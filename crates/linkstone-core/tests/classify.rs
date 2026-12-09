//! K0-K9 classification on fake installs (FAILURE-MODES section 2, test list item 1),
//! the I-2 walk (items 2 and 3), and the old-tool setup's raw facts (item 4).
#![cfg(windows)]

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use linkstone_core::CoreError;
use linkstone_core::classify::{Context, Kind, classify, require_real_path};
use linkstone_core::platform::{CreatedLink, LinkOps, Native, Node, PlatformError, RemovedLink};
use linkstone_testkit::{Account, FakeInstall, Snapshot, Version, assert_same};

fn n() -> Native {
    Native::default()
}

struct Setup {
    install: FakeInstall,
    v: Version,
    main: Account,
}

fn setup() -> Setup {
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let main = v.add_account("123456789#1");
    Setup { install, v, main }
}

fn ctx(s: &Setup, others: &[&Account]) -> Context {
    let paths: Vec<PathBuf> = others.iter().map(|a| a.settings()).collect();
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    Context::from_paths(&n(), Some(&s.main.settings()), &refs).unwrap()
}

fn kind_of(s: &Setup, acc: &Account, others: &[&Account]) -> Kind {
    classify(&n(), &n(), &acc.settings(), &ctx(s, others))
        .unwrap()
        .kind
}

#[test]
fn k0_absent() {
    let s = setup();
    let a = s.v.add_account_without_settings("123456789#2");
    assert_eq!(kind_of(&s, &a, &[]), Kind::Absent);
}

#[test]
fn k1_and_k2_real_folders() {
    let s = setup();
    let full = s.v.add_account("123456789#2");
    let empty = s.v.empty_settings_account("123456789#3");
    let c = classify(&n(), &n(), &full.settings(), &ctx(&s, &[])).unwrap();
    assert_eq!(c.kind, Kind::RealWithContent);
    assert_eq!(c.contents.unwrap().files, 3);
    assert_eq!(kind_of(&s, &empty, &[]), Kind::RealEmpty);
    // Empty sub-folders are still empty (no files at any depth).
    let sub = empty.settings().join("sub");
    linkstone_testkit::tree::mkdir(s.v.guard(), &sub);
    assert_eq!(kind_of(&s, &empty, &[]), Kind::RealEmpty);
    // One file deep down makes it K1.
    linkstone_testkit::tree::write(s.v.guard(), &sub.join("x.lua"), b"x");
    assert_eq!(kind_of(&s, &empty, &[]), Kind::RealWithContent);
}

#[test]
fn a_real_folder_holding_only_a_link_is_never_empty() {
    let s = setup();
    let a = s.v.empty_settings_account("123456789#2");
    linkstone_testkit::tree::junction(
        s.v.guard(),
        &a.settings().join("nested"),
        &s.main.settings(),
    );
    assert_eq!(kind_of(&s, &a, &[]), Kind::RealWithContent);
}

#[test]
fn k3_every_stored_form_of_the_main() {
    // EX-01, TESTED E5, E11, E14.
    let s = setup();
    let plain = s.v.shared_account("123456789#2", &s.main);
    let old =
        s.v.old_tool_shared_account("123456789#3", &s.main, "20240101_120000");
    let empty_print = s.v.empty_print_name_account("123456789#4", &s.main);
    let upper = s.v.upper_case_target_account("123456789#5", &s.main);
    let vol =
        s.v.volume_id_target_account("123456789#6", &s.main)
            .unwrap();
    let mut accounts = vec![plain, old, empty_print, upper, vol];
    if let Some(short) = s.v.short_name_target_account("123456789#7", &s.main) {
        accounts.push(short);
    }
    for a in &accounts {
        assert_eq!(kind_of(&s, a, &[]), Kind::SharedWithMain, "{:?}", a.name());
    }
}

#[test]
fn k3_through_a_directory_symlink_when_the_os_allows_it() {
    // EX-13.
    let s = setup();
    match s.v.dir_symlink_account("123456789#2", &s.main) {
        Some(a) => assert_eq!(kind_of(&s, &a, &[]), Kind::SharedWithMain),
        None => eprintln!("no Developer Mode: EX-13 live case not run"),
    }
}

#[test]
fn k4_shared_with_another_account_and_the_chain() {
    // EX-03, EX-04, EX-11.
    let s = setup();
    let old_main = s.v.add_account("123456789#2");
    let to_old = s.v.shared_account("123456789#3", &old_main);
    let c = classify(&n(), &n(), &to_old.settings(), &ctx(&s, &[&old_main])).unwrap();
    assert_eq!(c.kind, Kind::SharedWithAccount);
    assert_eq!(c.other, Some(0));
    assert!(!c.chain_to_main);

    // Chain: #5 -> #4 -> main. Resolves to M, but its first hop is #4's link.
    let middle = s.v.shared_account("123456789#4", &s.main);
    let chained = s.v.shared_account("123456789#5", &middle);
    let c = classify(
        &n(),
        &n(),
        &chained.settings(),
        &ctx(&s, &[&old_main, &middle]),
    )
    .unwrap();
    assert_eq!(c.kind, Kind::SharedWithAccount);
    assert_eq!(c.other, Some(1));
    assert!(c.chain_to_main);
}

#[test]
fn k5_shared_with_a_folder_outside() {
    // EX-16.
    let s = setup();
    let (a, outside) = s.v.outside_shared_account("123456789#2");
    let c = classify(&n(), &n(), &a.settings(), &ctx(&s, &[])).unwrap();
    assert_eq!(c.kind, Kind::SharedOutside);
    assert!(
        c.link()
            .unwrap()
            .target_path
            .as_ref()
            .unwrap()
            .ends_with(outside.strip_prefix(s.install.test_dir().path()).unwrap())
    );
}

#[test]
fn k6_every_broken_form() {
    // EX-05, EX-12, TESTED E4, E5, E6, E18.
    let s = setup();
    let gone = s.v.broken_link_account("123456789#2");
    let selfl = s.v.self_link_account("123456789#3");
    let (la, lb) = s.v.loop_accounts("123456789#4", "123456789#5");
    let rel = s.v.relative_junction_account("123456789#6", &s.main);
    let file = s.v.link_to_file_account("123456789#7");
    for (a, code) in [
        (&gone, None),
        (&selfl, Some(1921)),
        (&la, Some(1921)),
        (&lb, Some(1921)),
        (&rel, Some(123)),
        (&file, Some(267)),
    ] {
        let c = classify(&n(), &n(), &a.settings(), &ctx(&s, &[])).unwrap();
        assert_eq!(c.kind, Kind::Broken, "{:?}", a.name());
        if let Some(code) = code {
            assert_eq!(c.code, Some(code), "{:?}", a.name());
        } else {
            assert!(matches!(c.code, Some(2 | 3)));
        }
    }
}

#[test]
fn k7_files() {
    // EX-14.
    let s = setup();
    let stray = s.v.stray_file_account("123456789#2");
    assert_eq!(kind_of(&s, &stray, &[]), Kind::File);
    if let Some(fl) = s.v.file_symlink_account("123456789#3") {
        assert_eq!(kind_of(&s, &fl, &[]), Kind::File);
    }
}

/// Real platform, except `inspect` on one path returns a chosen node.
struct Faked {
    at: PathBuf,
    node: Node,
}

impl LinkOps for Faked {
    fn create_dir_link(&self, t: &Path, target: &Path) -> Result<CreatedLink, PlatformError> {
        n().create_dir_link(t, target)
    }
    fn inspect(&self, path: &Path) -> Result<Node, PlatformError> {
        if path == self.at {
            Ok(self.node.clone())
        } else {
            n().inspect(path)
        }
    }
    fn remove_dir_link(&self, l: &Path, e: &OsStr) -> Result<RemovedLink, PlatformError> {
        n().remove_dir_link(l, e)
    }
    fn recreate_dir_link(
        &self,
        temp: &Path,
        kind: linkstone_core::platform::LinkKind,
        stored: &OsStr,
        print: Option<&OsStr>,
    ) -> Result<linkstone_core::platform::RecreatedLink, PlatformError> {
        n().recreate_dir_link(temp, kind, stored, print)
    }
}

#[test]
fn k8_other_reparse_points_and_volume_roots() {
    // EX-15. Cloud and dedup tags cannot be made without privileges, so the read is
    // faked; a junction to a volume root would lead outside the test folder, so its
    // facts are faked too.
    let s = setup();
    let a = s.v.add_account_without_settings("123456789#2");
    let cloud = Faked {
        at: a.settings(),
        node: Node::OtherReparse {
            tag: 0x9000_601A,
            directory: true,
        },
    };
    let c = classify(&cloud, &n(), &a.settings(), &ctx(&s, &[])).unwrap();
    assert_eq!(c.kind, Kind::OtherReparse);

    let shared = s.v.shared_account("123456789#3", &s.main);
    let mut info = match n().inspect(&shared.settings()).unwrap() {
        Node::DirLink(l) => l,
        other => panic!("{other:?}"),
    };
    info.volume_root_target = true;
    let mount = Faked {
        at: shared.settings(),
        node: Node::DirLink(info),
    };
    let c = classify(&mount, &n(), &shared.settings(), &ctx(&s, &[])).unwrap();
    assert_eq!(c.kind, Kind::OtherReparse);
}

#[test]
fn k9_unreadable() {
    // PM-01: access denied or a sharing violation on the read itself. A deny ACL is not
    // built here; the read is faked.
    let s = setup();
    let a = s.v.add_account("123456789#2");
    let denied = Faked {
        at: a.settings(),
        node: Node::Unreadable { code: 5 },
    };
    let c = classify(&denied, &n(), &a.settings(), &ctx(&s, &[])).unwrap();
    assert_eq!(c.kind, Kind::Unreadable);
    assert_eq!(c.code, Some(5));
}

#[test]
fn classification_never_changes_anything() {
    let s = setup();
    s.v.shared_account("123456789#2", &s.main);
    s.v.broken_link_account("123456789#3");
    s.v.self_link_account("123456789#4");
    s.v.outside_shared_account("123456789#5");
    s.v.stray_file_account("123456789#6");
    let before = Snapshot::take(s.install.test_dir().path());
    for name in [
        "123456789#1",
        "123456789#2",
        "123456789#3",
        "123456789#4",
        "123456789#5",
        "123456789#6",
    ] {
        let a = s.v.account(name);
        classify(&n(), &n(), &a.settings(), &ctx(&s, &[])).unwrap();
    }
    assert_same(&before, &Snapshot::take(s.install.test_dir().path()));
}

#[test]
fn an_account_folder_that_is_a_link_is_refused_and_nothing_changes() {
    // Test list item 2, EX-09, TESTED E20.
    let s = setup();
    let alt = s.v.account_folder_link("123456789#2", &s.main);
    let before = Snapshot::take(s.install.test_dir().path());
    // Looking at P alone is the trap: it says "real folder with content" ...
    assert_eq!(kind_of(&s, &alt, &[]), Kind::RealWithContent);
    // ... so the walk must run first, and it refuses.
    let e = require_real_path(&n(), alt.path(), s.v.path()).unwrap_err();
    assert!(
        matches!(e, CoreError::MovedByAnotherTool { ref at } if at == alt.path()),
        "{e:?}"
    );
    require_real_path(&n(), s.main.path(), s.v.path()).unwrap();
    assert_same(&before, &Snapshot::take(s.install.test_dir().path()));
}

#[test]
fn a_linked_wtf_or_account_folder_refuses_the_version() {
    // Test list item 3, EX-10.
    use linkstone_testkit::tree::{junction, mkdir};
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let main = v.add_account("123456789#1");
    // Move `Account` aside by hand and link it back, as a user moving it to another
    // drive would (built fresh: the kit never moves things).
    let v2 = install.version("_classic_", "wow_classic", "WowClassic.exe");
    let elsewhere = install.elsewhere().join("Account");
    mkdir(install.guard(), &elsewhere);
    mkdir(install.guard(), &elsewhere.join("123456789#1"));
    let account_link = v2.path().join("WTF").join("Account2");
    junction(install.guard(), &account_link, &elsewhere);
    let e = require_real_path(&n(), &account_link.join("123456789#1"), v2.path()).unwrap_err();
    assert!(matches!(e, CoreError::MovedByAnotherTool { .. }));
    require_real_path(&n(), main.path(), v.path()).unwrap();
}

#[test]
fn old_tool_setup_shows_the_link_and_leaves_the_backup_folder_alone() {
    // Test list item 4 (the raw facts; adoption itself is the engine's).
    let s = setup();
    let a =
        s.v.old_tool_shared_account("123456789#2", &s.main, "20240101_120000");
    let before = Snapshot::take(a.path());
    assert_eq!(kind_of(&s, &a, &[]), Kind::SharedWithMain);
    let backup = a.path().join("SavedVariables_backup_20240101_120000");
    assert!(matches!(
        n().inspect(&backup).unwrap(),
        Node::Directory { .. }
    ));
    assert_same(&before, &Snapshot::take(a.path()));
}

#[test]
fn context_skips_absent_accounts_and_a_missing_main() {
    let s = setup();
    let absent = s.v.add_account_without_settings("123456789#2");
    let c = Context::from_paths(&n(), Some(&absent.settings()), &[&absent.settings()]).unwrap();
    assert_eq!(c.main, None);
    assert!(c.others.is_empty());
    // With no main, a link to the would-be main is K4 if it is listed, else K5.
    let linked = s.v.shared_account("123456789#3", &s.main);
    let none = Context::from_paths(&n(), None, &[&s.main.settings()]).unwrap();
    assert_eq!(
        classify(&n(), &n(), &linked.settings(), &none)
            .unwrap()
            .kind,
        Kind::SharedWithAccount
    );
    let empty = Context::default();
    assert_eq!(
        classify(&n(), &n(), &linked.settings(), &empty)
            .unwrap()
            .kind,
        Kind::SharedOutside
    );
}
