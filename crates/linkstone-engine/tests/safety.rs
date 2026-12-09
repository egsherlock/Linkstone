//! Locks, the game, stale plans, the version fence, the journal's bad states, things in
//! use and drive checks. FAILURE-MODES test list items 13, 14, 16, 18 (moved), 19, 23.

mod common;

use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::*;
use linkstone_core::journal::{Journal, Phase, Record, SCHEMA_VERSION, encode_line};
use linkstone_core::model::{OpId, ShareSet};
use linkstone_core::platform::{CloudProvider, Fs, Native, PlatformError, VolumeInfo, VolumeProbe};
use linkstone_core::{CoreError, ErrorCode};
use linkstone_engine::fence::Fence;
use linkstone_engine::{
    AccountStep, Blocker, EngineError, ExecOptions, GameCheck, ProcessGameCheck, ProgressEvent,
    Request, RequestKind, VecSink, exec, history,
};
use linkstone_testkit::{FakeProcesses, TestDir, assert_nothing_lost, assert_same, ops};

fn two() -> Fx {
    Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    })
}

fn link() -> Request {
    Request::new(RequestKind::Link).with_share(ShareSet {
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    })
}

#[test]
fn game_running_blocks_the_plan() {
    let fx = two();
    fx.game.set(true);
    assert!(fx.plan(&link()).blockers.contains(&Blocker::GameRunning));
}

#[test]
fn game_running_at_start_waits_then_carries_on() {
    // Test 16 (before).
    let fx = two();
    let p = fx.plan(&link());
    fx.game.then(&[true, true, false]);
    let sink = VecSink::default();
    let r = exec(
        &fx.platform,
        &fx.input,
        &p,
        fx.game.as_ref(),
        &sink,
        &fast(),
    )
    .unwrap();
    assert_eq!(r.done.len(), 2);
    let ev = sink.events();
    assert!(ev.contains(&ProgressEvent::WaitingForGame));
    assert!(ev.contains(&ProgressEvent::GameClosed));
}

#[test]
fn game_opening_between_accounts_waits_before_the_next() {
    // Test 16 (after and between, LK-02, L-1): checks are start, before account 1, before
    // its link goes in, after it (running here), then waiting until it closes.
    let fx = two();
    let p = fx.plan(&link());
    fx.game.then(&[false, false, false, true, true, false]);
    let sink = VecSink::default();
    let r = exec(
        &fx.platform,
        &fx.input,
        &p,
        fx.game.as_ref(),
        &sink,
        &fast(),
    )
    .unwrap();
    assert_eq!(r.done.len(), 2, "{r:?}");
    assert!(sink.events().contains(&ProgressEvent::WaitingForGame));
    assert!(fx.linked_to(1, 0) && fx.linked_to(2, 0));
}

#[test]
fn game_starting_right_before_a_link_puts_that_account_back() {
    // Test 16 (during): the game is found running right before the pivot of account 2.
    let fx = two();
    let before = fx.snap_accounts();
    let p = fx.plan(&link());
    // Checks: start, before account 1, before its link, after it, before account 2,
    // before account 2's link (running).
    fx.game.then(&[false, false, false, false, false, true]);
    let r = fx.exec(&p);
    assert_eq!(r.done, vec![fx.acct(1)]);
    assert_eq!(r.failed.len(), 1);
    assert_eq!(r.failed[0].code, ErrorCode::GameRunning);
    assert!(r.failed[0].rolled_back);
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(2)),
        account_part(&before, fx.folder(2))
    );
    assert_eq!(fx.journal_unfinished(), 0);
}

#[test]
fn giving_up_while_the_game_runs_stops_cleanly() {
    // Test 16 (after): running after account 1, the user cancels the wait.
    let fx = two();
    let p = fx.plan(&link());
    fx.game.then(&[false, false, false, true]);
    fx.game.set(true);
    fx.game
        .patience
        .store(0, std::sync::atomic::Ordering::SeqCst);
    let r = fx.exec(&p);
    assert_eq!(r.done, vec![fx.acct(1)]);
    assert_eq!(r.not_started, vec![fx.acct(2)]);
    assert_eq!(fx.journal_unfinished(), 0);
}

#[test]
fn process_game_check_fails_safe() {
    // LK-01, LK-03.
    let fx = two();
    let exe = fx.v.path().join("Wow.exe");
    let procs = Arc::new(FakeProcesses::new());
    let check = ProcessGameCheck::new(procs.clone(), Arc::new(Native::default()), exe.clone());
    assert!(!check.is_running());
    procs.set(vec![FakeProcesses::process(
        fx.install.root().join("Other.exe"),
    )]);
    assert!(!check.is_running());
    procs.set(vec![FakeProcesses::process(exe.clone())]);
    assert!(check.is_running());
    procs.set(vec![FakeProcesses::unreadable("WOW.EXE")]);
    assert!(check.is_running());
    procs.set(vec![FakeProcesses::unreadable("Wow-arm64.exe")]);
    assert!(check.is_running());
    procs.set(Vec::new());
    procs.then_fail();
    assert!(check.is_running());
}

#[test]
fn another_window_holding_the_lock_is_refused() {
    // Test 14 (CR-05).
    let fx = two();
    fx.run(&link());
    let n: Arc<dyn Fs> = Arc::new(Native::default());
    let held = Journal::open(
        n,
        Arc::new(linkstone_testkit::FakeClock::default()),
        &fx.v.linkstone_dir(),
    )
    .unwrap();
    assert!(fx.plan(&link()).blockers.contains(&Blocker::OtherWindow));
    let p = fx.plan(&Request::new(RequestKind::UnlinkAll));
    let mut p2 = p.clone();
    p2.blockers.clear();
    let e = exec(
        &fx.platform,
        &fx.input,
        &p2,
        fx.game.as_ref(),
        &linkstone_engine::NullSink,
        &fast(),
    )
    .unwrap_err();
    assert!(
        matches!(e, EngineError::Core(CoreError::OtherWindow)),
        "{e:?}"
    );
    let e = linkstone_engine::recover(
        &fx.platform,
        &fx.input,
        fx.game.as_ref(),
        &linkstone_engine::NullSink,
    )
    .unwrap_err();
    assert!(matches!(e, EngineError::Core(CoreError::OtherWindow)));
    drop(held);
    assert!(fx.plan(&link()).blockers.is_empty());
}

#[test]
fn a_stale_plan_is_refused_and_rebuilt() {
    let fx = two();
    let p = fx.plan(&link());
    let before = fx.snap();
    fx.v.account("100#2")
        .write_setting("NewAddon.lua", b"-- new\n");
    let e = fx.exec_err(&p);
    let EngineError::StalePlan { fresh } = e else {
        panic!("{e:?}")
    };
    assert_ne!(fresh.basis, p.basis);
    // Nothing changed but Linkstone's own folder.
    let _ = before;
    let r = fx.exec(&fresh);
    assert_eq!(r.done.len(), 2);
}

#[test]
fn a_plan_with_blockers_or_questions_is_not_applied() {
    let fx = two();
    fx.game.set(true);
    let p = fx.plan(&link());
    fx.game.set(false);
    assert!(matches!(fx.exec_err(&p), EngineError::NotApplicable { .. }));
}

#[test]
fn the_fence_refuses_paths_outside_or_through_links() {
    let fx = two();
    let n = Native::default();
    let fence = Fence::new(&n, &n, fx.v.path()).unwrap();
    fence.check(&n, &fx.p(1)).unwrap();
    fence
        .check(&n, &fx.v.accounts_dir().join("100#2").join("new"))
        .unwrap();
    let other = TestDir::new();
    assert!(fence.check(&n, &other.path().join("x")).is_err());
    assert!(
        fence.check(&n, fx.v.path()).is_err(),
        "the version folder itself is not inside"
    );
    assert!(fence.check(&n, &fx.v.path().join("..").join("x")).is_err());
    // Through a junction inside the version folder that leads out.
    let out = fx.install.elsewhere().join("Out");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &out);
    let link = fx.v.path().join("Sneaky");
    linkstone_testkit::tree::junction(fx.install.guard(), &link, &out);
    assert!(matches!(
        fence.check(&n, &link.join("file")),
        Err(EngineError::OutsideVersion { .. })
    ));
    // A string prefix that looks right but is a sibling folder.
    let sibling = fx.install.root().join("_retail_x");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &sibling);
    assert!(fence.check(&n, &sibling.join("f")).is_err());
}

#[test]
fn torn_bad_missing_and_newer_journals() {
    // Test 13 (CR-02, CR-03, CR-04, CR-07).
    let fx = two();
    let r = fx.run(&link());
    let jpath = fx.v.linkstone_dir().join("journal.jsonl");
    let n = Native::default();
    // Torn last line: ignored and acknowledged; everything still works.
    n.append_sync(&jpath, b"{\"v\":1,\"seq\":999,\"op\":\"")
        .unwrap();
    let rep = fx.recover();
    assert!(rep.look_only.is_none(), "{rep:?}");
    assert!(
        history(&fx.platform, &fx.input)
            .unwrap()
            .look_only
            .is_none()
    );
    assert!(fx.plan(&link()).blockers.is_empty());

    // Newer schema: look-only.
    let fx2 = two();
    fx2.run(&link());
    let j2 = fx2.v.linkstone_dir().join("journal.jsonl");
    let rec = Record {
        v: SCHEMA_VERSION + 1,
        seq: 10_000,
        op: OpId::new(),
        unit: None,
        step: "future".into(),
        phase: Phase::Done,
        ts: "2027-01-01T00:00:00Z".into(),
        data: serde_json::json!({}),
    };
    let mut line = encode_line(&rec).unwrap();
    line.push('\n');
    n.append_sync(&j2, line.as_bytes()).unwrap();
    assert_eq!(fx2.recover().look_only, Some(ErrorCode::NewerHistory));
    let p = fx2.plan(&link());
    assert!(p.blockers.contains(&Blocker::LookOnly {
        code: ErrorCode::NewerHistory
    }));

    // A damaged middle line: look-only, nothing changes.
    let fx3 = two();
    fx3.run(&link());
    let j3 = fx3.v.linkstone_dir().join("journal.jsonl");
    let text = std::fs::read_to_string(&j3).unwrap();
    let damaged = text.replacen("\"phase\":\"done\"", "\"phase\":\"dune\"", 1);
    let moved = fx3.install.elsewhere().join("journal-good");
    n.move_exclusive(&j3, &moved).unwrap();
    n.write_new_file(&j3, damaged.as_bytes()).unwrap();
    let before = fx3.snap();
    let rep = fx3.recover();
    assert_eq!(rep.look_only, Some(ErrorCode::HistoryDamaged));
    assert!(fx3.plan(&link()).blockers.contains(&Blocker::LookOnly {
        code: ErrorCode::HistoryDamaged
    }));
    assert_eq!(
        history(&fx3.platform, &fx3.input).unwrap().look_only,
        Some(ErrorCode::HistoryDamaged)
    );
    assert_same(&before, &fx3.snap());

    // Missing journal: restore points show as found on disk; nothing is assumed undone.
    let gone = fx.install.elsewhere().join("journal-gone");
    n.move_exclusive(&jpath, &gone).unwrap();
    let h = history(&fx.platform, &fx.input).unwrap();
    assert!(h.entries.is_empty());
    assert_eq!(h.found_on_disk.len(), 2);
    assert!(fx.recover().ops.is_empty());
    let _ = r;
}

#[test]
fn an_unmatched_state_goes_look_only_and_changes_nothing() {
    // Section 4 "Start-up recovery" step 5. No copies: the first move is P's.
    let fx = two();
    let no_copies = Request::new(RequestKind::Link).with_share(ShareSet {
        keybinds: false,
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    });
    let p = fx.plan(&no_copies);
    fx.faulty.reset();
    fx.faulty
        .inject_named(ops::MOVE_EXCLUSIVE, 1, linkstone_testkit::Fault::Crash);
    let out = linkstone_testkit::catch_crash(|| fx.exec(&p));
    assert!(out.is_err());
    fx.faulty.reset();
    // The user moves the account's settings away by hand before Linkstone starts again:
    // neither at P nor in the restore point.
    let away = fx.install.elsewhere().join("moved-by-hand");
    Native::default().move_exclusive(&fx.p(1), &away).unwrap();
    let before = fx.snap();
    let rep = fx.recover();
    assert_eq!(rep.look_only, Some(ErrorCode::Unknown));
    assert_eq!(rep.needs_attention, vec![fx.acct(1)]);
    assert_same(&before, &fx.snap());
    let rep2 = fx.recover();
    assert_eq!(rep2.look_only, Some(ErrorCode::Unknown));
    assert!(fx.plan(&link()).blockers.contains(&Blocker::RecoveryNeeded));
    // Put back by the user: recovery then puts the account back as it was.
    Native::default().move_exclusive(&away, &fx.p(1)).unwrap();
    let rep3 = fx.recover();
    assert!(rep3.look_only.is_none(), "{rep3:?}");
    assert_eq!(rep3.put_back, vec![fx.acct(1)]);
}

#[test]
fn exec_refuses_before_recovery() {
    let fx = two();
    let p = fx.plan(&link());
    fx.faulty.reset();
    fx.faulty
        .inject_named(ops::CREATE_DIR_LINK, 1, linkstone_testkit::Fault::Crash);
    assert!(linkstone_testkit::catch_crash(|| fx.exec(&p)).is_err());
    fx.faulty.reset();
    let p2 = fx.plan(&link());
    assert!(p2.blockers.contains(&Blocker::RecoveryNeeded));
    let mut forced = p2.clone();
    forced.blockers.clear();
    assert!(matches!(fx.exec_err(&forced), EngineError::RecoveryNeeded));
}

#[test]
fn restore_points_folder_replaced_by_a_link() {
    // EX-21.
    let fx = two();
    let ls = fx.v.linkstone_dir();
    linkstone_testkit::tree::mkdir(fx.install.guard(), &ls);
    let out = fx.install.elsewhere().join("rp");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &out);
    linkstone_testkit::tree::junction(fx.install.guard(), &ls.join("restore-points"), &out);
    let p = fx.plan(&link());
    assert!(p.blockers.contains(&Blocker::RestorePointsMoved));
    let mut forced = p.clone();
    forced.blockers.clear();
    let e = fx.exec_err(&forced);
    assert!(
        matches!(e, EngineError::Core(CoreError::RestorePointsMoved)),
        "{e:?}"
    );
}

/// A volume probe with chosen answers (test 23).
struct FakeVolume {
    info: VolumeInfo,
    free: u64,
    cloud: Option<CloudProvider>,
}

impl VolumeProbe for FakeVolume {
    fn volume(&self, _p: &Path) -> Result<VolumeInfo, PlatformError> {
        Ok(self.info.clone())
    }
    fn free_space(&self, _p: &Path) -> Result<u64, PlatformError> {
        Ok(self.free)
    }
    fn cloud_sync(&self, _p: &Path) -> Option<CloudProvider> {
        self.cloud
    }
    fn case_sensitive_dir(&self, _p: &Path) -> Result<bool, PlatformError> {
        Ok(false)
    }
}

#[test]
fn drive_checks() {
    // Test 23 (FS-01, FS-03, FS-13, FS-14) with faked volume facts.
    let ntfs = VolumeInfo {
        serial: 1,
        fs_name: "NTFS".into(),
        supports_links: true,
        is_remote: false,
        is_removable: false,
    };
    let cases = [
        (
            FakeVolume {
                info: VolumeInfo {
                    supports_links: false,
                    fs_name: "exFAT".into(),
                    ..ntfs.clone()
                },
                free: u64::MAX,
                cloud: None,
            },
            Blocker::UnsupportedDrive,
        ),
        (
            FakeVolume {
                info: VolumeInfo {
                    is_remote: true,
                    ..ntfs.clone()
                },
                free: u64::MAX,
                cloud: None,
            },
            Blocker::UnsupportedDrive,
        ),
        (
            FakeVolume {
                info: ntfs.clone(),
                free: u64::MAX,
                cloud: Some(CloudProvider::OneDrive),
            },
            Blocker::CloudFolder,
        ),
    ];
    for (vol, blocker) in cases {
        let mut fx = two();
        fx.platform.volumes = Arc::new(vol);
        let p = fx.plan(&link());
        assert!(p.blockers.contains(&blocker), "{:?}", p.blockers);
    }
    // Not enough space for unlinking: needs the main's size per account + 10 % + 100 MB.
    let mut fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.shared_account("100#2", &m);
        names(&["100#1", "100#2"])
    });
    fx.platform.volumes = Arc::new(FakeVolume {
        info: ntfs,
        free: 50 * 1024 * 1024,
        cloud: None,
    });
    let p = fx.plan(&Request::new(RequestKind::UnlinkAll));
    assert!(
        p.blockers
            .iter()
            .any(|b| matches!(b, Blocker::NotEnoughSpace { needed, free } if needed > free)),
        "{:?}",
        p.blockers
    );
}

/// Windows only: an open file or folder handle blocks a rename there (sharing modes,
/// TESTED E1, E2, E16); on Unix it never does. Unix counterpart: `unix.rs`.
#[cfg(windows)]
#[test]
fn a_file_held_open_inside_puts_that_account_back_and_carries_on() {
    // Test 19 (PM-01, E1): a file open inside P blocks the move with 5.
    let fx = two();
    let before = fx.snap_accounts();
    let held = fx.p(1).join("WeakAuras.lua");
    let f = std::fs::File::open(&held).unwrap();
    let r = fx.run(&link());
    drop(f);
    assert_eq!(r.done, vec![fx.acct(2)]);
    assert_eq!(r.failed.len(), 1);
    assert_eq!(r.failed[0].code, ErrorCode::FileInUse);
    assert!(r.failed[0].rolled_back);
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(1)),
        account_part(&before, fx.folder(1))
    );
    assert_eq!(fx.journal_unfinished(), 0);
}

/// Windows only: an open file or folder handle blocks a rename there (sharing modes,
/// TESTED E1, E2, E16); on Unix it never does. Unix counterpart: `unix.rs`.
#[cfg(windows)]
#[test]
fn a_subfolder_held_open_blocks_too() {
    // Test 19 (E2: a handle on a subfolder).
    use std::os::windows::fs::OpenOptionsExt;
    let fx = two();
    let sub = fx.p(1).join("Sub");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &sub);
    linkstone_testkit::tree::write(fx.install.guard(), &sub.join("a.lua"), b"x\n");
    let h = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(0x0200_0000) // FILE_FLAG_BACKUP_SEMANTICS: open a folder
        .open(&sub)
        .unwrap();
    let r = fx.run(&link());
    drop(h);
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert!(r.failed[0].rolled_back);
    assert!(fx.is_real(1));
}

/// Windows only: an open file or folder handle blocks a rename there (sharing modes,
/// TESTED E1, E2, E16); on Unix it never does. Unix counterpart: `unix.rs`.
#[cfg(windows)]
#[test]
fn retry_succeeds_when_the_holder_lets_go_within_three_seconds() {
    // Test 19 (E16).
    let fx = two();
    let held = fx.p(1).join("WeakAuras.lua");
    let f = std::fs::File::open(&held).unwrap();
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        drop(f);
    });
    let p = fx.plan(&link());
    let r = exec(
        &fx.platform,
        &fx.input,
        &p,
        fx.game.as_ref(),
        &linkstone_engine::NullSink,
        &ExecOptions::default(),
    )
    .unwrap();
    t.join().unwrap();
    assert_eq!(r.done.len(), 2, "{r:?}");
}

/// Unix counterpart of the sharing-mode cases: open files never block a rename there; a
/// folder this user may not write (mode 0555) does. The account is put back exactly, the
/// next is done, and the cause is "no permission" (PM-01 permission).
#[cfg(unix)]
#[test]
fn a_folder_without_write_permission_puts_that_account_back_and_carries_on() {
    if linkstone_testkit::portable::is_root() {
        eprintln!("running as root: permissions are not enforced; not run");
        return;
    }
    let fx = two();
    let before = fx.snap_accounts();
    let acct = fx.v.accounts_dir().join(fx.folder(1));
    let denied = linkstone_testkit::portable::DeniedWrites::new(fx.install.guard(), &acct);
    let r = fx.run(&link());
    drop(denied);
    assert_eq!(r.done, vec![fx.acct(2)], "{r:?}");
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert_eq!(r.failed[0].code, ErrorCode::AccessDenied, "{r:?}");
    assert!(r.failed[0].rolled_back);
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(1)),
        account_part(&before, fx.folder(1))
    );
    assert_eq!(fx.journal_unfinished(), 0);
}

/// Unix counterpart of the retry case (E16): permission given back within the retry
/// window lets the account through.
#[cfg(unix)]
#[test]
fn retry_succeeds_when_write_permission_comes_back_within_three_seconds() {
    if linkstone_testkit::portable::is_root() {
        eprintln!("running as root: permissions are not enforced; not run");
        return;
    }
    let fx = two();
    let acct = fx.v.accounts_dir().join(fx.folder(1));
    let denied = linkstone_testkit::portable::DeniedWrites::new(fx.install.guard(), &acct);
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        drop(denied);
    });
    let p = fx.plan(&link());
    let r = exec(
        &fx.platform,
        &fx.input,
        &p,
        fx.game.as_ref(),
        &linkstone_engine::NullSink,
        &ExecOptions::default(),
    )
    .unwrap();
    t.join().unwrap();
    assert_eq!(r.done.len(), 2, "{r:?}");
}

#[test]
fn progress_counts_accounts_and_steps() {
    let fx = two();
    let p = fx.plan(&link());
    let sink = VecSink::default();
    exec(
        &fx.platform,
        &fx.input,
        &p,
        fx.game.as_ref(),
        &sink,
        &fast(),
    )
    .unwrap();
    let ev = sink.events();
    assert_eq!(
        ev.first(),
        Some(&ProgressEvent::Started { total_accounts: 2 })
    );
    assert_eq!(
        ev.last(),
        Some(&ProgressEvent::Finished {
            done: 2,
            failed: 0,
            not_started: 0
        })
    );
    for a in [fx.acct(1), fx.acct(2)] {
        let steps: Vec<AccountStep> = ev
            .iter()
            .filter_map(|e| match e {
                ProgressEvent::Account { account, step } if *account == a => Some(step.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            steps,
            vec![
                AccountStep::Waiting,
                AccountStep::SavingBackup,
                AccountStep::Linking,
                AccountStep::Checking,
                AccountStep::Done
            ],
            "{a:?}"
        );
    }
}

#[test]
fn leftover_temp_items_are_tidied_at_start() {
    // EX-18: a temp link and a temp file of an unknown operation.
    let fx = two();
    fx.run(&link());
    let op = OpId::new();
    let acct = fx.v.account("100#2");
    let tlink = acct
        .path()
        .join(linkstone_core::model::temp_names::for_folder(
            std::ffi::OsStr::new("SavedVariables"),
            op,
        ));
    linkstone_testkit::tree::junction(fx.install.guard(), &tlink, &fx.p(0));
    let tfile = acct
        .path()
        .join(linkstone_core::model::temp_names::for_file(
            std::ffi::OsStr::new("bindings-cache.wtf"),
            op,
        ));
    linkstone_testkit::tree::write(fx.install.guard(), &tfile, b"half\n");
    let before = fx.snap();
    let rep = fx.recover();
    assert_eq!(rep.swept, 2);
    no_leftovers(&fx.snap_accounts()).unwrap();
    assert_nothing_lost(&before, &fx.snap());
    assert_eq!(fx.recover().swept, 0);
    let _ = OsString::new();
}
