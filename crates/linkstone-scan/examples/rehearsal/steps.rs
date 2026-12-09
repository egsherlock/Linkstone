//! The rehearsal itself: one version of the replica taken through the app's own calls
//! (detection, status, plan, exec, recover, history) with checks after every step.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use jiff::Timestamp;
use linkstone_core::classify::Kind as KClass;
use linkstone_core::model::{AccountId, OpId};
use linkstone_core::platform::{Identity, Node, Platform, ProcessProbe};
use linkstone_core::restore::{Check, CheckDepth, Store};
use linkstone_engine::settings::{SETTINGS_FILE, group_count, group_digest};
use linkstone_engine::{
    Action, Answers, Blocker, Change, EngineError, ExecOptions, ExecReport, GameCheck, Loss,
    NotUndoable, NullSink, OpKind, Plan, ProcessGameCheck, Request, RequestKind, SettingGroups,
    SettingsGroup, VersionInput, Winner, before_linking, current_main, exec, history, plan,
    recover,
};
use linkstone_scan::checks::{self, CheckOptions, Checks, FixedSession, Session};
use linkstone_scan::detect::Version;
use linkstone_scan::settings::Preferences;
use linkstone_scan::status::{self, Card, MainSource, Reason, Status, StatusInput, VersionStatus};
use linkstone_scan::{Locations, ScanOptions, scan};
use linkstone_testkit::{Entry, FakeProcesses, Snapshot};

use crate::crash::{self, Outcome};
use crate::replica::Replica;

const SETTINGS: &str = "SavedVariables";

/// Steps in a full run of one version.
pub const STEPS: usize = 16;

/// One step's result, without names.
pub struct StepOutcome {
    pub name: String,
    pub problems: Vec<String>,
    pub facts: Vec<String>,
    pub secs: f64,
}

impl StepOutcome {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            problems: Vec::new(),
            facts: Vec::new(),
            secs: 0.0,
        }
    }
    pub fn passed(&self) -> bool {
        self.problems.is_empty()
    }
    fn fail(&mut self, p: impl Into<String>) {
        self.problems.push(p.into());
    }
    fn fact(&mut self, f: impl Into<String>) {
        self.facts.push(f.into());
    }
}

/// The game check for the replica: the version's own exe in the scripted process list,
/// by file identity (as the app does it), and giving up at once instead of waiting.
struct ReplicaGame(ProcessGameCheck);

impl GameCheck for ReplicaGame {
    fn is_running(&self) -> bool {
        self.0.is_running()
    }
    fn wait(&self) -> bool {
        false
    }
}

pub struct VersionRun<'a> {
    replica: &'a Replica,
    platform: Platform,
    folder: OsString,
    pub label: String,
    prefs: Preferences,
    base: Snapshot,
    /// The main's addon settings as they were at the start, relative to that folder.
    main_content: Option<Snapshot>,
    pub steps: Vec<StepOutcome>,
    ops: Vec<OpId>,
    stopped_runs: usize,
    first_link_op: Option<OpId>,
    labels: BTreeMap<AccountId, String>,
    pub surprises: Vec<String>,
    pub accounts: usize,
    /// The version folder as step a found it, for "byte for byte as before".
    start: Snapshot,
    /// Reads the fence refused at the top of the backup's ancestor walk (step 0).
    pub ancestor_reads: usize,
    /// The settings switches, as the app keeps them: on from step e2, sent with every
    /// link, fix and update afterwards.
    settings: SettingGroups,
}

fn mb(b: u64) -> String {
    format!("{:.1} MB", b as f64 / 1_048_576.0)
}

/// "Linked 8, Main 1": a tally by each item's debug text.
fn counts<K: std::fmt::Debug>(items: impl Iterator<Item = K>) -> String {
    let mut m: BTreeMap<String, u32> = BTreeMap::new();
    for k in items {
        *m.entry(format!("{k:?}").replace('"', "")).or_default() += 1;
    }
    m.iter()
        .map(|(k, n)| format!("{k} {n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn settings_rel(folder: &std::ffi::OsStr) -> PathBuf {
    Path::new("WTF").join("Account").join(folder).join(SETTINGS)
}

fn account_rel(folder: &std::ffi::OsStr) -> PathBuf {
    Path::new("WTF").join("Account").join(folder)
}

impl<'a> VersionRun<'a> {
    pub fn new(replica: &'a Replica, folder: OsString, label: String) -> Self {
        Self {
            replica,
            platform: replica.platform(),
            folder,
            label,
            prefs: Preferences::default(),
            base: Snapshot::default(),
            start: Snapshot::default(),
            ancestor_reads: 0,
            main_content: None,
            steps: Vec::new(),
            ops: Vec::new(),
            stopped_runs: 0,
            first_link_op: None,
            labels: BTreeMap::new(),
            surprises: Vec::new(),
            accounts: 0,
            settings: SettingGroups::default(),
        }
    }

    fn path(&self) -> PathBuf {
        self.replica.root.join(&self.folder)
    }

    // -----------------------------------------------------------------------------------
    // Detection, status and engine inputs, as the app builds them

    fn version(&self) -> Option<Version> {
        let s = scan(
            &self.platform,
            &Locations {
                product_dbs: Vec::new(),
                extra_roots: vec![self.replica.root.clone()],
                preferences_dir: None,
            },
            &ScanOptions::new(Timestamp::now()),
        );
        s.versions().find(|v| v.folder_name == self.folder).cloned()
    }

    fn checks(&self, v: &Version) -> Checks {
        checks::blockers(
            &self.platform,
            v,
            &CheckOptions {
                sync_roots: &[],
                session: &FixedSession(Session::normal()),
                need_bytes: None,
            },
        )
    }

    fn evaluate(&self) -> Option<(Version, VersionStatus, Checks)> {
        let v = self.version()?;
        let c = self.checks(&v);
        let st = status::evaluate(
            &self.platform,
            &v,
            &StatusInput {
                prefs: &self.prefs,
                checks: &c,
                now: Timestamp::now(),
            },
        );
        Some((v, st, c))
    }

    /// As the app's `engine_map::version_input`, with the journal's main winning.
    fn input(&self, v: &Version, st: &VersionStatus, main: Option<AccountId>) -> VersionInput {
        let mut input = VersionInput {
            id: v.id.clone(),
            folder: v.path.clone(),
            name: format!("Rehearsal {}", v.code.code()),
            product: Some(v.code.code().to_string()),
            accounts: v
                .accounts
                .iter()
                .map(|a| linkstone_engine::AccountInput {
                    id: a.id.clone(),
                    folder: a.folder_name.clone(),
                    label: a.licence_name.clone(),
                })
                .collect(),
            main: main.or_else(|| st.main.clone()),
        };
        if let Ok(Some(m)) = current_main(&self.platform, &input) {
            input.main = Some(m);
        }
        input
    }

    fn exe(&self, v: &Version) -> PathBuf {
        v.exe_paths.first().cloned().unwrap_or_else(|| {
            v.path
                .join(v.code.exe_names().first().copied().unwrap_or("Wow.exe"))
        })
    }

    fn game(&self, v: &Version) -> ReplicaGame {
        let processes: Arc<dyn ProcessProbe> = self.replica.processes.clone();
        let identity: Arc<dyn Identity> = self.platform.identity.clone();
        ReplicaGame(ProcessGameCheck::new(processes, identity, self.exe(v)))
    }

    fn label(&self, id: &AccountId) -> String {
        self.labels
            .get(id)
            .cloned()
            .unwrap_or_else(|| "an account".into())
    }

    // -----------------------------------------------------------------------------------
    // Disk checks

    /// The version folder, without Linkstone's journal and lock (appended to and held as
    /// they should be; they are not content).
    fn snap(&self) -> Snapshot {
        let mut s = Snapshot::take(&self.path());
        s.entries.retain(|p, _| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            !(p.components().any(|c| c.as_os_str() == "Linkstone")
                && (name == "journal.jsonl" || name == "lock"))
        });
        s
    }

    fn main_folder(&self, st: &VersionStatus, v: &Version) -> Option<OsString> {
        st.main
            .as_ref()
            .and_then(|m| v.account(&m.0))
            .map(|a| a.folder_name.clone())
    }

    /// After a step: nothing lost since the last snapshot (each file still somewhere in
    /// the version folder, in a restore point included, or an exact duplicate of the
    /// main's), the main's addon settings exactly as at the start, and the counts.
    fn disk_checks(&mut self, out: &mut StepOutcome, st: &VersionStatus, v: &Version) {
        let now = self.snap();
        let main_p = self.main_folder(st, v).map(|f| settings_rel(&f));
        let main_now = main_p.as_ref().map(|p| now.subtree(p));
        let main_contents = main_now.as_ref().map(|s| s.contents()).unwrap_or_default();
        let lost: Vec<(u64, String)> = self
            .base
            .lost_in(&now)
            .into_iter()
            .filter(|k| !main_contents.contains_key(k))
            .collect();
        if !lost.is_empty() {
            let bytes: u64 = lost.iter().map(|(l, _)| l).sum();
            out.fail(format!(
                "file contents lost: {} ({})",
                lost.len(),
                mb(bytes)
            ));
        }
        match (&self.main_content, &main_now) {
            (Some(orig), Some(cur)) if orig.entries != cur.entries => {
                let d = orig.diff(cur).len();
                out.fail(format!(
                    "the main's addon settings differ from the start: {d} entries"
                ));
            }
            (Some(_), None) => out.fail("no main after the step"),
            _ => {}
        }
        let (new_files, new_bytes, gone) = file_delta(&self.base, &now);
        out.fact(format!(
            "files new {new_files} ({}), gone from their place {gone}",
            mb(new_bytes)
        ));
        self.base = now;
    }

    fn status_facts(&self, out: &mut StepOutcome, st: &VersionStatus) {
        out.fact(format!(
            "card {}; statuses {}",
            st.card.kind_name(),
            counts(st.rows.iter().map(|r| r.status))
        ));
    }

    fn expect_all_linked(&self, out: &mut StepOutcome, st: &VersionStatus) {
        for r in &st.rows {
            let want = if r.is_main {
                Status::Main
            } else {
                Status::Linked
            };
            if r.status != want {
                out.fail(format!(
                    "{} is {:?} (reason {:?}), expected {:?}",
                    self.label(&r.account),
                    r.status,
                    r.reason,
                    want
                ));
            }
        }
        if !matches!(st.card, Card::Linked { .. }) {
            out.fail(format!("card is {}, expected linked", st.card.kind_name()));
        }
    }

    fn after(&mut self, out: &mut StepOutcome) -> Option<(Version, VersionStatus, Checks)> {
        let Some((v, st, c)) = self.evaluate() else {
            out.fail("the version is no longer found by detection");
            return None;
        };
        self.disk_checks(out, &st, &v);
        self.status_facts(out, &st);
        if st.look_only() {
            out.fail(format!("look-only: {:?}", st.card));
        }
        Some((v, st, c))
    }

    fn plan_of(
        &self,
        out: &mut StepOutcome,
        v: &Version,
        input: &VersionInput,
        req: &Request,
    ) -> Option<Plan> {
        match plan(&self.platform, input, req, &self.game(v)) {
            Ok(p) => Some(p),
            Err(e) => {
                out.fail(format!("plan refused: {}", engine_error_text(&e)));
                None
            }
        }
    }

    fn run(
        &mut self,
        out: &mut StepOutcome,
        v: &Version,
        input: &VersionInput,
        p: &Plan,
    ) -> Option<ExecReport> {
        if !p.can_apply() {
            out.fail(format!(
                "plan cannot be applied: blockers {:?}, questions {:?}",
                p.blockers, p.questions
            ));
            return None;
        }
        match exec(
            &self.platform,
            input,
            p,
            &self.game(v),
            &NullSink,
            &ExecOptions::default(),
        ) {
            Ok(r) => {
                self.ops.push(r.op);
                for f in &r.failed {
                    out.fail(format!(
                        "{} failed: {:?} (put back {})",
                        self.label(&f.account),
                        f.code,
                        f.rolled_back
                    ));
                }
                if !r.needs_attention.is_empty() {
                    out.fail(format!(
                        "left for recovery: {} accounts",
                        r.needs_attention.len()
                    ));
                }
                if r.main_folder_changed {
                    out.fail("the engine says the main's folder changed during the run");
                }
                let main = r.new_main.clone().or_else(|| input.main.clone());
                if let Some(m) = main {
                    self.prefs.version_mut(&v.id).main = Some(m.0);
                }
                out.fact(format!(
                    "accounts done {}, failed {}, not started {}; needed {}",
                    r.done.len(),
                    r.failed.len(),
                    r.not_started.len(),
                    mb(p.needed_bytes)
                ));
                Some(r)
            }
            Err(e) => {
                out.fail(format!("exec refused: {}", engine_error_text(&e)));
                None
            }
        }
    }

    fn others(&self, input: &VersionInput) -> Vec<AccountId> {
        input
            .accounts
            .iter()
            .filter(|a| Some(&a.id) != input.main.as_ref())
            .map(|a| a.id.clone())
            .collect()
    }

    fn finish(&mut self, mut out: StepOutcome, t: Instant) {
        out.secs = t.elapsed().as_secs_f64();
        self.steps.push(out);
    }

    // -----------------------------------------------------------------------------------
    // The steps

    /// Every step in order. Returns early only when the version cannot be read at all.
    pub fn run_all(&mut self) {
        self.step_backup();
        if !self.step_a() {
            return;
        }
        self.step_b();
        self.step_c();
        self.step_before_linking();
        self.step_d();
        self.step_e();
        self.step_e_settings();
        self.step_f();
        self.step_g();
        self.step_h();
        self.step_i();
        self.step_j();
        self.step_j_link_again();
        self.step_unlink_one();
        self.step_k();
    }

    /// "Put back what it had before linking" for one account Linkstone itself linked:
    /// the engine's `before_linking` names the operation, a bring back for that account
    /// alone runs, and its addon settings must be byte for byte what step a saw. Then it
    /// is linked again so the later steps start from a linked version.
    fn step_before_linking(&mut self) {
        let t = Instant::now();
        let mut out = StepOutcome::new("c2. put back what one account had before linking");
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        let input = self.input(&v, &st, None);
        let list = match before_linking(&self.platform, &input) {
            Ok(l) => l,
            Err(e) => {
                out.fail(format!("before_linking refused: {}", engine_error_text(&e)));
                self.finish(out, t);
                return;
            }
        };
        let Some(entry) = list.first().cloned() else {
            out.fact(
                "no account had its own addon settings set aside by Linkstone (every link was adopted); nothing to put back",
            );
            self.finish(out, t);
            return;
        };
        out.fact(format!(
            "{} of {} accounts have what they had before linking kept; putting back {}",
            list.len(),
            input.accounts.len().saturating_sub(1),
            self.label(&entry.account)
        ));
        let Some(acc) = v.account(&entry.account.0) else {
            out.fail("the account is no longer found");
            self.finish(out, t);
            return;
        };
        let p_rel = settings_rel(&acc.folder_name);
        let had = self.start.subtree(&p_rel);
        let req = Request::new(RequestKind::BringBack { from: entry.op })
            .with_accounts([entry.account.clone()]);
        if let Some(p) = self.plan_of(&mut out, &v, &input, &req) {
            let others = p
                .accounts
                .iter()
                .filter(|a| a.account != entry.account && a.change == Change::BringBack)
                .count();
            if others > 0 {
                out.fail(format!("the plan brings back {others} other accounts too"));
            }
            self.run(&mut out, &v, &input, &p);
        }
        if let Some((v, st, _)) = self.after(&mut out) {
            let now = self.snap().subtree(&p_rel);
            match self.platform.links.inspect(&acc.path.join(SETTINGS)) {
                Ok(Node::Directory { .. }) if now.entries == had.entries => out.fact(format!(
                    "its addon settings are byte for byte what it had before linking ({} entries)",
                    had.entries.len()
                )),
                Ok(Node::Directory { .. }) => out.fail(format!(
                    "its addon settings differ from before linking: {} entries",
                    had.diff(&now).len()
                )),
                _ => out.fail("its addon settings folder is not a real folder"),
            }
            for r in st
                .rows
                .iter()
                .filter(|r| !r.is_main && r.account != entry.account)
            {
                if r.status != Status::Linked {
                    out.fail(format!(
                        "{} is {:?}, expected linked",
                        self.label(&r.account),
                        r.status
                    ));
                }
            }
            // Linked again, so the later steps start from a fully linked version.
            let input = self.input(&v, &st, None);
            let req = Request::new(RequestKind::Link)
                .with_settings(self.settings)
                .with_accounts([entry.account.clone()]);
            if let Some(p) = self.plan_of(&mut out, &v, &input, &req) {
                self.run(&mut out, &v, &input, &p);
            }
            if let Some((_, st, _)) = self.after(&mut out) {
                self.expect_all_linked(&mut out, &st);
            }
        }
        self.finish(out, t);
    }

    /// Unlink one account only: History's newest entry names that account alone, and the
    /// others stay linked.
    fn step_unlink_one(&mut self) {
        let t = Instant::now();
        let mut out = StepOutcome::new("l. unlink one account only");
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        let input = self.input(&v, &st, None);
        let Some(one) = self.others(&input).last().cloned() else {
            out.fail("no account to unlink");
            self.finish(out, t);
            return;
        };
        out.fact(format!("unlinking {}", self.label(&one)));
        let req = Request::new(RequestKind::UnlinkAll).with_accounts([one.clone()]);
        let op = self
            .plan_of(&mut out, &v, &input, &req)
            .and_then(|p| {
                out.fact(format!(
                    "plan: {}",
                    counts(p.accounts.iter().map(|a| &a.change))
                ));
                self.run(&mut out, &v, &input, &p)
            })
            .map(|r| r.op);
        if let Some((v, st, _)) = self.after(&mut out) {
            for r in st.rows.iter().filter(|r| !r.is_main) {
                let linked = r.status == Status::Linked;
                if r.account == one && linked {
                    out.fail("the unlinked account still shows linked");
                }
                if r.account != one && !linked {
                    out.fail(format!(
                        "{} is {:?}, expected linked",
                        self.label(&r.account),
                        r.status
                    ));
                }
            }
            if let Some(a) = v.account(&one.0)
                && !matches!(
                    self.platform.links.inspect(&a.path.join(SETTINGS)),
                    Ok(Node::Directory { .. })
                )
            {
                out.fail("the unlinked account has no real folder");
            }
            let input = self.input(&v, &st, None);
            match history(&self.platform, &input) {
                Ok(h) => match h.entries.first() {
                    Some(e) if Some(e.op) == op && e.accounts == vec![one.clone()] => {
                        out.fact("History's newest entry names that account alone")
                    }
                    Some(e) => out.fail(format!(
                        "History's newest entry ({:?}) names {} accounts",
                        e.kind,
                        e.accounts.len()
                    )),
                    None => out.fail("History is empty"),
                },
                Err(e) => out.fail(format!("history refused: {}", engine_error_text(&e))),
            }
        }
        self.finish(out, t);
    }

    /// "Back up everything now" on the replica, through the replica's guarded platform,
    /// into a folder beside it in the same temp folder; the backup is then compared with
    /// a fresh listing of the replica's `WTF`, entry by entry.
    fn step_backup(&mut self) {
        use crate::source::{self, Kind};
        let t = Instant::now();
        let mut out = StepOutcome::new("0. back up everything, verify against the source listing");
        struct GuardedTimes<'g>(&'g crate::replica::GuardedPlatform);
        impl linkstone_backup::SetTimes for GuardedTimes<'_> {
            fn set_modified(
                &self,
                p: &Path,
                t: Timestamp,
            ) -> Result<(), linkstone_core::platform::PlatformError> {
                self.0.write_check(p);
                linkstone_backup::NativeTimes.set_modified(p, t)
            }
        }
        let version = self.path();
        let reader = source::ReadOnlySource::new();
        let before = source::list_tree(&reader, &version.join("WTF"));
        let dest = self.replica.dir.join("Backups");
        if !matches!(
            self.platform.links.inspect(&dest),
            Ok(Node::Directory { .. })
        ) && let Err(e) = self.platform.fs.create_dir(&dest)
        {
            out.fail(format!("the backup folder could not be made: {:?}", e.kind));
            self.finish(out, t);
            return;
        }
        let times = GuardedTimes(&self.replica.guarded);
        let parts = linkstone_backup::Parts::new(&self.platform, &times);
        let req = linkstone_backup::Request {
            version_folder: version.clone(),
            destination_parent: dest,
            label: self.label.clone(),
            game_running: false,
            account_labels: Vec::new(),
            backup_id: "backup-rehearsal".into(),
            reason: linkstone_backup::Reason::ByHand,
        };
        let refused_before = self.replica.guarded.reads_outside();
        let p = linkstone_backup::plan(&parts, &req);
        out.fact(format!(
            "plan: {} folders, {} files ({:.1} MB), {} links, {} skipped, blockers {:?}",
            p.folders,
            p.files,
            p.bytes as f64 / 1_048_576.0,
            p.links.len(),
            p.skipped.len(),
            p.blockers
        ));
        let o = linkstone_backup::run(&parts, &p, &mut |_| {}, &|| false);
        // The backup's identity walk goes up the destination's own ancestors until one
        // cannot be read (N3-5); here the test fence refuses the first one above the temp
        // folder. Those refused reads are the walk's end, not a stray read: counted apart.
        self.ancestor_reads = self.replica.guarded.reads_outside() - refused_before;
        out.fact(format!(
            "the backup's ancestor walk stopped at the temp folder's edge ({} refused reads)",
            self.ancestor_reads
        ));
        out.fact(format!(
            "outcome {:?}: {} files ({:.1} MB) copied and verified, {} links recorded, {} files not copied",
            o.end,
            o.files_copied,
            o.bytes_copied as f64 / 1_048_576.0,
            o.links_recorded,
            o.files_not_copied
        ));
        if !o.complete() || o.files_not_copied > 0 {
            out.fail("the backup did not complete in full");
        }
        if let Some(folder) = o.folder.as_ref().filter(|_| o.complete()) {
            let copy = source::list_tree(&reader, &folder.join("WTF"));
            let linked: BTreeSet<PathBuf> = p.links.iter().map(|l| l.path.to_path_buf()).collect();
            let mut problems: BTreeMap<&str, usize> = BTreeMap::new();
            for (rel, e) in &before.entries {
                let got = copy.entries.get(rel);
                let problem = match (&e.kind, got) {
                    (Kind::Link { .. }, None) if linked.contains(rel) => None,
                    (Kind::Link { .. }, None) => Some("link not in the manifest"),
                    (Kind::Link { .. }, Some(_)) => Some("link copied"),
                    (Kind::Other { .. }, _) => None,
                    (_, None) => Some("missing from the backup"),
                    (k, Some(c)) if c.kind != *k => Some("size, content or kind differs"),
                    (_, Some(c)) if c.modified != e.modified => Some("modified time differs"),
                    _ => None,
                };
                if let Some(p) = problem {
                    *problems.entry(p).or_default() += 1;
                }
            }
            let extra = copy
                .entries
                .keys()
                .filter(|k| !before.entries.contains_key(*k))
                .count();
            if extra > 0 {
                *problems.entry("extra entry in the backup").or_default() += extra;
            }
            if problems.is_empty() {
                out.fact(format!(
                    "the backup matches the source listing: {} entries compared",
                    before.entries.len()
                ));
            } else {
                for (p, n) in problems {
                    out.fail(format!("{p} ({n})"));
                }
            }
        }
        let after = source::list_tree(&reader, &version.join("WTF"));
        let diffs = source::compare(&before, &after);
        if !diffs.is_empty() {
            out.fail(format!(
                "the backup changed its source: {}",
                source::summarise(&diffs)
            ));
        }
        self.finish(out, t);
    }

    fn step_a(&mut self) -> bool {
        let t = Instant::now();
        let mut out = StepOutcome::new("a. scan and evaluate");
        let Some((v, st, c)) = self.evaluate() else {
            out.fail("the replica version is not found by detection");
            self.finish(out, t);
            return false;
        };
        self.accounts = v.accounts.len();
        for (i, a) in v.accounts.iter().enumerate() {
            let l = if a.legacy_name.is_some() {
                format!("account {} (old-style)", i + 1)
            } else {
                format!("account {} ({})", i + 1, a.licence_name)
            };
            self.labels.insert(a.id.clone(), l);
        }
        out.fact(format!(
            "accounts {}, played {}, live {}, old install {}, game running {}",
            v.accounts.len(),
            v.played_account_count(),
            v.live,
            v.old_install,
            c.game.running
        ));
        out.fact(format!(
            "K-classes: {}",
            counts(
                st.links
                    .iter()
                    .map(|l| l.kind.map_or("account folder is a link", KClass::label))
            )
        ));
        let main = st
            .main
            .clone()
            .or_else(|| st.proposal.as_ref().map(|p| p.account_id.clone()));
        match (&st.main, &st.proposal) {
            (Some(m), _) => out.fact(format!(
                "main {} found from {:?}",
                self.label(m),
                st.main_source
            )),
            (None, Some(p)) => out.fact(format!(
                "no main yet; proposed {} ({:?}, warning {:?})",
                self.label(&p.account_id),
                p.reason,
                p.warning
            )),
            (None, None) => out.fail("no main and no proposal"),
        }
        self.status_facts(&mut out, &st);
        if st.look_only() {
            out.fail(format!("look-only at the start: {:?}", st.card));
        }
        self.base = self.snap();
        self.start = self.base.clone();
        if let Some(f) = main
            .as_ref()
            .and_then(|m| v.account(&m.0))
            .map(|a| a.folder_name.clone())
        {
            let s = self.base.subtree(&settings_rel(&f));
            let files = s.contents().values().sum::<usize>();
            let bytes: u64 = s
                .entries
                .values()
                .map(|e| match e {
                    Entry::File { len, .. } => *len,
                    _ => 0,
                })
                .sum();
            out.fact(format!(
                "main's addon settings: {files} files, {}",
                mb(bytes)
            ));
            self.main_content = Some(s);
        }
        self.finish(out, t);
        true
    }

    fn step_b(&mut self) {
        let t = Instant::now();
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        let already = st.main_source == Some(MainSource::InferredFromLinks)
            || st.links.iter().any(|l| {
                matches!(
                    l.kind,
                    Some(KClass::SharedWithMain | KClass::SharedWithAccount)
                )
            });
        let mut out = StepOutcome::new(if already {
            "b. link, adopting the other tool's links"
        } else {
            "b. link (first time)"
        });
        let main = st
            .main
            .clone()
            .or_else(|| st.proposal.as_ref().map(|p| p.account_id.clone()));
        let input = self.input(&v, &st, main);
        if input.main.is_none() {
            out.fail("no main to link to");
            self.finish(out, t);
            return;
        }
        let req = Request::new(RequestKind::Link)
            .with_settings(self.settings)
            .with_accounts(self.others(&input));
        let Some(p) = self.plan_of(&mut out, &v, &input, &req) else {
            self.finish(out, t);
            return;
        };
        out.fact(format!(
            "plan changes: {}",
            counts(p.accounts.iter().map(|a| &a.change))
        ));
        let before_links: BTreeMap<PathBuf, Entry> = self
            .base
            .entries
            .iter()
            .filter(|(_, e)| matches!(e, Entry::Link { .. }))
            .map(|(p, e)| (p.clone(), e.clone()))
            .collect();
        for a in p.accounts.iter().filter(|a| !a.is_main) {
            if already && a.found == Some(KClass::SharedWithMain) {
                let rebuilds = a.actions.iter().any(|x| {
                    matches!(
                        x,
                        Action::Link | Action::SetAsideOldLink | Action::RemoveOldLink
                    )
                });
                if rebuilds {
                    out.fail(format!(
                        "{}: the plan rebuilds a link that is already right",
                        self.label(&a.account)
                    ));
                }
            }
            if !already && a.found == Some(KClass::RealWithContent) {
                if !a.loses.contains(&Loss::AddonSettings) {
                    out.fail(format!(
                        "{}: the plan does not say its addon settings are replaced",
                        self.label(&a.account)
                    ));
                }
                out.fact(format!(
                    "{} loses (kept in a backup): {:?}",
                    self.label(&a.account),
                    a.loses
                ));
            }
        }
        if let Some(r) = self.run(&mut out, &v, &input, &p) {
            self.first_link_op = Some(r.op);
        }
        if let Some((_, st2, _)) = self.after(&mut out) {
            self.expect_all_linked(&mut out, &st2);
        }
        if already {
            let rebuilt = before_links
                .iter()
                .filter(|(p, e)| self.base.entries.get(*p) != Some(*e))
                .count();
            if rebuilt > 0 {
                out.fail(format!(
                    "{rebuilt} links made by the other tool were changed"
                ));
            } else {
                out.fact(format!(
                    "{} links made by the other tool left exactly as they were",
                    before_links.len()
                ));
            }
        }
        self.finish(out, t);
    }

    fn step_c(&mut self) {
        let t = Instant::now();
        let mut out = StepOutcome::new("c. recovery at start");
        if let Some((v, st, _)) = self.evaluate() {
            let input = self.input(&v, &st, None);
            match recover(&self.platform, &input, &self.game(&v), &NullSink) {
                Ok(r) => {
                    if !(r.finished.is_empty()
                        && r.put_back.is_empty()
                        && r.needs_attention.is_empty()
                        && r.look_only.is_none()
                        && r.swept == 0
                        && r.attention.is_empty())
                    {
                        out.fail(format!(
                            "recovery found work: finished {}, put back {}, attention {}, look-only {:?}, swept {}",
                            r.finished.len(),
                            r.put_back.len(),
                            r.needs_attention.len(),
                            r.look_only,
                            r.swept
                        ));
                    } else {
                        out.fact("nothing to do");
                    }
                }
                Err(e) => out.fail(format!("recover refused: {}", engine_error_text(&e))),
            }
            self.after(&mut out);
        }
        self.finish(out, t);
    }

    fn step_d(&mut self) {
        let t = Instant::now();
        let mut out = StepOutcome::new("d. game update empties two links, then fix");
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        let victims: Vec<AccountId> = st
            .rows
            .iter()
            .filter(|r| !r.is_main && r.status == Status::Linked)
            .map(|r| r.account.clone())
            .take(2)
            .collect();
        if victims.is_empty() {
            out.fail("no linked account to empty");
            self.finish(out, t);
            return;
        }
        for id in &victims {
            let Some(a) = v.account(&id.0) else { continue };
            let p = a.path.join(SETTINGS);
            match self.platform.links.inspect(&p) {
                Ok(Node::DirLink(l)) => {
                    if let Err(e) = self.platform.links.remove_dir_link(&p, &l.stored_target) {
                        out.fail(format!("link removal failed: {:?}", e.kind));
                    } else if let Err(e) = self.platform.fs.create_dir(&p) {
                        out.fail(format!("empty folder failed: {:?}", e.kind));
                    }
                }
                _ => out.fail(format!("{} was not a link", self.label(id))),
            }
        }
        out.fact(format!("{} links replaced by empty folders", victims.len()));
        if let Some((v, st, _)) = self.evaluate() {
            for r in &st.rows {
                if victims.contains(&r.account)
                    && (r.status != Status::NeedsFixing
                        || r.reason != Some(Reason::GameUpdateUnlinked))
                {
                    out.fail(format!(
                        "{} is {:?} ({:?}), expected needs fixing after a game update",
                        self.label(&r.account),
                        r.status,
                        r.reason
                    ));
                }
            }
            out.fact(format!(
                "after the update: card {}; statuses {}",
                st.card.kind_name(),
                counts(st.rows.iter().map(|r| r.status))
            ));
            let input = self.input(&v, &st, None);
            if let Some(p) = self.plan_of(
                &mut out,
                &v,
                &input,
                &Request::new(RequestKind::Fix).with_settings(self.settings),
            ) {
                out.fact(format!(
                    "fix plan: {}",
                    counts(p.accounts.iter().map(|a| &a.change))
                ));
                self.run(&mut out, &v, &input, &p);
            }
        }
        if let Some((_, st, _)) = self.after(&mut out) {
            self.expect_all_linked(&mut out, &st);
        }
        self.finish(out, t);
    }

    /// Rewrite the main's keybinds file through a temp file and the one deliberate
    /// replace, as a player's game would.
    fn rewrite_main_keybinds(
        &self,
        v: &Version,
        st: &VersionStatus,
        change: bool,
    ) -> Result<(), String> {
        let main = st
            .main
            .as_ref()
            .and_then(|m| v.account(&m.0))
            .ok_or("no main")?;
        let file = main.path.join("bindings-cache.wtf");
        let mut bytes = self.platform.fs.read_file(&file).unwrap_or_default();
        if change {
            bytes.extend_from_slice(b"bind CTRL-SHIFT-F12 NONE\r\n");
        }
        let temp = main.path.join("bindings-cache.wtf.rehearsal-temp");
        self.platform
            .fs
            .write_new_file(&temp, &bytes)
            .map_err(|e| format!("temp write failed: {:?}", e.kind))?;
        self.platform
            .fs
            .replace_file(&temp, &file)
            .map_err(|e| format!("replace failed: {:?}", e.kind))?;
        Ok(())
    }

    fn step_e(&mut self) {
        let t = Instant::now();
        let mut out = StepOutcome::new("e. main's keybinds change, update; same bytes again");
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        if let Err(e) = self.rewrite_main_keybinds(&v, &st, true) {
            out.fail(e);
            self.finish(out, t);
            return;
        }
        // The player's own edit replaced the old keybinds on purpose.
        self.base = self.snap();
        if let Some((v, st, _)) = self.evaluate() {
            for r in st.rows.iter().filter(|r| !r.is_main) {
                if r.status != Status::NeedsUpdate {
                    out.fail(format!(
                        "{} is {:?}, expected needs update",
                        self.label(&r.account),
                        r.status
                    ));
                }
            }
            out.fact(format!(
                "after the edit: card {}; statuses {}",
                st.card.kind_name(),
                counts(st.rows.iter().map(|r| r.status))
            ));
            let input = self.input(&v, &st, None);
            if let Some(p) = self.plan_of(
                &mut out,
                &v,
                &input,
                &Request::new(RequestKind::Update).with_settings(self.settings),
            ) {
                self.run(&mut out, &v, &input, &p);
            }
        }
        if let Some((v, st, _)) = self.after(&mut out) {
            self.expect_all_linked(&mut out, &st);
            if let Err(e) = self.rewrite_main_keybinds(&v, &st, false) {
                out.fail(e);
            }
            self.base = self.snap();
            if let Some((v, st, _)) = self.evaluate() {
                if st
                    .rows
                    .iter()
                    .any(|r| r.status != Status::Main && r.status != Status::Linked)
                {
                    out.fail(format!(
                        "identical bytes reported as a change: {}",
                        counts(st.rows.iter().map(|r| r.status))
                    ));
                }
                let input = self.input(&v, &st, None);
                if let Some(p) = self.plan_of(
                    &mut out,
                    &v,
                    &input,
                    &Request::new(RequestKind::Update).with_settings(self.settings),
                ) {
                    if p.changes_anything() {
                        out.fail("an update plan after identical bytes would change something");
                    } else {
                        out.fact("identical bytes: no change reported, update plan empty");
                    }
                }
            }
        }
        self.finish(out, t);
    }

    /// Replace the main's `config-cache.wtf` line for `name` (added when missing), as the
    /// game would rewrite it.
    fn set_main_setting(
        &self,
        v: &Version,
        st: &VersionStatus,
        name: &str,
        value: &str,
    ) -> Result<(), String> {
        let main = st
            .main
            .as_ref()
            .and_then(|m| v.account(&m.0))
            .ok_or("no main")?;
        let file = main.path.join("config-cache.wtf");
        let old = self.platform.fs.read_file(&file).unwrap_or_default();
        let prefix = format!("SET {name} ");
        let line = format!("SET {name} \"{value}\"\r");
        let mut out: Vec<u8> = Vec::new();
        let mut found = false;
        for l in old.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
            if l.starts_with(prefix.as_bytes()) {
                out.extend_from_slice(line.as_bytes());
                found = true;
            } else {
                out.extend_from_slice(l);
            }
            out.push(b'\n');
        }
        if !found {
            out.extend_from_slice(line.as_bytes());
            out.push(b'\n');
        }
        let temp = main.path.join("config-cache.wtf.rehearsal-temp");
        self.platform
            .fs
            .write_new_file(&temp, &out)
            .map_err(|e| format!("temp write failed: {:?}", e.kind))?;
        self.platform
            .fs
            .replace_file(&temp, &file)
            .map_err(|e| format!("replace failed: {:?}", e.kind))?;
        Ok(())
    }

    fn settings_request(&self) -> Request {
        Request::new(RequestKind::Update)
            .with_share(linkstone_core::model::ShareSet {
                keybinds: false,
                macros: false,
                hud_layout: false,
                ..Default::default()
            })
            .with_settings(self.settings)
    }

    fn step_e_settings(&mut self) {
        let t = Instant::now();
        let mut out = StepOutcome::new(
            "e2. camera and nameplates copied as chosen settings; a seen flag is not a change",
        );
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        let groups = [SettingsGroup::Camera, SettingsGroup::Nameplates];
        let main_file = st
            .main
            .as_ref()
            .and_then(|m| v.account(&m.0))
            .map(|m| m.path.join(SETTINGS_FILE));
        let main_bytes = main_file
            .as_ref()
            .and_then(|f| self.platform.fs.read_file(f).ok());
        if groups
            .iter()
            .all(|g| group_count(main_bytes.as_deref(), *g) == 0)
        {
            out.fact("the main has no camera or nameplate settings: not run on this version");
            self.finish(out, t);
            return;
        }
        // The player turns Camera and Nameplates on.
        self.settings = SettingGroups {
            camera: true,
            nameplates: true,
            ..SettingGroups::default()
        };
        let input = self.input(&v, &st, None);
        let Some(p) = self.plan_of(&mut out, &v, &input, &self.settings_request()) else {
            self.finish(out, t);
            return;
        };
        let (mut changed, mut added, mut removed) = (0, 0, 0);
        for a in &p.accounts {
            for c in &a.settings {
                changed += c.changes.changed.len();
                added += c.changes.added.len();
                removed += c.changes.removed.len();
            }
        }
        out.fact(format!(
            "settings plan: {changed} changed, {added} added, {removed} removed across {} accounts",
            p.accounts.iter().filter(|a| !a.settings.is_empty()).count()
        ));
        self.run(&mut out, &v, &input, &p);
        let Some((v, st, _)) = self.after(&mut out) else {
            self.finish(out, t);
            return;
        };
        self.expect_all_linked(&mut out, &st);
        // Every account's camera and nameplate values are now the main's.
        let main_bytes = main_file
            .as_ref()
            .and_then(|f| self.platform.fs.read_file(f).ok());
        for r in st.rows.iter().filter(|r| !r.is_main) {
            let Some(a) = v.account(&r.account.0) else {
                continue;
            };
            let bytes = self.platform.fs.read_file(&a.path.join(SETTINGS_FILE)).ok();
            for g in groups {
                if group_digest(bytes.as_deref(), g) != group_digest(main_bytes.as_deref(), g) {
                    out.fail(format!(
                        "{}'s {} differ from the main's after the copy",
                        self.label(&r.account),
                        g.label()
                    ));
                }
            }
        }
        // The game rewrites a "seen" flag on the main: not a change.
        if let Err(e) = self.set_main_setting(&v, &st, "seenRegionalChatDisabled", "1") {
            out.fail(e);
        }
        self.base = self.snap();
        if let Some((v, st, _)) = self.evaluate() {
            if st
                .rows
                .iter()
                .any(|r| r.status != Status::Main && r.status != Status::Linked)
            {
                out.fail(format!(
                    "a seen flag reported as a change: {}",
                    counts(st.rows.iter().map(|r| r.status))
                ));
            } else {
                out.fact("a seen flag changed on the main: no change reported");
            }
            // A chosen setting changes: every account needs an update.
            if let Err(e) = self.set_main_setting(&v, &st, "cameraDistanceMaxZoomFactor", "1.9") {
                out.fail(e);
            }
            self.base = self.snap();
        }
        if let Some((v, st, _)) = self.evaluate() {
            for r in st.rows.iter().filter(|r| !r.is_main) {
                if r.status != Status::NeedsUpdate {
                    out.fail(format!(
                        "{} is {:?} after a camera change, expected needs update",
                        self.label(&r.account),
                        r.status
                    ));
                }
            }
            let input = self.input(&v, &st, None);
            if let Some(p) = self.plan_of(&mut out, &v, &input, &self.settings_request()) {
                self.run(&mut out, &v, &input, &p);
            }
            if let Some((_, st, _)) = self.after(&mut out) {
                self.expect_all_linked(&mut out, &st);
                out.fact("camera change: needs update, then linked after the update");
            }
        }
        self.finish(out, t);
    }

    fn change_main(&mut self, out: &mut StepOutcome, to: &AccountId) {
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        let input = self.input(&v, &st, None);
        let req = Request::new(RequestKind::ChangeMain {
            new_main: to.clone(),
        })
        .with_answers(Answers {
            winner: Some(Winner::Current),
            ..Answers::default()
        });
        let Some(p) = self.plan_of(out, &v, &input, &req) else {
            return;
        };
        out.fact(format!(
            "change main plan: {}",
            counts(p.accounts.iter().map(|a| &a.change))
        ));
        if let Some(r) = self.run(out, &v, &input, &p)
            && r.new_main.as_ref() != Some(to)
        {
            out.fail("the engine did not report the new main");
        }
        if let Some((_, st, _)) = self.after(out) {
            if st.main.as_ref() != Some(to) {
                out.fail(format!(
                    "main after the change is {:?}",
                    st.main.as_ref().map(|m| self.label(m))
                ));
            }
            self.expect_all_linked(out, &st);
        }
    }

    fn step_f(&mut self) {
        let t = Instant::now();
        let mut out = StepOutcome::new("f. change main to another account, then back");
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        let Some(original) = st.main.clone() else {
            out.fail("no main");
            self.finish(out, t);
            return;
        };
        let Some(to) = v
            .accounts
            .iter()
            .find(|a| {
                a.id != original
                    && !a.characters.is_empty()
                    && st.row(&a.id).is_some_and(|r| r.status == Status::Linked)
            })
            .map(|a| a.id.clone())
        else {
            out.fail("no other linked account with characters");
            self.finish(out, t);
            return;
        };
        out.fact(format!(
            "to {}, then back to {}",
            self.label(&to),
            self.label(&original)
        ));
        self.change_main(&mut out, &to);
        self.change_main(&mut out, &original);
        self.finish(out, t);
    }

    /// Preview and apply a bring back. With `expected`, every account the plan brings
    /// back must end with the copied files that snapshot had.
    fn bring_back(
        &mut self,
        out: &mut StepOutcome,
        v: &Version,
        input: &VersionInput,
        p: &Plan,
        expected: Option<&Snapshot>,
    ) -> bool {
        let back: Vec<AccountId> = p
            .accounts
            .iter()
            .filter(|a| a.change == Change::BringBack)
            .map(|a| a.account.clone())
            .collect();
        out.fact(format!(
            "preview: {} accounts come back ({:?})",
            back.len(),
            p.accounts
                .iter()
                .flat_map(|a| a.comes_back.iter().copied())
                .collect::<BTreeSet<_>>()
        ));
        if back.is_empty() {
            out.fail("the bring back preview brings nothing back");
        }
        if self.run(out, v, input, p).is_none() {
            return false;
        }
        if let Some(exp) = expected {
            let now = self.snap();
            let mut same = 0;
            for id in &back {
                let Some(a) = v.account(&id.0) else { continue };
                let f = account_rel(&a.folder_name).join("bindings-cache.wtf");
                if now.entries.get(&f) == exp.entries.get(&f) {
                    same += 1;
                } else {
                    out.fail(format!(
                        "{}'s keybinds are not what the update had replaced",
                        self.label(id)
                    ));
                }
            }
            out.fact(format!(
                "{same} accounts have exactly the keybinds the update had replaced"
            ));
        }
        // Finding B: an account whose copied keybinds came back different from the main's
        // reads "Needs update", never "Linked".
        if let Some((v2, st, _)) = self.evaluate() {
            let now = self.snap();
            let main_binds = st
                .main
                .as_ref()
                .and_then(|m| v2.account(&m.0))
                .map(|m| account_rel(&m.folder_name).join("bindings-cache.wtf"))
                .and_then(|f| now.entries.get(&f).cloned());
            let mut differ = 0;
            for id in &back {
                let Some(a) = v2.account(&id.0) else { continue };
                let f = account_rel(&a.folder_name).join("bindings-cache.wtf");
                if now.entries.get(&f).cloned() != main_binds {
                    differ += 1;
                    let status = st.row(id).map(|r| r.status);
                    if status != Some(Status::NeedsUpdate) {
                        out.fail(format!(
                            "{}'s keybinds differ from the main's after bringing back, but it reads {:?}",
                            self.label(id),
                            status
                        ));
                    }
                }
            }
            out.fact(format!(
                "after bringing back: {differ} accounts' keybinds differ from the main's; statuses {}; row notes [{}]",
                counts(st.rows.iter().map(|r| r.status)),
                counts(st.rows.iter().flat_map(|r| r.notes.iter()))
            ));
            if st.rows.iter().any(|r| {
                r.notes
                    .iter()
                    .any(|n| format!("{n:?}").contains("ChangingBack"))
            }) {
                out.fail("\"keeps changing back\" was said because of a bring back");
            }
        }
        true
    }

    fn step_g(&mut self) {
        let t = Instant::now();
        let mut out = StepOutcome::new("g. bring back the latest; History and bring back agree");
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        let input = self.input(&v, &st, None);
        let h = match history(&self.platform, &input) {
            Ok(h) => h,
            Err(e) => {
                out.fail(format!("history refused: {}", engine_error_text(&e)));
                self.finish(out, t);
                return;
            }
        };
        // Finding C: History offers exactly what bring back accepts. Here the main was
        // changed and changed back to the same account (step f), so operations from before
        // that are allowed again.
        for e in &h.entries {
            if e.kind == Some(OpKind::Sweep) {
                continue;
            }
            let req = Request::new(RequestKind::BringBack { from: e.op });
            let Ok(p) = plan(&self.platform, &input, &req, &self.game(&v)) else {
                continue;
            };
            let refused = p.blockers.contains(&Blocker::MainChangedSince);
            if e.undoable && refused {
                out.fail(format!(
                    "History offers {:?} as undoable but bring back refuses it (main changed since)",
                    e.kind
                ));
            }
            if e.not_undoable == Some(NotUndoable::MainChangedSince) && !refused {
                out.fail(format!(
                    "History says {:?} is not undoable (main changed since) but bring back accepts it",
                    e.kind
                ));
            }
        }
        if let Some(op) = self.first_link_op {
            match h.entries.iter().find(|e| e.op == op) {
                Some(e) if e.undoable => out.fact(
                    "the first link, from before the main was changed and changed back: undoable",
                ),
                Some(e) => out.fact(format!(
                    "the first link is not undoable: {:?}",
                    e.not_undoable
                )),
                None => out.fail("the first link is not in History"),
            }
        }
        // The latest undoable update is brought back; if there is none, one is made: the
        // main's keybinds change again and are copied over, then that is brought back.
        let latest = h
            .entries
            .iter()
            .find(|e| e.undoable && e.kind == Some(OpKind::Update));
        let mut brought_back = false;
        if let Some(e) = latest {
            out.fact("bringing back History's latest undoable update");
            let req = Request::new(RequestKind::BringBack { from: e.op });
            if let Some(p) = self.plan_of(&mut out, &v, &input, &req) {
                brought_back = self.bring_back(&mut out, &v, &input, &p, None);
            }
        }
        if !brought_back {
            out.fact("making an undoable update: keybinds edit and update");
            if let Err(e) = self.rewrite_main_keybinds(&v, &st, true) {
                out.fail(e);
            }
            self.base = self.snap();
            let before_update = self.base.clone();
            if let Some((v, st, _)) = self.evaluate() {
                let input = self.input(&v, &st, None);
                let upd = self
                    .plan_of(
                        &mut out,
                        &v,
                        &input,
                        &Request::new(RequestKind::Update).with_settings(self.settings),
                    )
                    .and_then(|p| self.run(&mut out, &v, &input, &p));
                if let Some(r) = upd
                    && let Some((v, st, _)) = self.evaluate()
                {
                    let input = self.input(&v, &st, None);
                    let req = Request::new(RequestKind::BringBack { from: r.op });
                    if let Some(p) = self.plan_of(&mut out, &v, &input, &req) {
                        self.bring_back(&mut out, &v, &input, &p, Some(&before_update));
                    }
                }
            }
        }
        // An Update now brings everyone back up to date.
        if let Some((v, st, _)) = self.evaluate() {
            let input = self.input(&v, &st, None);
            if let Some(p) = self.plan_of(
                &mut out,
                &v,
                &input,
                &Request::new(RequestKind::Update).with_settings(self.settings),
            ) {
                self.run(&mut out, &v, &input, &p);
            }
        }
        if let Some((_, st, _)) = self.after(&mut out) {
            if !st.rows.iter().any(|r| r.is_main) {
                out.fail("no main after bringing back");
            }
            self.expect_all_linked(&mut out, &st);
        }
        self.finish(out, t);
    }

    fn step_h(&mut self) {
        let t = Instant::now();
        let mut out = StepOutcome::new("h. unlink all");
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        let input = self.input(&v, &st, None);
        if let Some(p) = self.plan_of(&mut out, &v, &input, &Request::new(RequestKind::UnlinkAll)) {
            out.fact(format!(
                "plan: {}",
                counts(p.accounts.iter().map(|a| &a.change))
            ));
            self.run(&mut out, &v, &input, &p);
        }
        if let Some((v, st, _)) = self.after(&mut out) {
            let main_f = self.main_folder(&st, &v);
            let main_s = main_f.as_ref().map(|f| self.base.subtree(&settings_rel(f)));
            let mut real = 0;
            for a in v
                .accounts
                .iter()
                .filter(|a| Some(&a.id) != st.main.as_ref())
            {
                match self.platform.links.inspect(&a.path.join(SETTINGS)) {
                    Ok(Node::Directory { .. }) => {
                        real += 1;
                        let own = self.base.subtree(&settings_rel(&a.folder_name));
                        if main_s.as_ref().is_some_and(|m| m.entries != own.entries) {
                            out.fail(format!(
                                "{}'s own copy differs from the shared settings",
                                self.label(&a.id)
                            ));
                        }
                    }
                    _ => out.fail(format!("{} has no real folder", self.label(&a.id))),
                }
            }
            out.fact(format!("{real} accounts have their own real copy again"));
            for r in st.rows.iter().filter(|r| !r.is_main) {
                if r.status == Status::Linked {
                    out.fail(format!("{} still shows linked", self.label(&r.account)));
                }
            }
        }
        self.finish(out, t);
    }

    fn step_i(&mut self) {
        let t = Instant::now();
        let mut out = StepOutcome::new("i. game open: nothing starts");
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        let exe = self.exe(&v);
        let input = self.input(&v, &st, None);
        let req = Request::new(RequestKind::Link)
            .with_settings(self.settings)
            .with_accounts(self.others(&input));
        let quiet = self.plan_of(&mut out, &v, &input, &req);
        self.replica
            .processes
            .set(vec![FakeProcesses::process(exe.clone())]);
        let before = self.snap();
        if let Some((_, _, c)) = self.evaluate()
            && !c.game.running
        {
            out.fail("detection does not see the game running");
        }
        if let Some(p) = self.plan_of(&mut out, &v, &input, &req) {
            if p.blockers.contains(&Blocker::GameRunning) {
                out.fact("plan reports the game running");
            } else {
                out.fail(format!("plan does not report the game: {:?}", p.blockers));
            }
            if exec(
                &self.platform,
                &input,
                &p,
                &self.game(&v),
                &NullSink,
                &ExecOptions::default(),
            )
            .is_ok()
            {
                out.fail("exec ran a plan with the game running");
            }
        }
        if let Some(p) = quiet {
            match exec(
                &self.platform,
                &input,
                &p,
                &self.game(&v),
                &NullSink,
                &ExecOptions::default(),
            ) {
                Err(EngineError::Cancelled) => {
                    out.fact("a plan made while closed: exec waited, gave up, changed nothing")
                }
                Err(e) => out.fact(format!(
                    "a plan made while closed: refused ({})",
                    engine_error_text(&e)
                )),
                Ok(_) => out.fail("exec ran while the game was open"),
            }
        }
        let d = before.diff(&self.snap());
        if !d.is_empty() {
            out.fail(format!(
                "the disk changed with the game open: {} entries",
                d.len()
            ));
        }
        self.replica.processes.set(Vec::new());
        self.after(&mut out);
        self.finish(out, t);
    }

    fn step_j(&mut self) {
        let t = Instant::now();
        let mut out = StepOutcome::new("j. interrupted link, then recovery");
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        let input = self.input(&v, &st, None);
        let others = self.others(&input);
        let req = Request::new(RequestKind::Link)
            .with_settings(self.settings)
            .with_accounts(others.clone());
        let Some(p) = self.plan_of(&mut out, &v, &input, &req) else {
            self.finish(out, t);
            return;
        };
        let before = self.snap();
        let links_first = others.len().div_ceil(2);
        match crash::run_with_stop(&self.platform, &input, &p, links_first) {
            Outcome::Stopped { call, op } => {
                self.stopped_runs += 1;
                out.fact(format!(
                    "stopped dead after changing call {call} ({op}), after {links_first} of {} links were made",
                    others.len()
                ));
            }
            Outcome::Finished(r) => {
                out.fail(format!(
                    "the run finished before the stop point: {}",
                    match *r {
                        Ok(r) => format!("{} done", r.done.len()),
                        Err(e) => engine_error_text(&e),
                    }
                ));
            }
        }
        match recover(&self.platform, &input, &self.game(&v), &NullSink) {
            Ok(r) => {
                out.fact(format!(
                    "recovery: finished {}, put back {}, attention {}, look-only {:?}, swept {}",
                    r.finished.len(),
                    r.put_back.len(),
                    r.needs_attention.len(),
                    r.look_only,
                    r.swept
                ));
                if !r.needs_attention.is_empty() || r.look_only.is_some() || !r.attention.is_empty()
                {
                    out.fail("recovery could not settle every account");
                }
            }
            Err(e) => out.fail(format!("recover refused: {}", engine_error_text(&e))),
        }
        match recover(&self.platform, &input, &self.game(&v), &NullSink) {
            Ok(r) if r.finished.is_empty() && r.put_back.is_empty() && r.swept == 0 => {}
            Ok(_) => out.fail("a second recovery still found work"),
            Err(e) => out.fail(format!("second recover refused: {}", engine_error_text(&e))),
        }
        // Each account exactly as before, or fully linked.
        let now = self.snap();
        let main_f = input
            .main
            .as_ref()
            .and_then(|m| v.account(&m.0))
            .map(|a| (a.folder_name.clone(), a.path.join(SETTINGS)));
        let main_id = main_f
            .as_ref()
            .and_then(|(_, p)| self.platform.identity.identity(p).ok());
        let (mut as_before, mut linked) = (0, 0);
        for id in &others {
            let Some(a) = v.account(&id.0) else { continue };
            let rel = account_rel(&a.folder_name);
            let was = before.subtree(&rel);
            let is = now.subtree(&rel);
            if was.entries == is.entries {
                as_before += 1;
                continue;
            }
            let p_link = matches!(
                self.platform.links.inspect(&a.path.join(SETTINGS)),
                Ok(Node::DirLink(l)) if l.resolves_to.ok() == main_id && main_id.is_some()
            );
            let copies_ok = main_f.as_ref().is_some_and(|(mf, _)| {
                [
                    "bindings-cache.wtf",
                    "macros-cache.txt",
                    "edit-mode-cache-account.txt",
                ]
                .iter()
                .all(|f| {
                    let m = now.entries.get(&account_rel(mf).join(f));
                    m.is_none() || now.entries.get(&rel.join(f)) == m
                })
            });
            if p_link && copies_ok {
                linked += 1;
            } else {
                out.fail(format!(
                    "{} is neither as before nor fully linked",
                    self.label(id)
                ));
            }
        }
        out.fact(format!(
            "after recovery: {as_before} accounts as before, {linked} fully linked"
        ));
        self.base = before;
        self.after(&mut out);
        self.finish(out, t);
    }

    fn step_j_link_again(&mut self) {
        let t = Instant::now();
        let mut out = StepOutcome::new("h'. link again (finishes h)");
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        let input = self.input(&v, &st, None);
        let req = Request::new(RequestKind::Link)
            .with_settings(self.settings)
            .with_accounts(self.others(&input));
        if let Some(p) = self.plan_of(&mut out, &v, &input, &req) {
            out.fact(format!(
                "plan: {}",
                counts(p.accounts.iter().map(|a| &a.change))
            ));
            if p.changes_anything() {
                self.run(&mut out, &v, &input, &p);
            }
        }
        if let Some((_, st, _)) = self.after(&mut out) {
            self.expect_all_linked(&mut out, &st);
        }
        self.finish(out, t);
    }

    fn step_k(&mut self) {
        let t = Instant::now();
        let mut out = StepOutcome::new("k. history and restore points");
        let Some((v, st, _)) = self.evaluate() else {
            return;
        };
        let input = self.input(&v, &st, None);
        let h = match history(&self.platform, &input) {
            Ok(h) => h,
            Err(e) => {
                out.fail(format!("history refused: {}", engine_error_text(&e)));
                self.finish(out, t);
                return;
            }
        };
        let listed: BTreeSet<OpId> = h
            .entries
            .iter()
            .filter(|e| e.kind != Some(OpKind::Sweep))
            .map(|e| e.op)
            .collect();
        let missing = self.ops.iter().filter(|o| !listed.contains(o)).count();
        if missing > 0 {
            out.fail(format!("{missing} operations missing from history"));
        }
        let expected = self.ops.len() + self.stopped_runs;
        if listed.len() != expected {
            out.fail(format!(
                "history lists {} operations, {} were run",
                listed.len(),
                expected
            ));
        }
        out.fact(format!(
            "history: {} entries ({}); stored in restore points {}",
            h.entries.len(),
            counts(h.entries.iter().map(|e| (e.kind, e.state))),
            mb(h.stored_bytes)
        ));
        let store = Store::new(&v.path);
        let ids = match store.list(self.platform.fs.as_ref()) {
            Ok(ids) => ids,
            Err(e) => {
                out.fail(format!("restore points could not be listed: {e}"));
                Vec::new()
            }
        };
        let moved_back: BTreeSet<_> = h
            .entries
            .iter()
            .filter(|e| !e.moved_back.is_empty())
            .flat_map(|e| e.restore_points.iter().cloned())
            .collect();
        let (mut complete, mut partial_explained) = (0, 0);
        for id in &ids {
            match store.check_with(
                self.platform.fs.as_ref(),
                self.platform.links.as_ref(),
                id,
                CheckDepth::Content,
            ) {
                Ok(Check::Complete(_)) => complete += 1,
                Ok(Check::Partial { .. }) if moved_back.contains(id) => partial_explained += 1,
                Ok(Check::Partial { have, total, .. }) => out.fail(format!(
                    "a restore point is partial ({have} of {total}) with nothing moved back"
                )),
                Ok(other) => out.fail(format!("a restore point check says {other:?}")),
                Err(e) => out.fail(format!("a restore point could not be checked: {e}")),
            }
        }
        out.fact(format!(
            "restore points: {} checked by content, {complete} complete, {partial_explained} partial after a bring back",
            ids.len()
        ));
        self.finish(out, t);
    }
}

fn file_delta(before: &Snapshot, after: &Snapshot) -> (u64, u64, u64) {
    let (mut new_files, mut new_bytes, mut gone) = (0, 0, 0);
    for (p, e) in &after.entries {
        if let Entry::File { len, .. } = e
            && before.entries.get(p) != Some(e)
        {
            new_files += 1;
            new_bytes += len;
        }
    }
    for (p, e) in &before.entries {
        if matches!(e, Entry::File { .. }) && after.entries.get(p) != Some(e) {
            gone += 1;
        }
    }
    (new_files, new_bytes, gone)
}

/// An engine error without paths or names.
pub fn engine_error_text(e: &EngineError) -> String {
    match e {
        EngineError::Core(c) => format!("core error {:?}", c.code()),
        EngineError::StalePlan { .. } => "stale plan".into(),
        EngineError::NotApplicable { .. } => "not applicable (blockers or questions)".into(),
        EngineError::RecoveryNeeded => "recovery needed".into(),
        EngineError::OutsideVersion { .. } => "outside the version folder".into(),
        EngineError::BadRequest(_) => "bad request".into(),
        EngineError::Cancelled => "cancelled".into(),
        EngineError::MainChanged { .. } => "main changed".into(),
        EngineError::MainFolderChanged { .. } => "main folder changed".into(),
        EngineError::InUse { cause, .. } => format!("in use: {cause:?}"),
        EngineError::LockedSincePlan { .. } => "a file was locked after the plan".into(),
        EngineError::NeedsAttention { attention } => {
            format!("needs attention: {:?}", attention.kind)
        }
    }
}
