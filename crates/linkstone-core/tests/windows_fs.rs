//! The Fs wrapper on real NTFS: exclusive moves (FS-05, MC-07, TESTED E7, E12, E15, E21),
//! the one deliberate replace (CP rules, E15), fresh writes (CP-09), own-item removal
//! (I-11) and the install lock (I-6, CR-05).
#![cfg(windows)]

use std::path::PathBuf;

use linkstone_core::platform::{Fs, Identity, LinkOps, Native, Node, PlatformErrorKind};
use linkstone_testkit::raw::set_read_only;
use linkstone_testkit::tree::{junction, mkdir, write};
use linkstone_testkit::{Snapshot, TestDir, assert_same};

fn n() -> Native {
    Native::default()
}

fn folder(t: &TestDir, name: &str) -> PathBuf {
    let d = t.join(name);
    mkdir(t.guard(), &d);
    write(t.guard(), &d.join("a.lua"), b"a");
    d
}

#[test]
fn moving_onto_an_existing_file_fails_and_overwrites_nothing() {
    let t = TestDir::new();
    let a = t.join("a.txt");
    let b = t.join("b.txt");
    write(t.guard(), &a, b"A");
    write(t.guard(), &b, b"B");
    let before = Snapshot::take(t.path());
    let e = n().move_exclusive(&a, &b).unwrap_err();
    assert_eq!(e.kind, PlatformErrorKind::AlreadyExists);
    assert_same(&before, &Snapshot::take(t.path()));
}

#[test]
fn moving_onto_an_existing_folder_fails_and_overwrites_nothing() {
    // TESTED E15: 183 without replace.
    let t = TestDir::new();
    let a = folder(&t, "A");
    let b = t.join("B");
    mkdir(t.guard(), &b);
    let before = Snapshot::take(t.path());
    assert_eq!(
        n().move_exclusive(&a, &b).unwrap_err().kind,
        PlatformErrorKind::AlreadyExists
    );
    assert_same(&before, &Snapshot::take(t.path()));
}

#[test]
fn moving_a_folder_keeps_its_attributes_and_contents() {
    // TESTED E7: read-only, hidden, system folder and files keep their attributes.
    let t = TestDir::new();
    let a = folder(&t, "P");
    set_read_only(&a.join("a.lua"), true).unwrap();
    set_read_only(&a, true).unwrap();
    let before = Snapshot::take(&a);
    let dest = t.join("R");
    n().move_exclusive(&a, &dest).unwrap();
    assert_same(&before, &Snapshot::take(&dest));
    assert!(n().file_info(&dest).unwrap().attributes.read_only);
    assert!(
        n().file_info(&dest.join("a.lua"))
            .unwrap()
            .attributes
            .read_only
    );
    // Leave nothing read-only for the temp folder cleanup.
    set_read_only(&dest.join("a.lua"), false).unwrap();
    set_read_only(&dest, false).unwrap();
}

#[test]
fn moving_a_link_moves_the_link_object_not_its_target() {
    // TESTED E12, E21: a nested link moves intact; a broken link moves too.
    let t = TestDir::new();
    let target = folder(&t, "Target");
    let outer = t.join("Outer");
    mkdir(t.guard(), &outer);
    junction(t.guard(), &outer.join("nested"), &target);
    junction(t.guard(), &outer.join("broken"), &t.path().join("gone"));
    let target_before = Snapshot::take(&target);
    let outer_before = Snapshot::take(&outer);
    let dest = t.join("Moved");
    n().move_exclusive(&outer, &dest).unwrap();
    assert_same(&outer_before, &Snapshot::take(&dest));
    assert_same(&target_before, &Snapshot::take(&target));
    assert!(matches!(
        n().inspect(&dest.join("nested")).unwrap(),
        Node::DirLink(_)
    ));
}

#[test]
fn replace_file_replaces_and_keeps_a_hard_linked_main_intact() {
    // CP-10, I-8, TESTED E15: replace-by-rename leaves the other hard link alone.
    let t = TestDir::new();
    let main = t.join("main.wtf");
    write(t.guard(), &main, b"MAIN");
    let alt = t.join("alt.wtf");
    std::fs::hard_link(
        linkstone_testkit::tree::os_path(&main),
        linkstone_testkit::tree::os_path(&alt),
    )
    .unwrap();
    assert_eq!(n().file_info(&alt).unwrap().link_count, 2);
    let temp = t.join("alt.wtf.linkstone-1.tmp");
    n().write_new_file(&temp, b"NEW").unwrap();
    n().replace_file(&temp, &alt).unwrap();
    assert_eq!(n().read_file(&alt).unwrap(), b"NEW");
    assert_eq!(n().read_file(&main).unwrap(), b"MAIN");
    assert_eq!(n().inspect(&temp).unwrap(), Node::Absent);
}

#[test]
fn replace_over_a_read_only_target_fails_until_cleared() {
    // CP-08, TESTED E15: 5 on a read-only target; never cleared silently.
    let t = TestDir::new();
    let target = t.join("bindings-cache.wtf");
    write(t.guard(), &target, b"OLD");
    set_read_only(&target, true).unwrap();
    let temp = t.join("bindings-cache.wtf.linkstone-1.tmp");
    n().write_new_file(&temp, b"NEW").unwrap();
    assert_eq!(
        n().replace_file(&temp, &target).unwrap_err().kind,
        PlatformErrorKind::AccessDenied
    );
    assert_eq!(n().read_file(&target).unwrap(), b"OLD");
    let id = n().file_info(&target).unwrap().identity;
    assert!(n().clear_read_only(&target, id).unwrap());
    assert!(!n().clear_read_only(&target, id).unwrap());
    n().replace_file(&temp, &target).unwrap();
    assert_eq!(n().read_file(&target).unwrap(), b"NEW");
}

#[test]
fn replace_refuses_a_folder_as_the_source() {
    let t = TestDir::new();
    let d = folder(&t, "D");
    let f = t.join("f");
    write(t.guard(), &f, b"x");
    assert_eq!(
        n().replace_file(&d, &f).unwrap_err().kind,
        PlatformErrorKind::BadPath
    );
}

#[test]
fn write_new_file_is_exclusive_and_has_normal_attributes() {
    // CP-09.
    let t = TestDir::new();
    let p = t.join("new.txt");
    let id = n().write_new_file(&p, b"hello").unwrap();
    assert_eq!(n().identity_no_follow(&p).unwrap(), id);
    assert_eq!(
        n().write_new_file(&p, b"again").unwrap_err().kind,
        PlatformErrorKind::AlreadyExists
    );
    assert_eq!(n().read_file(&p).unwrap(), b"hello");
    let info = n().file_info(&p).unwrap();
    assert!(!info.attributes.read_only && !info.attributes.hidden);
    assert_eq!(info.len, 5);
    assert!(info.modified.is_some());
}

#[test]
fn append_sync_creates_then_appends() {
    let t = TestDir::new();
    let p = t.join("journal.jsonl");
    n().append_sync(&p, b"one\n").unwrap();
    n().append_sync(&p, b"two\n").unwrap();
    assert_eq!(n().read_file(&p).unwrap(), b"one\ntwo\n");
}

#[test]
fn create_dir_is_exclusive_and_not_recursive() {
    let t = TestDir::new();
    let d = t.join("d");
    n().create_dir(&d).unwrap();
    assert_eq!(
        n().create_dir(&d).unwrap_err().kind,
        PlatformErrorKind::AlreadyExists
    );
    assert_eq!(
        n().create_dir(&t.join("x").join("y")).unwrap_err().kind,
        PlatformErrorKind::NotFound
    );
}

#[test]
fn own_items_are_removed_only_with_the_right_identity() {
    // I-11.
    let t = TestDir::new();
    let f = t.join("own.tmp");
    let fid = n().write_new_file(&f, b"x").unwrap();
    let other = t.join("other.tmp");
    let oid = n().write_new_file(&other, b"y").unwrap();
    assert!(matches!(
        n().remove_own_file(&f, oid).unwrap_err().kind,
        PlatformErrorKind::IdentityMismatch { .. }
    ));
    n().remove_own_file(&f, fid).unwrap();
    assert_eq!(n().inspect(&f).unwrap(), Node::Absent);

    let d = t.join("own dir");
    let did = n().create_dir(&d).unwrap();
    n().write_new_file(&d.join("inside"), b"z").unwrap();
    assert_eq!(
        n().remove_own_empty_dir(&d, did).unwrap_err().kind,
        PlatformErrorKind::DirectoryNotEmpty
    );
    assert_eq!(n().read_file(&d.join("inside")).unwrap(), b"z");
    let inside = n().identity_no_follow(&d.join("inside")).unwrap();
    n().remove_own_file(&d.join("inside"), inside).unwrap();
    n().remove_own_empty_dir(&d, did).unwrap();
    assert_eq!(n().inspect(&d).unwrap(), Node::Absent);

    // A file is never removed as a folder, nor a folder as a file.
    assert_eq!(
        n().remove_own_empty_dir(&other, oid).unwrap_err().kind,
        PlatformErrorKind::BadPath
    );
}

#[test]
fn own_item_removal_never_follows_a_link() {
    let t = TestDir::new();
    let target = folder(&t, "Target");
    let link = t.join("L");
    let made = n().create_dir_link(&link, &target).unwrap();
    let target_id = n().identity(&target).unwrap();
    assert!(matches!(
        n().remove_own_empty_dir(&link, target_id).unwrap_err().kind,
        PlatformErrorKind::IdentityMismatch { .. }
    ));
    assert_eq!(
        n().remove_own_empty_dir(&link, made.link_identity)
            .unwrap_err()
            .kind,
        PlatformErrorKind::BadPath
    );
    assert_eq!(n().read_dir(&target).unwrap().len(), 1);
}

#[test]
fn the_lock_is_exclusive_and_released_on_drop() {
    // I-6, CR-05.
    let t = TestDir::new();
    let p = t.join("lock");
    let held = n().try_lock(&p).unwrap();
    let e = n().try_lock(&p).unwrap_err();
    assert!(
        matches!(
            e.kind,
            PlatformErrorKind::SharingViolation | PlatformErrorKind::Locked
        ),
        "{e:?}"
    );
    drop(held);
    let again = n().try_lock(&p).unwrap();
    drop(again);
}

#[test]
fn read_dir_lists_links_without_following_them() {
    let t = TestDir::new();
    let target = folder(&t, "Target");
    let d = t.join("D");
    mkdir(t.guard(), &d);
    junction(t.guard(), &d.join("link"), &target);
    write(t.guard(), &d.join("file"), b"12345");
    mkdir(t.guard(), &d.join("sub"));
    let mut entries = n().read_dir(&d).unwrap();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    use linkstone_core::platform::EntryKind;
    let kinds: Vec<_> = entries
        .iter()
        .map(|e| (e.name.clone(), e.kind, e.len))
        .collect();
    assert_eq!(
        kinds,
        vec![
            ("file".into(), EntryKind::File, 5),
            ("link".into(), EntryKind::Link, 0),
            ("sub".into(), EntryKind::Directory, 0),
        ]
    );
}
