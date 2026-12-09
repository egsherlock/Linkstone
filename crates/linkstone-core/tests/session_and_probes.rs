//! The three probes added for the scan crate: who we run as (PM-06), per-folder case
//! sensitivity (EX-25) and asking whether the install lock is held (I-6, CR-05).
#![cfg(windows)]

use std::sync::Arc;

use linkstone_core::journal::{self, Journal};
use linkstone_core::platform::session::{current_user, desktop_user, owner};
use linkstone_core::platform::{Fs, LinkOps, Native, Node, VolumeProbe};
use linkstone_testkit::tree::mkdir;
use linkstone_testkit::{FakeClock, FaultyPlatform, TestDir, ops};

fn n() -> Native {
    Native::default()
}

#[test]
fn this_process_is_not_elevated_and_owns_what_it_makes() {
    // Run on the owner's PC, not elevated. A CI runner that runs tests as an
    // administrator would fail the first assertion by design.
    let me = current_user().unwrap();
    assert!(!me.elevated, "tests are expected to run without elevation");
    assert!(me.user.as_str().starts_with("S-1-5-"), "{}", me.user);
    let t = TestDir::new();
    let d = t.join("made by me");
    mkdir(t.guard(), &d);
    assert_eq!(owner(&d).unwrap(), me.user);
    assert_eq!(owner(t.path()).unwrap(), me.user);
}

#[test]
fn the_desktop_user_is_this_user_when_there_is_a_desktop() {
    match desktop_user() {
        Ok(u) => assert_eq!(u, current_user().unwrap().user),
        Err(e) => eprintln!("no shell window in this session ({e}); comparison not run"),
    }
}

#[test]
fn owner_of_a_missing_path_is_an_error() {
    let t = TestDir::new();
    assert!(owner(&t.path().join("missing")).unwrap_err().is_not_found());
}

#[test]
fn ordinary_folders_are_not_case_sensitive() {
    let t = TestDir::new();
    assert!(!n().case_sensitive_dir(t.path()).unwrap());
}

#[test]
fn a_case_sensitive_folder_is_seen_when_this_pc_can_make_one() {
    let t = TestDir::new();
    let d = t.join("case sensitive");
    mkdir(t.guard(), &d);
    match linkstone_testkit::raw::set_case_sensitive(&d) {
        Ok(()) => {
            assert!(n().case_sensitive_dir(&d).unwrap());
            // Two names differing only in case can then both exist.
            n().create_dir(&d.join("SavedVariables")).unwrap();
            n().create_dir(&d.join("savedvariables")).unwrap();
            assert_eq!(n().read_dir(&d).unwrap().len(), 2);
        }
        Err(e) => eprintln!(
            "this PC cannot switch on per-folder case sensitivity ({e}); EX-25 live case not run"
        ),
    }
}

#[test]
fn lock_held_reports_held_and_free_and_never_creates_the_file() {
    let t = TestDir::new();
    let lock = t.path().join(journal::LOCK_FILE);
    // Absent: not held, and still absent afterwards.
    assert!(!n().lock_held(&lock).unwrap());
    assert!(!journal::lock_held(&n(), t.path()).unwrap());
    assert_eq!(n().inspect(&lock).unwrap(), Node::Absent);

    let (j, _) = Journal::open(Arc::new(n()), Arc::new(FakeClock::default()), t.path()).unwrap();
    assert!(journal::lock_held(&n(), t.path()).unwrap());
    // Asking did not disturb the holder.
    j.intent(
        linkstone_core::model::OpId::new(),
        None,
        "S1",
        serde_json::json!({}),
    )
    .unwrap();
    drop(j);

    // The file exists now, but nobody holds it.
    assert!(matches!(n().inspect(&lock).unwrap(), Node::File { .. }));
    assert!(!journal::lock_held(&n(), t.path()).unwrap());
    // And the lock can be taken straight after asking.
    let _again = n().try_lock(&lock).unwrap();
}

#[test]
fn lock_held_goes_through_fault_injection() {
    let t = TestDir::new();
    let faulty = Arc::new(FaultyPlatform::native());
    faulty.lock_held(&t.path().join("lock")).unwrap();
    assert_eq!(faulty.log()[0].op, ops::LOCK_HELD);
}
