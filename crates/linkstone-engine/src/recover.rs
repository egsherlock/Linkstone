//! Start-up recovery (FAILURE-MODES section 4 "Start-up recovery"): take the lock, read
//! the journal, reconcile every unfinished operation from what is on disk ("put back if
//! the link is not yet in place, finish if it is"), then tidy Linkstone's own leftover
//! temp names (EX-18). Anything that matches no expected state is left alone and the
//! version goes look-only, with a precise reason and a step a person can follow
//! ([`RecoveryReport::attention`]). Recovery journals what it does, so it can itself be
//! interrupted and run again.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;

use linkstone_core::ErrorCode;
use linkstone_core::journal::{Journal, LINKSTONE_DIR, Phase, steps as core_steps};
use linkstone_core::model::{AccountId, EncodedPath, OpId, temp_names};
use linkstone_core::platform::{Node, Platform};
use linkstone_core::restore::{
    self, MANIFEST_VERSION, Manifest, RemovedLinkNote, RestorePointId, Store,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::attention::Attention;
use crate::error::EngineError;
use crate::exec::{ExecOptions, unit_accounts, wait_for_game};
use crate::fence::Fence;
use crate::game::GameCheck;
use crate::input::{VersionInput, account_rel};
use crate::plan::{OpHeader, OpKind};
use crate::progress::{AccountStep, ProgressEvent, ProgressSink};
use crate::runner::{End, OpView, Runner, StepHook, UnitResult, UnitSpec, view};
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
    /// For each state that matched nothing: what, where, and what a person can do.
    #[serde(default)]
    pub attention: Vec<Attention>,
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
    let (journal, contents) = match crate::exec::open_journal(platform, &store.linkstone_dir()) {
        Ok(j) => j,
        // Damaged or newer history, and (N3-8) a link where the lock or the journal
        // should be: look-only for this version, nothing followed.
        Err(e) if e.is_look_only() => {
            report.look_only = Some(e.code());
            return Ok(report);
        }
        Err(e) => return Err(e.into()),
    };
    let linkstone_id = platform
        .identity
        .identity_no_follow(&version.folder.join(LINKSTONE_DIR))
        .ok();
    let unfinished: BTreeSet<OpId> = contents.unfinished_ops().into_iter().collect();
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
                linkstone_id,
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
            // I-9, L-1: the game is closed before each account is reconciled.
            if !wait_for_game(game, sink) {
                return Err(EngineError::Cancelled);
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
                    if let Some(a) = error.attention() {
                        report.attention.push(a.clone());
                    }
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
    let ctx = Ctx {
        platform,
        fence: &fence,
        store: &store,
        retry: &options.retry_delays,
        linkstone_id,
    };
    let (swept, notes, attention) = sweep(&ctx, version, &journal, &ops, game, sink)?;
    report.swept = swept;
    report.notes.extend(notes);
    report.attention.extend(attention);
    Ok(report)
}

/// L-2: the stored target each known operation recorded for its temp and parked links.
fn recorded_targets(ops: &[OpView]) -> BTreeMap<EncodedPath, EncodedPath> {
    let mut out = BTreeMap::new();
    for o in ops {
        for uv in o.units.values() {
            for (i, s) in uv.spec.steps.iter().enumerate() {
                match s {
                    Step::Move {
                        to,
                        role: MoveRole::Park,
                        link: Some(note),
                        ..
                    } => {
                        out.insert(to.clone(), note.stored.clone());
                    }
                    Step::RecreateLink { temp, note } => {
                        out.insert(temp.clone(), note.stored.clone());
                    }
                    Step::MakeLink { temp, .. } => {
                        if let Some(stored) = uv
                            .outs
                            .get(&i)
                            .and_then(|o| o.get("stored"))
                            .and_then(|v| serde_json::from_value::<EncodedPath>(v.clone()).ok())
                        {
                            out.insert(temp.clone(), stored);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// EX-18: Linkstone temp names beside account settings whose operation is finished or
/// unknown. Links are removed under I-7 (their target noted in a restore point) when
/// their stored target is the one the journal recorded for them, or when their
/// operation is not in the journal at all; anything else is moved into a restore point
/// named "Unfinished work found". Done as its own journalled operation that only ever
/// moves forward.
fn sweep(
    ctx: &Ctx,
    version: &VersionInput,
    journal: &Journal,
    ops: &[OpView],
    game: &dyn GameCheck,
    sink: &dyn ProgressSink,
) -> Result<(u32, Vec<String>, Vec<crate::attention::Attention>), EngineError> {
    let platform = ctx.platform;
    let fs = platform.fs.as_ref();
    let links = platform.links.as_ref();
    let idp = platform.identity.as_ref();
    let op = OpId::new();
    let now = platform.clock.now();
    let known_ops: BTreeSet<OpId> = ops.iter().map(|o| o.op).collect();
    let recorded = recorded_targets(ops);
    let mut units = Vec::new();
    let mut count = 0u32;
    let mut notes = Vec::new();
    let mut attention = Vec::new();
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
            let Some((_, item_op, _)) = temp_names::parse(&e.name) else {
                continue;
            };
            let rel = EncodedPath::from(dir_rel.join(&e.name));
            let path = version.folder.join(rel.as_path());
            match links.inspect(&path)? {
                Node::DirLink(l) => {
                    if known_ops.contains(&item_op)
                        && let Some(expected) = recorded.get(&rel)
                        && expected.as_os_str() != l.stored_target
                    {
                        notes.push(format!(
                            "left alone: {} does not point where its record says",
                            rel.display_lossy()
                        ));
                        continue;
                    }
                    removed.push(RemovedLinkNote {
                        at: rel.clone(),
                        stored_target: EncodedPath::new(&l.stored_target),
                        label: format!("A leftover link beside {}'s addon settings", a.label),
                    });
                    drops.push(Step::DropParked {
                        park: rel.clone(),
                        stored: EncodedPath::new(&l.stored_target),
                    });
                }
                // A Locked leftover (macOS) cannot be moved and is never unlocked: left
                // where it is and reported; the rest of the tidy carries on.
                Node::File { .. } | Node::Directory { .. } if ctx.is_locked(&path) => {
                    attention.push(crate::attention::Attention::new(
                        crate::attention::AttentionKind::UnexpectedTempItem,
                        &rel,
                        None,
                    ));
                    continue;
                }
                Node::File { identity, .. } | Node::Directory { identity, .. } => {
                    // A leftover of Linkstone's own never holds links; one that does is
                    // not Linkstone's and is left alone (restore points never hold links).
                    match crate::content::describe(
                        fs,
                        links,
                        &path,
                        rel.clone(),
                        format!("Unfinished work found beside {}'s settings", a.label),
                        true,
                    ) {
                        Ok(d) if d.inside.is_empty() => items.push(d.item),
                        _ => continue,
                    }
                    moves.push((rel.clone(), identity));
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
        let mut steps = vec![Step::MakeRestorePoint {
            manifest,
            slots,
            links: Vec::new(),
        }];
        for (from, id) in moves {
            let to = EncodedPath::from(
                std::path::Path::new(LINKSTONE_DIR)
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
                rp: Some(rp.clone()),
                unlock: None,
                refuse_read_only: false,
            });
        }
        steps.extend(drops);
        let account = Some(EncodedPath::new(&a.folder));
        let records =
            crate::records::name_steps(crate::records::Family::Sweep, &steps, account.as_ref());
        units.push(UnitSpec {
            account,
            accounts: vec![EncodedPath::new(&a.folder)],
            steps,
            // Always finishes once begun: removing a leftover link cannot be put back.
            pivot: 0,
            before: None,
            records,
        });
    }
    if units.is_empty() {
        return Ok((0, notes, attention));
    }
    let header = OpHeader {
        kind: OpKind::Sweep,
        version_name: version.name.clone(),
        main: None,
        main_path: None,
        previous_main: None,
        from: None,
        labels: Vec::new(),
        settings: None,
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
            fence: ctx.fence,
            store: ctx.store,
            retry: ctx.retry,
            linkstone_id: ctx.linkstone_id,
        },
        journal,
        op,
    };
    for (u, spec) in units.iter().enumerate() {
        // L-1: the tidy changes nothing while the game runs.
        if !wait_for_game(game, sink) {
            return Err(EngineError::Cancelled);
        }
        match runner.run_live(u, spec, None, &mut crate::runner::NoHook) {
            UnitResult::Committed { .. } | UnitResult::GameStarted => {}
            UnitResult::Stuck { error } | UnitResult::RolledBack { error } => return Err(error),
        }
    }
    journal.done(op, None, core_steps::COMMIT, json!({}))?;
    Ok((count, notes, attention))
}
