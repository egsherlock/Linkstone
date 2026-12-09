//! Third review N3-8: Linkstone's own files (the lock, the journal, manifests, link lists)
//! are never followed when they are links, and the `Linkstone` folder must be a plain
//! folder before anything is made in it. On every OS: a symlink on Unix, a file symbolic
//! link on Windows (which needs Developer Mode; the case is skipped with a note without
//! it).

use std::path::Path;
use std::sync::Arc;

use linkstone_core::CoreError;
use linkstone_core::journal::{self, JOURNAL_FILE, Journal, LOCK_FILE};
use linkstone_core::platform::{Fs, Native, PlatformErrorKind};
use linkstone_testkit::tree::{mkdir, write};
use linkstone_testkit::{FakeClock, TestDir};

fn n() -> Native {
    Native::default()
}

/// A file link at `link` to `target`; false where the OS does not allow one.
fn file_link(t: &TestDir, link: &Path, target: &Path) -> bool {
    let l = t.guard().check(link);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, &l).is_ok()
    }
    #[cfg(windows)]
    {
        let ok = std::os::windows::fs::symlink_file(
            linkstone_testkit::tree::os_path(target),
            linkstone_testkit::tree::os_path(&l),
        )
        .is_ok();
        if !ok {
            eprintln!("file symbolic links need Developer Mode here; case not run");
        }
        ok
    }
}

fn is_link_refusal(kind: &PlatformErrorKind) -> bool {
    matches!(kind, PlatformErrorKind::ComponentIsLink { .. })
}

#[test]
fn a_lock_file_that_is_a_link_is_refused_and_its_target_never_created() {
    let t = TestDir::new();
    let ls = t.join("Linkstone");
    mkdir(t.guard(), &ls);
    let outside = t.join("outside-lock");
    if !file_link(&t, &ls.join(LOCK_FILE), &outside) {
        return;
    }
    let e = n().try_lock(&ls.join(LOCK_FILE)).unwrap_err();
    assert!(is_link_refusal(&e.kind), "{e:?}");
    let e = n().lock_held(&ls.join(LOCK_FILE)).unwrap_err();
    assert!(is_link_refusal(&e.kind), "{e:?}");
    assert!(!outside.exists(), "the link's target was created");
    // The journal refuses to open, as "moved by another tool" (look-only).
    let err = Journal::open(Arc::new(n()), Arc::new(FakeClock::default()), &ls).unwrap_err();
    assert!(
        matches!(err, CoreError::MovedByAnotherTool { .. }),
        "{err:?}"
    );
    assert!(err.is_look_only());
    assert!(!outside.exists());
}

#[test]
fn a_journal_that_is_a_link_is_never_read_or_appended_through() {
    let t = TestDir::new();
    let ls = t.join("Linkstone");
    mkdir(t.guard(), &ls);
    let outside = t.join("outside-journal");
    write(t.guard(), &outside, b"someone else's file\n");
    if !file_link(&t, &ls.join(JOURNAL_FILE), &outside) {
        return;
    }
    let e = n().append_sync(&ls.join(JOURNAL_FILE), b"x\n").unwrap_err();
    assert!(is_link_refusal(&e.kind), "{e:?}");
    let e = n().read_own_file(&ls.join(JOURNAL_FILE)).unwrap_err();
    assert!(is_link_refusal(&e.kind), "{e:?}");
    let err = journal::read(&n(), &ls.join(JOURNAL_FILE)).unwrap_err();
    assert!(err.is_look_only(), "{err:?}");
    let err = Journal::open(Arc::new(n()), Arc::new(FakeClock::default()), &ls).unwrap_err();
    assert!(err.is_look_only(), "{err:?}");
    assert_eq!(std::fs::read(&outside).unwrap(), b"someone else's file\n");
}

#[test]
fn a_new_file_is_never_created_through_a_link() {
    let t = TestDir::new();
    let outside = t.join("outside-new");
    let name = t.join("manifest.json");
    if !file_link(&t, &name, &outside) {
        return;
    }
    // Exclusive creation fails on the name; the dangling target is not made.
    assert_eq!(
        n().write_new_file(&name, b"{}").unwrap_err().kind,
        PlatformErrorKind::AlreadyExists
    );
    assert!(!outside.exists());
}

#[test]
fn a_linkstone_folder_that_is_a_link_is_refused_before_anything_is_made() {
    let t = TestDir::new();
    let elsewhere = t.join("elsewhere");
    mkdir(t.guard(), &elsewhere);
    let ls = t.join("Linkstone");
    linkstone_testkit::tree::junction(t.guard(), &ls, &elsewhere);
    let err = Journal::open(Arc::new(n()), Arc::new(FakeClock::default()), &ls).unwrap_err();
    assert!(matches!(err, CoreError::RestorePointsMoved), "{err:?}");
    assert_eq!(
        std::fs::read_dir(&elsewhere).unwrap().count(),
        0,
        "something was made"
    );
}
