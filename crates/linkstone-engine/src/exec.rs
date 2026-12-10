//! The executor: applies a plan account by account under the install lock, journalling
//! every step, checking the game before the run, before and after each account and
//! right before each link goes in (I-4, I-6, I-9, LK-02).

use std::time::Duration;

use linkstone_core::ErrorCode;
use linkstone_core::journal::{Journal, LINKSTONE_DIR, steps as core_steps};
use linkstone_core::model::{AccountId, OpId};
use linkstone_core::platform::{Node, Platform};
use linkstone_core::restore::Store;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::attention::Attention;
use crate::case_names;
use crate::error::{EngineError, InUseCause};
use crate::fence::Fence;
use crate::game::GameCheck;
use crate::input::VersionInput;
use crate::plan::{Blocker, Built, Plan, build};
use crate::progress::{AccountStep, ProgressEvent, ProgressSink};
use crate::runner::{NoHook, Runner, StepHook, UnitResult, UnitSpec};
use crate::steps::{Ctx, MoveRole, Step, Target};

/// Knobs for a run.
#[derive(Debug, Clone)]
pub struct ExecOptions {
    /// PM-01: waits between retries when something is in use (about 3 seconds in all).
    pub retry_delays: Vec<Duration>,
}

impl Default for ExecOptions {
    fn default() -> Self {
        Self {
            retry_delays: [50, 100, 200, 400, 800, 1450]
                .into_iter()
                .map(Duration::from_millis)
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountFailure {
    pub account: AccountId,
    pub code: ErrorCode,
    /// The account was put back exactly as it was.
    pub rolled_back: bool,
    /// For the report only.
    pub detail: String,
    /// For "in use": which of PM-01's three causes, with program names (A-10).
    #[serde(default)]
    pub cause: Option<InUseCause>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecReport {
    /// The history entry this run made.
    pub op: OpId,
    pub done: Vec<AccountId>,
    pub failed: Vec<AccountFailure>,
    pub not_started: Vec<AccountId>,
    /// Left for start-up recovery: the run stopped (journal unwritable or a state that
    /// matches nothing). The version is look-only until recovery has run.
    pub needs_attention: Vec<AccountId>,
    pub notes: Vec<String>,
    /// After a main change: the main the caller must record from now on.
    pub new_main: Option<AccountId>,
    /// For each state that matched nothing: what, where, and what a person can do.
    #[serde(default)]
    pub attention: Vec<Attention>,
    /// H-2: the main's settings folder changed during the run; the run stopped.
    #[serde(default)]
    pub main_folder_changed: bool,
}

pub(crate) fn unit_accounts(version: &VersionInput, spec: &UnitSpec) -> Vec<AccountId> {
    spec.accounts
        .iter()
        .filter_map(|f| {
            version
                .account_by_folder(f.as_os_str())
                .map(|a| a.id.clone())
        })
        .collect()
}

pub(crate) fn unit_account(version: &VersionInput, spec: &UnitSpec) -> Option<AccountId> {
    spec.account
        .as_ref()
        .and_then(|f| version.account_by_folder(f.as_os_str()))
        .map(|a| a.id.clone())
}

struct Hook<'a> {
    sink: &'a dyn ProgressSink,
    account: Option<AccountId>,
    last: Option<AccountStep>,
}

impl StepHook for Hook<'_> {
    fn before_step(&mut self, step: &Step) {
        let s = match step {
            Step::MakeRestorePoint { .. }
            | Step::Move {
                role: MoveRole::Aside | MoveRole::Park,
                ..
            } => AccountStep::SavingBackup,
            Step::Verify { .. } | Step::VerifyMoved { .. } | Step::VerifyLink { .. } => {
                AccountStep::Checking
            }
            _ => AccountStep::Linking,
        };
        // Steps only move forward on screen: backup, link, check (copies interleave
        // backups and writes, which would otherwise flicker).
        let rank = |x: &AccountStep| match x {
            AccountStep::SavingBackup => 1,
            AccountStep::Linking => 2,
            AccountStep::Checking => 3,
            _ => 0,
        };
        if self.last.as_ref().is_none_or(|l| rank(&s) > rank(l))
            && let Some(a) = &self.account
        {
            self.sink.event(ProgressEvent::Account {
                account: a.clone(),
                step: s.clone(),
            });
            self.last = Some(s);
        }
    }
    fn putting_back(&mut self) {
        if let Some(a) = &self.account {
            self.sink.event(ProgressEvent::Account {
                account: a.clone(),
                step: AccountStep::PuttingBack,
            });
        }
    }
}

/// Wait while the game runs. `false`: the caller gave up.
pub(crate) fn wait_for_game(game: &dyn GameCheck, sink: &dyn ProgressSink) -> bool {
    if !game.is_running() {
        return true;
    }
    sink.event(ProgressEvent::WaitingForGame);
    loop {
        if !game.wait() {
            return false;
        }
        if !game.is_running() {
            sink.event(ProgressEvent::GameClosed);
            return true;
        }
    }
}

fn main_changed(blockers: &[Blocker]) -> Option<EngineError> {
    blockers.iter().find_map(|b| match b {
        Blocker::MainChanged { main, folder } => Some(EngineError::MainChanged {
            main: main.clone(),
            folder: folder.clone(),
        }),
        _ => None,
    })
}

/// Take the install lock, retrying briefly: another window's look-only probe holds it
/// for an instant (second review N-7), which must not read as "another window working".
pub(crate) fn open_journal(
    platform: &Platform,
    dir: &std::path::Path,
) -> Result<(Journal, linkstone_core::journal::Contents), linkstone_core::CoreError> {
    let mut tries = 0;
    loop {
        match Journal::open(platform.fs.clone(), platform.clock.clone(), dir) {
            Err(linkstone_core::CoreError::OtherWindow) if tries < 10 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(25));
            }
            other => return other,
        }
    }
}

/// Rebuild the plan and refuse it if it differs from the one shown.
fn rebuilt(
    platform: &Platform,
    version: &VersionInput,
    plan: &Plan,
    op: OpId,
    lock_held_by_us: bool,
) -> Result<Built, EngineError> {
    // Content is hashed only under the lock, once, for what will be moved or copied; a
    // check without the lock compares names, sizes, times and identities (L-4).
    let built = build(
        platform,
        version,
        &plan.request,
        None,
        op,
        lock_held_by_us,
        lock_held_by_us,
    )?;
    if let Some(e) = main_changed(&built.plan.blockers) {
        return Err(e);
    }
    if built.plan.basis != plan.basis {
        return Err(EngineError::StalePlan {
            fresh: Box::new(built.plan),
        });
    }
    if !built.plan.can_apply() {
        return Err(EngineError::NotApplicable {
            reason: format!("blockers {}", kinds(&built.plan.blockers)),
        });
    }
    Ok(built)
}

/// R6-2: the serialised `kind` of each blocker or question, and nothing else. Their
/// fields carry account ids (an account's id is its folder name, the Battle.net account
/// number), and this text reaches the player's "Copy report" as an error detail.
pub(crate) fn kinds<T: serde::Serialize>(items: &[T]) -> String {
    let names: Vec<String> = items
        .iter()
        .map(|x| {
            serde_json::to_value(x)
                .ok()
                .and_then(|v| match v {
                    serde_json::Value::String(s) => Some(s),
                    v => v.get("kind").and_then(|k| k.as_str()).map(str::to_string),
                })
                .unwrap_or_else(|| "other".to_string())
        })
        .collect();
    if names.is_empty() {
        "none".to_string()
    } else {
        names.join(", ")
    }
}

/// Apply a plan. Refuses a plan that is stale (the disk changed since it was built), has
/// blockers or unanswered questions, a main the install does not record, or a version
/// whose recovery has not run.
pub fn exec(
    platform: &Platform,
    version: &VersionInput,
    plan: &Plan,
    game: &dyn GameCheck,
    sink: &dyn ProgressSink,
    options: &ExecOptions,
) -> Result<ExecReport, EngineError> {
    if let Some(e) = main_changed(&plan.blockers) {
        return Err(e);
    }
    if !plan.can_apply() {
        return Err(EngineError::NotApplicable {
            reason: format!(
                "blockers {}, questions {}",
                kinds(&plan.blockers),
                kinds(&plan.questions)
            ),
        });
    }
    if !wait_for_game(game, sink) {
        return Err(EngineError::Cancelled);
    }
    let fs = platform.fs.as_ref();
    let fence = Fence::new(fs, platform.identity.as_ref(), &version.folder)?;
    let store = Store::new(&version.folder);
    let op = OpId::new();
    // L-3: Linkstone's folders are made only for a plan that still holds. When they do
    // not exist yet nobody can hold the lock, so the plan is checked first without it,
    // and again under it.
    if matches!(
        platform.links.inspect(&store.linkstone_dir())?,
        Node::Absent
    ) {
        rebuilt(platform, version, plan, op, false)?;
    }
    // EX-21: Linkstone's folders are plain folders on the version's volume.
    store.prepare(fs, platform.identity.as_ref(), platform.links.as_ref())?;
    let (journal, contents) = open_journal(platform, &store.linkstone_dir())?;
    if !contents.unfinished_ops().is_empty() {
        return Err(EngineError::RecoveryNeeded);
    }
    let built = rebuilt(platform, version, plan, op, true)?;
    let linkstone_id = platform
        .identity
        .identity_no_follow(&version.folder.join(LINKSTONE_DIR))
        .ok();
    let mut report = ExecReport {
        op,
        done: Vec::new(),
        failed: Vec::new(),
        not_started: Vec::new(),
        needs_attention: Vec::new(),
        notes: Vec::new(),
        new_main: None,
        attention: Vec::new(),
        main_folder_changed: false,
    };
    sink.event(ProgressEvent::Started {
        total_accounts: built
            .units
            .iter()
            .filter(|u| !crate::plan::record_only(u))
            .count() as u32,
    });
    if built.units.is_empty() {
        sink.event(ProgressEvent::Finished {
            done: 0,
            failed: 0,
            not_started: 0,
        });
        return Ok(report);
    }
    journal.append(
        op,
        None,
        core_steps::BEGIN,
        linkstone_core::journal::Phase::Intent,
        serde_json::to_value(&built.header).unwrap_or(json!({})),
    )?;
    for spec in built.units.iter().filter(|u| !crate::plan::record_only(u)) {
        if let Some(a) = unit_account(version, spec) {
            sink.event(ProgressEvent::Account {
                account: a,
                step: AccountStep::Waiting,
            });
        }
    }
    let ctx = Ctx {
        platform,
        fence: &fence,
        store: &store,
        retry: &options.retry_delays,
        linkstone_id,
    };
    let runner = Runner {
        ctx,
        journal: &journal,
        op,
    };
    let mut stopped = false;
    let mut any_committed = false;
    for (u, spec) in built.units.iter().enumerate() {
        let accounts = if crate::plan::record_only(spec) {
            Vec::new()
        } else {
            unit_accounts(version, spec)
        };
        if stopped {
            report.not_started.extend(accounts);
            continue;
        }
        // I-9: checked before each account, waiting if needed.
        if !wait_for_game(game, sink) {
            stopped = true;
            report.not_started.extend(accounts);
            continue;
        }
        // I-3, H-2: what the plan saw is still there, and the main's folder is still the
        // one every link must reach. L5-6 (EX-26): on Linux, no name that differs only in
        // case has appeared since the plan.
        let checked = case_names_now(fs, version, &accounts)
            .and_then(|()| check_expectations(&runner.ctx, spec));
        if let Err(e) = checked {
            let main_gone = matches!(e, EngineError::MainFolderChanged { .. });
            report
                .failed
                .extend(accounts.iter().map(|a| AccountFailure {
                    account: a.clone(),
                    code: e.code(),
                    rolled_back: true,
                    detail: e.to_string(),
                    cause: None,
                }));
            for a in &accounts {
                sink.event(ProgressEvent::Account {
                    account: a.clone(),
                    step: AccountStep::Failed {
                        code: e.code(),
                        rolled_back: true,
                    },
                });
            }
            if main_gone {
                report.main_folder_changed = true;
                stopped = true;
            }
            continue;
        }
        let mut hook = Hook {
            sink,
            account: unit_account(version, spec),
            last: None,
        };
        // Confirmations only (Finding A): journalled, not reported as accounts changed.
        if crate::plan::record_only(spec) {
            if let UnitResult::Committed { .. } = runner.run_live(u, spec, None, &mut NoHook) {
                any_committed = true;
            }
            continue;
        }
        let result = runner.run_live(u, spec, Some(game), &mut hook);
        let event_step = match &result {
            UnitResult::Committed { notes } => {
                any_committed = true;
                report.done.extend(accounts.clone());
                report.notes.extend(notes.iter().cloned());
                AccountStep::Done
            }
            UnitResult::RolledBack { error } => {
                let code = classify_failure(error);
                let cause = match error {
                    EngineError::InUse { cause, .. } => Some(cause.clone()),
                    _ => None,
                };
                // H-2: stop before touching another account.
                if matches!(error, EngineError::MainFolderChanged { .. }) {
                    report.main_folder_changed = true;
                    stopped = true;
                }
                report
                    .failed
                    .extend(accounts.iter().map(|a| AccountFailure {
                        account: a.clone(),
                        code,
                        rolled_back: true,
                        detail: error.to_string(),
                        cause: cause.clone(),
                    }));
                AccountStep::Failed {
                    code,
                    rolled_back: true,
                }
            }
            UnitResult::GameStarted => {
                report
                    .failed
                    .extend(accounts.iter().map(|a| AccountFailure {
                        account: a.clone(),
                        code: ErrorCode::GameRunning,
                        rolled_back: true,
                        detail: "the game started".into(),
                        cause: None,
                    }));
                AccountStep::Failed {
                    code: ErrorCode::GameRunning,
                    rolled_back: true,
                }
            }
            UnitResult::Stuck { error } => {
                stopped = true;
                report.needs_attention.extend(accounts.clone());
                report.notes.push(error.to_string());
                if let Some(a) = error.attention() {
                    report.attention.push(a.clone());
                }
                AccountStep::Failed {
                    code: classify_failure(error),
                    rolled_back: false,
                }
            }
        };
        for a in &accounts {
            sink.event(ProgressEvent::Account {
                account: a.clone(),
                step: event_step.clone(),
            });
        }
        // I-9: checked after each account too; the next waits until the game closes.
        if !stopped && game.is_running() && !wait_for_game(game, sink) {
            stopped = true;
        }
    }
    // A unit left for recovery keeps the operation open, so recovery reconciles it.
    if report.needs_attention.is_empty() {
        let end = if any_committed {
            core_steps::COMMIT
        } else {
            core_steps::ABANDON
        };
        journal.done(op, None, end, json!({}))?;
    }
    if any_committed {
        report.new_main = built.new_main.clone();
    }
    sink.event(ProgressEvent::Finished {
        done: report.done.len() as u32,
        failed: (report.failed.len() + report.needs_attention.len()) as u32,
        not_started: report.not_started.len() as u32,
    });
    Ok(report)
}

fn classify_failure(e: &EngineError) -> ErrorCode {
    e.code()
}

/// L5-6 (EX-26): where the game reads names without case (Linux), the plan's case rule
/// again, right before a unit changes anything: the settings tree and the folders above it
/// ([`case_names::settings_tree_clash`]) and each of the unit's accounts
/// ([`case_names::account_clash`]). A twin made by another tool since the plan fails the
/// unit with nothing changed. Elsewhere nothing to do.
fn case_names_now(
    fs: &dyn linkstone_core::platform::Fs,
    version: &VersionInput,
    accounts: &[AccountId],
) -> Result<(), EngineError> {
    if !case_names::CASE_BLIND_GAME {
        return Ok(());
    }
    let changed = || {
        Err(EngineError::Core(linkstone_core::CoreError::Unexpected {
            what: "names that differ only in letter case appeared since the plan".into(),
        }))
    };
    if case_names::settings_tree_clash(fs, &version.folder) {
        return changed();
    }
    let accounts_dir = version.folder.join("WTF").join("Account");
    for id in accounts {
        if let Some(a) = version.accounts.iter().find(|a| &a.id == id)
            && case_names::account_clash(fs, &accounts_dir, &a.folder)
        {
            return changed();
        }
    }
    Ok(())
}

/// I-3: right before a unit, the items its first steps act on are still the ones the plan
/// saw (by identity); H-2: the main's settings folder is still the pinned plain folder.
fn check_expectations(ctx: &Ctx, spec: &UnitSpec) -> Result<(), EngineError> {
    let idp = ctx.platform.identity.as_ref();
    let mut relocated = false;
    for s in &spec.steps {
        match s {
            Step::Move {
                from,
                id: crate::steps::IdSource::Known(id),
                role: role @ (MoveRole::Aside | MoveRole::Park | MoveRole::Relocate),
                refuse_read_only,
                ..
            } => {
                if *role == MoveRole::Relocate {
                    relocated = true;
                }
                let found = idp.identity_no_follow(&ctx.abs(from)).ok();
                if found != Some(*id) {
                    return Err(EngineError::Core(linkstone_core::CoreError::Unexpected {
                        what: format!("{} changed since the plan", from.display_shown()),
                    }));
                }
                // CP-08: locked since the plan, so never asked about (the move checks
                // again, for a lock set while this account is being changed).
                if *refuse_read_only
                    && crate::steps::locked_since_plan(ctx.platform.fs.as_ref(), &ctx.abs(from))
                {
                    return Err(crate::steps::locked_since_plan_error(from));
                }
            }
            // The link target only exists at its place before a main change moves it.
            Step::MakeLink {
                target: target @ Target::Rel(_),
                pin: Some(pin),
                ..
            } if !relocated => {
                let t = ctx.target(target);
                let ok = matches!(
                    ctx.platform.links.inspect(&t),
                    Ok(Node::Directory { identity, .. }) if identity == *pin
                );
                if !ok {
                    return Err(EngineError::MainFolderChanged { path: t });
                }
            }
            _ => {}
        }
    }
    Ok(())
}
