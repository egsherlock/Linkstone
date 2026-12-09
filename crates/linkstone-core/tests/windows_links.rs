//! Link operations on real NTFS in a temp folder: FAILURE-MODES I-1, I-2, I-5, I-7, I-10,
//! A-04, EX-05, EX-12, EX-13, PM-03, FS-07, FS-09, FS-10, FS-11, E4-E8, E11-E14, E18, E20.
#![cfg(windows)]

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use linkstone_core::platform::{Fs, Identity, LinkKind, LinkOps, Native, Node, PlatformErrorKind};
use linkstone_testkit::tree::{junction, mkdir, write};
use linkstone_testkit::{FakeInstall, Snapshot, TestDir, assert_same};

fn n() -> Native {
    Native::default()
}

fn dir_with_files(t: &TestDir, name: &str) -> PathBuf {
    let d = t.join(name);
    mkdir(t.guard(), &d);
    write(t.guard(), &d.join("a.lua"), b"a");
    write(t.guard(), &d.join("b.lua"), b"bb");
    d
}

fn stored(path: &Path) -> OsString {
    match n().inspect(path).unwrap() {
        Node::DirLink(l) => l.stored_target,
        other => panic!("not a link: {other:?}"),
    }
}

#[test]
fn create_link_at_temp_resolves_to_target_and_stores_final_path() {
    let t = TestDir::new();
    let target = dir_with_files(&t, "Main SV");
    let temp = t.join("SavedVariables.linkstone-x");
    let made = n().create_dir_link(&temp, &target).unwrap();
    assert_eq!(made.resolves_to, n().identity(&target).unwrap());
    assert!(made.stored_target.to_string_lossy().starts_with(r"\??\"));
    match n().inspect(&temp).unwrap() {
        Node::DirLink(l) => {
            assert_eq!(l.kind, LinkKind::Junction);
            assert_eq!(l.resolves_to, Ok(made.resolves_to));
            assert_eq!(l.identity, made.link_identity);
            assert_eq!(l.stored_target, made.stored_target);
            assert!(!l.volume_root_target);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn create_link_refuses_an_existing_name_and_changes_nothing() {
    // A-04: "already exists" is an error, never "carry on" (TESTED E5: setting a link on
    // an existing link silently re-targets it).
    let t = TestDir::new();
    let a = dir_with_files(&t, "A");
    let b = dir_with_files(&t, "B");
    let existing_dir = dir_with_files(&t, "T");
    let before = Snapshot::take(t.path());
    let e = n().create_dir_link(&existing_dir, &a).unwrap_err();
    assert_eq!(e.kind, PlatformErrorKind::AlreadyExists);
    assert_same(&before, &Snapshot::take(t.path()));
    // An existing link at T is not re-targeted either.
    let link = t.join("L");
    n().create_dir_link(&link, &a).unwrap();
    let mid = Snapshot::take(t.path());
    let e = n().create_dir_link(&link, &b).unwrap_err();
    assert_eq!(e.kind, PlatformErrorKind::AlreadyExists);
    assert_same(&mid, &Snapshot::take(t.path()));
    assert_eq!(n().identity(&link).unwrap(), n().identity(&a).unwrap());
}

#[test]
fn create_link_to_a_missing_target_fails_and_makes_nothing() {
    let t = TestDir::new();
    let before = Snapshot::take(t.path());
    let e = n()
        .create_dir_link(&t.join("T"), &t.join("missing"))
        .unwrap_err();
    assert_eq!(e.kind, PlatformErrorKind::NotFound);
    assert_same(&before, &Snapshot::take(t.path()));
}

#[test]
fn removing_a_link_never_touches_the_targets_contents() {
    // I-7, TESTED E12.
    let t = TestDir::new();
    let target = dir_with_files(&t, "Main");
    let link = t.join("Link");
    let made = n().create_dir_link(&link, &target).unwrap();
    let before = Snapshot::take(&target);
    let removed = n().remove_dir_link(&link, &made.stored_target).unwrap();
    assert!(!removed.cleared_read_only);
    assert_eq!(n().inspect(&link).unwrap(), Node::Absent);
    assert_same(&before, &Snapshot::take(&target));
}

#[test]
fn removal_refuses_a_link_pointing_elsewhere_than_recorded() {
    // I-7 and UN-06: the stored target is checked against the journal's.
    let t = TestDir::new();
    let a = dir_with_files(&t, "A");
    let b = dir_with_files(&t, "B");
    let link = t.join("Link");
    n().create_dir_link(&link, &a).unwrap();
    let expected_b = n()
        .create_dir_link(&t.join("Other"), &b)
        .unwrap()
        .stored_target;
    let e = n().remove_dir_link(&link, &expected_b).unwrap_err();
    assert!(matches!(e.kind, PlatformErrorKind::TargetMismatch { .. }));
    assert!(matches!(n().inspect(&link).unwrap(), Node::DirLink(_)));
}

#[test]
fn removal_refuses_a_real_folder_and_a_file() {
    let t = TestDir::new();
    let d = dir_with_files(&t, "Real");
    let before = Snapshot::take(t.path());
    let e = n()
        .remove_dir_link(&d, OsStr::new(r"\??\C:\x"))
        .unwrap_err();
    assert_eq!(e.kind, PlatformErrorKind::NotALink);
    let f = d.join("a.lua");
    let e = n()
        .remove_dir_link(&f, OsStr::new(r"\??\C:\x"))
        .unwrap_err();
    assert_eq!(e.kind, PlatformErrorKind::NotALink);
    assert_same(&before, &Snapshot::take(t.path()));
}

#[test]
fn a_read_only_link_is_removed_by_clearing_read_only_on_the_link_only() {
    // PM-03, TESTED E7.
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let main = v.add_account("1#1");
    let alt = v.read_only_shared_account("1#2", &main);
    match n().inspect(&alt.settings()).unwrap() {
        Node::DirLink(l) => assert!(l.attributes.read_only),
        other => panic!("{other:?}"),
    }
    let main_before = Snapshot::take(&main.settings());
    let main_attrs = n().file_info(&main.settings()).unwrap().attributes;
    let removed = n()
        .remove_dir_link(&alt.settings(), &stored(&alt.settings()))
        .unwrap();
    assert!(removed.cleared_read_only);
    assert_eq!(n().inspect(&alt.settings()).unwrap(), Node::Absent);
    assert_same(&main_before, &Snapshot::take(&main.settings()));
    assert_eq!(
        n().file_info(&main.settings()).unwrap().attributes,
        main_attrs
    );
}

#[test]
fn a_broken_link_is_inspectable_and_removable() {
    // EX-05, TESTED E4.
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let alt = v.broken_link_account("1#2");
    let info = match n().inspect(&alt.settings()).unwrap() {
        Node::DirLink(l) => l,
        other => panic!("{other:?}"),
    };
    assert!(matches!(info.resolves_to, Err(2 | 3)));
    // Writing inside fails; creating the folder fails because the name is taken.
    assert!(
        n().write_new_file(&alt.settings().join("x.lua"), b"x")
            .is_err()
    );
    assert_eq!(
        n().create_dir(&alt.settings()).unwrap_err().kind,
        PlatformErrorKind::AlreadyExists
    );
    n().remove_dir_link(&alt.settings(), &info.stored_target)
        .unwrap();
    assert_eq!(n().inspect(&alt.settings()).unwrap(), Node::Absent);
}

#[test]
fn self_links_and_loops_fail_with_1921_and_are_removable() {
    // EX-12, TESTED E6.
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let s = v.self_link_account("1#3");
    let (a, b) = v.loop_accounts("1#4", "1#5");
    for acc in [&s, &a, &b] {
        match n().inspect(&acc.settings()).unwrap() {
            Node::DirLink(l) => assert_eq!(l.resolves_to, Err(1921), "{:?}", acc.name()),
            other => panic!("{other:?}"),
        }
    }
    for acc in [&s, &a, &b] {
        n().remove_dir_link(&acc.settings(), &stored(&acc.settings()))
            .unwrap();
    }
}

#[test]
fn relative_junction_and_junction_to_a_file_are_broken() {
    // TESTED E5 (123) and E18 (267).
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let main = v.add_account("1#1");
    let rel = v.relative_junction_account("1#2", &main);
    let to_file = v.link_to_file_account("1#3");
    match n().inspect(&rel.settings()).unwrap() {
        Node::DirLink(l) => {
            assert_eq!(l.resolves_to, Err(123));
            assert_eq!(l.target_path, None);
        }
        other => panic!("{other:?}"),
    }
    match n().inspect(&to_file.settings()).unwrap() {
        Node::DirLink(l) => assert_eq!(l.resolves_to, Err(267)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn identity_ignores_case_trailing_backslash_8dot3_and_volume_id() {
    // I-1, TESTED E5, E11, E14.
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let main = v.add_account("123456789#1");
    let m = n().identity(&main.settings()).unwrap();
    let upper = v.upper_case_target_account("1#2", &main);
    let empty_print = v.empty_print_name_account("1#3", &main);
    for acc in [&upper, &empty_print] {
        assert_eq!(
            n().identity(&acc.settings()).unwrap(),
            m,
            "{:?}",
            acc.name()
        );
    }
    if let Some(short) = v.short_name_target_account("1#4", &main) {
        assert_eq!(n().identity(&short.settings()).unwrap(), m);
    } else {
        eprintln!("8.3 names are not made on this volume; short-name case not run");
    }
    let vol = v
        .volume_id_target_account("1#5", &main)
        .expect("volume GUID path");
    assert_eq!(n().identity(&vol.settings()).unwrap(), m);
    // Lower-cased path string, same folder.
    let lower = PathBuf::from(main.settings().to_string_lossy().to_lowercase());
    assert_eq!(n().identity(&lower).unwrap(), m);
}

#[test]
fn require_real_components_finds_a_linked_account_folder() {
    // I-2, EX-09, TESTED E20: P seen through a linked account folder is M itself.
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let main = v.add_account("1#1");
    let alt = v.account_folder_link("1#2", &main);
    // The trap: a naive check on P says "a real folder".
    assert!(matches!(
        n().inspect(&alt.settings()).unwrap(),
        Node::Directory { .. }
    ));
    assert_eq!(
        n().identity(&alt.settings()).unwrap(),
        n().identity(&main.settings()).unwrap()
    );
    let e = n()
        .require_real_components(alt.path(), v.path())
        .unwrap_err();
    assert_eq!(
        e.kind,
        PlatformErrorKind::ComponentIsLink {
            at: alt.path().to_path_buf()
        }
    );
    n().require_real_components(main.path(), v.path()).unwrap();
}

#[test]
fn require_real_components_finds_a_linked_wtf_and_a_file_in_the_way() {
    // EX-10, and a file where a folder is expected.
    let t = TestDir::new();
    let version = t.join("_retail_");
    mkdir(t.guard(), &version);
    let real_wtf = t.join("WTF elsewhere");
    mkdir(t.guard(), &real_wtf);
    mkdir(t.guard(), &real_wtf.join("Account"));
    mkdir(t.guard(), &real_wtf.join("Account").join("1#1"));
    junction(t.guard(), &version.join("WTF"), &real_wtf);
    let account = version.join("WTF").join("Account").join("1#1");
    let e = n().require_real_components(&account, &version).unwrap_err();
    assert_eq!(
        e.kind,
        PlatformErrorKind::ComponentIsLink {
            at: version.join("WTF")
        }
    );

    let v2 = t.join("_classic_");
    mkdir(t.guard(), &v2);
    write(t.guard(), &v2.join("WTF"), b"a file");
    let e = n()
        .require_real_components(&v2.join("WTF").join("Account"), &v2)
        .unwrap_err();
    assert_eq!(
        e.kind,
        PlatformErrorKind::ComponentNotDirectory { at: v2.join("WTF") }
    );
}

#[test]
fn a_file_where_a_folder_is_expected() {
    // EX-14, TESTED E18: creating the folder fails with 183.
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let alt = v.stray_file_account("1#2");
    assert!(matches!(
        n().inspect(&alt.settings()).unwrap(),
        Node::File { .. }
    ));
    assert_eq!(
        n().create_dir(&alt.settings()).unwrap_err().kind,
        PlatformErrorKind::AlreadyExists
    );
    // Nothing can be made "inside" it either.
    assert!(
        n().create_dir_link(&alt.settings().join("T"), alt.path())
            .is_err()
    );
}

#[test]
fn directory_symlinks_are_seen_and_removed_when_the_os_allows_them() {
    // EX-13, TESTED E11.
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let main = v.add_account("1#1");
    let Some(alt) = v.dir_symlink_account("1#2", &main) else {
        eprintln!("symbolic links need Developer Mode here (1314); EX-13 live case not run");
        return;
    };
    let info = match n().inspect(&alt.settings()).unwrap() {
        Node::DirLink(l) => l,
        other => panic!("{other:?}"),
    };
    assert_eq!(info.kind, LinkKind::Symlink { relative: false });
    assert_eq!(
        info.resolves_to,
        Ok(n().identity(&main.settings()).unwrap())
    );
    let before = Snapshot::take(&main.settings());
    n().remove_dir_link(&alt.settings(), &info.stored_target)
        .unwrap();
    assert_eq!(n().inspect(&alt.settings()).unwrap(), Node::Absent);
    assert_same(&before, &Snapshot::take(&main.settings()));

    if let Some(f) = v.file_symlink_account("1#3") {
        assert!(matches!(
            n().inspect(&f.settings()).unwrap(),
            Node::FileLink(_)
        ));
        let st = match n().inspect(&f.settings()).unwrap() {
            Node::FileLink(l) => l.stored_target,
            _ => unreachable!(),
        };
        assert_eq!(
            n().remove_dir_link(&f.settings(), &st).unwrap_err().kind,
            PlatformErrorKind::NotALink
        );
    }
}

#[test]
fn long_paths_work_for_links_targets_and_moves() {
    // FS-07, TESTED E8: over 260 characters with \\?\.
    let t = TestDir::new();
    let mut deep = t.path().to_path_buf();
    let seg = "a long folder name with spaces and # signs";
    while deep.as_os_str().len() < 320 {
        deep.push(seg);
        mkdir(t.guard(), &deep);
    }
    assert!(deep.as_os_str().len() > 260);
    let target = deep.join("Main");
    mkdir(t.guard(), &target);
    write(t.guard(), &target.join("x.lua"), b"x");
    let link = deep.join("SavedVariables.linkstone-1");
    let made = n().create_dir_link(&link, &target).unwrap();
    assert_eq!(made.resolves_to, n().identity(&target).unwrap());
    let moved = deep.join("moved");
    n().move_exclusive(&target, &moved).unwrap();
    assert!(matches!(
        n().inspect(&link).unwrap(),
        Node::DirLink(l) if l.resolves_to.is_err()
    ));
    n().remove_dir_link(&link, &made.stored_target).unwrap();
    assert_eq!(n().read_dir(&moved).unwrap().len(), 1);
}

fn odd_names() -> Vec<OsString> {
    let mut v: Vec<OsString> = [
        "123456789#1",
        "[x] brackets",
        "%TEMP%",
        "trailing dot.",
        "trailing space ",
        "Ågård é",
        "emoji \u{1F409}",
        "CON",
        "aux.txt",
    ]
    .iter()
    .map(OsString::from)
    .collect();
    v.push(OsString::from_wide(&[0x0041, 0xD800, 0x0042])); // unpaired surrogate
    v
}

#[test]
fn odd_names_survive_create_list_link_move_and_remove() {
    // FS-08 to FS-11, TESTED E13: names exactly as enumerated, never trimmed.
    let t = TestDir::new();
    let base = t.join("names");
    mkdir(t.guard(), &base);
    for name in odd_names() {
        let d = base.join(&name);
        n().create_dir(&d).unwrap();
        n().write_new_file(&d.join("f.lua"), b"x").unwrap();
    }
    let listed: Vec<OsString> = n()
        .read_dir(&base)
        .unwrap()
        .into_iter()
        .map(|e| e.name)
        .collect();
    for name in odd_names() {
        assert!(
            listed.contains(&name),
            "{name:?} not listed as written: {listed:?}"
        );
        let d = base.join(&name);
        let link = base.join({
            let mut l = name.clone();
            l.push(".link");
            l
        });
        let made = n().create_dir_link(&link, &d).unwrap();
        assert_eq!(n().identity(&link).unwrap(), n().identity(&d).unwrap());
        let moved = base.join({
            let mut m = name.clone();
            m.push(" moved");
            m
        });
        n().move_exclusive(&d, &moved).unwrap();
        assert_eq!(
            n().read_dir(&moved).unwrap()[0].name,
            OsString::from("f.lua")
        );
        n().remove_dir_link(&link, &made.stored_target).unwrap();
    }
}

#[test]
fn final_path_follows_links_to_the_real_folder() {
    // FS-06: the stored target is the final path.
    let t = TestDir::new();
    let target = dir_with_files(&t, "Real");
    let via = t.join("Via");
    junction(t.guard(), &via, &target);
    let fp = n().final_path(&via.join("a.lua")).unwrap();
    assert!(fp.to_string_lossy().starts_with(r"\\?\"));
    assert!(fp.ends_with(Path::new("Real").join("a.lua")));
    let made = n().create_dir_link(&t.join("L"), &via).unwrap();
    assert!(
        made.stored_target.to_string_lossy().ends_with("Real"),
        "{:?}",
        made.stored_target
    );
}

#[test]
fn the_volume_supports_links_and_reports_free_space() {
    // FS-01, TESTED E19.
    use linkstone_core::platform::VolumeProbe;
    let t = TestDir::new();
    let vi = n().volume(t.path()).unwrap();
    assert!(vi.supports_links, "{vi:?}");
    assert!(!vi.is_remote);
    assert!(n().free_space(t.path()).unwrap() > 0);
    assert_eq!(n().cloud_sync(t.path()), None);
}
