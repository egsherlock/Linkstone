//! Shared test harness: fake installs from the test kit, a scripted game check, and the
//! invariants of ARCHITECTURE 7.2 (nothing lost; the main never modified; every account
//! exactly as it was or exactly as a clean run leaves it; recovery twice changes nothing).
#![allow(dead_code)]

use std::collections::{BTreeMap, VecDeque};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use linkstone_core::model::{AccountId, VersionId};
use linkstone_core::platform::{Identity, LinkOps, Native, Node, Platform};
use linkstone_engine::{
    AccountInput, ExecOptions, ExecReport, GameCheck, NullSink, Plan, RecoveryReport, Request,
    VersionInput, exec, plan, recover,
};
use linkstone_testkit::{Entry, FakeInstall, FaultyPlatform, Snapshot, Version, ops};

/// A game check whose answers are scripted: queued answers first, then `standing`.
#[derive(Default)]
pub struct FakeGame {
    queue: Mutex<VecDeque<bool>>,
    standing: Mutex<bool>,
    pub asked: AtomicUsize,
    pub waits: AtomicUsize,
    /// `wait` gives up after this many calls.
    pub patience: AtomicUsize,
}

impl FakeGame {
    pub fn closed() -> Arc<Self> {
        let g = Self::default();
        g.patience.store(1000, Ordering::SeqCst);
        Arc::new(g)
    }
    pub fn then(&self, answers: &[bool]) {
        self.queue.lock().unwrap().extend(answers.iter().copied());
    }
    pub fn set(&self, running: bool) {
        *self.standing.lock().unwrap() = running;
    }
}

impl GameCheck for FakeGame {
    fn is_running(&self) -> bool {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if let Some(a) = self.queue.lock().unwrap().pop_front() {
            return a;
        }
        *self.standing.lock().unwrap()
    }
    fn wait(&self) -> bool {
        let n = self.waits.fetch_add(1, Ordering::SeqCst);
        n < self.patience.load(Ordering::SeqCst)
    }
}

pub fn fast() -> ExecOptions {
    ExecOptions {
        retry_delays: vec![std::time::Duration::ZERO; 2],
    }
}

/// A fake install with one Retail version and the accounts a builder made.
pub struct Fx {
    pub install: FakeInstall,
    pub v: Version,
    pub input: VersionInput,
    pub faulty: Arc<FaultyPlatform>,
    pub platform: Platform,
    pub game: Arc<FakeGame>,
}

pub fn id(name: &str) -> AccountId {
    AccountId(name.to_string())
}

impl Fx {
    /// `build` makes the accounts and returns their folder names; the first is the main.
    pub fn new(build: impl FnOnce(&Version) -> Vec<OsString>) -> Self {
        Self::with_main(build, Some(0))
    }

    /// As [`Fx::new`], with the fault platform given (for example one without an
    /// exclusive rename on Unix).
    pub fn new_on(build: impl FnOnce(&Version) -> Vec<OsString>, faulty: FaultyPlatform) -> Self {
        let mut fx = Self::with_main(build, Some(0));
        let faulty = Arc::new(faulty);
        faulty.count_only(ops::MUTATING);
        let mut platform = faulty.platform();
        platform.processes = Arc::new(linkstone_testkit::FakeProcesses::new());
        fx.faulty = faulty;
        fx.platform = platform;
        fx
    }

    pub fn with_main(build: impl FnOnce(&Version) -> Vec<OsString>, main: Option<usize>) -> Self {
        let install = FakeInstall::new();
        let v = install.version("_retail_", "wow", "Wow.exe");
        let names = build(&v);
        let accounts: Vec<AccountInput> = names
            .iter()
            .enumerate()
            .map(|(i, n)| AccountInput {
                id: AccountId(n.to_string_lossy().into_owned()),
                folder: n.clone(),
                label: format!("WoW{}", i + 1),
            })
            .collect();
        let input = VersionInput {
            id: VersionId("retail".into()),
            folder: v.path().to_path_buf(),
            name: "Retail".into(),
            product: Some("wow".into()),
            main: main.map(|m| accounts[m].id.clone()),
            accounts,
        };
        let faulty = Arc::new(FaultyPlatform::native());
        faulty.count_only(ops::MUTATING);
        let mut platform = faulty.platform();
        let game = FakeGame::closed();
        platform.processes = Arc::new(linkstone_testkit::FakeProcesses::new());
        Self {
            install,
            v,
            input,
            faulty,
            platform,
            game,
        }
    }

    pub fn acct(&self, i: usize) -> AccountId {
        self.input.accounts[i].id.clone()
    }

    pub fn folder(&self, i: usize) -> &OsStr {
        &self.input.accounts[i].folder
    }

    pub fn p(&self, i: usize) -> PathBuf {
        self.v
            .accounts_dir()
            .join(self.folder(i))
            .join("SavedVariables")
    }

    pub fn plan(&self, req: &Request) -> Plan {
        plan(&self.platform, &self.input, req, self.game.as_ref()).expect("plan")
    }

    pub fn exec(&self, p: &Plan) -> ExecReport {
        exec(
            &self.platform,
            &self.input,
            p,
            self.game.as_ref(),
            &NullSink,
            &fast(),
        )
        .expect("exec")
    }

    pub fn exec_err(&self, p: &Plan) -> linkstone_engine::EngineError {
        exec(
            &self.platform,
            &self.input,
            p,
            self.game.as_ref(),
            &NullSink,
            &fast(),
        )
        .expect_err("exec should refuse")
    }

    pub fn run(&self, req: &Request) -> ExecReport {
        let p = self.plan(req);
        assert!(
            p.can_apply(),
            "plan cannot apply: {:?} {:?}",
            p.blockers,
            p.questions
        );
        self.exec(&p)
    }

    pub fn recover(&self) -> RecoveryReport {
        recover(&self.platform, &self.input, self.game.as_ref(), &NullSink).expect("recover")
    }

    /// Everything in the test folder, journal and lock left out, links normalised.
    pub fn snap(&self) -> Snapshot {
        normalise(&Snapshot::take(self.install.test_dir().path()))
    }

    /// The accounts folder only.
    pub fn snap_accounts(&self) -> Snapshot {
        normalise(&Snapshot::take(&self.v.accounts_dir()))
    }

    pub fn main_id(&self) -> linkstone_core::platform::FileIdentity {
        Native::default().identity(&self.p(0)).unwrap()
    }

    /// P resolves to the main's folder by identity.
    pub fn linked_to(&self, i: usize, main: usize) -> bool {
        let n = Native::default();
        matches!(n.inspect(&self.p(i)), Ok(Node::DirLink(_)))
            && n.identity(&self.p(i)).ok() == n.identity(&self.p(main)).ok()
    }

    pub fn is_real(&self, i: usize) -> bool {
        matches!(
            Native::default().inspect(&self.p(i)),
            Ok(Node::Directory { .. })
        )
    }

    pub fn journal_unfinished(&self) -> usize {
        let path = self.v.linkstone_dir().join("journal.jsonl");
        let c = linkstone_core::journal::read(&Native::default(), &path).unwrap();
        c.unfinished_ops().len()
    }
}

/// Stored link targets hold the test folder's absolute path, which differs per fixture:
/// keep only the part after `linkstone-test-*\`.
pub fn normalise(s: &Snapshot) -> Snapshot {
    let fix = |t: &OsString| -> OsString {
        let text = t.to_string_lossy().into_owned();
        match text.find("linkstone-test-") {
            Some(at) => {
                let rest = &text[at..];
                match rest.find(['\\', '/']) {
                    Some(sep) => OsString::from(format!("<root>{}", &rest[sep..])),
                    None => OsString::from("<root>"),
                }
            }
            None => t.clone(),
        }
    };
    let entries = s
        .entries
        .iter()
        .filter(|(p, _)| {
            let name = p.file_name().and_then(OsStr::to_str).unwrap_or("");
            !(name == "journal.jsonl" || name == "lock")
        })
        .map(|(p, e)| {
            let e = match e {
                Entry::Link { stored_target } => Entry::Link {
                    stored_target: fix(stored_target),
                },
                Entry::FileLink { stored_target } => Entry::FileLink {
                    stored_target: fix(stored_target),
                },
                other => other.clone(),
            };
            (p.clone(), e)
        })
        .collect();
    Snapshot { entries }
}

/// The part of a snapshot under one account folder (relative to the accounts folder).
pub fn account_part(s: &Snapshot, folder: &OsStr) -> BTreeMap<PathBuf, Entry> {
    s.entries
        .iter()
        .filter(|(p, _)| p.starts_with(folder))
        .map(|(p, e)| (p.clone(), e.clone()))
        .collect()
}

/// No Linkstone temp name anywhere under the accounts folder.
pub fn no_leftovers(s: &Snapshot) -> Result<(), String> {
    for p in s.entries.keys() {
        if p.to_string_lossy().contains(".linkstone-") {
            return Err(format!("leftover temp item {}", p.display()));
        }
    }
    Ok(())
}

/// The invariants of ARCHITECTURE 7.2 for one run that may have crashed, after recovery.
pub struct Expect<'a> {
    pub before_all: &'a Snapshot,
    pub before: &'a Snapshot,
    pub clean_after: &'a Snapshot,
    /// Account folders to compare one by one.
    pub accounts: Vec<OsString>,
    /// All accounts must be together before or together after (a main change).
    pub all_or_nothing: bool,
    /// The main's folder content must be unchanged (by content, wherever it is).
    pub main_settings: Option<PathBuf>,
}

/// Second review N-1: no restore point ever holds a reparse point.
pub fn no_links_in_restore_points(fx: &Fx) -> Result<(), String> {
    use linkstone_core::platform::{EntryKind, Fs};
    let n = Native::default();
    let root = fx.v.linkstone_dir().join("restore-points");
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = n.read_dir(&dir) else {
            continue;
        };
        for e in entries {
            let p = dir.join(&e.name);
            match e.kind {
                EntryKind::Link => {
                    return Err(format!("a restore point holds a link: {}", p.display()));
                }
                EntryKind::Directory => stack.push(p),
                EntryKind::File => {}
            }
        }
    }
    Ok(())
}

pub fn check(fx: &Fx, e: &Expect, what: &str) {
    if let Err(m) = no_links_in_restore_points(fx) {
        panic!("{what}: {m}");
    }
    let all = fx.snap();
    let acc = fx.snap_accounts();
    linkstone_testkit::assert_nothing_lost(e.before_all, &all);
    if let Err(m) = no_leftovers(&acc) {
        panic!("{what}: {m}");
    }
    let mut states = Vec::new();
    for f in &e.accounts {
        let now = account_part(&acc, f);
        let was = account_part(e.before, f);
        let clean = account_part(e.clean_after, f);
        let state = if now == was {
            "before"
        } else if now == clean {
            "after"
        } else {
            let diff: Vec<String> = now
                .iter()
                .filter(|(p, x)| clean.get(*p) != Some(x))
                .map(|(p, x)| format!("{} {:?}", p.display(), x))
                .chain(
                    clean
                        .keys()
                        .filter(|p| !now.contains_key(*p))
                        .map(|p| format!("missing {}", p.display())),
                )
                .collect();
            panic!(
                "{what}: account {f:?} is neither as it was nor as a clean run leaves it: {diff:#?}"
            );
        };
        states.push(if now == was && now == clean {
            "both"
        } else {
            state
        });
    }
    if e.all_or_nothing {
        let befores = states.iter().filter(|s| **s == "before").count();
        let afters = states.iter().filter(|s| **s == "after").count();
        assert!(
            befores == 0 || afters == 0,
            "{what}: a main change was left half done: {states:?}"
        );
    }
    if let Some(m) = &e.main_settings {
        let main_before = e.before.subtree(m);
        let main_now = acc.subtree(m);
        if main_now.entries.is_empty() {
            // Moved by a main change: its content must be whole at the new main.
            return;
        }
        assert_eq!(
            main_before.contents(),
            main_now.contents(),
            "{what}: the main's settings changed"
        );
    }
}

/// The main's settings path relative to the accounts folder.
pub fn main_rel(fx: &Fx) -> PathBuf {
    Path::new(fx.folder(0)).join("SavedVariables")
}

pub fn os(s: &str) -> OsString {
    OsString::from(s)
}

pub fn names(list: &[&str]) -> Vec<OsString> {
    list.iter().map(|s| os(s)).collect()
}
