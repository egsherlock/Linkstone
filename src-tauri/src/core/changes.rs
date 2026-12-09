//! The commands that change game files: start-up recovery, plans, applying them,
//! cancelling a wait, and bringing things back. Real only in the `changes` build
//! ([`crate::CHANGES`]); the look-only build answers `notAvailableYet` from every one of
//! them except `recover_pending`, which reports nothing to do.
//!
//! The real platform is used only inside [`AppCore::apply_plan`], [`AppCore::undo`] and
//! recovery, under one lock for the whole app (a second change gets `busy`). Plans and
//! previews are built through the read-only platform: planning changes nothing.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use linkstone_core::model::{AccountId, OpId};
use linkstone_core::platform::Platform;
use linkstone_engine::{
    self as engine, Answers, EngineError, ExecOptions, GameCheck, ProgressSink, Request,
    RequestKind, VersionInput,
};
use linkstone_scan::checks;
use linkstone_scan::detect::Version;
use linkstone_scan::propose::{self, LoginGroup};
use linkstone_scan::status::{FirstRunState, LinkThing, Status};
use linkstone_scan::view::{self, BlockerView, VersionCardView};

use super::{AppCore, lock};
use crate::engine_map as map;
use crate::wire::{
    AccountNow, AccountNowEntry, ApplyResult, BuildPlanRequest, ErrorCode, FailedAccount,
    NotBroughtBack, Plan, PlanKind, ProgressEvent, RecoveryItem, RecoveryReport, UiError,
    UndoPreview, Winner,
};

/// The answers a bring back can carry (`undo`, `preview_undo`).
#[derive(Clone, Copy, Debug, Default)]
pub struct BringBackAnswers {
    /// `backupPartial`: bring back what is there.
    pub accept_partial: bool,
    /// `changedLinks`: bring back with the history's own record of links.
    pub accept_changed_links: bool,
}

/// The interface's progress callback.
pub type OnProgress<'a> = &'a (dyn Fn(ProgressEvent) + Send + Sync);

/// A plan kept for `apply_plan`.
#[derive(Clone)]
pub struct CachedPlan {
    pub version_id: String,
    /// What the engine was given; `exec` must get the same.
    pub input: VersionInput,
    /// The plan to run; `None` when nothing is switched on.
    pub engine: Option<engine::Plan>,
    pub req: BuildPlanRequest,
    /// The accounts switched on (link), saved to preferences after the run.
    pub include: Vec<AccountId>,
    pub drive: String,
}

#[derive(Default)]
pub struct RecoveryState {
    /// `recover_pending` has run at least once.
    pub ran: bool,
    /// Versions whose journal is reconciled, so changes may run.
    pub ready: HashSet<String>,
}

/// The change running now.
pub struct Running {
    pub plan_id: String,
    pub cancel: Arc<AtomicBool>,
    /// An account has started changing: too late to cancel.
    pub started: Arc<AtomicBool>,
}

/// "Is this version's game running?", the same check as the blockers (by file identity,
/// failing safe), and a wait that the user can cancel.
struct AppGame {
    platform: Platform,
    version: Version,
    wait: Duration,
    /// `None`: never wait (recovery reports the version as waiting instead).
    cancel: Option<Arc<AtomicBool>>,
}

impl GameCheck for AppGame {
    fn is_running(&self) -> bool {
        checks::game_running(&self.platform, &self.version).running
    }

    fn wait(&self) -> bool {
        let Some(cancel) = &self.cancel else {
            return false;
        };
        let until = Instant::now() + self.wait;
        while Instant::now() < until {
            if cancel.load(Ordering::SeqCst) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10).min(self.wait));
        }
        !cancel.load(Ordering::SeqCst)
    }
}

/// Forwards the engine's progress in the contract's shape.
struct Sink<'a> {
    version: String,
    out: Option<OnProgress<'a>>,
    started: Arc<AtomicBool>,
    /// The close guard's view of this run: held from the first account on (N3-11).
    run: &'a crate::close_guard::Run<'a>,
}

impl ProgressSink for Sink<'_> {
    fn event(&self, event: engine::ProgressEvent) {
        if let engine::ProgressEvent::Account { step, .. } = &event
            && *step != engine::AccountStep::Waiting
            && !self.started.swap(true, Ordering::SeqCst)
        {
            self.run.started();
        }
        if let (Some(out), Some(e)) = (self.out, map::progress(&self.version, &event)) {
            out(e);
        }
    }
}

fn refused(error: UiError) -> ApplyResult {
    ApplyResult {
        history_id: None,
        done: 0,
        failed: Vec::new(),
        refused: Some(error),
        cancelled: None,
        notes: Vec::new(),
        next_version: None,
        attention: None,
        main_folder_changed: None,
    }
}

fn empty_result() -> ApplyResult {
    ApplyResult {
        history_id: None,
        done: 0,
        failed: Vec::new(),
        refused: None,
        cancelled: None,
        notes: Vec::new(),
        next_version: None,
        attention: None,
        main_folder_changed: None,
    }
}

fn busy() -> UiError {
    UiError::new(ErrorCode::Busy, "another change is running")
}

impl AppCore {
    /// The one write lock. A lock poisoned by a crash in a test counts as free: the data
    /// it guards is nothing.
    fn try_write(&self) -> Result<MutexGuard<'_, ()>, UiError> {
        match self.writing.try_lock() {
            Ok(g) => Ok(g),
            Err(TryLockError::Poisoned(p)) => Ok(p.into_inner()),
            Err(TryLockError::WouldBlock) => Err(busy()),
        }
    }

    fn real(&self, command: &str) -> Result<&Platform, UiError> {
        // A constant: in the look-only build everything after this is dead code.
        if !crate::CHANGES {
            return Err(UiError::not_available_yet(command));
        }
        self.write_platform
            .as_ref()
            .ok_or_else(|| UiError::not_available_yet(command))
    }

    fn game_for(&self, v: &Version, cancel: Option<Arc<AtomicBool>>) -> AppGame {
        AppGame {
            platform: self.platform.clone(),
            version: v.clone(),
            wait: self.game_wait,
            cancel,
        }
    }

    fn version_clone(&self, id: &str) -> Result<Version, UiError> {
        self.with_version(id, |v| Ok(v.clone()))
    }

    // -----------------------------------------------------------------------------------
    // Recovery

    /// Recovery for one version (caller holds the write lock). `Ok(true)`: changes may
    /// run; `Ok(false)`: the game is open, try again.
    fn recover_version(
        &self,
        platform: &Platform,
        v: &Version,
        report: &mut RecoveryReport,
    ) -> bool {
        let (prefs, app) = self.snapshot();
        let input = self.input_for(v, &prefs, &app, None).0;
        let game = self.game_for(v, None);
        let id = v.id.0.clone();
        let item = |a: AccountId| RecoveryItem {
            version_id: id.clone(),
            account_id: a.0,
        };
        let label = |a: &AccountId| {
            input
                .account(a)
                .map_or_else(|| a.0.clone(), |x| x.label.clone())
        };
        // Recovery changes files: a close waits for it (N3-11).
        let _held = self.close_guard.recovering();
        match engine::recover(platform, &input, &game, &engine::NullSink) {
            Ok(r) => {
                report.finished.extend(r.finished.into_iter().map(item));
                report.rolled_back.extend(r.put_back.into_iter().map(item));
                report
                    .needs_attention
                    .extend(r.needs_attention.iter().map(label));
                // The engine's own words: what it found and the step a person can take.
                report
                    .needs_attention
                    .extend(r.attention.iter().map(|a| a.help.clone()));
                let found: Vec<_> = r.attention.iter().map(map::attention).collect();
                if !found.is_empty() {
                    report
                        .attention
                        .get_or_insert_with(Vec::new)
                        .extend(found.iter().cloned());
                }
                self.remember_attention(&id, found);
                if r.look_only.is_some() {
                    report.safe_mode.push(id.clone());
                    lock(&self.recovery).ready.remove(&id);
                } else {
                    lock(&self.recovery).ready.insert(id.clone());
                }
                if !r.ops.is_empty() || r.swept > 0 {
                    log::info!(
                        "recovery on {}: {} operations, {} swept",
                        id,
                        r.ops.len(),
                        r.swept
                    );
                }
                true
            }
            Err(EngineError::Cancelled) => {
                report.waiting_for_game.push(id);
                false
            }
            Err(e) => {
                log::error!("recovery failed on {id}: {e}");
                report
                    .needs_attention
                    .push(format!("{}: {e}", map::version_name(v.code)));
                report.safe_mode.push(id.clone());
                lock(&self.recovery).ready.remove(&id);
                true
            }
        }
    }

    /// At start, before anything else: finishes or puts back every interrupted run, per
    /// version. Versions whose game is open are listed in `waitingForGame`; call again.
    pub fn recover_pending(&self) -> RecoveryReport {
        let mut report = RecoveryReport::default();
        let Some(platform) = self.write_platform.as_ref().filter(|_| crate::CHANGES) else {
            lock(&self.recovery).ran = true;
            return report;
        };
        let Ok(_w) = self.try_write() else {
            return report;
        };
        let scan = self.detect();
        for v in scan.versions() {
            self.recover_version(platform, v, &mut report);
        }
        lock(&self.recovery).ran = true;
        if !report.finished.is_empty() || !report.rolled_back.is_empty() {
            self.detect();
        }
        report
    }

    /// What recovery or a run found on a version; an empty list clears it.
    fn remember_attention(&self, version_id: &str, found: Vec<crate::wire::Attention>) {
        let mut all = lock(&self.attention);
        if found.is_empty() {
            all.remove(version_id);
        } else {
            all.insert(version_id.to_string(), found);
        }
    }

    /// Changes may run on this version: recovery ran (for a version found since, it runs
    /// now) and left it neither waiting nor look-only.
    fn ensure_ready(&self, platform: &Platform, v: &Version) -> Result<(), UiError> {
        let (ran, ready) = {
            let r = lock(&self.recovery);
            (r.ran, r.ready.contains(&v.id.0))
        };
        if !ran {
            return Err(UiError::unknown("start-up recovery has not run yet"));
        }
        if ready {
            return Ok(());
        }
        let mut report = RecoveryReport::default();
        if !self.recover_version(platform, v, &mut report) {
            return Err(UiError::new(
                ErrorCode::GameRunning,
                "an interrupted run waits for the game to close",
            ));
        }
        if lock(&self.recovery).ready.contains(&v.id.0) {
            Ok(())
        } else {
            Err(UiError::new(
                ErrorCode::LookOnly,
                "this version is look-only until its history is sorted out",
            ))
        }
    }

    // -----------------------------------------------------------------------------------
    // Plans

    /// Builds the plan for the review screen. Changes nothing.
    pub fn build_plan(&self, req: BuildPlanRequest) -> Result<Plan, UiError> {
        if !crate::CHANGES {
            return Err(UiError::not_available_yet("build_plan"));
        }
        let (plan, cached) = match self.make_plan(&req) {
            // The main the install records changed under us: read it again and rebuild
            // once; if it still disagrees, say the plan changed.
            Err(e) if e.code == ErrorCode::PlanChanged => {
                self.detect();
                self.make_plan(&req)?
            }
            other => other?,
        };
        lock(&self.plans).insert(plan.plan_id.clone(), cached);
        Ok(plan)
    }

    fn make_plan(&self, req: &BuildPlanRequest) -> Result<(Plan, CachedPlan), UiError> {
        let (prefs, app) = self.snapshot();
        let v = self.version_clone(&req.version_id)?;
        let link = req.kind == PlanKind::Link;
        let main_override = if link {
            req.main.clone().map(AccountId)
        } else {
            None
        };
        let (input, e) = self.input_for(&v, &prefs, &app, main_override);
        let main = input.main.clone();
        let drive = e.checks.drive.drive.clone();
        let ids = |l: &[String]| -> Vec<AccountId> {
            l.iter()
                .map(|a| AccountId(a.clone()))
                .filter(|a| Some(a) != main.as_ref())
                .collect()
        };
        let take_over = ids(req.take_over.as_deref().unwrap_or_default());
        let mut include = ids(&req.include);
        for t in &take_over {
            if !include.contains(t) {
                include.push(t.clone());
            }
        }
        let unlink_some = req.kind == PlanKind::Unlink;
        if unlink_some {
            if req
                .include
                .iter()
                .any(|a| Some(a) == main.as_ref().map(|m| &m.0))
            {
                return Err(UiError::unknown("the main cannot be unlinked"));
            }
            if include.is_empty() {
                return Err(UiError::unknown("choose at least one account to unlink"));
            }
        }
        let kind = match req.kind {
            PlanKind::Link => RequestKind::Link,
            PlanKind::Repair => RequestKind::Fix,
            PlanKind::Update => RequestKind::Update,
            // Unlinking some accounts is the engine's unlink with those accounts.
            PlanKind::UnlinkAll | PlanKind::Unlink => RequestKind::UnlinkAll,
            PlanKind::ChangeMain => RequestKind::ChangeMain {
                new_main: AccountId(
                    req.new_main
                        .clone()
                        .ok_or_else(|| UiError::unknown("changeMain needs newMain"))?,
                ),
            },
        };
        let (reset_files, reset_groups) =
            map::reset_answers(req.copy_reset_main.as_deref().unwrap_or_default());
        let answers = Answers {
            take_over: take_over.clone(),
            copy_reset_main: reset_files,
            copy_reset_settings: reset_groups,
            winner: req.winner.map(|w| match w {
                Winner::Current => engine::Winner::Current,
                Winner::NewMainsOwn => engine::Winner::NewMainsOwn,
            }),
            replace_shared: req.replace_shared.unwrap_or(false),
            ..Answers::default()
        };
        let game = self.game_for(&v, None);
        let plan_of = |r: &Request| {
            engine::plan(&self.platform, &input, r, &game).map_err(|e| map::engine_error(&e))
        };
        let base = Request::new(kind)
            .with_share(map::share_set(&req.link))
            .with_settings(map::setting_groups(&req.link))
            .with_answers(answers);
        // The review shows every account's plan; the run covers the switched-on ones.
        let mut base = base;
        if unlink_some {
            base.accounts = include.clone();
        }
        let display = plan_of(&base)?;
        let mut run_req = base.clone();
        if link {
            run_req.accounts = include.clone();
        }
        let mut run = if link && include.is_empty() {
            None
        } else {
            Some(plan_of(&run_req)?)
        };
        // Read-only files: answered once the request carries `skipReadOnly`; every other
        // account's read-only file is then replaced.
        if let (Some(skip), Some(r)) = (&req.skip_read_only, &run) {
            let replace: Vec<(AccountId, engine::CopyFile)> = r
                .questions
                .iter()
                .filter_map(|q| match q {
                    engine::Question::ReplaceReadOnly { account, file }
                        if !skip.contains(&account.0) =>
                    {
                        Some((account.clone(), *file))
                    }
                    _ => None,
                })
                .collect();
            if !replace.is_empty() {
                run_req.answers.replace_read_only = replace;
                run = Some(plan_of(&run_req)?);
            }
        }
        let shown = run.as_ref().unwrap_or(&display);

        let groups = propose::login_groups(&v, main.as_ref());
        let row_of = |a: &AccountId| e.status.row(a);
        let accounts = if link {
            input
                .accounts
                .iter()
                .filter(|a| Some(&a.id) != main.as_ref())
                .filter_map(|a| {
                    let on = include.contains(&a.id);
                    let p = run
                        .as_ref()
                        .filter(|_| on)
                        .and_then(|r| r.accounts.iter().find(|p| p.account == a.id))
                        .or_else(|| display.accounts.iter().find(|p| p.account == a.id))?;
                    let row = row_of(&a.id);
                    let other_login = matches!(groups.get(&a.id), Some(LoginGroup::Other(_)));
                    Some(map::account_plan(
                        p,
                        on,
                        Some(map::left_out_reason(row.and_then(|r| r.reason))),
                        take_over.contains(&a.id),
                        other_login,
                    ))
                })
                .collect::<Vec<_>>()
        } else {
            let changed = map::changed_accounts(shown);
            shown
                .accounts
                .iter()
                .filter(|p| changed.contains(&p.account))
                .map(|p| map::account_plan(p, true, None, take_over.contains(&p.account), false))
                .collect()
        };
        // Left out for an account because the main has far less (first-copy guard).
        let mut accounts = accounts;
        for (account, thing) in map::far_less(&shown.questions) {
            if let Some(line) = accounts.iter_mut().find(|l| l.account_id == account.0) {
                let list = line.main_has_far_less.get_or_insert_with(Vec::new);
                if !list.contains(&thing) {
                    list.push(thing);
                }
            }
        }
        let mut blockers = map::blockers(&shown.blockers, &drive)?;
        for b in view::blockers(&e.checks) {
            if !blockers.contains(&b) && !matches!(b, BlockerView::NotEnoughSpace { .. }) {
                blockers.push(b);
            }
        }
        lock(&self.last_need).insert(v.id.0.clone(), shown.needed_bytes);
        let plan = Plan {
            plan_id: uuid::Uuid::new_v4().to_string(),
            version_id: v.id.0.clone(),
            kind: req.kind,
            link_count: accounts.iter().filter(|a| a.include).count() as u32,
            accounts,
            questions: map::questions(&shown.questions, req.skip_read_only.is_some()),
            blockers,
            new_main: if req.kind == PlanKind::ChangeMain {
                req.new_main.clone()
            } else {
                None
            },
        };
        let cached = CachedPlan {
            version_id: v.id.0.clone(),
            input,
            engine: run,
            req: req.clone(),
            include,
            drive,
        };
        Ok((plan, cached))
    }

    // -----------------------------------------------------------------------------------
    // Running a plan

    /// Runs a reviewed plan: waits while the game is open (and carries on by itself),
    /// streams progress, puts a failed account back. Afterwards the main and the choices
    /// are saved and the scan refreshed.
    pub fn apply_plan(&self, plan_id: &str, on: OnProgress<'_>) -> Result<ApplyResult, UiError> {
        let platform = self.real("apply_plan")?;
        let cached = lock(&self.plans)
            .get(plan_id)
            .cloned()
            .ok_or_else(|| UiError::unknown("this plan has expired; build it again"))?;
        let v = self.version_clone(&cached.version_id)?;
        let _w = match self.try_write() {
            Ok(g) => g,
            Err(e) => return Ok(refused(e)),
        };
        if let Err(e) = self.ensure_ready(platform, &v) {
            return Ok(refused(e));
        }
        let Some(plan) = cached.engine.clone() else {
            on(ProgressEvent::Started { total_accounts: 0 });
            on(ProgressEvent::Finished { done: 0, failed: 0 });
            return Ok(empty_result());
        };
        // A question that must be answered first: refused by name, nothing touched.
        if let Some(e) = map::unanswered_error(&plan.questions) {
            return Ok(refused(e));
        }
        let outcome = self.exec(platform, &v, &cached.input, &plan, plan_id, on);
        let report = match outcome {
            Exec::Done(r) => r,
            Exec::Cancelled => {
                return Ok(ApplyResult {
                    cancelled: Some(true),
                    ..empty_result()
                });
            }
            Exec::Stale => {
                // Rebuilt from the same request, kept under the same id for the review.
                if let Ok((_, fresh)) = self.make_plan(&cached.req) {
                    lock(&self.plans).insert(plan_id.to_string(), fresh);
                }
                return Ok(refused(UiError::new(
                    ErrorCode::PlanChanged,
                    "something changed on disk since this plan was built",
                )));
            }
            Exec::Refused(e) => return Ok(refused(e)),
        };
        lock(&self.plans).remove(plan_id);
        self.after_change(&cached, report.new_main.clone(), &report.done);
        let mut result = self.result_of(&report, &plan, &cached.drive);
        self.remember_attention(
            &cached.version_id,
            result.attention.clone().unwrap_or_default(),
        );
        if cached.req.kind == PlanKind::Link && !report.done.is_empty() {
            result.next_version = self.next_version(&cached.version_id);
        }
        Ok(result)
    }

    fn exec(
        &self,
        platform: &Platform,
        v: &Version,
        input: &VersionInput,
        plan: &engine::Plan,
        plan_id: &str,
        on: OnProgress<'_>,
    ) -> Exec {
        let cancel = Arc::new(AtomicBool::new(false));
        let started = Arc::new(AtomicBool::new(false));
        *lock(&self.running) = Some(Running {
            plan_id: plan_id.to_string(),
            cancel: cancel.clone(),
            started: started.clone(),
        });
        let game = self.game_for(v, Some(cancel.clone()));
        // While it only waits for the game, a close cancels the wait (N3-11).
        let guard_run = self.close_guard.run(cancel.clone());
        let sink = Sink {
            version: v.id.0.clone(),
            out: Some(on),
            started,
            run: &guard_run,
        };
        // The game being open is not a reason to refuse: the run waits for it.
        let mut to_run = plan.clone();
        to_run
            .blockers
            .retain(|b| *b != engine::Blocker::GameRunning);
        let result = engine::exec(
            platform,
            input,
            &to_run,
            &game,
            &sink,
            &ExecOptions::default(),
        );
        *lock(&self.running) = None;
        match result {
            Ok(r) if cancel.load(Ordering::SeqCst) && r.done.is_empty() && r.failed.is_empty() => {
                Exec::Cancelled
            }
            Ok(r) => Exec::Done(r),
            Err(EngineError::Cancelled) => Exec::Cancelled,
            // The disk, or the main the install records, changed since the plan: the
            // caller rebuilds it rather than showing an error.
            Err(EngineError::StalePlan { .. } | EngineError::MainChanged { .. }) => Exec::Stale,
            Err(e) => Exec::Refused(map::engine_error(&e)),
        }
    }

    fn result_of(
        &self,
        report: &engine::ExecReport,
        plan: &engine::Plan,
        drive: &str,
    ) -> ApplyResult {
        let mut failed: Vec<FailedAccount> = report
            .failed
            .iter()
            .map(|f| {
                let mut error = map::ui_error(f.code, f.detail.clone());
                if let Some(cause) = &f.cause {
                    map::in_use(&mut error, cause);
                }
                if error.code == ErrorCode::NotEnoughSpace {
                    error.drive = Some(drive.to_string());
                    error.needed_bytes = Some(plan.needed_bytes);
                    error.free_bytes = plan.free_bytes;
                }
                FailedAccount {
                    account_id: f.account.0.clone(),
                    error,
                }
            })
            .collect();
        // An account whose only trouble is a Linkstone temp folder left in place (not
        // empty, so not removed) is not a failure: it is shown as an attention item with
        // the folder and "Show in File Explorer".
        let temp_left: Vec<&str> = report
            .attention
            .iter()
            .filter(|a| matches!(a.kind, engine::AttentionKind::UnexpectedTempItem))
            .filter_map(|a| a.account.as_ref().map(|p| p.as_os_str()))
            .filter_map(|p| p.to_str())
            .collect();
        failed.extend(
            report
                .needs_attention
                .iter()
                .filter(|a| !temp_left.contains(&a.0.as_str()))
                .map(|a| FailedAccount {
                    account_id: a.0.clone(),
                    error: UiError::unknown("left for start-up recovery"),
                }),
        );
        let touched = !report.done.is_empty() || !failed.is_empty();
        let attention: Vec<_> = report.attention.iter().map(map::attention).collect();
        ApplyResult {
            history_id: touched.then(|| report.op.to_string()),
            done: report.done.len() as u32,
            failed,
            refused: None,
            cancelled: None,
            notes: map::finish_notes(plan, &report.done),
            next_version: None,
            attention: (!attention.is_empty()).then_some(attention),
            main_folder_changed: report.main_folder_changed.then_some(true),
        }
    }

    /// After a run: the main and the link switches are saved, and the scan refreshed.
    /// After a run: the main and the Link switches are saved, and the scan refreshed. A
    /// link saves every account's switch as chosen; an unlink (some or all) switches off
    /// each account it unlinked, so the Home card does not ask to link it again.
    fn after_change(&self, cached: &CachedPlan, new_main: Option<AccountId>, done: &[AccountId]) {
        if !done.is_empty() {
            let vid = linkstone_core::model::VersionId(cached.version_id.clone());
            let link = cached.req.kind == PlanKind::Link;
            let unlink = matches!(cached.req.kind, PlanKind::Unlink | PlanKind::UnlinkAll);
            let main = new_main.or_else(|| cached.input.main.clone());
            let _ = self.update_prefs(|prefs, _| {
                let vp = prefs.version_mut(&vid);
                if let Some(m) = &main {
                    vp.main = Some(m.0.clone());
                }
                vp.first_run_put_off = false;
                if link {
                    for a in &cached.input.accounts {
                        if Some(&a.id) == main.as_ref() {
                            continue;
                        }
                        vp.account_mut(&a.id).include = Some(cached.include.contains(&a.id));
                    }
                }
                if unlink {
                    for a in done {
                        if Some(a) != main.as_ref() {
                            vp.account_mut(a).include = Some(false);
                        }
                    }
                }
            });
        }
        self.detect();
    }

    /// "Next: Forever": the newest played version that still needs its first run.
    fn next_version(&self, after: &str) -> Option<String> {
        let scan = self.scan(false);
        scan.versions
            .iter()
            .filter(|v| v.id.0 != after && !v.code.is_test() && !v.old_install)
            .filter(|v| v.played_account_count >= 2)
            .filter(|v| {
                matches!(
                    v.first_run_state,
                    FirstRunState::NeedsPick | FirstRunState::TwoMains
                )
            })
            .filter(|v| !matches!(v.card, VersionCardView::LookOnly { .. }))
            .max_by(|a, b| a.last_played.cmp(&b.last_played))
            .map(|v| v.id.0.clone())
    }

    /// "Cancel" while a run waits for the game, before any account started.
    pub fn cancel_waiting(&self, plan_id: &str) -> Result<(), UiError> {
        if !crate::CHANGES {
            return Err(UiError::not_available_yet("cancel_waiting"));
        }
        if let Some(r) = lock(&self.running).as_ref()
            && r.plan_id == plan_id
            && !r.started.load(Ordering::SeqCst)
        {
            r.cancel.store(true, Ordering::SeqCst);
        }
        Ok(())
    }

    // -----------------------------------------------------------------------------------
    // Bringing back

    /// The version a history entry belongs to, its input and the operation.
    fn find_entry(
        &self,
        history_id: &str,
    ) -> Result<(Version, VersionInput, OpId, Vec<engine::HistoryEntry>), UiError> {
        let op = OpId::parse(history_id)
            .ok_or_else(|| UiError::unknown(format!("no history entry {history_id}")))?;
        let scan = self.current_scan();
        let (prefs, app) = self.snapshot();
        for v in scan.versions() {
            let input = self.input_for(v, &prefs, &app, None).0;
            if let Ok(h) = engine::history(&self.platform, &input)
                && h.entries.iter().any(|e| e.op == op)
            {
                return Ok((v.clone(), input, op, h.entries));
            }
        }
        Err(UiError::unknown(format!("no history entry {history_id}")))
    }

    fn bring_back_plan(
        &self,
        v: &Version,
        input: &VersionInput,
        op: OpId,
        answers: BringBackAnswers,
        accounts: Option<&[String]>,
    ) -> Result<engine::Plan, UiError> {
        let mut req = Request::new(RequestKind::BringBack { from: op }).with_answers(Answers {
            accept_partial: answers.accept_partial,
            accept_changed_links: answers.accept_changed_links,
            ..Answers::default()
        });
        if let Some(only) = accounts {
            if only.is_empty() {
                return Err(UiError::unknown(
                    "choose at least one account to bring back",
                ));
            }
            req.accounts = only.iter().map(|a| AccountId(a.clone())).collect();
        }
        let game = self.game_for(v, None);
        engine::plan(&self.platform, input, &req, &game).map_err(|e| map::engine_error(&e))
    }

    /// What "Bring back" would do, and what it asks given `answers`. Changes nothing.
    pub fn preview_undo(
        &self,
        history_id: &str,
        accounts: Option<&[String]>,
        answers: BringBackAnswers,
    ) -> Result<UndoPreview, UiError> {
        if !crate::CHANGES {
            return Err(UiError::not_available_yet("preview_undo"));
        }
        let (v, input, op, entries) = self.find_entry(history_id)?;
        let plan = self.bring_back_plan(&v, &input, op, answers, accounts)?;
        let drive = String::new();
        let _ = map::blockers(
            &plan
                .blockers
                .iter()
                .filter(|b| **b != engine::Blocker::GameRunning)
                .cloned()
                .collect::<Vec<_>>(),
            &drive,
        )?;
        let comes_back: Vec<AccountId> = plan
            .accounts
            .iter()
            .filter(|a| a.change == engine::Change::BringBack)
            .map(|a| a.account.clone())
            .collect();
        let (prefs, app) = self.snapshot();
        let st = self.evaluate(&v, &prefs, app.include_old_accounts).status;
        let per_account_now = comes_back
            .iter()
            .map(|a| {
                let row = st.row(a);
                let now = match row {
                    Some(r) if r.status == Status::Main => AccountNow::OwnSettings,
                    Some(r) if r.uses.contains(&LinkThing::AddonSettings) => {
                        AccountNow::LinkedToMain
                    }
                    Some(r) if r.own_things.contains(&LinkThing::AddonSettings) => {
                        AccountNow::OwnSettings
                    }
                    _ => AccountNow::NotLinked,
                };
                AccountNowEntry {
                    account_id: a.0.clone(),
                    now,
                }
            })
            .collect();
        // Entries are newest first: anything before this one is newer.
        let pos = entries.iter().position(|e| e.op == op).unwrap_or(0);
        let also_undoes_newer = entries[..pos].iter().any(|e| {
            e.state == engine::EntryState::Done
                && e.kind != Some(engine::OpKind::Sweep)
                && e.accounts.iter().any(|a| comes_back.contains(a))
        });
        let not_brought_back: Vec<NotBroughtBack> = plan
            .accounts
            .iter()
            .filter(|a| matches!(a.change, engine::Change::NotIncluded { .. }))
            .map(|a| NotBroughtBack {
                account_id: a.account.0.clone(),
                notes: map::plan_notes(&a.account.0, &a.notes, false, false),
            })
            .collect();
        Ok(UndoPreview {
            comes_back: comes_back.into_iter().map(|a| a.0).collect(),
            per_account_now,
            also_undoes_newer,
            questions: map::questions(&plan.questions, false),
            not_brought_back: (!not_brought_back.is_empty()).then_some(not_brought_back),
        })
    }

    /// "Bring back": a forward operation that saves the present state first. Refused with
    /// `questionsUnanswered` while a blocking question is not answered in `answers`.
    pub fn undo(
        &self,
        history_id: &str,
        answers: BringBackAnswers,
        accounts: Option<&[String]>,
        on: OnProgress<'_>,
    ) -> Result<ApplyResult, UiError> {
        let platform = self.real("undo")?;
        let (v, input, op, _) = self.find_entry(history_id)?;
        let _w = match self.try_write() {
            Ok(g) => g,
            Err(e) => return Ok(refused(e)),
        };
        if let Err(e) = self.ensure_ready(platform, &v) {
            return Ok(refused(e));
        }
        let plan = match self.bring_back_plan(&v, &input, op, answers, accounts) {
            Ok(p) => p,
            Err(e) => return Ok(refused(e)),
        };
        let drive = self.checks(&v).drive.drive.clone();
        // Refusals the interface has words for (a later change of main, a missing
        // backup...) before anything runs.
        let others: Vec<_> = plan
            .blockers
            .iter()
            .filter(|b| **b != engine::Blocker::GameRunning)
            .cloned()
            .collect();
        if let Err(e) = map::blockers(&others, &drive) {
            return Ok(refused(e));
        }
        if let Some(e) = map::unanswered_error(&plan.questions) {
            return Ok(refused(e));
        }
        let plan_id = format!("undo-{history_id}");
        let report = match self.exec(platform, &v, &input, &plan, &plan_id, on) {
            Exec::Done(r) => r,
            Exec::Cancelled => {
                return Ok(ApplyResult {
                    cancelled: Some(true),
                    ..empty_result()
                });
            }
            Exec::Stale => {
                return Ok(refused(UiError::new(
                    ErrorCode::PlanChanged,
                    "something changed on disk; try again",
                )));
            }
            Exec::Refused(e) => return Ok(refused(e)),
        };
        let cached = CachedPlan {
            version_id: v.id.0.clone(),
            input: input.clone(),
            engine: Some(plan.clone()),
            req: BuildPlanRequest {
                version_id: v.id.0.clone(),
                kind: PlanKind::Repair,
                include: Vec::new(),
                link: Default::default(),
                main: None,
                new_main: None,
                winner: None,
                skip_read_only: None,
                take_over: None,
                copy_reset_main: None,
                replace_shared: None,
            },
            include: Vec::new(),
            drive: drive.clone(),
        };
        self.after_change(&cached, report.new_main.clone(), &report.done);
        Ok(self.result_of(&report, &plan, &drive))
    }
}

/// How a run ended.
enum Exec {
    Done(engine::ExecReport),
    Cancelled,
    Stale,
    Refused(UiError),
}
