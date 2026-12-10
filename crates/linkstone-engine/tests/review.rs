//! Tests for the findings of `docs/REVIEW-ENGINE.md` (H-1, H-2, M-1 to M-4, L-1 to L-8, the
//! departure conditions) and the reviewer's experiments X1 to X10 as permanent tests.
//!
//! `cargo test -p linkstone-engine` runs them all except the large-fixture measurement
//! (L-4), which runs with `LINKSTONE_EXHAUSTIVE=1`.

mod common;

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use common::*;
use linkstone_core::ErrorCode;
use linkstone_core::classify::Kind;
use linkstone_core::journal::Journal;
use linkstone_core::model::{OpId, ShareSet};
use linkstone_core::platform::{
    CreatedLink, DirEntry, FileIdentity, FileInfo, FileLock, Fs, LinkKind, LinkOps, Native, Node,
    PlatformError, RecreatedLink, RemovedLink,
};
use linkstone_engine::{
    AttentionKind, Blocker, Change, EngineError, GameCheck, InUseCause, Note, NullSink, Request,
    RequestKind, current_main, exec, history, plan, recover,
};
use linkstone_testkit::{
    FaultyPlatform, SimulatedCrash, Snapshot, assert_nothing_lost, assert_same, catch_crash, ops,
};

/// A request built for a given fixture.
type MakeRequest = Box<dyn Fn(&Fx) -> Request>;

fn link() -> Request {
    Request::new(RequestKind::Link)
}

fn no_copies() -> ShareSet {
    ShareSet {
        keybinds: false,
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    }
}

fn mv(fx: &Fx, from: &Path, to: &Path) {
    let g = fx.install.guard();
    Native::default()
        .move_exclusive(&g.check(from), &g.check(to))
        .unwrap();
}

fn main_content(fx: &Fx, i: usize) -> Vec<(PathBuf, String)> {
    let s = Snapshot::take(&fx.p(i));
    s.entries
        .iter()
        .map(|(p, e)| (p.clone(), format!("{e:?}")))
        .collect()
}

fn with_main(fx: &Fx, i: usize) -> linkstone_engine::VersionInput {
    let mut input = fx.input.clone();
    input.main = Some(fx.acct(i));
    input
}

// ---------------------------------------------------------------------------------------
// H-1: the main from the install

fn three() -> Fx {
    Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    })
}

#[test]
fn h1_a_stale_main_is_refused_by_every_request_kind() {
    let fx = three();
    let op1 = fx.run(&link()).op;
    let r = fx.run(&Request::new(RequestKind::ChangeMain {
        new_main: fx.acct(1),
    }));
    assert_eq!(r.new_main, Some(fx.acct(1)));
    // The install says the main is now account 2, whatever the caller remembers.
    assert_eq!(
        current_main(&fx.platform, &fx.input).unwrap(),
        Some(fx.acct(1))
    );
    let before = fx.snap();
    let kinds = vec![
        RequestKind::Link,
        RequestKind::Fix,
        RequestKind::Update,
        RequestKind::UnlinkAll,
        RequestKind::TakeOver,
        RequestKind::ChangeMain {
            new_main: fx.acct(2),
        },
        RequestKind::BringBack { from: op1 },
    ];
    for kind in kinds {
        let req = Request::new(kind.clone());
        let p = fx.plan(&req);
        assert!(
            p.blockers.contains(&Blocker::MainChanged {
                main: Some(fx.acct(1)),
                folder: Some("100#2".into())
            }),
            "{kind:?}: {:?}",
            p.blockers
        );
        // Exec refuses it with the distinct error, before touching anything.
        let e = fx.exec_err(&p);
        assert!(
            matches!(&e, EngineError::MainChanged { main: Some(m), .. } if *m == fx.acct(1)),
            "{kind:?}: {e:?}"
        );
    }
    assert_same(&before, &fx.snap());
}

#[test]
fn h1_reviewers_scenario_bring_back_before_a_main_change_is_refused() {
    // X6: link all, change main, stale caller, bring back the first link.
    let fx = three();
    let shared = main_content(&fx, 0);
    let op1 = fx.run(&link()).op;
    fx.run(&Request::new(RequestKind::ChangeMain {
        new_main: fx.acct(1),
    }));
    let before = fx.snap();
    let back = Request::new(RequestKind::BringBack { from: op1 });
    // Stale caller: refused as "main changed".
    let p = fx.plan(&back);
    assert!(!p.can_apply());
    assert!(matches!(fx.exec_err(&p), EngineError::MainChanged { .. }));
    // Caller up to date: still refused, the operation predates the main change.
    let input = with_main(&fx, 1);
    let p = plan(&fx.platform, &input, &back, fx.game.as_ref()).unwrap();
    assert!(
        p.blockers.contains(&Blocker::MainChangedSince),
        "{:?}",
        p.blockers
    );
    assert_same(&before, &fx.snap());
    // Every account still reaches the shared settings, now at account 2.
    assert_eq!(main_content(&fx, 1), shared);
    assert!(fx.linked_to(0, 1) && fx.linked_to(2, 1));
}

#[test]
fn h1_bring_back_after_a_main_change_of_a_later_operation_works() {
    let fx = three();
    fx.run(&link());
    fx.run(&Request::new(RequestKind::ChangeMain {
        new_main: fx.acct(1),
    }));
    let input = with_main(&fx, 1);
    let p = plan(
        &fx.platform,
        &input,
        &Request::new(RequestKind::UnlinkAll),
        fx.game.as_ref(),
    )
    .unwrap();
    let r = exec(
        &fx.platform,
        &input,
        &p,
        fx.game.as_ref(),
        &NullSink,
        &fast(),
    )
    .unwrap();
    assert_eq!(r.done.len(), 2);
    let p = plan(
        &fx.platform,
        &input,
        &Request::new(RequestKind::BringBack { from: r.op }),
        fx.game.as_ref(),
    )
    .unwrap();
    assert!(p.can_apply(), "{:?}", p.blockers);
    let r = exec(
        &fx.platform,
        &input,
        &p,
        fx.game.as_ref(),
        &NullSink,
        &fast(),
    )
    .unwrap();
    assert_eq!(r.done.len(), 2, "{r:?}");
    assert!(fx.linked_to(0, 1) && fx.linked_to(2, 1));
}

#[test]
fn h1_no_journal_means_no_recorded_main() {
    let fx = three();
    assert_eq!(current_main(&fx.platform, &fx.input).unwrap(), None);
    // Any caller main is accepted until an operation records one.
    let input = with_main(&fx, 2);
    let p = plan(&fx.platform, &input, &link(), fx.game.as_ref()).unwrap();
    assert!(p.blockers.is_empty(), "{:?}", p.blockers);
}

// ---------------------------------------------------------------------------------------
// X2 / H-2 / M-1: the disk changes during a run.

/// A game check that runs `action` on its nth call and otherwise says "closed".
struct Hooked {
    n: AtomicUsize,
    at: usize,
    action: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl GameCheck for Hooked {
    fn is_running(&self) -> bool {
        let k = self.n.fetch_add(1, Ordering::SeqCst) + 1;
        if k == self.at
            && let Some(f) = self.action.lock().unwrap().take()
        {
            f();
        }
        false
    }
    fn wait(&self) -> bool {
        false
    }
}

fn x2_fixture() -> Fx {
    Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", b"main binds\n");
        v.add_account("100#2");
        v.add_account_without_settings("100#3");
        v.add_account("100#4");
        names(&["100#1", "100#2", "100#3", "100#4"])
    })
}

#[test]
fn x2_the_disk_changes_mid_run() {
    for kind in 0..5 {
        for at in 1..=14 {
            let fx = x2_fixture();
            let before = fx.snap();
            let before_acc = fx.snap_accounts();
            let main_before = main_content(&fx, 0);
            let accounts = fx.v.accounts_dir();
            let elsewhere = fx.install.elsewhere();
            let g = fx.install.guard().clone();
            let (a1, a2, a3, a4) = (
                accounts.join("100#1"),
                accounts.join("100#2"),
                accounts.join("100#3"),
                accounts.join("100#4"),
            );
            let action: Box<dyn FnOnce() + Send> = match kind {
                // Account 2's folder becomes a link to the main's account folder (EX-09).
                0 => Box::new(move || {
                    let n = Native::default();
                    if matches!(n.inspect(&a2), Ok(Node::Directory { .. })) {
                        n.move_exclusive(&g.check(&a2), &g.check(&elsewhere.join("a2")))
                            .unwrap();
                        linkstone_testkit::tree::junction(&g, &a2, &a1);
                    }
                }),
                // Account 3's absent P appears with data (M-1).
                1 => Box::new(move || {
                    let p = a3.join("SavedVariables");
                    if matches!(Native::default().inspect(&p), Ok(Node::Absent)) {
                        linkstone_testkit::tree::mkdir(&g, &p);
                        linkstone_testkit::tree::write(&g, &p.join("NewAddon.lua"), b"-- new\n");
                    }
                }),
                // Account 4's real P is replaced by a link to the main's P.
                2 => Box::new(move || {
                    let n = Native::default();
                    let p = a4.join("SavedVariables");
                    if matches!(n.inspect(&p), Ok(Node::Directory { .. })) {
                        n.move_exclusive(&g.check(&p), &g.check(&elsewhere.join("a4")))
                            .unwrap();
                        linkstone_testkit::tree::junction(&g, &p, &a1.join("SavedVariables"));
                    }
                }),
                // The main's P is replaced by a link to an outside copy (H-2).
                3 => Box::new(move || {
                    let n = Native::default();
                    let p = a1.join("SavedVariables");
                    if matches!(n.inspect(&p), Ok(Node::Directory { .. })) {
                        let out = elsewhere.join("main-sv");
                        n.move_exclusive(&g.check(&p), &g.check(&out)).unwrap();
                        linkstone_testkit::tree::junction(&g, &p, &out);
                    }
                }),
                // The main's P is replaced by a different real folder (H-2).
                _ => Box::new(move || {
                    let n = Native::default();
                    let p = a1.join("SavedVariables");
                    if matches!(n.inspect(&p), Ok(Node::Directory { .. })) {
                        n.move_exclusive(&g.check(&p), &g.check(&elsewhere.join("main-sv2")))
                            .unwrap();
                        linkstone_testkit::tree::mkdir(&g, &p);
                        linkstone_testkit::tree::write(&g, &p.join("Other.lua"), b"other\n");
                    }
                }),
            };
            let hooked = Hooked {
                n: AtomicUsize::new(0),
                at,
                action: Mutex::new(Some(action)),
            };
            let p = fx.plan(&link());
            let what = format!("kind {kind} at {at}");
            let r = match exec(&fx.platform, &fx.input, &p, &hooked, &NullSink, &fast()) {
                Ok(r) => r,
                // The change landed before exec re-checked the plan: refused, as it must.
                Err(EngineError::StalePlan { .. }) => {
                    assert_nothing_lost(&before, &fx.snap());
                    assert!(matches!(
                        Native::default().inspect(&fx.v.linkstone_dir()),
                        Ok(Node::Absent)
                    ));
                    continue;
                }
                Err(e) => panic!("{what}: {e}"),
            };
            let rec = fx.recover();
            assert_nothing_lost(&before, &fx.snap());
            if kind < 3 {
                assert_eq!(main_content(&fx, 0), main_before, "{what}");
            }
            if kind != 0 {
                // M-1 / H-2: never look-only for these.
                assert!(rec.look_only.is_none(), "{what}: {rec:?}");
                assert!(r.needs_attention.is_empty(), "{what}: {r:?}");
            } else if rec.look_only.is_some() {
                // L-6: an account folder swapped for a link mid-run may need a person;
                // then the reason is precise.
                assert!(!rec.attention.is_empty(), "{what}: {rec:?}");
            }
            if kind >= 3 {
                // H-2: nothing was linked to whatever the main's folder became.
                let n = Native::default();
                for i in 1..4 {
                    if let Ok(Node::DirLink(l)) = n.inspect(&fx.p(i)) {
                        let s = l.stored_target.to_string_lossy().into_owned();
                        assert!(!s.contains("main-sv"), "{what}: account {i} linked outside");
                    }
                }
                if r.main_folder_changed {
                    // Accounts after the change were left exactly as they were.
                    for a in &r.not_started {
                        let f = OsStr::new(&a.0);
                        assert_eq!(
                            account_part(&fx.snap_accounts(), f),
                            account_part(&before_acc, f),
                            "{what}: {a:?} touched after the main changed"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn h2_the_main_replaced_between_accounts_stops_the_run() {
    let fx = x2_fixture();
    let before_acc = fx.snap_accounts();
    let p = fx.plan(&link().with_share(no_copies()));
    let a1 = fx.p(0);
    let out = fx.install.elsewhere().join("main-sv");
    let g = fx.install.guard().clone();
    // Checks: start(1), account 2 before(2), its link(3), after(4), account 3 before(5).
    let hooked = Hooked {
        n: AtomicUsize::new(0),
        at: 4,
        action: Mutex::new(Some(Box::new(move || {
            let n = Native::default();
            n.move_exclusive(&g.check(&a1), &g.check(&out)).unwrap();
            linkstone_testkit::tree::junction(&g, &a1, &out);
        }))),
    };
    let r = exec(&fx.platform, &fx.input, &p, &hooked, &NullSink, &fast()).unwrap();
    assert!(r.main_folder_changed, "{r:?}");
    assert_eq!(r.done.len(), 1, "{r:?}");
    assert_eq!(r.failed.len(), 1);
    assert_eq!(r.failed[0].code, ErrorCode::MovedByAnotherTool);
    assert!(r.failed[0].rolled_back);
    assert_eq!(r.not_started.len(), 1);
    for a in r
        .failed
        .iter()
        .map(|f| &f.account)
        .chain(r.not_started.iter())
    {
        let f = OsStr::new(&a.0);
        assert_eq!(
            account_part(&fx.snap_accounts(), f),
            account_part(&before_acc, f)
        );
    }
    assert!(fx.recover().look_only.is_none());
}

#[test]
fn m1_a_folder_appearing_where_the_link_goes_is_put_back_cleanly() {
    // The absent P of account 2 appears for real after its link was made at T.
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account_without_settings("100#2");
        names(&["100#1", "100#2"])
    });
    let p = fx.plan(&link().with_share(no_copies()));
    let p2 = fx.p(1);
    let g = fx.install.guard().clone();
    // Checks: start(1), before account(2), right before the link goes in (3).
    let hooked = Hooked {
        n: AtomicUsize::new(0),
        at: 3,
        action: Mutex::new(Some(Box::new(move || {
            linkstone_testkit::tree::mkdir(&g, &p2);
            linkstone_testkit::tree::write(&g, &p2.join("Game.lua"), b"made by the game\n");
        }))),
    };
    let before = fx.snap();
    let r = exec(&fx.platform, &fx.input, &p, &hooked, &NullSink, &fast()).unwrap();
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert!(r.failed[0].rolled_back);
    assert!(r.needs_attention.is_empty());
    assert_eq!(fx.journal_unfinished(), 0);
    assert!(fx.is_real(1));
    no_leftovers(&fx.snap_accounts()).unwrap();
    let _ = before;
    let rec = fx.recover();
    assert!(rec.look_only.is_none());
}

#[test]
fn m1_a_folder_appearing_where_the_old_one_must_go_back_is_set_aside() {
    // Account 2's real P was moved into the restore point; before the link goes in, the
    // run fails; meanwhile a new folder appeared at P. Putting back sets the newcomer
    // aside in the restore point instead of failing for good.
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let p = fx.plan(&link().with_share(no_copies()));
    let before = fx.snap();
    fx.faulty.reset();
    fx.faulty
        .inject_named(ops::MOVE_EXCLUSIVE, 1, linkstone_testkit::Fault::CrashAfter);
    assert!(catch_crash(|| fx.exec(&p)).is_err());
    fx.faulty.reset();
    linkstone_testkit::tree::mkdir(fx.install.guard(), &fx.p(1));
    linkstone_testkit::tree::write(fx.install.guard(), &fx.p(1).join("New.lua"), b"new\n");
    let rec = fx.recover();
    assert!(rec.look_only.is_none(), "{rec:?}");
    assert_eq!(rec.put_back, vec![fx.acct(1)]);
    // Account 2 has its own settings back; the newcomer is kept in the restore point.
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(1))
            .keys()
            .filter(|p| p.to_string_lossy().contains("WeakAuras"))
            .count(),
        1
    );
    assert_nothing_lost(&before, &fx.snap());
    let all = fx.snap();
    assert!(
        all.entries
            .keys()
            .any(|p| p.to_string_lossy().contains("appeared during the change"))
    );
}

// ---------------------------------------------------------------------------------------
// M-2: torn platform calls

/// Wraps the fault-injecting platform: the chosen call of `op` does part of its effect
/// (an empty folder for a link, half the bytes for a write or a journal append) and then
/// the process "dies".
struct Torn {
    inner: Arc<FaultyPlatform>,
    rule: Mutex<Option<(&'static str, usize)>>,
    seen: Mutex<HashMap<&'static str, usize>>,
}

impl Torn {
    fn new(inner: Arc<FaultyPlatform>) -> Arc<Self> {
        Arc::new(Self {
            inner,
            rule: Mutex::new(None),
            seen: Mutex::new(HashMap::new()),
        })
    }
    fn hit(&self, op: &'static str) -> bool {
        let mut seen = self.seen.lock().unwrap();
        let n = seen.entry(op).or_insert(0);
        *n += 1;
        *self.rule.lock().unwrap() == Some((op, *n))
    }
    fn die(op: &'static str, path: &Path) -> ! {
        std::panic::panic_any(SimulatedCrash {
            call: 0,
            op,
            path: Some(path.to_path_buf()),
            after: false,
        })
    }
    fn count(&self, op: &'static str) -> usize {
        self.seen.lock().unwrap().get(op).copied().unwrap_or(0)
    }
}

impl Fs for Torn {
    fn move_exclusive(&self, a: &Path, b: &Path) -> Result<(), PlatformError> {
        self.inner.move_exclusive(a, b)
    }
    fn replace_file(&self, a: &Path, b: &Path) -> Result<(), PlatformError> {
        self.inner.replace_file(a, b)
    }
    fn write_new_file(&self, p: &Path, b: &[u8]) -> Result<FileIdentity, PlatformError> {
        if self.hit(ops::WRITE_NEW_FILE) {
            let _ = self.inner.write_new_file(p, &b[..b.len() / 2]);
            Self::die(ops::WRITE_NEW_FILE, p);
        }
        self.inner.write_new_file(p, b)
    }
    fn append_sync(&self, p: &Path, b: &[u8]) -> Result<(), PlatformError> {
        if self.hit(ops::APPEND_SYNC) {
            let _ = self.inner.append_sync(p, &b[..b.len() / 2]);
            Self::die(ops::APPEND_SYNC, p);
        }
        self.inner.append_sync(p, b)
    }
    fn create_dir(&self, p: &Path) -> Result<FileIdentity, PlatformError> {
        self.inner.create_dir(p)
    }
    fn read_file(&self, p: &Path) -> Result<Vec<u8>, PlatformError> {
        self.inner.read_file(p)
    }
    fn read_dir(&self, p: &Path) -> Result<Vec<DirEntry>, PlatformError> {
        self.inner.read_dir(p)
    }
    fn file_info(&self, p: &Path) -> Result<FileInfo, PlatformError> {
        self.inner.file_info(p)
    }
    fn sync_dir(&self, p: &Path) -> Result<(), PlatformError> {
        self.inner.sync_dir(p)
    }
    fn clear_read_only(&self, p: &Path, e: FileIdentity) -> Result<bool, PlatformError> {
        self.inner.clear_read_only(p, e)
    }
    fn remove_own_file(&self, p: &Path, e: FileIdentity) -> Result<(), PlatformError> {
        self.inner.remove_own_file(p, e)
    }
    fn remove_own_empty_dir(&self, p: &Path, e: FileIdentity) -> Result<(), PlatformError> {
        self.inner.remove_own_empty_dir(p, e)
    }
    fn try_lock(&self, p: &Path) -> Result<FileLock, PlatformError> {
        self.inner.try_lock(p)
    }
    fn lock_held(&self, p: &Path) -> Result<bool, PlatformError> {
        self.inner.lock_held(p)
    }
    fn read_own_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.inner.read_own_file(path)
    }
    fn restore_read_only(
        &self,
        path: &Path,
        expected: FileIdentity,
        before: &linkstone_core::platform::Attributes,
    ) -> Result<(), PlatformError> {
        self.inner.restore_read_only(path, expected, before)
    }
    fn is_system_litter(&self, name: &std::ffi::OsStr) -> bool {
        self.inner.is_system_litter(name)
    }
    /// Through this wrapper's own reads, as before (said, not defaulted).
    fn hash_file(&self, p: &Path) -> Result<linkstone_core::platform::FileDigest, PlatformError> {
        linkstone_core::platform::fallback::hash_file(self, p)
    }
    /// Through this wrapper's own `write_new_file`, so its torn-write crash covers copies.
    fn copy_file_fresh(
        &self,
        from: &Path,
        to: &Path,
    ) -> Result<linkstone_core::platform::CopiedFile, PlatformError> {
        linkstone_core::platform::fallback::copy_file_fresh(self, from, to)
    }
}

impl LinkOps for Torn {
    fn create_dir_link(&self, temp: &Path, target: &Path) -> Result<CreatedLink, PlatformError> {
        if self.hit(ops::CREATE_DIR_LINK) {
            let _ = self.inner.create_dir(temp);
            Self::die(ops::CREATE_DIR_LINK, temp);
        }
        self.inner.create_dir_link(temp, target)
    }
    fn inspect(&self, p: &Path) -> Result<Node, PlatformError> {
        self.inner.inspect(p)
    }
    fn remove_dir_link(&self, l: &Path, e: &OsStr) -> Result<RemovedLink, PlatformError> {
        self.inner.remove_dir_link(l, e)
    }
    fn recreate_dir_link(
        &self,
        temp: &Path,
        kind: LinkKind,
        stored: &OsStr,
        print: Option<&OsStr>,
    ) -> Result<RecreatedLink, PlatformError> {
        if self.hit(ops::RECREATE_DIR_LINK) {
            let _ = self.inner.create_dir(temp);
            Self::die(ops::RECREATE_DIR_LINK, temp);
        }
        self.inner.recreate_dir_link(temp, kind, stored, print)
    }
}

/// Every torn call of the four non-atomic platform calls, for one scenario.
fn torn_suite(name: &str, build: &dyn Fn() -> (Fx, Request)) {
    // A clean run, to count the calls and record the end state.
    let (fx, req) = build();
    let torn = Torn::new(fx.faulty.clone());
    let mut platform = fx.platform.clone();
    platform.fs = torn.clone();
    platform.links = torn.clone();
    let p = plan(&platform, &fx.input, &req, fx.game.as_ref()).unwrap();
    *torn.seen.lock().unwrap() = HashMap::new();
    exec(
        &platform,
        &fx.input,
        &p,
        fx.game.as_ref(),
        &NullSink,
        &fast(),
    )
    .unwrap();
    let clean_after = fx.snap_accounts();
    let counts: Vec<(&'static str, usize)> = [
        ops::CREATE_DIR_LINK,
        ops::RECREATE_DIR_LINK,
        ops::WRITE_NEW_FILE,
        ops::APPEND_SYNC,
    ]
    .into_iter()
    .map(|op| (op, torn.count(op)))
    .collect();
    let mut tried = 0;
    for (op, n) in counts {
        for k in 1..=n {
            let what = format!("{name}: torn {op} #{k}/{n}");
            let (fx, req) = build();
            let before_all = fx.snap();
            let before = fx.snap_accounts();
            let torn = Torn::new(fx.faulty.clone());
            let mut platform = fx.platform.clone();
            platform.fs = torn.clone();
            platform.links = torn.clone();
            let p = plan(&platform, &fx.input, &req, fx.game.as_ref()).unwrap();
            *torn.seen.lock().unwrap() = HashMap::new();
            *torn.rule.lock().unwrap() = Some((op, k));
            let out = catch_crash(|| {
                exec(
                    &platform,
                    &fx.input,
                    &p,
                    fx.game.as_ref(),
                    &NullSink,
                    &fast(),
                )
            });
            assert!(out.is_err(), "{what}: did not tear");
            let rec = fx.recover();
            assert!(rec.look_only.is_none(), "{what}: look-only {rec:?}");
            check(
                &fx,
                &Expect {
                    before_all: &before_all,
                    before: &before,
                    clean_after: &clean_after,
                    accounts: fx.input.accounts.iter().map(|a| a.folder.clone()).collect(),
                    all_or_nothing: false,
                    main_settings: Some(main_rel(&fx)),
                },
                &what,
            );
            let again = fx.recover();
            assert!(
                again.ops.is_empty() && again.swept == 0,
                "{what}: {again:?}"
            );
            tried += 1;
        }
    }
    assert!(tried > 0);
    eprintln!("torn calls for {name}: {tried}");
}

#[test]
fn m2_torn_calls_during_link() {
    torn_suite("link", &|| {
        let fx = Fx::new(|v| {
            let m = v.add_account("100#1");
            m.write("bindings-cache.wtf", b"main binds, long enough to tear\n");
            v.add_account("100#2");
            v.add_account_without_settings("100#3");
            v.broken_link_account("100#4");
            names(&["100#1", "100#2", "100#3", "100#4"])
        });
        let req = link().with_share(ShareSet {
            macros: false,
            hud_layout: false,
            ..ShareSet::default()
        });
        (fx, req)
    });
}

#[test]
fn m2_torn_calls_during_unlink_and_bring_back_of_a_broken_link() {
    torn_suite("unlink all", &|| {
        let fx = Fx::new(|v| {
            let m = v.add_account("100#1");
            v.shared_account("100#2", &m);
            names(&["100#1", "100#2"])
        });
        (fx, Request::new(RequestKind::UnlinkAll))
    });
    torn_suite("bring back a broken link", &|| {
        let fx = Fx::new(|v| {
            v.add_account("100#1");
            v.broken_link_account("100#2");
            names(&["100#1", "100#2"])
        });
        let r = fx.run(&Request::new(RequestKind::TakeOver).with_share(no_copies()));
        fx.faulty.reset();
        (fx, Request::new(RequestKind::BringBack { from: r.op }))
    });
}

#[test]
fn x8_x9_the_reviewers_torn_shapes_recover() {
    // X8: an empty real folder at T after a crash at link creation.
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account_without_settings("100#2");
        names(&["100#1", "100#2"])
    });
    let before = fx.snap();
    let p = fx.plan(&link().with_share(no_copies()));
    fx.faulty.reset();
    fx.faulty
        .inject_named(ops::CREATE_DIR_LINK, 1, linkstone_testkit::Fault::Crash);
    assert!(catch_crash(|| fx.exec(&p)).is_err());
    fx.faulty.reset();
    let op = unfinished_op(&fx);
    let t =
        fx.v.accounts_dir()
            .join("100#2")
            .join(format!("SavedVariables.linkstone-{op}"));
    linkstone_testkit::tree::mkdir(fx.install.guard(), &t);
    let r = fx.recover();
    assert!(r.look_only.is_none(), "{r:?}");
    assert_eq!(r.put_back, vec![fx.acct(1)]);
    no_leftovers(&fx.snap_accounts()).unwrap();
    assert!(fx.plan(&link()).blockers.is_empty());
    assert_nothing_lost(&before, &fx.snap());

    // X9: a partly written temp copy after a crash in the write.
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", b"main binds, a long enough line\n");
        v.add_empty_account("100#2");
        names(&["100#1", "100#2"])
    });
    let before = fx.snap();
    let p = fx.plan(&link().with_share(ShareSet {
        addon_settings: false,
        keybinds: true,
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    }));
    fx.faulty.reset();
    // The copy into the temp file is the first streamed copy.
    fx.faulty
        .inject_named(ops::COPY_FILE_FRESH, 1, linkstone_testkit::Fault::Crash);
    assert!(catch_crash(|| fx.exec(&p)).is_err());
    fx.faulty.reset();
    let op = unfinished_op(&fx);
    let t =
        fx.v.accounts_dir()
            .join("100#2")
            .join(format!("bindings-cache.wtf.linkstone-{op}.tmp"));
    linkstone_testkit::tree::write(fx.install.guard(), &t, b"main bi");
    let r = fx.recover();
    assert!(r.look_only.is_none(), "{r:?}");
    no_leftovers(&fx.snap_accounts()).unwrap();
    assert_nothing_lost(&before, &fx.snap());
    // The partial file is kept in the restore point, never deleted.
    assert!(
        fx.snap()
            .entries
            .keys()
            .any(|p| p.to_string_lossy().contains("unfinished copy"))
    );
}

fn unfinished_op(fx: &Fx) -> String {
    let c = linkstone_core::journal::read(
        &Native::default(),
        &fx.v.linkstone_dir().join("journal.jsonl"),
    )
    .unwrap();
    c.unfinished_ops()[0].to_string()
}

// ---------------------------------------------------------------------------------------
// M-3: planning never takes the lock

#[test]
fn m3_planning_reports_another_window_without_taking_the_lock() {
    let fx = three();
    fx.run(&link());
    let n: Arc<dyn Fs> = Arc::new(Native::default());
    let held = Journal::open(
        n.clone(),
        Arc::new(linkstone_testkit::FakeClock::default()),
        &fx.v.linkstone_dir(),
    )
    .unwrap();
    // A second writer is refused on the real platform.
    let second = Journal::open(
        n,
        Arc::new(linkstone_testkit::FakeClock::default()),
        &fx.v.linkstone_dir(),
    );
    assert!(matches!(
        second,
        Err(linkstone_core::CoreError::OtherWindow)
    ));
    fx.faulty.reset();
    let p = fx.plan(&link());
    assert!(p.blockers.contains(&Blocker::OtherWindow));
    // Planning asked without taking it.
    assert!(!fx.faulty.log().iter().any(|c| c.op == ops::TRY_LOCK));
    // The holder still writes while plans are made.
    held.0
        .append(
            OpId::new(),
            None,
            "probe",
            linkstone_core::journal::Phase::Done,
            serde_json::json!({}),
        )
        .unwrap();
}

#[test]
fn x7_two_engines_without_the_lock_lose_nothing() {
    for round in 0..4 {
        let fx = Fx::new(|v| {
            let m = v.add_account("100#1");
            m.write("bindings-cache.wtf", b"main binds\n");
            v.add_account("100#2");
            v.add_account_without_settings("100#3");
            names(&["100#1", "100#2", "100#3"])
        });
        if round % 2 == 1 {
            fx.run(&link());
        }
        let before = fx.snap();
        let main_before = main_content(&fx, 0);
        let mut platform = fx.platform.clone();
        platform.fs = Arc::new(NoLock(Native::default()));
        let req = if round % 2 == 0 {
            link()
        } else {
            Request::new(RequestKind::UnlinkAll)
        };
        let p = plan(&platform, &fx.input, &req, fx.game.as_ref()).unwrap();
        std::thread::scope(|s| {
            for _ in 0..2 {
                let platform = platform.clone();
                let p = p.clone();
                let input = fx.input.clone();
                s.spawn(move || {
                    let _ = exec(
                        &platform,
                        &input,
                        &p,
                        &linkstone_engine::NotRunning,
                        &NullSink,
                        &fast(),
                    );
                });
            }
        });
        let _ = recover(
            &fx.platform,
            &fx.input,
            &linkstone_engine::NotRunning,
            &NullSink,
        );
        assert_nothing_lost(&before, &fx.snap());
        assert_eq!(main_content(&fx, 0), main_before);
    }
}

struct NoLock(Native);
impl Fs for NoLock {
    fn move_exclusive(&self, a: &Path, b: &Path) -> Result<(), PlatformError> {
        self.0.move_exclusive(a, b)
    }
    fn replace_file(&self, a: &Path, b: &Path) -> Result<(), PlatformError> {
        self.0.replace_file(a, b)
    }
    fn write_new_file(&self, p: &Path, b: &[u8]) -> Result<FileIdentity, PlatformError> {
        self.0.write_new_file(p, b)
    }
    fn append_sync(&self, p: &Path, b: &[u8]) -> Result<(), PlatformError> {
        self.0.append_sync(p, b)
    }
    fn create_dir(&self, p: &Path) -> Result<FileIdentity, PlatformError> {
        self.0.create_dir(p)
    }
    fn read_file(&self, p: &Path) -> Result<Vec<u8>, PlatformError> {
        self.0.read_file(p)
    }
    fn read_dir(&self, p: &Path) -> Result<Vec<DirEntry>, PlatformError> {
        self.0.read_dir(p)
    }
    fn file_info(&self, p: &Path) -> Result<FileInfo, PlatformError> {
        self.0.file_info(p)
    }
    fn sync_dir(&self, p: &Path) -> Result<(), PlatformError> {
        self.0.sync_dir(p)
    }
    fn clear_read_only(&self, p: &Path, e: FileIdentity) -> Result<bool, PlatformError> {
        self.0.clear_read_only(p, e)
    }
    fn remove_own_file(&self, p: &Path, e: FileIdentity) -> Result<(), PlatformError> {
        self.0.remove_own_file(p, e)
    }
    fn remove_own_empty_dir(&self, p: &Path, e: FileIdentity) -> Result<(), PlatformError> {
        self.0.remove_own_empty_dir(p, e)
    }
    fn try_lock(&self, _p: &Path) -> Result<FileLock, PlatformError> {
        Ok(FileLock::detached())
    }
    fn lock_held(&self, _p: &Path) -> Result<bool, PlatformError> {
        Ok(false)
    }
    fn read_own_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.0.read_own_file(path)
    }
    fn restore_read_only(
        &self,
        path: &Path,
        expected: FileIdentity,
        before: &linkstone_core::platform::Attributes,
    ) -> Result<(), PlatformError> {
        self.0.restore_read_only(path, expected, before)
    }
    fn is_system_litter(&self, name: &std::ffi::OsStr) -> bool {
        self.0.is_system_litter(name)
    }
    fn hash_file(&self, p: &Path) -> Result<linkstone_core::platform::FileDigest, PlatformError> {
        self.0.hash_file(p)
    }
    fn copy_file_fresh(
        &self,
        from: &Path,
        to: &Path,
    ) -> Result<linkstone_core::platform::CopiedFile, PlatformError> {
        self.0.copy_file_fresh(from, to)
    }
}

// ---------------------------------------------------------------------------------------
// M-4: Fix for setups made before any journal

#[test]
fn m4_fix_sees_an_old_script_setup_reset_by_a_game_update() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.old_tool_shared_account("100#2", &m, "20240101");
        v.shared_account("100#3", &m);
        v.add_account("100#4");
        names(&["100#1", "100#2", "100#3", "100#4"])
    });
    // A game update removes 2's and 3's links (empty folders); 4 never was linked.
    let n = Native::default();
    for i in [1, 2] {
        let p = fx.p(i);
        let Node::DirLink(l) = n.inspect(&p).unwrap() else {
            panic!()
        };
        n.remove_dir_link(&p, &l.stored_target).unwrap();
        linkstone_testkit::tree::mkdir(fx.install.guard(), &p);
    }
    // No journal. Unnamed: only the old-script pattern (backup folder beside) is fixed.
    let p = fx.plan(&Request::new(RequestKind::Fix));
    assert!(
        p.accounts[1].notes.contains(&Note::ResetByGameUpdate),
        "{:?}",
        p.accounts[1]
    );
    assert_eq!(p.accounts[1].change, Change::Link);
    assert_eq!(p.accounts[2].change, Change::Nothing);
    assert_eq!(p.accounts[3].change, Change::Nothing);
    // Named by the caller: the empty folder is fixed too; a folder with real addon
    // settings is not (Link handles that).
    let named = Request::new(RequestKind::Fix).with_accounts([fx.acct(1), fx.acct(2), fx.acct(3)]);
    let p = fx.plan(&named);
    assert_eq!(p.accounts[2].change, Change::Link);
    assert!(p.accounts[2].notes.contains(&Note::ResetByGameUpdate));
    assert_eq!(p.accounts[3].change, Change::Nothing);
    let before = fx.snap();
    let r = fx.exec(&p);
    assert_eq!(r.done.len(), 2, "{r:?}");
    assert!(fx.linked_to(1, 0) && fx.linked_to(2, 0));
    assert_nothing_lost(&before, &fx.snap());
}

#[test]
fn m4_only_the_games_own_files_count_as_reset() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        let a = v.add_account_without_settings("100#2");
        linkstone_testkit::tree::mkdir(v.guard(), &a.settings());
        a.write_setting("Blizzard_Console.lua", b"-- game\n");
        names(&["100#1", "100#2"])
    });
    let p = fx.plan(&Request::new(RequestKind::Fix).with_accounts([fx.acct(1)]));
    assert_eq!(p.accounts[1].change, Change::Link, "{:?}", p.accounts[1]);
    fx.v.account("100#2")
        .write_setting("WeakAuras.lua", b"-- real addon data\n");
    let p = fx.plan(&Request::new(RequestKind::Fix).with_accounts([fx.acct(1)]));
    assert_eq!(p.accounts[1].change, Change::Nothing);
}

// ---------------------------------------------------------------------------------------
// L-2, L-3, L-5, L-7, departures 4, 7, 10, 13 and the new core calls

#[test]
fn l2_the_sweep_leaves_a_known_link_that_points_elsewhere() {
    let fx = three();
    let r = fx.run(&link().with_share(no_copies()));
    // A link at a name of that (known) operation whose record says nothing pointed there.
    let park =
        fx.v.accounts_dir()
            .join("100#2")
            .join(linkstone_core::model::temp_names::for_folder(
                OsStr::new("SavedVariables-old"),
                r.op,
            ));
    let out = fx.install.elsewhere().join("x");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &out);
    linkstone_testkit::tree::junction(fx.install.guard(), &park, &out);
    // Known op, no record for that name: removed (as before). Now make it a recorded one:
    // a unit that parked 100#3's old link records its target; point that name elsewhere.
    let rep = fx.recover();
    assert_eq!(rep.swept, 1);
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.broken_link_account("100#2");
        names(&["100#1", "100#2"])
    });
    let p = fx.plan(&link().with_share(no_copies()));
    fx.faulty.reset();
    // Crash right after the old link is parked: the op is unfinished, then recovered.
    fx.faulty
        .inject_named(ops::MOVE_EXCLUSIVE, 1, linkstone_testkit::Fault::CrashAfter);
    assert!(catch_crash(|| fx.exec(&p)).is_err());
    fx.faulty.reset();
    // Recovery puts the parked link back. Then a foreign link appears at the park name.
    fx.recover();
    let op = {
        let c = linkstone_core::journal::read(
            &Native::default(),
            &fx.v.linkstone_dir().join("journal.jsonl"),
        )
        .unwrap();
        c.records
            .iter()
            .find(|r| r.step == "begin")
            .map(|r| r.op)
            .unwrap()
    };
    let park =
        fx.v.accounts_dir()
            .join("100#2")
            .join(linkstone_core::model::temp_names::for_folder(
                OsStr::new("SavedVariables-old"),
                op,
            ));
    let out = fx.install.elsewhere().join("foreign");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &out);
    linkstone_testkit::tree::junction(fx.install.guard(), &park, &out);
    let rep = fx.recover();
    assert_eq!(rep.swept, 0, "{rep:?}");
    assert!(rep.notes.iter().any(|n| n.contains("left alone")));
    assert!(matches!(
        Native::default().inspect(&park),
        Ok(Node::DirLink(_))
    ));
}

#[test]
fn l3_a_stale_plan_on_a_new_install_creates_nothing() {
    let fx = three();
    let p = fx.plan(&link());
    fx.v.account("100#2").write_setting("New.lua", b"new\n");
    assert!(matches!(fx.exec_err(&p), EngineError::StalePlan { .. }));
    assert!(matches!(
        Native::default().inspect(&fx.v.linkstone_dir()),
        Ok(Node::Absent)
    ));
}

#[test]
fn l5_a_case_sensitive_account_folder_is_left_alone() {
    let fx = three();
    let dir = fx.v.accounts_dir().join("100#2");
    // Windows can switch the real flag on where this PC allows it; elsewhere a volume
    // probe says the folder is case-sensitive.
    #[cfg(windows)]
    let real = linkstone_testkit::raw::set_case_sensitive(&dir).is_ok();
    #[cfg(not(windows))]
    let real = {
        let _ = &dir;
        false
    };
    if !real {
        eprintln!("per-folder case sensitivity is not available here; checked with a fake");
        // Fall back to a volume probe that says so for that folder.
        struct CaseVol(PathBuf);
        impl linkstone_core::platform::VolumeProbe for CaseVol {
            fn volume(
                &self,
                p: &Path,
            ) -> Result<linkstone_core::platform::VolumeInfo, PlatformError> {
                Native::default().volume(p)
            }
            fn free_space(&self, p: &Path) -> Result<u64, PlatformError> {
                Native::default().free_space(p)
            }
            fn cloud_sync(&self, _p: &Path) -> Option<linkstone_core::platform::CloudProvider> {
                None
            }
            fn case_sensitive_dir(&self, p: &Path) -> Result<bool, PlatformError> {
                Ok(p == self.0)
            }
        }
        let mut fx2 = three();
        let d2 = fx2.v.accounts_dir().join("100#2");
        fx2.platform.volumes = Arc::new(CaseVol(d2));
        let p = fx2.plan(&link());
        if cfg!(target_os = "linux") {
            // Linux file systems are case-sensitive throughout: the folder setting is not
            // asked there; names that differ only in case decide instead (plan.rs, L-5,
            // `case_names`), and this account has none, so it is linked like any other.
            assert!(!p.accounts[1].notes.contains(&Note::CaseSensitiveFolder));
            assert!(!matches!(p.accounts[1].change, Change::NotIncluded { .. }));
            return;
        }
        assert!(matches!(p.accounts[1].change, Change::NotIncluded { .. }));
        assert!(p.accounts[1].notes.contains(&Note::CaseSensitiveFolder));
        return;
    }
    let p = fx.plan(&link());
    assert!(matches!(p.accounts[1].change, Change::NotIncluded { .. }));
    assert!(p.accounts[1].notes.contains(&Note::CaseSensitiveFolder));
}

#[test]
fn l7_and_departure_13_history_counts_hidden_points_and_names_adoptions() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.shared_account("100#2", &m);
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    let p = fx.plan(&link().with_share(no_copies()));
    fx.faulty.reset();
    // Account 3's link creation fails: its restore point is left, its unit put back.
    fx.faulty.inject_named(
        ops::CREATE_DIR_LINK,
        1,
        linkstone_testkit::Fault::disk_full(),
    );
    let r = fx.exec(&p);
    fx.faulty.reset();
    assert_eq!(r.failed.len(), 1, "{r:?}");
    let h = history(&fx.platform, &fx.input).unwrap();
    let e = &h.entries[0];
    assert_eq!(e.adopted, vec![fx.acct(1)]);
    assert!(e.restore_point_bytes > 0, "{e:?}");
    assert!(h.stored_bytes >= e.restore_point_bytes);
}

#[test]
fn departure_7_a_folder_other_accounts_use_says_so() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        let c = v.add_account("100#3");
        v.shared_account("100#2", &c);
        v.shared_account("100#4", &c);
        names(&["100#1", "100#2", "100#3", "100#4"])
    });
    let p = fx.plan(&link());
    assert!(
        p.accounts[2]
            .notes
            .contains(&Note::UsedByOthers { count: 2 }),
        "{:?}",
        p.accounts[2]
    );
}

/// Windows only: a deny-delete security descriptor, and a file held open blocking a
/// rename, exist only there. Unix counterpart: `unix.rs`,
/// `a_folder_without_write_permission_is_no_permission`.
#[cfg(windows)]
#[test]
fn departure_10_no_permission_is_told_apart_from_in_use() {
    let fx = three();
    let p2 = fx.p(1);
    let acct = fx.v.accounts_dir().join("100#2");
    // Deny delete on P and delete-child on its account folder, for everyone.
    linkstone_testkit::raw::set_dacl_sddl(&p2, "D:P(D;;SD;;;WD)(A;OICI;FA;;;WD)").unwrap();
    // 0x40 is FILE_DELETE_CHILD (SDDL's "DC" is a directory-service right).
    linkstone_testkit::raw::set_dacl_sddl(&acct, "D:P(D;;0x40;;;WD)(A;OICI;FA;;;WD)").unwrap();
    let r = fx.run(&link().with_share(no_copies()));
    linkstone_testkit::raw::set_dacl_sddl(&acct, "D:P(A;OICI;FA;;;WD)").unwrap();
    linkstone_testkit::raw::set_dacl_sddl(&p2, "D:P(A;OICI;FA;;;WD)").unwrap();
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert_eq!(r.failed[0].cause, Some(InUseCause::NoPermission), "{r:?}");
    assert_eq!(r.failed[0].code, ErrorCode::AccessDenied);
    assert!(r.failed[0].rolled_back);

    // A file held open inside: "in use", with the program when Restart Manager names it.
    let fx = three();
    let f = std::fs::File::open(fx.p(1).join("WeakAuras.lua")).unwrap();
    let r = fx.run(&link().with_share(no_copies()));
    drop(f);
    assert_eq!(r.failed.len(), 1);
    assert_eq!(r.failed[0].code, ErrorCode::FileInUse, "{r:?}");
    assert!(
        matches!(
            r.failed[0].cause,
            Some(InUseCause::ProgramsHaveFilesOpen { .. } | InUseCause::HeldUnnamed)
        ),
        "{r:?}"
    );
}

#[test]
fn departure_4_a_copied_file_in_neither_place_says_which_and_that_nothing_was_lost() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", b"main binds\n");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let p = fx.plan(&link().with_share(ShareSet {
        addon_settings: false,
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    }));
    fx.faulty.reset();
    // Crash right after the old keybinds file moved into the restore point.
    fx.faulty
        .inject_named(ops::MOVE_EXCLUSIVE, 1, linkstone_testkit::Fault::CrashAfter);
    assert!(catch_crash(|| fx.exec(&p)).is_err());
    fx.faulty.reset();
    // The user moves the backup copy away: it is now in neither place.
    let rp = fx.v.linkstone_dir().join("restore-points");
    let point = std::fs::read_dir(&rp)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let slot = point
        .join("files")
        .join("WTF")
        .join("Account")
        .join("100#2")
        .join("bindings-cache.wtf");
    mv(&fx, &slot, &fx.install.elsewhere().join("binds-moved"));
    let rep = fx.recover();
    assert_eq!(rep.look_only, Some(ErrorCode::Unknown));
    let a = &rep.attention[0];
    assert_eq!(
        a.kind,
        AttentionKind::CopiedFile {
            file: "bindings-cache.wtf".into()
        }
    );
    assert!(a.nothing_lost);
    assert!(a.help.contains("bindings-cache.wtf") && a.help.contains("Nothing was lost"));
}

#[test]
fn settings_with_links_inside_are_backed_up_with_their_links_and_come_back() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let out = fx.install.elsewhere().join("SharedAddonData");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &out);
    linkstone_testkit::tree::write(fx.install.guard(), &out.join("big.lua"), b"data\n");
    linkstone_testkit::tree::junction(fx.install.guard(), &fx.p(1).join("Linked"), &out);
    let before_acc = fx.snap_accounts();
    let before = fx.snap();
    let p = fx.plan(&link().with_share(no_copies()));
    assert!(
        p.accounts[1]
            .notes
            .contains(&Note::LinksInsideKept { count: 1 })
    );
    let r = fx.exec(&p);
    assert_eq!(r.done.len(), 1, "{r:?}");
    assert_nothing_lost(&before, &fx.snap());
    // The link was never followed: the outside folder is untouched.
    assert_eq!(
        Native::default().read_file(&out.join("big.lua")).unwrap(),
        b"data\n"
    );
    let r = fx.run(&Request::new(RequestKind::BringBack { from: r.op }));
    assert_eq!(r.done.len(), 1, "{r:?}");
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(1)),
        account_part(&before_acc, fx.folder(1))
    );
}

#[test]
fn a_broken_link_comes_back_exactly_as_it_was() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.broken_link_account("100#2");
        names(&["100#1", "100#2"])
    });
    let before = fx.snap_accounts();
    let r = fx.run(&Request::new(RequestKind::TakeOver).with_share(no_copies()));
    assert!(fx.linked_to(1, 0));
    let p = fx.plan(&Request::new(RequestKind::BringBack { from: r.op }));
    assert!(p.accounts[1].notes.contains(&Note::LinkTargetGone));
    let r = fx.exec(&p);
    assert_eq!(r.done.len(), 1, "{r:?}");
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(1)),
        account_part(&before, fx.folder(1))
    );
    let p = fx.plan(&link());
    assert_eq!(p.accounts[1].found, Some(Kind::Broken));
}

// ---------------------------------------------------------------------------------------
// The reviewer's X1, X3, X5 and section 4 cases

#[test]
fn x1_an_account_folder_linked_to_the_main_under_every_kind() {
    let build = || {
        Fx::new(|v| {
            let m = v.add_account("100#1");
            m.write("bindings-cache.wtf", b"main binds\n");
            v.account_folder_link("100#2", &m);
            v.shared_account("100#3", &m);
            v.add_account("100#4");
            let _ = v.outside_shared_account("100#5");
            names(&["100#1", "100#2", "100#3", "100#4", "100#5"])
        })
    };
    let kinds: Vec<MakeRequest> = vec![
        Box::new(|_| link()),
        Box::new(|fx| link().with_accounts([fx.acct(1)])),
        Box::new(|_| Request::new(RequestKind::Fix)),
        Box::new(|_| Request::new(RequestKind::Update)),
        Box::new(|_| Request::new(RequestKind::UnlinkAll)),
        Box::new(|_| Request::new(RequestKind::TakeOver)),
        Box::new(|fx| {
            Request::new(RequestKind::ChangeMain {
                new_main: fx.acct(1),
            })
        }),
        Box::new(|fx| {
            Request::new(RequestKind::ChangeMain {
                new_main: fx.acct(2),
            })
        }),
    ];
    for (k, mk) in kinds.iter().enumerate() {
        let fx = build();
        let before = fx.snap();
        let main_before = main_content(&fx, 0);
        let req = mk(&fx);
        let p = fx.plan(&req);
        if p.can_apply() {
            let r = fx.exec(&p);
            if let Some(nm) = r.new_main {
                let i = fx.input.accounts.iter().position(|a| a.id == nm).unwrap();
                assert_eq!(main_content(&fx, i), main_before, "kind {k}");
            } else {
                assert_eq!(main_content(&fx, 0), main_before, "kind {k}");
            }
        }
        assert_nothing_lost(&before, &fx.snap());
        assert!(matches!(
            Native::default().inspect(&fx.v.accounts_dir().join("100#2")),
            Ok(Node::DirLink(_))
        ));
    }
}

#[test]
fn x3_restore_points_replaced_by_a_link_mid_run() {
    let fx = x2_fixture();
    fx.run(&link().with_accounts([fx.acct(3)]));
    let before = fx.snap();
    let rp = fx.v.linkstone_dir().join("restore-points");
    let decoy = fx.install.elsewhere().join("decoy");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &decoy);
    let parked = fx.install.elsewhere().join("parked-rp");
    let g = fx.install.guard().clone();
    let hooked = Hooked {
        n: AtomicUsize::new(0),
        at: 2,
        action: Mutex::new(Some(Box::new(move || {
            Native::default()
                .move_exclusive(&g.check(&rp), &g.check(&parked))
                .unwrap();
            linkstone_testkit::tree::junction(&g, &rp, &decoy);
        }))),
    };
    let p = fx.plan(&link().with_accounts([fx.acct(1), fx.acct(2)]));
    let _ = exec(&fx.platform, &fx.input, &p, &hooked, &NullSink, &fast());
    let _ = recover(
        &fx.platform,
        &fx.input,
        &linkstone_engine::NotRunning,
        &NullSink,
    );
    assert_nothing_lost(&before, &fx.snap());
    // Nothing was written into the decoy.
    assert!(
        std::fs::read_dir(fx.install.elsewhere().join("decoy"))
            .unwrap()
            .next()
            .is_none()
    );
}

#[test]
fn x5_main_change_interrupted_then_recovery_with_the_game_running() {
    for fault in [
        linkstone_testkit::Fault::Crash,
        linkstone_testkit::Fault::CrashAfter,
    ] {
        let fx = Fx::new(|v| {
            let m = v.add_account("100#1");
            v.shared_account("100#2", &m);
            v.shared_account("100#3", &m);
            names(&["100#1", "100#2", "100#3"])
        });
        let main_before = main_content(&fx, 0);
        let before = fx.snap();
        let req = Request::new(RequestKind::ChangeMain {
            new_main: fx.acct(1),
        });
        let p = fx.plan(&req);
        fx.faulty.reset();
        // The relocation is the second exclusive move (after the new main's link park).
        fx.faulty
            .inject_named(ops::MOVE_EXCLUSIVE, 2, fault.clone());
        assert!(catch_crash(|| fx.exec(&p)).is_err());
        fx.faulty.reset();
        assert!(fx.plan(&link()).blockers.contains(&Blocker::RecoveryNeeded));
        fx.game.set(true);
        fx.game.patience.store(0, Ordering::SeqCst);
        assert!(matches!(
            recover(&fx.platform, &fx.input, fx.game.as_ref(), &NullSink),
            Err(EngineError::Cancelled)
        ));
        fx.game.set(false);
        let r = fx.recover();
        assert!(r.look_only.is_none());
        assert_nothing_lost(&before, &fx.snap());
        assert!(main_content(&fx, 0) == main_before || main_content(&fx, 1) == main_before);
    }
}

#[test]
fn section_4_notes_newer_characters_folder_target_and_missing_backup_file() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", b"bind A JUMP\nbind B SIT\n");
        m.write("macros-cache.txt", b"main macros\n");
        let a = v.add_account("100#2");
        a.add_character("Realm", "Hero");
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    // CP-03: account 2's keybinds are newer than the main's (and hold some, so there is
    // something to lose).
    std::thread::sleep(std::time::Duration::from_millis(30));
    fx.v.account("100#2").write(
        "bindings-cache.wtf",
        b"bind A JUMP\nbind C FOLLOW\nbind D SIT\n",
    );
    // CP-11-like: account 3's macros file is a folder.
    let m3 = fx.v.account("100#3").path().join("macros-cache.txt");
    mv(&fx, &m3, &fx.install.elsewhere().join("m3"));
    linkstone_testkit::tree::mkdir(fx.install.guard(), &m3);
    let p = fx.plan(&link());
    let a2 = &p.accounts[1].notes;
    assert!(
        a2.contains(&Note::NewerThanMain {
            file: linkstone_engine::CopyFile::Keybinds,
            main_count: Some(2),
            own_count: Some(3),
        }),
        "{a2:?}"
    );
    assert!(a2.contains(&Note::CharactersKeepOwn { count: 1 }));
    assert!(p.accounts[2].notes.contains(&Note::TargetNotAFile {
        file: linkstone_engine::CopyFile::Macros
    }));
    let r = fx.exec(&p);
    // A single file missing from the restore point at bring back.
    let rp = fx.v.linkstone_dir().join("restore-points");
    for e in std::fs::read_dir(&rp).unwrap() {
        let f = e
            .unwrap()
            .path()
            .join("files")
            .join("WTF")
            .join("Account")
            .join("100#2")
            .join("bindings-cache.wtf");
        if f.exists() {
            mv(&fx, &f, &fx.install.elsewhere().join("gone-binds"));
        }
    }
    let p =
        fx.plan(&Request::new(RequestKind::BringBack { from: r.op }).with_accounts([fx.acct(1)]));
    assert!(
        p.accounts[1].notes.contains(&Note::BackupMissing),
        "{:?}",
        p.accounts[1]
    );
}

/// Unix counterpart of departure 10: a folder this user may not write gives "no
/// permission", told apart from "in use" (which open files never cause on Unix).
#[cfg(unix)]
#[test]
fn departure_10_no_permission_on_unix() {
    if linkstone_testkit::portable::is_root() {
        eprintln!("running as root: permissions are not enforced; not run");
        return;
    }
    let fx = three();
    let acct = fx.v.accounts_dir().join("100#2");
    let denied = linkstone_testkit::portable::DeniedWrites::new(fx.install.guard(), &acct);
    let r = fx.run(&link().with_share(no_copies()));
    drop(denied);
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert_eq!(r.failed[0].cause, Some(InUseCause::NoPermission), "{r:?}");
    assert_eq!(r.failed[0].code, ErrorCode::AccessDenied);
    assert!(r.failed[0].rolled_back);
}

/// Peak working set of this test process, in MB.
#[cfg(windows)]
fn peak_mb() -> f64 {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: a zeroed counters struct with its size set, for the current process.
    unsafe {
        let mut c: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb);
        c.PeakWorkingSetSize as f64 / 1_000_000.0
    }
}

/// Peak resident size of this test process, in MB (getrusage: kilobytes on Linux,
/// bytes on macOS).
#[cfg(unix)]
fn peak_mb() -> f64 {
    // SAFETY: a zeroed rusage for the current process.
    let max = unsafe {
        let mut u: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut u);
        u.ru_maxrss as f64
    };
    if cfg!(target_os = "macos") {
        max / 1_000_000.0
    } else {
        max * 1024.0 / 1_000_000.0
    }
}

#[test]
fn l4_large_main_timings() {
    if std::env::var_os("LINKSTONE_EXHAUSTIVE").is_none() {
        eprintln!("skipped: set LINKSTONE_EXHAUSTIVE=1 (and build with --release to measure)");
        return;
    }
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        let chunk = vec![b'x'; 240 * 1024];
        for i in 0..500 {
            let mut data = chunk.clone();
            data[..8].copy_from_slice(&(i as u64).to_le_bytes());
            m.write_setting(format!("Addon{i:03}.lua"), &data);
        }
        let a = v.add_account("100#2");
        for i in 0..500 {
            let mut data = chunk.clone();
            data[..8].copy_from_slice(&((i + 1000) as u64).to_le_bytes());
            a.write_setting(format!("Addon{i:03}.lua"), &data);
        }
        v.shared_account("100#3", &m);
        names(&["100#1", "100#2", "100#3"])
    });
    let base = peak_mb();
    let time = |f: &mut dyn FnMut()| {
        let t = std::time::Instant::now();
        f();
        t.elapsed()
    };
    let mut p = None;
    let plan_link = time(&mut || p = Some(fx.plan(&link())));
    let mut op1 = None;
    let exec_link = time(&mut || {
        let r = fx.exec(p.as_ref().unwrap());
        assert_eq!(r.done.len(), 2);
        op1 = Some(r.op);
    });
    fx.v.account("100#1").write(
        "bindings-cache.wtf",
        b"changed keybinds
",
    );
    let update = time(&mut || {
        let r = fx.run(&Request::new(RequestKind::Update));
        assert_eq!(r.done.len(), 2);
    });
    let bring_back = time(&mut || {
        let r = fx.run(&Request::new(RequestKind::BringBack { from: op1.unwrap() }));
        assert!(!r.done.is_empty(), "{r:?}");
    });
    fx.run(&link());
    let change_main = time(&mut || {
        let r = fx.run(&Request::new(RequestKind::ChangeMain {
            new_main: fx.acct(2),
        }));
        assert_eq!(r.new_main, Some(fx.acct(2)));
    });
    let input = with_main(&fx, 2);
    let unlink = time(&mut || {
        let p = plan(
            &fx.platform,
            &input,
            &Request::new(RequestKind::UnlinkAll),
            fx.game.as_ref(),
        )
        .unwrap();
        let r = exec(
            &fx.platform,
            &input,
            &p,
            fx.game.as_ref(),
            &NullSink,
            &fast(),
        )
        .unwrap();
        assert_eq!(r.done.len(), 2);
    });
    let history_t = time(&mut || {
        history(&fx.platform, &fx.input).unwrap();
    });
    let peak = peak_mb();
    let jlen = std::fs::metadata(fx.v.linkstone_dir().join("journal.jsonl"))
        .unwrap()
        .len();
    eprintln!(
        "L-4 (main 500 files, 120 MB; one account with its own 120 MB; one already linked):
           plan link {plan_link:?}
  exec link, first (re-check and 120 MB moved) {exec_link:?}
           update (plan and exec) {update:?}
  bring back (plan and exec) {bring_back:?}
           change main (plan and exec) {change_main:?}
  unlink all (plan and exec, 2 x 120 MB copied) {unlink:?}
           history {history_t:?}
  journal {jlen} bytes
  peak working set {base:.0} MB before, {peak:.0} MB after"
    );
}
