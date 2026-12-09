//! What the engine asked of the base layer: exact link re-creation (section 4 "re-create
//! the recorded link"), the PM-01 diagnosis (A-10), restore points that keep links inside
//! a folder, and the by-content check (EX-20).
#![cfg(windows)]

use std::ffi::OsStr;
use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use linkstone_core::model::{EncodedPath, OpId};
use linkstone_core::platform::denial::{Denial, diagnose};
use linkstone_core::platform::session::current_user;
use linkstone_core::platform::{
    Fs, Identity, LinkInfo, LinkKind, LinkOps, Native, Node, PlatformErrorKind,
};
use linkstone_core::restore::{self, Check, CheckDepth, Manifest, RestorePointId, Store};
use linkstone_testkit::raw::set_dacl_sddl;
use linkstone_testkit::tree::{junction, mkdir, write};
use linkstone_testkit::{
    FakeInstall, FaultyPlatform, Snapshot, TestDir, assert_nothing_lost, assert_same, ops,
};

fn n() -> Native {
    Native::default()
}

fn link_info(p: &Path) -> LinkInfo {
    match n().inspect(p).unwrap() {
        Node::DirLink(l) => l,
        other => panic!("not a link: {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------
// 1. Exact re-creation

#[test]
fn a_broken_link_comes_back_exactly_as_it_was() {
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let alt = v.broken_link_account("123456789#2");
    let before = link_info(&alt.settings());
    n().remove_dir_link(&alt.settings(), &before.stored_target)
        .unwrap();
    let temp = alt.path().join("SavedVariables.linkstone-1");
    let made = n()
        .recreate_dir_link(
            &temp,
            before.kind,
            &before.stored_target,
            before.print_name.as_deref(),
        )
        .unwrap();
    assert!(made.resolves_to.is_err(), "still broken");
    n().move_exclusive(&temp, &alt.settings()).unwrap();
    let after = link_info(&alt.settings());
    assert_eq!(after.stored_target, before.stored_target);
    assert_eq!(after.print_name, before.print_name);
    assert_eq!(after.kind, LinkKind::Junction);
}

#[test]
fn odd_stored_forms_come_back_byte_for_byte_and_resolve() {
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let main = v.add_account("123456789#1");
    let m = n().identity(&main.settings()).unwrap();
    for (i, acc) in [
        v.empty_print_name_account("123456789#2", &main),
        v.upper_case_target_account("123456789#3", &main),
        v.volume_id_target_account("123456789#4", &main).unwrap(),
    ]
    .into_iter()
    .enumerate()
    {
        let before = link_info(&acc.settings());
        let temp = acc.path().join(format!("T{i}"));
        let made = n()
            .recreate_dir_link(
                &temp,
                before.kind,
                &before.stored_target,
                before.print_name.as_deref(),
            )
            .unwrap();
        assert_eq!(made.resolves_to, Ok(m));
        let after = link_info(&temp);
        assert_eq!(after.stored_target, before.stored_target);
        assert_eq!(after.print_name, before.print_name);
    }
}

#[test]
fn recreation_refuses_an_existing_name_a_symlink_kind_and_a_volume_root() {
    let t = TestDir::new();
    let existing = t.join("T");
    mkdir(t.guard(), &existing);
    let before = Snapshot::take(t.path());
    let stored = OsStr::new(r"\??\C:\Nowhere\SavedVariables");
    assert_eq!(
        n().recreate_dir_link(&existing, LinkKind::Junction, stored, None)
            .unwrap_err()
            .kind,
        PlatformErrorKind::AlreadyExists
    );
    assert_eq!(
        n().recreate_dir_link(
            &t.join("S"),
            LinkKind::Symlink { relative: false },
            stored,
            None
        )
        .unwrap_err()
        .kind,
        PlatformErrorKind::Unsupported
    );
    assert_eq!(
        n().recreate_dir_link(
            &t.join("V"),
            LinkKind::Junction,
            OsStr::new(r"\??\C:\"),
            None
        )
        .unwrap_err()
        .kind,
        PlatformErrorKind::VolumeRootTarget
    );
    assert_same(&before, &Snapshot::take(t.path()));
}

#[test]
fn recreation_goes_through_fault_injection() {
    let t = TestDir::new();
    let faulty = Arc::new(FaultyPlatform::native());
    let target = t.join("target");
    mkdir(t.guard(), &target);
    let stored = n()
        .create_dir_link(&t.join("L"), &target)
        .unwrap()
        .stored_target;
    faulty
        .recreate_dir_link(&t.join("R"), LinkKind::Junction, &stored, None)
        .unwrap();
    assert_eq!(faulty.log()[0].op, ops::RECREATE_DIR_LINK);
    assert_eq!(
        n().identity(&t.join("R")).unwrap(),
        n().identity(&target).unwrap()
    );
}

// ---------------------------------------------------------------------------------------
// 2. Why was it denied

const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_WRITE: u32 = 2;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;

fn settings_folder(t: &TestDir) -> PathBuf {
    let p = t.join("SavedVariables");
    mkdir(t.guard(), &p);
    write(t.guard(), &p.join("WeakAuras.lua"), b"x");
    mkdir(t.guard(), &p.join("sub"));
    write(t.guard(), &p.join("sub").join("deep.lua"), b"y");
    p
}

#[test]
fn a_file_open_inside_names_the_program_holding_it() {
    // PM-01 named holder, TESTED E1: the rename fails with 5; Restart Manager names us.
    let t = TestDir::new();
    let p = settings_folder(&t);
    let _open = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(linkstone_testkit::tree::os_path(&p.join("WeakAuras.lua")))
        .unwrap();
    let e = n().move_exclusive(&p, &t.join("R")).unwrap_err();
    assert_eq!(e.kind, PlatformErrorKind::AccessDenied);
    match diagnose(&p).unwrap() {
        Denial::HeldBy { holders } => {
            assert!(
                holders.iter().any(|h| h.pid == std::process::id()),
                "{holders:?}"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_handle_on_the_folder_itself_is_item_held() {
    // TESTED E2: a handle on P without delete-sharing gives 32.
    let t = TestDir::new();
    let p = settings_folder(&t);
    let _open = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(linkstone_testkit::tree::os_path(&p))
        .unwrap();
    assert!(n().move_exclusive(&p, &t.join("R")).is_err());
    assert_eq!(diagnose(&p).unwrap(), Denial::ItemHeld);
}

#[test]
fn a_subfolder_held_open_is_unnamed() {
    // TESTED E2 and RM: Restart Manager reports nothing for folder handles.
    let t = TestDir::new();
    let p = settings_folder(&t);
    let _open = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(linkstone_testkit::tree::os_path(&p.join("sub")))
        .unwrap();
    assert_eq!(
        n().move_exclusive(&p, &t.join("R")).unwrap_err().kind,
        PlatformErrorKind::AccessDenied
    );
    assert_eq!(diagnose(&p).unwrap(), Denial::HeldUnnamed);
}

/// Puts full access back on drop so the temp folder can be cleaned up.
struct AclReset(Vec<PathBuf>, String);
impl Drop for AclReset {
    fn drop(&mut self) {
        for p in &self.0 {
            let _ = set_dacl_sddl(p, &format!("D:P(A;OICI;FA;;;{})", self.1));
        }
    }
}

#[test]
fn a_real_permission_problem_is_no_permission() {
    // PM-01 permission, TESTED E9: deny DELETE on P and DELETE_CHILD on its parent.
    let t = TestDir::new();
    let parent = t.join("parent");
    mkdir(t.guard(), &parent);
    let p = parent.join("SavedVariables");
    mkdir(t.guard(), &p);
    write(t.guard(), &p.join("a.lua"), b"a");
    let sid = current_user().unwrap().user.to_string();
    let _reset = AclReset(vec![p.clone(), parent.clone()], sid.clone());
    set_dacl_sddl(&p, &format!("D:P(D;;SD;;;{sid})(A;OICI;FA;;;{sid})")).unwrap();
    // Only DELETE on P denied: the parent still allows it, so not a permission problem.
    assert_ne!(diagnose(&p).unwrap(), Denial::NoPermission);
    set_dacl_sddl(&parent, &format!("D:P(D;;0x40;;;{sid})(A;OICI;FA;;;{sid})")).unwrap();
    assert_eq!(
        n().move_exclusive(&p, &t.join("R")).unwrap_err().kind,
        PlatformErrorKind::AccessDenied
    );
    assert_eq!(diagnose(&p).unwrap(), Denial::NoPermission);
}

#[test]
fn nothing_holding_it_and_full_rights_is_unnamed() {
    let t = TestDir::new();
    let p = settings_folder(&t);
    assert_eq!(diagnose(&p).unwrap(), Denial::HeldUnnamed);
    assert_eq!(
        diagnose(&p.join("WeakAuras.lua")).unwrap(),
        Denial::HeldUnnamed
    );
}

// ---------------------------------------------------------------------------------------
// 3 and 4. Restore points with links inside, and the by-content check

fn manifest(id: RestorePointId, items: Vec<restore::ManifestItem>) -> Manifest {
    Manifest {
        v: restore::MANIFEST_VERSION,
        id,
        op: OpId::new(),
        created: "2026-12-09T15:30:05Z".into(),
        label: "test".into(),
        version_name: "Retail".into(),
        version_folder: EncodedPath::new("_retail_"),
        product: Some("wow".into()),
        items,
        removed_links: Vec::new(),
    }
}

#[test]
fn a_settings_folder_holding_links_is_backed_up_with_its_links_as_links() {
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let main = v.add_account("123456789#1");
    let alt = v.add_account("123456789#2");
    junction(
        install.guard(),
        &alt.settings().join("Shared addon"),
        &main.settings(),
    );
    junction(
        install.guard(),
        &alt.settings().join("Gone"),
        &install.test_dir().path().join("nowhere"),
    );
    let main_before = Snapshot::take(&main.settings());
    let all_before = Snapshot::take(install.test_dir().path());

    // The plain describe still refuses; the new one records the links.
    let original = Path::new("WTF")
        .join("Account")
        .join("123456789#2")
        .join("SavedVariables");
    assert!(
        restore::describe(
            &n(),
            &alt.settings(),
            EncodedPath::from(original.as_path()),
            "x"
        )
        .is_err()
    );
    let (item, inner) = restore::describe_keeping_links(
        &n(),
        &n(),
        &alt.settings(),
        EncodedPath::from(original.as_path()),
        "WoW2's addon settings",
    )
    .unwrap();
    assert_eq!(item.files, 3, "only the real files are counted");
    assert_eq!(inner.len(), 2);
    assert!(inner.iter().all(|l| l.kind == LinkKind::Junction));

    let store = Store::new(v.path());
    store.prepare(&n(), &n(), &n()).unwrap();
    let id = RestorePointId::new("2026-12-09T15:30:05Z".parse().unwrap(), 1);
    let point = store
        .create_with_links(&n(), &manifest(id.clone(), vec![item]), &inner)
        .unwrap();
    let dest = store.prepare_item(&n(), &n(), &point, &original).unwrap();
    n().move_exclusive(&alt.settings(), &dest).unwrap();

    assert!(matches!(
        store.check(&n(), &id).unwrap(),
        Check::Complete(_)
    ));
    assert!(matches!(
        store
            .check_with(&n(), &n(), &id, CheckDepth::Content)
            .unwrap(),
        Check::Complete(_)
    ));
    assert_eq!(store.links(&n(), &id).unwrap(), inner);
    let text = String::from_utf8(
        n().read_file(&point.path.join(restore::HOW_TO_FILE))
            .unwrap(),
    )
    .unwrap();
    assert!(text.contains("Shared addon"));
    assert_same(&main_before, &Snapshot::take(&main.settings()));
    assert_nothing_lost(&all_before, &Snapshot::take(install.test_dir().path()));

    // A recorded link that goes missing makes the restore point partial.
    let gone = dest.join("Gone");
    let stored = link_info(&gone).stored_target;
    n().remove_dir_link(&gone, &stored).unwrap();
    match store.check(&n(), &id).unwrap() {
        Check::Partial { have, total, .. } => assert_eq!((have, total), (4, 5)),
        other => panic!("{other:?}"),
    }
    assert_same(&main_before, &Snapshot::take(&main.settings()));
}

#[test]
fn a_link_list_naming_another_restore_point_is_damage() {
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let store = Store::new(v.path());
    store.prepare(&n(), &n(), &n()).unwrap();
    let id = RestorePointId::new("2026-12-09T15:30:05Z".parse().unwrap(), 2);
    let p = store.create(&n(), &manifest(id.clone(), vec![])).unwrap();
    let other = restore::LinkList {
        v: 1,
        id: RestorePointId::new("2026-12-09T15:30:05Z".parse().unwrap(), 3),
        links: Vec::new(),
    };
    n().write_new_file(
        &p.path.join(restore::LINKS_FILE),
        &serde_json::to_vec(&other).unwrap(),
    )
    .unwrap();
    assert!(matches!(
        store.check(&n(), &id).unwrap(),
        Check::ManifestDamaged { .. }
    ));
    assert!(store.links(&n(), &id).is_err());
}

#[test]
fn the_content_check_catches_a_same_size_change_the_size_check_misses() {
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let a = v.add_account("123456789#2");
    let original = Path::new("WTF")
        .join("Account")
        .join("123456789#2")
        .join("SavedVariables");
    let item = restore::describe(
        &n(),
        &a.settings(),
        EncodedPath::from(original.as_path()),
        "x",
    )
    .unwrap();
    let store = Store::new(v.path());
    store.prepare(&n(), &n(), &n()).unwrap();
    let id = RestorePointId::new("2026-12-09T15:30:05Z".parse().unwrap(), 4);
    let point = store
        .create(&n(), &manifest(id.clone(), vec![item]))
        .unwrap();
    let dest = store.prepare_item(&n(), &n(), &point, &original).unwrap();
    n().move_exclusive(&a.settings(), &dest).unwrap();

    let f = dest.join("WeakAuras.lua");
    let old = n().read_file(&f).unwrap();
    let mut changed = old.clone();
    changed[0] ^= 0x20;
    let fid = n().identity_no_follow(&f).unwrap();
    n().remove_own_file(&f, fid).unwrap();
    n().write_new_file(&f, &changed).unwrap();

    assert!(matches!(
        store.check(&n(), &id).unwrap(),
        Check::Complete(_)
    ));
    match store
        .check_with(&n(), &n(), &id, CheckDepth::Content)
        .unwrap()
    {
        Check::Partial { have, total, .. } => assert_eq!((have, total), (2, 3)),
        other => panic!("{other:?}"),
    }
}
