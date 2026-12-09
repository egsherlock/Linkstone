//! The Unix platform on a real file system in a temp folder (MAC.md 3, FAILURE-MODES
//! "macOS outline", I-2, I-5, I-6, I-7, EX-05, EX-12, EX-14). Run by Linux and macOS CI;
//! never run on the Windows development PC.
#![cfg(unix)]

use std::ffi::OsStr;
use std::path::PathBuf;

use linkstone_core::classify::{Context, Kind, classify};
use linkstone_core::platform::{
    EntryKind, Fs, Identity, LinkKind, LinkOps, Native, Node, PlatformErrorKind,
};
use linkstone_core::walk;
use linkstone_testkit::tree::{junction, mkdir, write};
use linkstone_testkit::{FakeInstall, Snapshot, TestDir, assert_same};

fn n() -> Native {
    Native::default()
}

fn folder(t: &TestDir, name: &str) -> PathBuf {
    let d = t.join(name);
    mkdir(t.guard(), &d);
    write(t.guard(), &d.join("a.lua"), b"a");
    write(t.guard(), &d.join("b.lua"), b"bb");
    d
}

#[test]
fn exclusive_move_refuses_an_existing_name() {
    let t = TestDir::new();
    let a = t.join("a");
    let b = t.join("b");
    write(t.guard(), &a, b"A");
    write(t.guard(), &b, b"B");
    let da = folder(&t, "DA");
    let db = folder(&t, "DB");
    let before = Snapshot::take(t.path());
    assert_eq!(
        n().move_exclusive(&a, &b).unwrap_err().kind,
        PlatformErrorKind::AlreadyExists
    );
    assert_eq!(
        n().move_exclusive(&da, &db).unwrap_err().kind,
        PlatformErrorKind::AlreadyExists
    );
    assert_same(&before, &Snapshot::take(t.path()));
    // To a free name it moves.
    n().move_exclusive(&a, &t.join("c")).unwrap();
    assert_eq!(n().read_file(&t.join("c")).unwrap(), b"A");
}

#[test]
fn relative_link_built_beside_then_renamed_into_place() {
    // I-5 and MAC.md 3: `../<main>/SavedVariables`, built at T, renamed onto P.
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "World of Warcraft.app");
    let main = v.add_account("123456789#1");
    let alt = v.add_account_without_settings("123456789#2");
    let temp = alt.path().join("SavedVariables.linkstone-test");
    let made = n().create_dir_link(&temp, &main.settings()).unwrap();
    assert_eq!(
        PathBuf::from(&made.stored_target),
        PathBuf::from("../123456789#1/SavedVariables")
    );
    n().move_exclusive(&temp, &alt.settings()).unwrap();
    let m = n().identity(&main.settings()).unwrap();
    assert_eq!(n().identity(&alt.settings()).unwrap(), m);
    match n().inspect(&alt.settings()).unwrap() {
        Node::DirLink(l) => {
            assert_eq!(l.kind, LinkKind::Symlink { relative: true });
            assert_eq!(l.resolves_to, Ok(m));
            assert_eq!(l.stored_target, made.stored_target);
            assert_eq!(l.identity, made.link_identity);
        }
        other => panic!("{other:?}"),
    }
    let ctx = Context::from_paths(&n(), Some(&main.settings()), &[]).unwrap();
    assert_eq!(
        classify(&n(), &n(), &alt.settings(), &ctx).unwrap().kind,
        Kind::SharedWithMain
    );
    // Creating at a name that exists is refused (A-04).
    assert_eq!(
        n().create_dir_link(&alt.settings(), &main.settings())
            .unwrap_err()
            .kind,
        PlatformErrorKind::AlreadyExists
    );
}

#[test]
fn link_removal_leaves_the_targets_contents_alone() {
    let t = TestDir::new();
    let target = folder(&t, "Main");
    let link = t.join("Link");
    let made = n().create_dir_link(&link, &target).unwrap();
    let before = Snapshot::take(&target);
    // A wrong expected target is refused and the link stays.
    assert!(matches!(
        n().remove_dir_link(&link, OsStr::new("../Other"))
            .unwrap_err()
            .kind,
        PlatformErrorKind::TargetMismatch { .. }
    ));
    n().remove_dir_link(&link, &made.stored_target).unwrap();
    assert_eq!(n().inspect(&link).unwrap(), Node::Absent);
    assert_same(&before, &Snapshot::take(&target));
    // A real folder is never removed as a link.
    assert_eq!(
        n().remove_dir_link(&target, OsStr::new("x"))
            .unwrap_err()
            .kind,
        PlatformErrorKind::NotALink
    );
}

#[test]
fn broken_links_and_links_to_files_are_reported_as_such() {
    // EX-05, EX-12 (K6). A symlink to a file is a link that leads nowhere usable: K6,
    // never a stray file (K7) that would be moved, link and all, into a restore point.
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "World of Warcraft.app");
    let gone = v.broken_link_account("123456789#2");
    let (la, _lb) = v.loop_accounts("123456789#3", "123456789#4");
    let to_file = v.link_to_file_account("123456789#5");
    let ctx = Context::default();
    match n().inspect(&gone.settings()).unwrap() {
        Node::DirLink(l) => assert_eq!(l.resolves_to, Err(libc_enoent())),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        classify(&n(), &n(), &gone.settings(), &ctx).unwrap().kind,
        Kind::Broken
    );
    assert_eq!(
        classify(&n(), &n(), &la.settings(), &ctx).unwrap().kind,
        Kind::Broken
    );
    assert!(matches!(
        n().inspect(&to_file.settings()).unwrap(),
        Node::DirLink(l) if l.target_is_dir == Some(false) && l.resolves_to.is_ok()
    ));
    assert_eq!(
        classify(&n(), &n(), &to_file.settings(), &ctx)
            .unwrap()
            .kind,
        Kind::Broken
    );
    // A broken link can still be removed.
    let stored = match n().inspect(&gone.settings()).unwrap() {
        Node::DirLink(l) => l.stored_target,
        _ => unreachable!(),
    };
    n().remove_dir_link(&gone.settings(), &stored).unwrap();
}

fn libc_enoent() -> i32 {
    std::io::Error::from(std::io::ErrorKind::NotFound)
        .raw_os_error()
        .unwrap_or(2)
}

#[test]
fn a_linked_account_folder_is_found_by_the_component_walk() {
    // I-2, EX-09.
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "World of Warcraft.app");
    let main = v.add_account("123456789#1");
    let alt = v.account_folder_link("123456789#2", &main);
    assert!(matches!(
        n().require_real_components(alt.path(), v.path())
            .unwrap_err()
            .kind,
        PlatformErrorKind::ComponentIsLink { .. }
    ));
    n().require_real_components(main.path(), v.path()).unwrap();
}

#[test]
fn try_lock_refuses_a_second_holder() {
    // I-6, CR-05.
    let t = TestDir::new();
    let p = t.path().join("lock");
    assert!(!n().lock_held(&p).unwrap());
    assert_eq!(
        n().inspect(&p).unwrap(),
        Node::Absent,
        "asking never creates it"
    );
    let held = n().try_lock(&p).unwrap();
    assert_eq!(
        n().try_lock(&p).unwrap_err().kind,
        PlatformErrorKind::Locked
    );
    assert!(n().lock_held(&p).unwrap());
    drop(held);
    assert!(!n().lock_held(&p).unwrap());
    let _again = n().try_lock(&p).unwrap();
}

#[test]
fn the_walker_never_descends_a_symlink() {
    let t = TestDir::new();
    let target = folder(&t, "Target");
    let d = t.join("D");
    mkdir(t.guard(), &d);
    junction(t.guard(), &d.join("link"), &target);
    write(t.guard(), &d.join("file"), b"12345");
    mkdir(t.guard(), &d.join("sub"));
    write(t.guard(), &d.join("sub").join("deep"), b"x");
    let entries = walk::walk(&n(), &d).unwrap();
    let names: Vec<String> = entries
        .iter()
        .map(|e| e.rel.to_string_lossy().into_owned())
        .collect();
    assert!(!names.iter().any(|n| n.starts_with("link/")), "{names:?}");
    let link = entries
        .iter()
        .find(|e| e.rel == std::path::Path::new("link"))
        .unwrap();
    assert_eq!(link.kind, EntryKind::Link);
    assert_eq!(walk::totals(&entries).files, 3); // file, sub/deep, and the link itself
}

#[test]
fn identity_ignores_how_the_path_is_written() {
    // I-1 on Unix: (st_dev, st_ino).
    let t = TestDir::new();
    let target = folder(&t, "Real");
    let via = t.join("via");
    junction(t.guard(), &via, &target);
    assert_eq!(n().identity(&via).unwrap(), n().identity(&target).unwrap());
    assert_ne!(
        n().identity_no_follow(&via).unwrap(),
        n().identity(&target).unwrap()
    );
    assert_eq!(
        n().final_path(&via).unwrap(),
        n().final_path(&target).unwrap()
    );
}

#[test]
fn a_symlink_comes_back_exactly_including_a_broken_one() {
    let t = TestDir::new();
    let temp = t.join("T");
    let stored = OsStr::new("../nowhere/SavedVariables");
    let made = n()
        .recreate_dir_link(&temp, LinkKind::Symlink { relative: true }, stored, None)
        .unwrap();
    assert!(made.resolves_to.is_err(), "still broken");
    match n().inspect(&temp).unwrap() {
        Node::DirLink(l) => assert_eq!(l.stored_target.as_os_str(), stored),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        n().recreate_dir_link(&temp, LinkKind::Symlink { relative: true }, stored, None)
            .unwrap_err()
            .kind,
        PlatformErrorKind::AlreadyExists
    );
    assert_eq!(
        n().recreate_dir_link(&t.join("J"), LinkKind::Junction, stored, None)
            .unwrap_err()
            .kind,
        PlatformErrorKind::Unsupported
    );
}

#[test]
fn restore_points_keep_symlinks_inside_as_links() {
    use linkstone_core::model::{EncodedPath, OpId};
    use linkstone_core::restore::{self, Check, CheckDepth, Manifest, RestorePointId, Store};
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "World of Warcraft.app");
    let main = v.add_account("123456789#1");
    let alt = v.add_account("123456789#2");
    junction(
        install.guard(),
        &alt.settings().join("Shared addon"),
        &main.settings(),
    );
    let main_before = Snapshot::take(&main.settings());
    let original = std::path::Path::new("WTF")
        .join("Account")
        .join("123456789#2")
        .join("SavedVariables");
    let (item, inner) = restore::describe_keeping_links(
        &n(),
        &n(),
        &alt.settings(),
        EncodedPath::from(original.as_path()),
        "x",
    )
    .unwrap();
    assert_eq!(item.files, 3);
    assert_eq!(inner.len(), 1);
    let store = Store::new(v.path());
    store.prepare(&n(), &n(), &n()).unwrap();
    let id = RestorePointId::new("2026-12-09T15:30:05Z".parse().unwrap(), 1);
    let m = Manifest {
        v: restore::MANIFEST_VERSION,
        id: id.clone(),
        op: OpId::new(),
        created: "2026-12-09T15:30:05Z".into(),
        label: "x".into(),
        version_name: "Retail".into(),
        version_folder: EncodedPath::new("_retail_"),
        product: None,
        items: vec![item],
        removed_links: Vec::new(),
    };
    let point = store.create_with_links(&n(), &m, &inner).unwrap();
    let dest = store.prepare_item(&n(), &n(), &point, &original).unwrap();
    n().move_exclusive(&alt.settings(), &dest).unwrap();
    assert!(matches!(
        store
            .check_with(&n(), &n(), &id, CheckDepth::Content)
            .unwrap(),
        Check::Complete(_)
    ));
    assert_same(&main_before, &Snapshot::take(&main.settings()));
}

#[test]
fn a_parent_without_write_permission_is_no_permission() {
    use linkstone_core::platform::denial::{Denial, diagnose};
    use linkstone_core::platform::session::current_user;
    use std::os::unix::fs::PermissionsExt;
    if current_user().unwrap().elevated {
        eprintln!("running as root: permissions are not enforced; not run");
        return;
    }
    let t = TestDir::new();
    let parent = folder(&t, "parent");
    let p = parent.join("a.lua");
    assert_eq!(diagnose(&p).unwrap(), Denial::Unknown);
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o555)).unwrap();
    let result = diagnose(&p);
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(result.unwrap(), Denial::NoPermission);
}
