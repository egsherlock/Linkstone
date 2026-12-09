//! The engine's macOS-only paths, run on every OS through the test kit's fakes: Finder's
//! litter (`FaultyPlatform::treat_as_litter`) and the Locked flag
//! (`FaultyPlatform::lock_like_macos`), which refuses a rename until read-only is cleared
//! on the file. `unix.rs` runs the same cases against the real macOS behaviour.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use linkstone_core::classify::Kind;
use linkstone_core::model::ShareSet;
use linkstone_core::platform::LinkOps;
use linkstone_engine::{Answers, CopyFile, Question, Request, RequestKind};
use linkstone_testkit::portable::ds_store;
use linkstone_testkit::{Fault, assert_nothing_lost, ops};

fn link() -> Request {
    Request::new(RequestKind::Link).with_share(ShareSet {
        keybinds: false,
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    })
}

/// Every file named `name` under the version's restore points.
fn in_restore_points(fx: &Fx, name: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![fx.v.linkstone_dir().join("restore-points")];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd {
            let e = e.unwrap();
            if e.file_type().unwrap().is_dir() {
                stack.push(e.path());
            } else if e.file_name() == name {
                out.push(e.path());
            }
        }
    }
    out
}

#[test]
fn a_folder_holding_only_litter_is_empty_and_the_litter_moves_with_it() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        let a = v.empty_settings_account("100#2");
        ds_store(v.guard(), &a.settings());
        names(&["100#1", "100#2"])
    });
    fx.faulty.treat_as_litter(".DS_Store");
    let p = fx.plan(&link());
    assert_eq!(
        p.accounts[1].found,
        Some(Kind::RealEmpty),
        "{:?}",
        p.accounts[1]
    );
    assert!(p.accounts[1].loses.is_empty(), "{:?}", p.accounts[1]);
    let before = fx.snap();
    let r = fx.exec(&p);
    assert!(r.failed.is_empty(), "{r:?}");
    assert!(fx.linked_to(1, 0));
    assert_eq!(in_restore_points(&fx, ".DS_Store").len(), 1);
    assert_nothing_lost(&before, &fx.snap());
}

#[test]
fn litter_written_after_planning_does_not_make_the_plan_stale() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    fx.faulty.treat_as_litter(".DS_Store");
    let p = fx.plan(&link());
    // Finder opens both settings folders between the review and the change.
    ds_store(fx.install.guard(), &fx.p(0));
    ds_store(fx.install.guard(), &fx.p(1));
    let before = fx.snap();
    let r = fx.exec(&p);
    assert!(r.failed.is_empty(), "{r:?}");
    assert!(fx.linked_to(1, 0));
    // Account 2's moved with its folder; the main's stays where it is.
    assert_eq!(in_restore_points(&fx, ".DS_Store").len(), 1);
    assert!(fx.p(0).join(".DS_Store").exists());
    assert_nothing_lost(&before, &fx.snap());
}

#[test]
fn litter_in_the_main_neither_stales_an_unlink_nor_is_copied() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.shared_account("100#2", &m);
        names(&["100#1", "100#2"])
    });
    fx.faulty.treat_as_litter(".DS_Store");
    let p = fx.plan(&Request::new(RequestKind::UnlinkAll));
    ds_store(fx.install.guard(), &fx.p(0));
    let r = fx.exec(&p);
    assert_eq!(r.done, vec![fx.acct(1)], "{r:?}");
    assert!(fx.is_real(1));
    assert!(
        !fx.p(1).join(".DS_Store").exists(),
        "Finder's file was copied"
    );
}

/// Account 2's `macros-cache.txt`, which differs from the main's, carrying the fake
/// Locked flag.
fn locked_macros() -> (Fx, PathBuf) {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("macros-cache.txt", b"main macros\n");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let target = fx.v.account("100#2").path().join("macros-cache.txt");
    fx.faulty.lock_like_macos(&target);
    (fx, target)
}

fn replace_it(fx: &Fx) -> Request {
    Request::new(RequestKind::Link).with_answers(Answers {
        replace_read_only: vec![(fx.acct(1), CopyFile::Macros)],
        ..Answers::default()
    })
}

fn read(p: &Path) -> Vec<u8> {
    std::fs::read(p).unwrap()
}

#[test]
fn a_locked_file_is_asked_about_and_left_locked_unless_answered() {
    let (fx, target) = locked_macros();
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert!(p.questions.contains(&Question::ReplaceReadOnly {
        account: fx.acct(1),
        file: CopyFile::Macros
    }));
    let before = fx.snap();
    let r = fx.exec(&p);
    assert!(r.failed.is_empty(), "{r:?}");
    assert_eq!(read(&target), b"100#2 macros-cache.txt\n");
    assert!(fx.faulty.is_locked_like_macos(&target));
    assert_nothing_lost(&before, &fx.snap());
}

#[test]
fn a_locked_file_answered_is_unlocked_moved_aside_and_replaced() {
    let (fx, target) = locked_macros();
    let before = fx.snap();
    let r = fx.run(&replace_it(&fx));
    assert!(r.failed.is_empty(), "{r:?}");
    assert_eq!(read(&target), b"main macros\n");
    assert!(!fx.faulty.is_locked_like_macos(&target));
    // The original is kept in the restore point, unlocked so that bring back and
    // removing old restore points can move it.
    let kept = in_restore_points(&fx, "macros-cache.txt");
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(read(&kept[0]), b"100#2 macros-cache.txt\n");
    assert!(!fx.faulty.is_locked_like_macos(&kept[0]));
    assert_nothing_lost(&before, &fx.snap());
    // Read-only was cleared once, on that file, and only after the rename was refused.
    let cleared: Vec<_> = fx
        .faulty
        .log()
        .into_iter()
        .filter(|c| c.op == ops::CLEAR_READ_ONLY)
        .collect();
    assert_eq!(cleared.len(), 1, "{cleared:?}");
    assert_eq!(cleared[0].path.file_name(), target.file_name());
}

#[test]
fn a_read_only_file_that_renames_is_never_unlocked() {
    // Windows and Linux rename a read-only file as it is: nothing is cleared.
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("macros-cache.txt", b"main macros\n");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let target = fx.v.account("100#2").path().join("macros-cache.txt");
    if cfg!(target_os = "macos") {
        return; // macOS's read-only is the Locked flag: covered above and in unix.rs.
    }
    linkstone_testkit::portable::set_read_only(fx.install.guard(), &target, true);
    let r = fx.run(&replace_it(&fx));
    assert!(r.failed.is_empty(), "{r:?}");
    assert_eq!(read(&target), b"main macros\n");
    assert!(fx.faulty.log().iter().all(|c| c.op != ops::CLEAR_READ_ONLY));
    let kept = in_restore_points(&fx, "macros-cache.txt");
    let info = linkstone_core::platform::Fs::file_info(
        &linkstone_core::platform::Native::default(),
        &kept[0],
    )
    .unwrap();
    assert!(
        info.attributes.read_only,
        "the kept original stays read-only"
    );
    linkstone_testkit::portable::set_read_only(fx.install.guard(), &kept[0], false);
}

/// The 1-based `move_exclusive` call that installs the new `macros-cache.txt`.
fn install_move_nth() -> usize {
    let (fx, _) = locked_macros();
    fx.run(&replace_it(&fx));
    let name = std::ffi::OsStr::new("macros-cache.txt");
    1 + fx
        .faulty
        .moves()
        .iter()
        .position(|(from, to)| from.file_name() != Some(name) && to.file_name() == Some(name))
        .expect("the install move")
}

#[test]
fn a_failed_replace_puts_the_lock_back() {
    let nth = install_move_nth();
    let (fx, target) = locked_macros();
    fx.faulty
        .inject_named(ops::MOVE_EXCLUSIVE, nth, Fault::disk_full());
    let before = fx.snap();
    let r = fx.run(&replace_it(&fx));
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert!(r.failed[0].rolled_back, "{r:?}");
    assert_eq!(read(&target), b"100#2 macros-cache.txt\n");
    assert!(
        fx.faulty.is_locked_like_macos(&target),
        "the Locked flag is back"
    );
    assert_nothing_lost(&before, &fx.snap());
    assert_eq!(fx.journal_unfinished(), 0);
}

#[test]
fn a_stop_right_after_unlocking_is_recovered_with_the_lock_back_or_the_file_replaced() {
    let (fx, target) = locked_macros();
    fx.faulty
        .inject_named(ops::CLEAR_READ_ONLY, 1, Fault::CrashAfter);
    let before = fx.snap();
    let p = fx.plan(&replace_it(&fx));
    let out = linkstone_testkit::catch_crash(|| fx.exec(&p));
    assert!(out.is_err(), "the stop was not reached");
    fx.faulty.reset();
    fx.recover();
    assert_eq!(fx.journal_unfinished(), 0);
    let now = read(&target);
    if now == b"main macros\n" {
        // Carried forward: the original is in the restore point.
        assert_eq!(in_restore_points(&fx, "macros-cache.txt").len(), 1);
    } else {
        assert_eq!(now, b"100#2 macros-cache.txt\n");
        assert!(
            fx.faulty.is_locked_like_macos(&target),
            "put back without its Locked flag"
        );
    }
    assert_nothing_lost(&before, &fx.snap());
}

// ---------------------------------------------------------------------------------------
// A Locked item among Linkstone's own leftovers never blocks the version

/// Linkstone's temp items beside account `i`'s settings.
fn temp_items(fx: &Fx, i: usize) -> Vec<PathBuf> {
    let dir = fx.p(i).parent().unwrap().to_path_buf();
    std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| linkstone_core::model::temp_names::parse(&e.file_name()).is_some())
        .map(|e| e.path())
        .collect()
}

fn is_reported(r: &linkstone_engine::RecoveryReport, p: &Path) -> bool {
    r.attention.iter().any(|a| {
        a.kind == linkstone_engine::AttentionKind::UnexpectedTempItem
            && a.path.as_path().file_name() == p.file_name()
    })
}

#[test]
fn a_locked_leftover_is_left_in_place_and_reported_and_the_rest_is_tidied() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    fx.run(&link());
    let op = linkstone_core::model::OpId::new();
    let dir = fx.v.account("100#2").path().to_path_buf();
    let name = |f: &str| {
        dir.join(linkstone_core::model::temp_names::for_file(
            std::ffi::OsStr::new(f),
            op,
        ))
    };
    let (locked, plain) = (name("macros-cache.txt"), name("bindings-cache.wtf"));
    linkstone_testkit::tree::write(fx.install.guard(), &locked, b"locked\n");
    linkstone_testkit::tree::write(fx.install.guard(), &plain, b"plain\n");
    fx.faulty.lock_like_macos(&locked);
    let before = fx.snap();
    let r = fx.recover();
    assert_eq!(r.look_only, None, "{r:?}");
    assert_eq!(r.swept, 1, "{r:?}");
    assert!(is_reported(&r, &locked), "{r:?}");
    assert_eq!(read(&locked), b"locked\n");
    assert!(fx.faulty.is_locked_like_macos(&locked));
    assert!(!plain.exists());
    assert_nothing_lost(&before, &fx.snap());
    // Every start reports it again until the user unlocks it; nothing else happens.
    let r = fx.recover();
    assert_eq!((r.look_only, r.swept), (None, 0), "{r:?}");
    assert!(is_reported(&r, &locked));
}

#[test]
fn a_temp_copy_locked_before_it_was_put_back_does_not_leave_the_version_stuck() {
    let (fx, target) = locked_macros();
    fx.faulty
        .inject_named(ops::COPY_FILE_FRESH, 1, Fault::CrashAfter);
    let before = fx.snap();
    let p = fx.plan(&replace_it(&fx));
    assert!(linkstone_testkit::catch_crash(|| fx.exec(&p)).is_err());
    fx.faulty.reset();
    let temps = temp_items(&fx, 1);
    assert_eq!(temps.len(), 1, "{temps:?}");
    fx.faulty.lock_like_macos(&temps[0]);
    let r = fx.recover();
    assert_eq!(r.look_only, None, "{r:?}");
    assert!(r.needs_attention.is_empty(), "{r:?}");
    assert!(is_reported(&r, &temps[0]), "{r:?}");
    assert!(temps[0].exists(), "a Locked item is never removed");
    assert_eq!(fx.journal_unfinished(), 0);
    assert_eq!(read(&target), b"100#2 macros-cache.txt\n");
    assert_nothing_lost(&before, &fx.snap());
}

#[test]
fn a_torn_link_folder_holding_finders_litter_is_kept_and_tidied_not_stuck() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    fx.faulty
        .inject_named(ops::CREATE_DIR_LINK, 1, Fault::CrashAfter);
    let before = fx.snap();
    let p = fx.plan(&link());
    assert!(linkstone_testkit::catch_crash(|| fx.exec(&p)).is_err());
    fx.faulty.reset();
    // The new link's temp name is left as a folder Finder has opened (a torn link).
    let n = linkstone_core::platform::Native::default();
    let temp = temp_items(&fx, 1)
        .into_iter()
        .find(|t| matches!(n.inspect(t), Ok(linkstone_core::platform::Node::DirLink(_))))
        .expect("the new link at its temp name");
    let stored = match n.inspect(&temp).unwrap() {
        linkstone_core::platform::Node::DirLink(l) => l.stored_target,
        _ => unreachable!(),
    };
    n.remove_dir_link(&temp, &stored).unwrap();
    linkstone_testkit::tree::mkdir(fx.install.guard(), &temp);
    ds_store(fx.install.guard(), &temp);
    fx.faulty.treat_as_litter(".DS_Store");
    let r = fx.recover();
    assert_eq!(r.look_only, None, "{r:?}");
    assert!(r.needs_attention.is_empty(), "{r:?}");
    assert_eq!(fx.journal_unfinished(), 0);
    assert!(fx.is_real(1));
    assert!(!temp.exists(), "moved into a restore point, never emptied");
    assert_eq!(in_restore_points(&fx, ".DS_Store").len(), 1);
    assert_nothing_lost(&before, &fx.snap());
}
