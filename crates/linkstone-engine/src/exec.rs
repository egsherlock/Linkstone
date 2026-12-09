//! The executor: applies a plan account by account under the install lock, journalling
//! every step, checking the game before the run, before and after each account and
//! right before each link goes in (I-4, I-6, I-9, LK-02).

use std::time::Duration;

use linkstone_core::ErrorCode;
use linkstone_core::journal::{Journal, steps as core_steps};
use linkstone_core::model::{AccountId, OpId};
use linkstone_core::platform::Platform;
use linkstone_core::restore::Store;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::error::EngineError;
use crate::fence::Fence;
use crate::game::GameCheck;
use crate::input::VersionInput;
use crate::plan::{Plan, build};
use crate::progress::{AccountStep, ProgressEvent, ProgressSink};
use crate::runner::{Runner, StepHook, UnitResult, UnitSpec};
use crate::steps::{Ctx, MoveRole, Step};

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
            Step::Verify { .. } | Step::VerifyMoved { .. } => AccountStep::Checking,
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

/// Apply a plan. Refuses a plan that is stale (the disk changed since it was built), has
/// blockers or unanswered questions, or a version whose recovery has not run.
pub fn exec(
    platform: &Platform,
    version: &VersionInput,
    plan: &Plan,
    game: &dyn GameCheck,
    sink: &dyn ProgressSink,
    options: &ExecOptions,
) -> Result<ExecReport, EngineError> {
    if !plan.can_apply() {
        return Err(EngineError::NotApplicable {
            reason: format!(
                "blockers {:?}, questions {:?}",
                plan.blockers, plan.questions
            ),
        });
    }
    if !wait_for_game(game, sink) {
        return Err(EngineError::Cancelled);
    }
    let fs = platform.fs.as_ref();
    let fence = Fence::new(fs, platform.identity.as_ref(), &version.folder)?;
    let store = Store::new(&version.folder);
    // EX-21 before the lock can even be taken: Linkstone's folders are plain folders on
    // the version's volume (created when absent).
    store.prepare(fs, platform.identity.as_ref(), platform.links.as_ref())?;
    let (journal, contents) = Journal::open(
        platform.fs.clone(),
        platform.clock.clone(),
        &store.linkstone_dir(),
    )?;
    if !contents.unfinished_ops().is_empty() {
        return Err(EngineError::RecoveryNeeded);
    }
    let op = OpId::new();
    let built = build(platform, version, &plan.request, None, op, true)?;
    if built.plan.basis != plan.basis {
        return Err(EngineError::StalePlan {
            fresh: Box::new(built.plan),
        });
    }
    if !built.plan.can_apply() {
        return Err(EngineError::NotApplicable {
            reason: format!("blockers {:?}", built.plan.blockers),
        });
    }
    let mut report = ExecReport {
        op,
        done: Vec::new(),
        failed: Vec::new(),
        not_started: Vec::new(),
        needs_attention: Vec::new(),
        notes: Vec::new(),
        new_main: None,
    };
    sink.event(ProgressEvent::Started {
        total_accounts: built.units.len() as u32,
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
    for spec in &built.units {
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
    };
    let runner = Runner {
        ctx,
        journal: &journal,
        op,
    };
    let mut stopped = false;
    let mut any_committed = false;
    for (u, spec) in built.units.iter().enumerate() {
        let accounts = unit_accounts(version, spec);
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
        // I-3: what the plan saw is still there.
        if let Err(e) = check_expectations(&runner.ctx, spec) {
            report
                .failed
                .extend(accounts.iter().map(|a| AccountFailure {
                    account: a.clone(),
                    code: e.code(),
                    rolled_back: true,
                    detail: e.to_string(),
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
            continue;
        }
        let mut hook = Hook {
            sink,
            account: unit_account(version, spec),
            last: None,
        };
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
                report
                    .failed
                    .extend(accounts.iter().map(|a| AccountFailure {
                        account: a.clone(),
                        code,
                        rolled_back: true,
                        detail: error.to_string(),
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

/// PM-01 after retries: a sharing violation or "access denied" on a move or removal is
/// most often something holding a file; the core cannot yet tell it from a real
/// permission problem (no Restart Manager or permission probe), so both report as in use.
fn classify_failure(e: &EngineError) -> ErrorCode {
    match e {
        EngineError::Core(linkstone_core::CoreError::AccessDenied { .. }) => ErrorCode::FileInUse,
        other => other.code(),
    }
}

/// I-3: right before a unit, the items its first steps act on are still the ones the plan
/// saw (by identity).
fn check_expectations(ctx: &Ctx, spec: &UnitSpec) -> Result<(), EngineError> {
    let idp = ctx.platform.identity.as_ref();
    for s in &spec.steps {
        if let Step::Move {
            from,
            id: crate::steps::IdSource::Known(id),
            role: MoveRole::Aside | MoveRole::Park | MoveRole::Relocate,
            ..
        } = s
        {
            let found = idp.identity_no_follow(&ctx.abs(from)).ok();
            if found != Some(*id) {
                return Err(EngineError::Core(linkstone_core::CoreError::Unexpected {
                    what: format!("{} changed since the plan", from.display_lossy()),
                }));
            }
        }
    }
    Ok(())
}
