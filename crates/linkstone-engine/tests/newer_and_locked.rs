//! CP-03: the "changed more recently" note carries how many keybinds or macros each side
//! holds, and is not raised for an account file that holds none. CP-08: a file made
//! read-only after the plan was built is never replaced without the user's word.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use common::*;
use linkstone_core::ErrorCode;
use linkstone_core::platform::{Fs, Native};
use linkstone_engine::{
    Answers, CopyFile, EngineError, GameCheck, Note, NullSink, Plan, Request, RequestKind, exec,
};
use linkstone_testkit::portable::set_read_only;
use linkstone_testkit::{Fault, assert_nothing_lost, ops};

fn link() -> Request {
    Request::new(RequestKind::Link)
}

fn read(p: &Path) -> Vec<u8> {
    Native::default().read_file(p).unwrap()
}

fn is_read_only(p: &Path) -> bool {
    Native::default().file_info(p).unwrap().attributes.read_only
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

/// Account `i`'s "changed more recently" note about `file`, if any.
fn newer(p: &Plan, i: usize, file: CopyFile) -> Option<Note> {
    p.accounts[i]
        .notes
        .iter()
        .find(|n| matches!(n, Note::NewerThanMain { file: f, .. } if *f == file))
        .cloned()
}

const MAIN_BINDS: &[u8] = b"bind A JUMP\nbind B SIT\n";
const MAIN_MACROS: &[u8] = b"MACRO 1 \"Hi\" INV_Misc_QuestionMark\n/say hi\nEND\n";

/// A main with two keybinds and one macro, and account 2, whose files are written after
/// the main's (so they are newer) with the given content.
fn newer_account(binds: &[u8], macros: &[u8], hud: &[u8]) -> Fx {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", MAIN_BINDS);
        m.write("macros-cache.txt", MAIN_MACROS);
        m.write("edit-mode-cache-account.txt", b"main layout\n");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    std::thread::sleep(std::time::Duration::from_millis(30));
    let a = fx.v.account("100#2");
    a.write("bindings-cache.wtf", binds);
    a.write("macros-cache.txt", macros);
    a.write("edit-mode-cache-account.txt", hud);
    fx
}

// ---------------------------------------------------------------------------------------
// CP-03 counts

#[test]
fn the_newer_note_counts_keybinds_and_macros_on_both_sides() {
    let fx = newer_account(
        b"bind A JUMP\nBIND C FOLLOW\nbind D SIT\n# not a bind\n",
        // Two macros (one in the older format): under the reset guard's floor of three,
        // so the main's one is still copied.
        b"MACRO 1 \"A\" X\n/say a\nEND\nVER 3 \"C\"\n/say c\nEND\n",
        b"the alt's layout\n",
    );
    let p = fx.plan(&link());
    assert_eq!(
        newer(&p, 1, CopyFile::Keybinds),
        Some(Note::NewerThanMain {
            file: CopyFile::Keybinds,
            main_count: Some(2),
            own_count: Some(3),
        }),
        "{:?}",
        p.accounts[1].notes
    );
    assert_eq!(
        newer(&p, 1, CopyFile::Macros),
        Some(Note::NewerThanMain {
            file: CopyFile::Macros,
            main_count: Some(1),
            own_count: Some(2),
        })
    );
    // The HUD layout's measure is bytes, which mean nothing to a player: no counts.
    assert_eq!(
        newer(&p, 1, CopyFile::HudLayout),
        Some(Note::NewerThanMain {
            file: CopyFile::HudLayout,
            main_count: None,
            own_count: None,
        })
    );
}

#[test]
fn no_newer_note_for_an_empty_keybinds_or_macros_file_but_it_is_still_replaced() {
    // Only blank lines (CRLF), and no bytes at all.
    let fx = newer_account(b"\r\n\r\n", b"", b"the alt's layout\n");
    let p = fx.plan(&link());
    assert_eq!(newer(&p, 1, CopyFile::Keybinds), None, "{p:?}");
    assert_eq!(newer(&p, 1, CopyFile::Macros), None);
    // Other files keep the note as before.
    assert!(newer(&p, 1, CopyFile::HudLayout).is_some());
    // Still replaced, and still listed as replaced.
    assert!(
        p.accounts[1]
            .loses
            .contains(&linkstone_engine::Loss::Keybinds)
    );
    assert!(
        p.accounts[1]
            .loses
            .contains(&linkstone_engine::Loss::Macros)
    );
    let before = fx.snap();
    let r = fx.exec(&p);
    assert!(r.failed.is_empty(), "{r:?}");
    let acct = fx.v.account("100#2").path().to_path_buf();
    assert_eq!(read(&acct.join("bindings-cache.wtf")), MAIN_BINDS);
    assert_eq!(read(&acct.join("macros-cache.txt")), MAIN_MACROS);
    // The originals are kept in the restore point.
    let kept = in_restore_points(&fx, "bindings-cache.wtf");
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(read(&kept[0]), b"\r\n\r\n");
    let kept = in_restore_points(&fx, "macros-cache.txt");
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(read(&kept[0]), b"");
    assert_nothing_lost(&before, &fx.snap());
}

/// Account 2's keybinds note when its file holds `own` and the main's holds `main`.
fn keybinds_note(main: &[u8], own: &[u8]) -> Option<Note> {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", main);
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    std::thread::sleep(std::time::Duration::from_millis(30));
    fx.v.account("100#2").write("bindings-cache.wtf", own);
    let p = fx.plan(&link());
    newer(&p, 1, CopyFile::Keybinds)
}

fn counts(main: Option<u64>, own: Option<u64>) -> Option<Note> {
    Some(Note::NewerThanMain {
        file: CopyFile::Keybinds,
        main_count: main,
        own_count: own,
    })
}

/// UTF-16 LE with its byte-order mark.
fn utf16(text: &str) -> Vec<u8> {
    let mut out = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

#[test]
fn zero_is_only_counted_for_a_file_that_is_empty_in_fact() {
    // CRLF line ends count as any other.
    assert_eq!(
        keybinds_note(
            MAIN_BINDS,
            b"bind A JUMP\r\nbind C FOLLOW\r\nbind D SIT\r\n"
        ),
        counts(Some(2), Some(3))
    );
    // A UTF-8 byte-order mark is skipped: the first line still counts.
    assert_eq!(
        keybinds_note(MAIN_BINDS, b"\xEF\xBB\xBFbind A JUMP\nbind C FOLLOW\n"),
        counts(Some(2), Some(2))
    );
    assert_eq!(
        keybinds_note(b"\xEF\xBB\xBFbind A JUMP\r\nbind B SIT\r\n", b"bind Z X\n"),
        counts(Some(2), Some(1))
    );
    // Empty in fact: only blank lines, with or without a byte-order mark. No note.
    assert_eq!(keybinds_note(MAIN_BINDS, b"\n \n\t\r\n"), None);
    assert_eq!(keybinds_note(MAIN_BINDS, b"\xEF\xBB\xBF\r\n\r\n"), None);
    // Content that counts none is not "none": UTF-16, or lines that are not binds. The
    // note is raised without a count.
    assert_eq!(
        keybinds_note(MAIN_BINDS, &utf16("bind A JUMP\r\nbind C FOLLOW\r\n")),
        counts(Some(2), None)
    );
    assert_eq!(
        keybinds_note(MAIN_BINDS, b"# my binds\nSET something 1\n"),
        counts(Some(2), None)
    );
    // The same care for the main's count (the account's counts none too, so the reset
    // guard does not hold the copy back).
    assert_eq!(
        keybinds_note(b"# not binds\n", b"# nor these\n"),
        counts(None, None)
    );
    assert_eq!(
        keybinds_note(&utf16("bind A JUMP\r\n"), &utf16("bind C FOLLOW\r\n")),
        counts(None, None)
    );
}

#[test]
fn a_file_that_cannot_be_measured_still_gets_the_note_without_a_count() {
    let binds: &[u8] = b"bind A JUMP\nbind C FOLLOW\nbind D SIT\n";
    let target = |fx: &Fx| fx.v.account("100#2").path().join("bindings-cache.wtf");
    // Count the reads of account 2's keybinds file while planning; the last is the
    // note's measure.
    let fx = newer_account(binds, b"text\n", b"layout\n");
    fx.plan(&link());
    let t = target(&fx);
    let reads: Vec<usize> = fx
        .faulty
        .log()
        .iter()
        .filter(|c| c.op == ops::READ_FILE)
        .enumerate()
        .filter(|(_, c)| c.path == t)
        .map(|(i, _)| i + 1)
        .collect();
    let nth = *reads.last().expect("the measure reads the file");
    let fx = newer_account(binds, b"text\n", b"layout\n");
    fx.faulty
        .inject_named(ops::READ_FILE, nth, Fault::access_denied());
    let p = fx.plan(&link());
    assert_eq!(
        newer(&p, 1, CopyFile::Keybinds),
        Some(Note::NewerThanMain {
            file: CopyFile::Keybinds,
            main_count: Some(2),
            own_count: None,
        }),
        "{:?}",
        p.accounts[1].notes
    );
    assert!(p.can_apply(), "{:?} {:?}", p.blockers, p.questions);
    // The plan is as runnable as without the fault.
    fx.faulty.reset();
    let r = fx.exec(&p);
    assert!(r.failed.is_empty(), "{r:?}");
    assert_eq!(read(&target(&fx)), MAIN_BINDS);
}

// ---------------------------------------------------------------------------------------
// CP-08: read-only after the plan was built

/// Main plus accounts 2 and 3, each with its own keybinds (differing from the main's).
fn three_accounts() -> Fx {
    Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", MAIN_BINDS);
        v.add_account("100#2");
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    })
}

fn binds_of(fx: &Fx, name: &str) -> PathBuf {
    fx.v.account(name).path().join("bindings-cache.wtf")
}

#[test]
fn read_only_between_the_review_and_the_run_makes_the_plan_stale() {
    let fx = three_accounts();
    let p = fx.plan(&link());
    assert!(p.can_apply());
    let t = binds_of(&fx, "100#2");
    set_read_only(fx.install.guard(), &t, true);
    let before = fx.snap();
    let e = fx.exec_err(&p);
    let EngineError::StalePlan { fresh } = e else {
        panic!("expected a stale plan, got {e:?}");
    };
    // The fresh plan asks about it.
    assert!(
        fresh
            .questions
            .contains(&linkstone_engine::Question::ReplaceReadOnly {
                account: fx.acct(1),
                file: CopyFile::Keybinds
            })
    );
    assert_eq!(read(&t), b"100#2 bindings-cache.wtf\n");
    assert!(is_read_only(&t));
    assert_nothing_lost(&before, &fx.snap());
    set_read_only(fx.install.guard(), &t, false);
}

/// A game check that runs `then` once, the first time `when` holds at a check.
struct Meanwhile<W: Fn() -> bool, T: Fn()> {
    when: W,
    then: Mutex<Option<T>>,
}

impl<W: Fn() -> bool + Send + Sync, T: Fn() + Send + Sync> GameCheck for Meanwhile<W, T> {
    fn is_running(&self) -> bool {
        if (self.when)()
            && let Some(f) = self.then.lock().unwrap().take()
        {
            f();
        }
        false
    }
    fn wait(&self) -> bool {
        false
    }
}

#[test]
fn read_only_while_another_account_is_being_changed_is_refused() {
    let fx = three_accounts();
    let p = fx.plan(&link());
    assert!(p.can_apply());
    let (t2, t3) = (binds_of(&fx, "100#2"), binds_of(&fx, "100#3"));
    let guard = fx.install.guard().clone();
    // Account 3's keybinds are locked once account 2's have been replaced: after the
    // plan was checked again under the lock, before account 3's turn.
    let game = Meanwhile {
        when: || std::fs::read(&t2).is_ok_and(|b| b == MAIN_BINDS),
        then: Mutex::new(Some(|| set_read_only(&guard, &t3, true))),
    };
    let before = fx.snap();
    let r = exec(&fx.platform, &fx.input, &p, &game, &NullSink, &fast()).unwrap();
    assert_eq!(r.done, vec![fx.acct(1)], "{r:?}");
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert_eq!(r.failed[0].account, fx.acct(2));
    assert!(r.failed[0].rolled_back);
    is_plan_changed(&r.failed[0]);
    detail_is_short(&fx, &r.failed[0].detail);
    // Caught by the account-start check alone: nothing in account 3's folder was touched,
    // so its change never reached the move (or any step).
    let a3 = fx.v.account("100#3").path().to_path_buf();
    let touched = touched_under(&fx, &a3);
    assert!(touched.is_empty(), "{touched:?}");
    assert_eq!(
        read(&t3),
        b"100#3 bindings-cache.wtf\n",
        "a file locked after the review was replaced without asking"
    );
    assert!(is_read_only(&t3));
    assert!(!fx.linked_to(2, 0), "account 3 was changed");
    assert_nothing_lost(&before, &fx.snap());
    assert_eq!(fx.journal_unfinished(), 0);
    set_read_only(fx.install.guard(), &t3, false);
}

#[test]
fn read_only_part_way_through_an_accounts_own_change_is_refused_and_rolled_back() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", MAIN_BINDS);
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let p = fx.plan(&link());
    assert!(p.can_apply());
    let t = binds_of(&fx, "100#2");
    let acct_before = fx.snap_accounts();
    // The first temp copy is written inside the account's change, after its checks and
    // before its keybinds are moved aside.
    fx.faulty
        .make_read_only_before(ops::COPY_FILE_FRESH, 1, fx.install.guard(), &t);
    let before = fx.snap();
    let r = fx.exec(&p);
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert!(r.failed[0].rolled_back, "{r:?}");
    assert_eq!(
        read(&t),
        b"100#2 bindings-cache.wtf\n",
        "a file locked after the review was replaced without asking"
    );
    assert!(is_read_only(&t), "still read-only after the refusal");
    assert!(!fx.linked_to(1, 0));
    is_plan_changed(&r.failed[0]);
    detail_is_short(&fx, &r.failed[0].detail);
    // Caught by the check right before the move alone: the account's change had started
    // (its temp copy was written in its folder, so the account-start check had passed),
    // and the locked file itself was never moved.
    let a2 = fx.v.account("100#2").path().to_path_buf();
    assert!(
        !touched_under(&fx, &a2).is_empty(),
        "the change never started"
    );
    assert!(
        fx.faulty
            .log()
            .iter()
            .all(|c| !(c.op == ops::MOVE_EXCLUSIVE && c.path == t)),
        "the locked file was moved"
    );
    // The account is exactly as it was (the read-only flag is not in the snapshot).
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(1)),
        account_part(&acct_before, fx.folder(1))
    );
    assert_nothing_lost(&before, &fx.snap());
    assert_eq!(fx.journal_unfinished(), 0);
    set_read_only(fx.install.guard(), &t, false);
}

#[test]
fn a_file_given_the_macos_locked_flag_part_way_through_is_refused_and_never_unlocked() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", MAIN_BINDS);
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let p = fx.plan(&link());
    assert!(p.can_apply());
    let t = binds_of(&fx, "100#2");
    fx.faulty
        .lock_like_macos_before(ops::COPY_FILE_FRESH, 1, &t);
    let before = fx.snap();
    let r = fx.exec(&p);
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert!(r.failed[0].rolled_back, "{r:?}");
    assert_eq!(read(&t), b"100#2 bindings-cache.wtf\n");
    is_plan_changed(&r.failed[0]);
    detail_is_short(&fx, &r.failed[0].detail);
    assert!(
        fx.faulty.is_locked_like_macos(&t),
        "the Locked flag was cleared"
    );
    let log = fx.faulty.log();
    assert!(log.iter().all(|c| c.op != ops::CLEAR_READ_ONLY), "unlocked");
    // Refused by the check, not by the fake's refusal to rename a Locked file.
    assert!(
        log.iter()
            .all(|c| !(c.op == ops::MOVE_EXCLUSIVE && c.path == t)),
        "a rename of the locked file was tried"
    );
    assert_nothing_lost(&before, &fx.snap());
    assert_eq!(fx.journal_unfinished(), 0);
}

fn replace_binds(fx: &Fx) -> Request {
    link().with_answers(Answers {
        replace_read_only: vec![(fx.acct(1), CopyFile::Keybinds)],
        ..Answers::default()
    })
}

/// The 1-based `move_exclusive` call that installs the new `bindings-cache.wtf`.
fn install_move_nth() -> usize {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", MAIN_BINDS);
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let t = binds_of(&fx, "100#2");
    set_read_only(fx.install.guard(), &t, true);
    fx.run(&replace_binds(&fx));
    let name = std::ffi::OsStr::new("bindings-cache.wtf");
    let nth = 1 + fx
        .faulty
        .moves()
        .iter()
        .position(|(from, to)| from.file_name() != Some(name) && to.file_name() == Some(name))
        .expect("the install move");
    for k in in_restore_points(&fx, "bindings-cache.wtf") {
        if is_read_only(&k) {
            set_read_only(fx.install.guard(), &k, false);
        }
    }
    nth
}

#[test]
fn an_agreed_read_only_file_is_still_replaced_and_a_rollback_keeps_it_read_only() {
    let nth = install_move_nth();
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", MAIN_BINDS);
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let t = binds_of(&fx, "100#2");
    set_read_only(fx.install.guard(), &t, true);
    // Agreed, but the change fails at the install: rolled back, read-only as it was.
    fx.faulty
        .inject_named(ops::MOVE_EXCLUSIVE, nth, Fault::disk_full());
    let before = fx.snap();
    let r = fx.run(&replace_binds(&fx));
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert!(r.failed[0].rolled_back, "{r:?}");
    assert_eq!(read(&t), b"100#2 bindings-cache.wtf\n");
    assert!(
        is_read_only(&t),
        "the read-only flag is back: now {:?}, install move nth {nth}, calls {:#?}",
        Native::default().file_info(&t).map(|i| i.attributes),
        fx.faulty
            .log()
            .iter()
            .filter(|c| [
                ops::CLEAR_READ_ONLY,
                ops::RESTORE_READ_ONLY,
                ops::MOVE_EXCLUSIVE
            ]
            .contains(&c.op))
            .collect::<Vec<_>>(),
    );
    assert_nothing_lost(&before, &fx.snap());
    assert_eq!(fx.journal_unfinished(), 0);
    // Agreed and run cleanly: replaced.
    fx.faulty.reset();
    let r = fx.run(&replace_binds(&fx));
    assert!(r.failed.is_empty(), "{r:?}");
    assert_eq!(read(&t), MAIN_BINDS);
    for k in in_restore_points(&fx, "bindings-cache.wtf") {
        if is_read_only(&k) {
            set_read_only(fx.install.guard(), &k, false);
        }
    }
}

#[test]
fn an_account_settings_file_locked_part_way_through_a_merge_is_left_alone() {
    use linkstone_core::model::ShareSet;
    use linkstone_engine::SettingGroups;
    use linkstone_engine::settings::SETTINGS_FILE;
    let own: &[u8] = b"SET cameraSmoothStyle \"1\"\r\nSET chatStyle \"classic\"\r\n";
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write(
            SETTINGS_FILE,
            b"SET cameraDistanceMaxZoomFactor \"2.6\"\r\n",
        );
        let a = v.add_account("100#2");
        a.write(SETTINGS_FILE, own);
        names(&["100#1", "100#2"])
    });
    let req = link()
        .with_share(ShareSet {
            keybinds: false,
            macros: false,
            hud_layout: false,
            ..ShareSet::default()
        })
        .with_settings(SettingGroups {
            camera: true,
            ..SettingGroups::default()
        });
    let p = fx.plan(&req);
    assert!(p.can_apply());
    let t = fx.v.account("100#2").path().join(SETTINGS_FILE);
    // The trigger is the write of the merged temp file (Linkstone's temp name for
    // `config-cache.wtf`, in account 2's folder): inside the account's change, after its
    // start check, before its own file is moved aside. Which write that is was found by
    // a clean run of the same plan on a twin fixture.
    let nth = merged_temp_write_nth(&req);
    fx.faulty
        .make_read_only_before(ops::WRITE_NEW_FILE, nth, fx.install.guard(), &t);
    let before = fx.snap();
    let r = fx.exec(&p);
    let w = fx
        .faulty
        .log()
        .into_iter()
        .filter(|c| c.op == ops::WRITE_NEW_FILE)
        .nth(nth - 1)
        .expect("the trigger write happened");
    assert!(is_merged_temp(&w.path, &t), "triggered at {:?}", w.path);
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert!(r.failed[0].rolled_back, "{r:?}");
    assert_eq!(read(&t), own, "a locked settings file was merged into");
    is_plan_changed(&r.failed[0]);
    let root = fx.install.guard().root().to_string_lossy().into_owned();
    assert!(!r.failed[0].detail.contains(&root), "{:?}", r.failed[0]);
    assert!(
        r.failed[0].detail.contains(SETTINGS_FILE),
        "{:?}",
        r.failed[0]
    );
    assert!(is_read_only(&t));
    assert_nothing_lost(&before, &fx.snap());
    assert_eq!(fx.journal_unfinished(), 0);
    set_read_only(fx.install.guard(), &t, false);
}

/// Two accounts with their own `config-cache.wtf`, for the merge test.
fn settings_fixture() -> Fx {
    use linkstone_engine::settings::SETTINGS_FILE;
    Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write(
            SETTINGS_FILE,
            b"SET cameraDistanceMaxZoomFactor \"2.6\"\r\n",
        );
        let a = v.add_account("100#2");
        a.write(
            SETTINGS_FILE,
            b"SET cameraSmoothStyle \"1\"\r\nSET chatStyle \"classic\"\r\n",
        );
        names(&["100#1", "100#2"])
    })
}

/// Linkstone's temp file for `target`, in the same folder.
fn is_merged_temp(p: &Path, target: &Path) -> bool {
    p.parent() == target.parent()
        && p.file_name().is_some_and(|n| {
            linkstone_core::model::temp_names::parse(n).is_some()
                && n.to_string_lossy().contains("config-cache")
        })
}

/// The 1-based `write_new_file` call that writes the merged settings temp file in a clean
/// run of `req`.
fn merged_temp_write_nth(req: &Request) -> usize {
    use linkstone_engine::settings::SETTINGS_FILE;
    let fx = settings_fixture();
    let t = fx.v.account("100#2").path().join(SETTINGS_FILE);
    let p = fx.plan(req);
    fx.faulty.reset();
    let r = fx.exec(&p);
    assert!(r.failed.is_empty(), "{r:?}");
    1 + fx
        .faulty
        .log()
        .into_iter()
        .filter(|c| c.op == ops::WRITE_NEW_FILE)
        .position(|c| is_merged_temp(&c.path, &t))
        .expect("the merged temp file is written")
}

/// Mutating platform calls (and move destinations) under `dir` so far.
fn touched_under(fx: &Fx, dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = fx
        .faulty
        .log()
        .into_iter()
        .filter(|c| ops::MUTATING.contains(&c.op) && c.path.starts_with(dir))
        .map(|c| format!("{} {}", c.op, c.path.display()))
        .collect();
    out.extend(
        fx.faulty
            .moves()
            .into_iter()
            .filter(|(_, to)| to.starts_with(dir))
            .map(|(_, to)| format!("moved to {}", to.display())),
    );
    out
}

/// R5-1: the refusal fails the account with `planChanged` (review again), not `unknown`.
fn is_plan_changed(f: &linkstone_engine::AccountFailure) {
    assert_eq!(f.code, ErrorCode::PlanChanged, "{f:?}");
}

/// R5-2: the refusal's detail names the file inside the game folder only.
fn detail_is_short(fx: &Fx, detail: &str) {
    let root = fx.install.guard().root().to_string_lossy().into_owned();
    assert!(!detail.contains(&root), "absolute path in {detail:?}");
    assert!(detail.contains("bindings-cache.wtf"), "{detail}");
    assert!(detail.contains("read-only"), "{detail}");
}

#[test]
fn a_journalled_move_reads_back_with_and_without_the_refusal_flag() {
    use linkstone_core::model::EncodedPath;
    use linkstone_core::platform::FileIdentity;
    use linkstone_engine::steps::{IdSource, MoveRole, Step};
    let step = |refuse| Step::Move {
        from: EncodedPath::new("WTF/Account/100#2/bindings-cache.wtf"),
        to: EncodedPath::new(
            "Linkstone/restore-points/x/files/WTF/Account/100#2/bindings-cache.wtf",
        ),
        id: IdSource::Known(FileIdentity { volume: 1, file: 2 }),
        role: MoveRole::Aside,
        link: None,
        rp: None,
        unlock: None,
        refuse_read_only: refuse,
    };
    // Written by an engine before this field: no such key. Reads as false.
    let mut old = serde_json::to_value(step(false)).unwrap();
    assert!(
        old.get("refuseReadOnly").is_none() && old.get("refuse_read_only").is_none(),
        "{old}"
    );
    old.as_object_mut().unwrap().remove("refuseReadOnly");
    assert_eq!(serde_json::from_value::<Step>(old).unwrap(), step(false));
    // Set: written and read back.
    let new = serde_json::to_value(step(true)).unwrap();
    assert!(new.to_string().contains("efuse"), "{new}");
    assert_eq!(serde_json::from_value::<Step>(new).unwrap(), step(true));
}
