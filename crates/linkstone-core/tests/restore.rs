//! Restore points (section 4 layout, EX-19, EX-20, EX-21, AP-04, UN-09; test list item
//! 18 except "moved to another volume", which needs a second volume).
#![cfg(windows)]

use std::path::{Path, PathBuf};

use linkstone_core::CoreError;
use linkstone_core::model::{EncodedPath, OpId};
use linkstone_core::platform::{Fs, Identity, Native};
use linkstone_core::restore::{
    self, Check, HOW_TO_FILE, MANIFEST_FILE, Manifest, RestorePointId, Store,
};
use linkstone_testkit::tree::{junction, mkdir, write};
use linkstone_testkit::{FakeInstall, Snapshot, Version, assert_nothing_lost};

fn n() -> Native {
    Native::default()
}

fn id(k: u32) -> RestorePointId {
    RestorePointId::new("2026-12-09T15:30:05Z".parse().unwrap(), k)
}

fn manifest(id: RestorePointId, items: Vec<restore::ManifestItem>) -> Manifest {
    Manifest {
        v: restore::MANIFEST_VERSION,
        id,
        op: OpId::new(),
        created: "2026-12-09T15:30:05Z".into(),
        label: "Addon settings WoW2 saved while sharing was off".into(),
        version_name: "Retail".into(),
        version_folder: EncodedPath::new("_retail_"),
        product: Some("wow".into()),
        items,
        removed_links: vec![restore::RemovedLinkNote {
            at: EncodedPath::new(r"WTF\Account\123456789#3\SavedVariables"),
            stored_target: EncodedPath::new(r"\??\E:\Old\SavedVariables"),
            label: "WoW3's addon settings".into(),
        }],
    }
}

fn setup() -> (FakeInstall, Version, Store) {
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let store = Store::new(v.path());
    store.prepare(&n(), &n(), &n()).unwrap();
    (install, v, store)
}

/// Move one account's P into a new restore point, the way the engine will (S1, S2).
fn back_up(v: &Version, store: &Store, account: &str, k: u32) -> (restore::RestorePoint, PathBuf) {
    let a = v.add_account(account);
    let original: PathBuf = Path::new("WTF")
        .join("Account")
        .join(account)
        .join("SavedVariables");
    let item = restore::describe(
        &n(),
        &a.settings(),
        EncodedPath::from(original.as_path()),
        "WoW2's addon settings",
    )
    .unwrap();
    let point = store.create(&n(), &manifest(id(k), vec![item])).unwrap();
    let dest = store.prepare_item(&n(), &n(), &point, &original).unwrap();
    n().move_exclusive(&a.settings(), &dest).unwrap();
    (point, dest)
}

#[test]
fn prepare_makes_the_folders_once() {
    let (_i, v, store) = setup();
    assert!(
        store
            .root()
            .ends_with(Path::new("Linkstone").join("restore-points"))
    );
    store.prepare(&n(), &n(), &n()).unwrap();
    assert!(n().file_info(&v.linkstone_dir()).unwrap().is_dir);
}

#[test]
fn a_restore_points_folder_that_is_a_link_is_refused() {
    // EX-21.
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let elsewhere = install.elsewhere().join("Linkstone");
    mkdir(install.guard(), &elsewhere);
    junction(install.guard(), &v.linkstone_dir(), &elsewhere);
    let store = Store::new(v.path());
    assert!(matches!(
        store.prepare(&n(), &n(), &n()).unwrap_err(),
        CoreError::RestorePointsMoved
    ));
}

#[test]
fn create_writes_manifest_and_how_to_and_refuses_a_second_time() {
    let (_i, _v, store) = setup();
    let m = manifest(id(1), vec![]);
    let p = store.create(&n(), &m).unwrap();
    assert_eq!(p.path.file_name().unwrap(), "20261209-153005-00000001");
    let back: Manifest =
        serde_json::from_slice(&n().read_file(&p.path.join(MANIFEST_FILE)).unwrap()).unwrap();
    assert_eq!(back, m);
    let text = String::from_utf8(n().read_file(&p.path.join(HOW_TO_FILE)).unwrap()).unwrap();
    assert!(text.contains("Close World of Warcraft"));
    assert!(text.contains(r"\??\E:\Old\SavedVariables"));
    assert!(text.contains("never deletes"));
    assert!(store.create(&n(), &m).is_err());
}

#[test]
fn a_backed_up_folder_checks_complete_and_loses_nothing() {
    let (_install, v, store) = setup();
    let (point, dest) = back_up(&v, &store, "123456789#2", 2);
    match store.check(&n(), &point.id).unwrap() {
        Check::Complete(m) => {
            assert_eq!(m.total_files(), 3);
            assert_eq!(m.items[0].entries.len(), 3);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(n().read_dir(&dest).unwrap().len(), 3);
    assert_eq!(store.list(&n()).unwrap(), vec![point.id.clone()]);
}

#[test]
fn moving_into_a_restore_point_loses_nothing() {
    let (install, v, store) = setup();
    let a = v.add_account("123456789#4");
    let before = Snapshot::take(install.test_dir().path());
    let original = Path::new("WTF")
        .join("Account")
        .join("123456789#4")
        .join("SavedVariables");
    let item = restore::describe(
        &n(),
        &a.settings(),
        EncodedPath::from(original.as_path()),
        "x",
    )
    .unwrap();
    let point = store.create(&n(), &manifest(id(4), vec![item])).unwrap();
    let dest = store.prepare_item(&n(), &n(), &point, &original).unwrap();
    n().move_exclusive(&a.settings(), &dest).unwrap();
    assert_nothing_lost(&before, &Snapshot::take(install.test_dir().path()));
}

#[test]
fn a_partly_missing_restore_point_is_reported() {
    // EX-20.
    let (_i, v, store) = setup();
    let (point, dest) = back_up(&v, &store, "123456789#2", 3);
    let victim = dest.join("WeakAuras.lua");
    let vid = n().identity_no_follow(&victim).unwrap();
    n().remove_own_file(&victim, vid).unwrap();
    match store.check(&n(), &point.id).unwrap() {
        Check::Partial { have, total, .. } => assert_eq!((have, total), (2, 3)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_moved_or_renamed_restore_point_is_missing_and_never_recreated() {
    // EX-19.
    let (install, v, store) = setup();
    let (point, _) = back_up(&v, &store, "123456789#2", 5);
    let away = install.elsewhere().join("moved by the user");
    n().move_exclusive(&point.path, &away).unwrap();
    assert_eq!(store.check(&n(), &point.id).unwrap(), Check::Missing);
    assert!(store.list(&n()).unwrap().is_empty());
    assert!(!point.path.exists());
}

#[test]
fn damaged_wrong_and_newer_manifests() {
    let (_i, _v, store) = setup();
    // Unreadable manifest.
    let p = store.create(&n(), &manifest(id(6), vec![])).unwrap();
    let m = p.path.join(MANIFEST_FILE);
    let mid = n().identity_no_follow(&m).unwrap();
    n().remove_own_file(&m, mid).unwrap();
    assert!(matches!(
        store.check(&n(), &p.id).unwrap(),
        Check::ManifestDamaged { .. }
    ));
    n().write_new_file(&m, b"{ not json").unwrap();
    assert!(matches!(
        store.check(&n(), &p.id).unwrap(),
        Check::ManifestDamaged { .. }
    ));

    // A manifest that names another restore point.
    let q = store.create(&n(), &manifest(id(7), vec![])).unwrap();
    let wrong = manifest(id(8), vec![]);
    let qm = q.path.join(MANIFEST_FILE);
    let qid = n().identity_no_follow(&qm).unwrap();
    n().remove_own_file(&qm, qid).unwrap();
    n().write_new_file(&qm, &serde_json::to_vec(&wrong).unwrap())
        .unwrap();
    assert!(matches!(
        store.check(&n(), &q.id).unwrap(),
        Check::ManifestDamaged { .. }
    ));

    // Newer.
    let r = store.create(&n(), &manifest(id(9), vec![])).unwrap();
    let rm = r.path.join(MANIFEST_FILE);
    let rid = n().identity_no_follow(&rm).unwrap();
    n().remove_own_file(&rm, rid).unwrap();
    n().write_new_file(&rm, br#"{"v": 99}"#).unwrap();
    assert_eq!(
        store.check(&n(), &r.id).unwrap(),
        Check::Newer { found: 99 }
    );
}

#[test]
fn list_ignores_other_names_and_sorts() {
    let (install, _v, store) = setup();
    store.create(&n(), &manifest(id(0xb), vec![])).unwrap();
    store.create(&n(), &manifest(id(0xa), vec![])).unwrap();
    mkdir(install.guard(), &store.root().join("my notes"));
    write(
        install.guard(),
        &store.root().join("20261209-153005-0000000c"),
        b"a file, not a folder",
    );
    let ids = store.list(&n()).unwrap();
    assert_eq!(ids, vec![id(0xa), id(0xb)]);
}

#[test]
fn update_manifest_replaces_it_atomically() {
    let (_i, _v, store) = setup();
    let m = manifest(id(0x10), vec![]);
    let p = store.create(&n(), &m).unwrap();
    let mut m2 = m.clone();
    m2.label = "changed".into();
    store.update_manifest(&n(), &p, &m2).unwrap();
    match store.check(&n(), &p.id).unwrap() {
        Check::Complete(back) => assert_eq!(back.label, "changed"),
        other => panic!("{other:?}"),
    }
    assert_eq!(n().read_dir(&p.path).unwrap().len(), 3, "no temp file left");
    let other = manifest(id(0x11), vec![]);
    assert!(store.update_manifest(&n(), &p, &other).is_err());
}

#[test]
fn describe_refuses_links_inside_and_describes_single_files() {
    // Restore points never contain links (section 4).
    let (install, v, _store) = setup();
    let main = v.add_account("123456789#1");
    let a = v.add_account("123456789#2");
    junction(
        install.guard(),
        &a.settings().join("nested"),
        &main.settings(),
    );
    assert!(restore::describe(&n(), &a.settings(), EncodedPath::new("x"), "x").is_err());
    let shared = v.shared_account("123456789#3", &main);
    assert!(restore::describe(&n(), &shared.settings(), EncodedPath::new("x"), "x").is_err());
    let f = restore::describe(
        &n(),
        &main.path().join("bindings-cache.wtf"),
        EncodedPath::new(r"WTF\Account\123456789#1\bindings-cache.wtf"),
        "WoW1's keybinds",
    )
    .unwrap();
    assert_eq!(f.kind, restore::ItemKind::File);
    assert_eq!(f.files, 1);
    assert_eq!(f.entries[0].sha256.len(), 64);
}

#[test]
fn a_crash_at_any_step_of_backing_up_loses_nothing() {
    // Section 4 rows S1 and S2 at the base-layer level: crash before or after every
    // mutating call of "make R, write its files, move P in"; P's content is always
    // whole, either at P or inside R, never half in each.
    use linkstone_testkit::{Fault, FaultyPlatform, catch_crash, ops};
    use std::sync::Arc;

    let run = |faulty: &Arc<FaultyPlatform>, v: &Version, store: &Store| {
        let a = v.account("123456789#2");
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
        let point = store
            .create(faulty.as_ref(), &manifest(id(0x20), vec![item]))
            .unwrap();
        let dest = store
            .prepare_item(faulty.as_ref(), faulty.as_ref(), &point, &original)
            .unwrap();
        faulty.move_exclusive(&a.settings(), &dest).unwrap();
    };

    // Count the mutating calls once.
    let total = {
        let (_i, v, store) = setup();
        v.add_account("123456789#2");
        let faulty = Arc::new(FaultyPlatform::native());
        faulty.count_only(ops::MUTATING);
        run(&faulty, &v, &store);
        faulty.calls()
    };
    assert!(total >= 6, "{total}");

    for k in 1..=total {
        for fault in [Fault::Crash, Fault::CrashAfter] {
            let (install, v, store) = setup();
            v.add_account("123456789#2");
            let before = Snapshot::take(install.test_dir().path());
            let faulty = Arc::new(FaultyPlatform::native());
            faulty.count_only(ops::MUTATING);
            faulty.inject_at(k, fault.clone());
            assert!(catch_crash(|| run(&faulty, &v, &store)).is_err());
            assert_nothing_lost(&before, &Snapshot::take(install.test_dir().path()));
            let p = v.account("123456789#2").settings();
            let moved = k == total && fault == Fault::CrashAfter;
            assert_eq!(p.exists(), !moved, "k={k} {fault:?}");
        }
    }
}
