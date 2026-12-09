//! Start-up recovery (FAILURE-MODES section 4 "Start-up recovery"): take the lock, read
//! the journal, reconcile every unfinished operation from what is on disk ("put back if
//! the link is not yet in place, finish if it is"), then tidy Linkstone's own leftover
//! temp names (EX-18). Anything that matches no expected state is left alone and the
//! version goes look-only (safe mode). Recovery journals what it does, so it can itself
//! be interrupted and run again.

use std::collections::BTreeSet;
use std::ffi::OsStr;

use linkstone_core::journal::{Journal, Phase, steps as core_steps};
use linkstone_core::model::{AccountId, EncodedPath, OpId, temp_names};
use linkstone_core::platform::{Node, Platform};
use linkstone_core::restore::{
    self, MANIFEST_VERSION, Manifest, RemovedLinkNote, RestorePointId, Store,
};
use linkstone_core::{CoreError, ErrorCode};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::error::EngineError;
use crate::exec::{ExecOptions, unit_accounts, wait_for_game};
use crate::fence::Fence;
use crate::game::GameCheck;
use crate::input::{VersionInput, account_rel};
use crate::plan::{OpHeader, OpKind};
use crate::progress::{AccountStep, ProgressEvent, ProgressSink};
use crate::runner::{End, Runner, StepHook, UnitResult, UnitSpec, view};
use crate::steps::{Ctx, IdSource, MoveRole, Step};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryReport {
    /// "WoW2's linking was finished."
    pub finished: Vec<AccountId>,
    /// "WoW2 was put back as it was."
    pub put_back: Vec<AccountId>,
    /// Left alone: what is on disk matches nothing expected.
    pub needs_attention: Vec<AccountId>,
    /// The version is look-only until this is sorted out (CR-03, CR-07, unmatched state).
    pub look_only: Option<ErrorCode>,
    /// Leftover temp items moved into a restore point or removed (EX-18).
    pub swept: u32,
    /// Operations reconciled.
    pub ops: Vec<OpId>,
    /// For the report.
    pub notes: Vec<String>,
}

struct Hook<'a> {
    sink: &'a dyn ProgressSink,
    accounts: Vec<AccountId>,
}

impl StepHook for Hook<'_> {
    fn before_step(&mut self, _step: &Step) {}
    fn putting_back(&mut self) {
        for a in &self.accounts {
            self.sink.event(ProgressEvent::Account {
                account: a.clone(),
                step: AccountStep::PuttingBack,
            });
        }
    }
}

/// Run before anything else is allowed for this version. Idempotent.
pub fn recover(
    platform: &Platform,
    version: &VersionInput,
    game: &dyn GameCheck,
    sink: &dyn ProgressSink,
) -> Result<RecoveryReport, EngineError> {
    let mut report = RecoveryReport::default();
    let fs = platform.fs.as_ref();
    let store = Store::new(&version.folder);
    // CR-04: no Linkstone folder means nothing to reconcile; History is rebuilt from what
    // is on disk.
    match platform.links.inspect(&store.linkstone_dir())? {
        Node::Absent => return Ok(report),
        Node::Directory { .. } => {}
        _ => {
            report.look_only = Some(ErrorCode::RestorePointsMoved);
            return Ok(report);
        }
    }
    let fence = Fence::new(fs, platform.identity.as_ref(), &version.folder)?;
    let (journal, contents) = match Journal::open(
        platform.fs.clone(),
        platform.clock.clone(),
        &store.linkstone_dir(),
    ) {
        Ok(j) => j,
        Err(e @ (CoreError::HistoryDamaged { .. } | CoreError::NewerHistory { .. })) => {
            report.look_only = Some(e.code());
            return Ok(report);
        }
        Err(e) => return Err(e.into()),
    };
    let unfinished: BTreeSet<OpId> = contents.unfinished_ops().into_iter().collect();
    if !unfinished.is_empty() && !wait_for_game(game, sink) {
        return Err(EngineError::Cancelled);
    }
    let options = ExecOptions::default();
    let ops = view(&contents);
    let mut stuck_ops = BTreeSet::new();
    for o in ops.iter().filter(|o| unfinished.contains(&o.op)) {
        report.ops.push(o.op);
        let runner = Runner {
            ctx: Ctx {
                platform,
                fence: &fence,
                store: &store,
                retry: &options.retry_delays,
            },
            journal: &journal,
            op: o.op,
        };
        let mut stuck = false;
        let mut any_committed = o.units.values().any(|u| u.end == Some(End::Committed));
        for (u, uv) in &o.units {
            if uv.end.is_some() {
                continue;
            }
            let accounts = unit_accounts(version, &uv.spec);
            let mut hook = Hook {
                sink,
                accounts: accounts.clone(),
            };
            match runner.reconcile(*u, uv, &mut hook) {
                UnitResult::Committed { notes } => {
                    any_committed = true;
                    report.finished.extend(accounts);
                    report.notes.extend(notes);
                }
                UnitResult::RolledBack { .. } | UnitResult::GameStarted => {
                    report.put_back.extend(accounts);
                }
                UnitResult::Stuck { error } => {
                    stuck = true;
                    report.needs_attention.extend(accounts);
                    report.notes.push(error.to_string());
                }
            }
        }
        if stuck {
            stuck_ops.insert(o.op);
            continue;
        }
        let end = if any_committed {
            core_steps::COMMIT
        } else {
            core_steps::ABANDON
        };
        journal.done(o.op, None, end, json!({}))?;
    }
    if !stuck_ops.is_empty() {
        report.look_only = Some(ErrorCode::Unknown);
        return Ok(report);
    }
    report.swept = sweep(platform, version, &fence, &store, &journal, &options)?;
    Ok(report)
}

/// EX-18: Linkstone temp names beside account settings whose operation is finished or
/// unknown. Links are removed under I-7 (their target noted in a restore point); anything
/// else is moved into a restore point named "Unfinished work found". Done as its own
/// journalled operation that only ever moves forward.
fn sweep(
    platform: &Platform,
    version: &VersionInput,
    fence: &Fence,
    store: &Store,
    journal: &Journal,
    options: &ExecOptions,
) -> Result<u32, EngineError> {
    let fs = platform.fs.as_ref();
    let links = platform.links.as_ref();
    let idp = platform.identity.as_ref();
    let op = OpId::new();
    let now = platform.clock.now();
    let mut units = Vec::new();
    let mut count = 0u32;
    for a in &version.accounts {
        let dir_rel = account_rel(&a.folder);
        let dir = version.folder.join(&dir_rel);
        if idp.require_real_components(&dir, &version.folder).is_err() {
            continue;
        }
        let Ok(entries) = fs.read_dir(&dir) else {
            continue;
        };
        let mut items = Vec::new();
        let mut removed = Vec::new();
        let mut moves = Vec::new();
        let mut drops = Vec::new();
        for e in entries {
            if temp_names::parse(&e.name).is_none() {
                continue;
            }
            let rel = dir_rel.join(&e.name);
            let path = version.folder.join(&rel);
            match links.inspect(&path)? {
                Node::DirLink(l) => {
                    removed.push(RemovedLinkNote {
                        at: EncodedPath::from(rel.as_path()),
                        stored_target: EncodedPath::new(&l.stored_target),
                        label: format!("A leftover link beside {}'s addon settings", a.label),
                    });
                    drops.push(Step::DropParked {
                        park: EncodedPath::from(rel.as_path()),
                        stored: EncodedPath::new(&l.stored_target),
                    });
                }
                Node::File { identity, .. } | Node::Directory { identity, .. } => {
                    match restore::describe(
                        fs,
                        &path,
                        EncodedPath::from(rel.as_path()),
                        format!("Unfinished work found beside {}'s settings", a.label),
                    ) {
                        Ok(item) => items.push(item),
                        Err(_) => continue,
                    }
                    moves.push((EncodedPath::from(rel.as_path()), identity));
                }
                _ => continue,
            }
            count += 1;
        }
        if moves.is_empty() && drops.is_empty() {
            continue;
        }
        let manifest = Manifest {
            v: MANIFEST_VERSION,
            id: RestorePointId::generate(now),
            op,
            created: now.to_string(),
            label: "Unfinished work found".into(),
            version_name: version.name.clone(),
            version_folder: EncodedPath::new(version.folder.file_name().unwrap_or(OsStr::new(""))),
            product: version.product.clone(),
            items,
            removed_links: removed,
        };
        let slots: Vec<EncodedPath> = manifest.items.iter().map(|i| i.original.clone()).collect();
        let rp = manifest.id.clone();
        let mut steps = vec![Step::MakeRestorePoint { manifest, slots }];
        for (from, id) in moves {
            let to = EncodedPath::from(
                std::path::Path::new(linkstone_core::journal::LINKSTONE_DIR)
                    .join(restore::RESTORE_POINTS_DIR)
                    .join(rp.as_str())
                    .join(restore::FILES_DIR)
                    .join(from.as_path()),
            );
            steps.push(Step::Move {
                from,
                to,
                id: IdSource::Known(id),
                role: MoveRole::Aside,
                link: None,
            });
        }
        steps.extend(drops);
        units.push(UnitSpec {
            account: Some(EncodedPath::new(&a.folder)),
            accounts: vec![EncodedPath::new(&a.folder)],
            steps,
            // Always finishes once begun: removing a leftover link cannot be put back.
            pivot: 0,
            before: None,
            records: Vec::new(),
        });
        let last = units.last_mut().expect("pushed");
        last.records = crate::records::name_steps(
            crate::records::Family::Sweep,
            &last.steps,
            last.account.as_ref(),
        );
    }
    if units.is_empty() {
        return Ok(0);
    }
    let header = OpHeader {
        kind: OpKind::Sweep,
        version_name: version.name.clone(),
        main: version
            .main_account()
            .map(|a| a.folder.to_string_lossy().into_owned()),
        main_path: version.main_account().map(|a| EncodedPath::new(&a.folder)),
        previous_main: None,
        from: None,
        labels: Vec::new(),
    };
    journal.append(
        op,
        None,
        core_steps::BEGIN,
        Phase::Intent,
        serde_json::to_value(&header).unwrap_or(json!({})),
    )?;
    let runner = Runner {
        ctx: Ctx {
            platform,
            fence,
            store,
            retry: &options.retry_delays,
        },
        journal,
        op,
    };
    for (u, spec) in units.iter().enumerate() {
        match runner.run_live(u, spec, None, &mut crate::runner::NoHook) {
            UnitResult::Committed { .. } => {}
            UnitResult::Stuck { error } => return Err(error),
            UnitResult::RolledBack { error } => return Err(error),
            UnitResult::GameStarted => {}
        }
    }
    journal.done(op, None, core_steps::COMMIT, json!({}))?;
    Ok(count)
}
