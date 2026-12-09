//! Unix links of every shape at P, classified (FAILURE-MODES section 2), and the macOS
//! specifics (MAC.md 3, 4, 9): case and normalisation, flags, Finder's .DS_Store, volume,
//! processes. Runs on Linux (WSL, CI) and on the macOS runner; the macOS-only parts are
//! marked and only run there.
#![cfg(unix)]

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use linkstone_core::classify::{Context, Kind, classify};
use linkstone_core::platform::denial::{Denial, DenialReason, explain};
use linkstone_core::platform::processes::{NativeProcesses, exe_in_bundle};
use linkstone_core::platform::session::{current_user, owner};
use linkstone_core::platform::{
    Fs, Identity, LinkKind, LinkOps, Native, Node, PlatformErrorKind, ProcessProbe, VolumeProbe,
};
use linkstone_testkit::tree::{mkdir, write};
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
    let v = install.version("_retail_", "wow", "World of Warcraft.app");
    let main = v.add_account("100#1");
    Setup { install, v, main }
}

/// An account with P as a symlink storing exactly `text` (made by hand, guarded).
fn link_account(s: &Setup, name: &str, text: impl AsRef<OsStr>) -> Account {
    let a = s.v.add_account_without_settings(name);
    let p = s.v.guard().check(&a.settings());
    symlink(Path::new(text.as_ref()), &p).unwrap();
    a
}

fn ctx(s: &Setup, others: &[&Account]) -> Context {
    let paths: Vec<PathBuf> = others.iter().map(|a| a.settings()).collect();
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    Context::from_paths(&n(), Some(&s.main.settings()), &refs).unwrap()
}

fn kind(s: &Setup, a: &Account, others: &[&Account]) -> Kind {
    classify(&n(), &n(), &a.settings(), &ctx(s, others))
        .unwrap()
        .kind
}

fn stored(p: &Path) -> OsString {
    match n().inspect(p).unwrap() {
        Node::DirLink(l) => l.stored_target,
        other => panic!("not a link: {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------
// Every shape of link at P

#[test]
fn a_link_to_a_file_is_broken_and_removable_never_a_file() {
    let s = setup();
    let a = link_account(&s, "100#2", "bindings-cache.wtf");
    let node = n().inspect(&a.settings()).unwrap();
    assert!(
        matches!(&node, Node::DirLink(l) if l.target_is_dir == Some(false)),
        "{node:?}"
    );
    assert_eq!(kind(&s, &a, &[]), Kind::Broken);
    let before = Snapshot::take(a.path());
    n().remove_dir_link(&a.settings(), &stored(&a.settings()))
        .unwrap();
    assert_eq!(n().inspect(&a.settings()).unwrap(), Node::Absent);
    // The file it pointed at is untouched.
    assert_eq!(
        before.entries.get(Path::new("bindings-cache.wtf")),
        Snapshot::take(a.path())
            .entries
            .get(Path::new("bindings-cache.wtf"))
    );
}

#[test]
fn missing_self_and_loop_links_are_broken() {
    let s = setup();
    let missing = link_account(&s, "100#2", "../100#9/SavedVariables");
    let selfl = link_account(&s, "100#3", "SavedVariables");
    let a = link_account(&s, "100#4", "../100#5/SavedVariables");
    let b = link_account(&s, "100#5", "../100#4/SavedVariables");
    for acc in [&missing, &selfl, &a, &b] {
        let c = classify(&n(), &n(), &acc.settings(), &ctx(&s, &[])).unwrap();
        assert_eq!(c.kind, Kind::Broken, "{:?}", acc.name());
        assert!(c.code.is_some(), "{:?}", acc.name());
    }
}

#[test]
fn relative_and_absolute_links_to_the_main_are_shared() {
    let s = setup();
    let rel = link_account(&s, "100#2", "../100#1/SavedVariables");
    let abs = link_account(&s, "100#3", s.main.settings());
    assert_eq!(kind(&s, &rel, &[]), Kind::SharedWithMain);
    assert_eq!(kind(&s, &abs, &[]), Kind::SharedWithMain);
    match n().inspect(&rel.settings()).unwrap() {
        Node::DirLink(l) => assert_eq!(l.kind, LinkKind::Symlink { relative: true }),
        other => panic!("{other:?}"),
    }
    match n().inspect(&abs.settings()).unwrap() {
        Node::DirLink(l) => assert_eq!(l.kind, LinkKind::Symlink { relative: false }),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_link_to_a_link_is_a_chain() {
    // EX-11: #3 -> #2 -> main.
    let s = setup();
    let middle = link_account(&s, "100#2", "../100#1/SavedVariables");
    let chained = link_account(&s, "100#3", "../100#2/SavedVariables");
    let c = classify(&n(), &n(), &chained.settings(), &ctx(&s, &[&middle])).unwrap();
    assert_eq!(c.kind, Kind::SharedWithAccount);
    assert_eq!(c.other, Some(0));
    assert!(c.chain_to_main);
}

#[test]
fn a_chain_that_ends_outside() {
    // #3 -> #2 -> a folder outside the game.
    let s = setup();
    let outside = s.install.elsewhere().join("Store");
    mkdir(s.install.guard(), &outside);
    write(s.install.guard(), &outside.join("x.lua"), b"x");
    let middle = link_account(&s, "100#2", &outside);
    let chained = link_account(&s, "100#3", "../100#2/SavedVariables");
    let with_middle = classify(&n(), &n(), &chained.settings(), &ctx(&s, &[&middle])).unwrap();
    assert_eq!(with_middle.kind, Kind::SharedWithAccount);
    assert!(!with_middle.chain_to_main);
    assert_eq!(kind(&s, &chained, &[]), Kind::SharedOutside);
}

#[test]
fn an_empty_link_is_broken_removable_and_never_recreated() {
    let s = setup();
    let a = s.v.add_account_without_settings("100#2");
    let p = s.v.guard().check(&a.settings());
    let made = symlink("", &p);
    // Observed: Linux refuses an empty link text (ENOENT); macOS makes one (first macOS
    // CI run, 2026-12-09).
    if cfg!(target_os = "linux") {
        assert!(made.is_err(), "Linux refuses an empty link text");
    }
    if cfg!(target_os = "macos") {
        made.as_ref().expect("macOS makes an empty link text");
    }
    if made.is_ok() {
        // A link, with its empty text, that leads nowhere: broken (K6), never a file and
        // never absent.
        match n().inspect(&p).unwrap() {
            Node::DirLink(l) => {
                assert!(l.stored_target.is_empty());
                assert!(l.resolves_to.is_err());
                assert_eq!(l.target_path, None);
            }
            other => panic!("{other:?}"),
        }
        let c = classify(&n(), &n(), &p, &ctx(&s, &[])).unwrap();
        assert_eq!(c.kind, Kind::Broken);
        // Safe removal compares the empty text like any other.
        assert!(matches!(
            n().remove_dir_link(&p, OsStr::new("x")).unwrap_err().kind,
            PlatformErrorKind::TargetMismatch { .. }
        ));
        n().remove_dir_link(&p, OsStr::new("")).unwrap();
    }
    assert_eq!(n().inspect(&p).unwrap(), Node::Absent);
    // Linkstone never makes one: re-creating it is refused as unsupported.
    assert_eq!(
        n().recreate_dir_link(
            &p,
            LinkKind::Symlink { relative: true },
            OsStr::new(""),
            None
        )
        .unwrap_err()
        .kind,
        PlatformErrorKind::Unsupported
    );
    assert_eq!(n().inspect(&p).unwrap(), Node::Absent);
}

#[test]
fn a_very_long_dangling_link_keeps_its_text_exactly() {
    let s = setup();
    // 1000 bytes: under macOS's 1023-byte limit and Linux's 4095.
    let text: String = "../nowhere/".to_string() + &"x".repeat(989);
    assert_eq!(text.len(), 1000);
    let a = link_account(&s, "100#2", &text);
    assert_eq!(stored(&a.settings()), OsString::from(&text));
    assert_eq!(kind(&s, &a, &[]), Kind::Broken);
    // Back exactly as it was after removal.
    n().remove_dir_link(&a.settings(), OsStr::new(&text))
        .unwrap();
    let temp = a.path().join("SavedVariables.linkstone-1");
    n().recreate_dir_link(
        &temp,
        LinkKind::Symlink { relative: true },
        OsStr::new(&text),
        None,
    )
    .unwrap();
    assert_eq!(stored(&temp), OsString::from(&text));
}

#[test]
fn link_text_that_is_not_utf8_survives_inspect_recreate_and_removal() {
    let s = setup();
    let text = OsString::from_vec(vec![b'.', b'.', b'/', 0xFF, 0xFE, b'x']);
    let a = s.v.add_account_without_settings("100#2");
    let p = s.v.guard().check(&a.settings());
    if symlink(Path::new(&text), &p).is_err() {
        // APFS stores names as UTF-8 and may refuse other bytes in link text.
        eprintln!("this file system refuses non-UTF-8 link text; case not run");
        return;
    }
    assert_eq!(stored(&p).as_bytes(), text.as_bytes());
    n().remove_dir_link(&p, &text).unwrap();
    n().recreate_dir_link(&p, LinkKind::Symlink { relative: true }, &text, None)
        .unwrap();
    assert_eq!(stored(&p).as_bytes(), text.as_bytes());
    // A wrong expectation is refused and the link stays.
    assert!(matches!(
        n().remove_dir_link(&p, OsStr::new("../x"))
            .unwrap_err()
            .kind,
        PlatformErrorKind::TargetMismatch { .. }
    ));
    assert!(matches!(n().inspect(&p).unwrap(), Node::DirLink(_)));
}

#[test]
fn removal_never_touches_a_real_folder_or_file_at_that_name() {
    let s = setup();
    let before = Snapshot::take(s.main.path());
    for p in [s.main.settings(), s.main.path().join("cache.md5")] {
        assert_eq!(
            n().remove_dir_link(&p, OsStr::new("x")).unwrap_err().kind,
            PlatformErrorKind::NotALink
        );
    }
    assert_same(&before, &Snapshot::take(s.main.path()));
}

// ---------------------------------------------------------------------------------------
// Identity, case and normalisation

#[test]
fn identity_is_the_same_through_another_spelling_of_the_path() {
    // Stand-in for an APFS firmlink (/Applications and /System/Volumes/Data/Applications):
    // a folder reached through a linked parent has the same (st_dev, st_ino).
    let s = setup();
    let via = s.install.elsewhere().join("Applications");
    symlink(s.install.root(), s.install.guard().check(&via)).unwrap();
    let direct = s.main.settings();
    let other = via
        .join("_retail_")
        .join("WTF")
        .join("Account")
        .join("100#1")
        .join("SavedVariables");
    assert_eq!(
        n().identity(&direct).unwrap(),
        n().identity(&other).unwrap()
    );

    // A game binary inside its bundle is matched by identity whichever spelling is used.
    // (FakeInstall leaves an executable placeholder named after the version's exe, so
    // the bundle here has a name of its own.)
    let bundle = s.v.path().join("Game.app");
    let macos = bundle.join("Contents").join("MacOS");
    mkdir(s.install.guard(), &bundle);
    mkdir(s.install.guard(), &bundle.join("Contents"));
    mkdir(s.install.guard(), &macos);
    write(s.install.guard(), &macos.join("World of Warcraft"), b"");
    let exe_via = via
        .join("_retail_")
        .join("Game.app")
        .join("Contents")
        .join("MacOS")
        .join("World of Warcraft");
    assert!(exe_in_bundle(&exe_via, &bundle, &n()));
    let other_bundle = s.v.path().join("Other.app");
    mkdir(s.install.guard(), &other_bundle);
    assert!(!exe_in_bundle(&exe_via, &other_bundle, &n()));
}

#[test]
fn case_sensitivity_matches_what_the_volume_does() {
    // APFS (macOS default) answers false, Linux file systems true.
    let s = setup();
    let d = s.main.settings();
    let sensitive = n().case_sensitive_dir(&d).unwrap();
    let upper = d.join("WEAKAURAS.LUA");
    assert_eq!(
        sensitive,
        !upper.exists(),
        "pathconf disagrees with the volume"
    );
    if cfg!(target_os = "macos") {
        eprintln!("macOS volume case-sensitive: {sensitive}");
    } else {
        assert!(sensitive);
    }
}

#[test]
fn two_spellings_of_one_name_are_one_folder_by_identity() {
    // "é" composed (NFC) and decomposed (NFD). APFS keeps the name as written and, on a
    // case-insensitive volume, finds it by either spelling; Linux treats them as two
    // names. Either way the core compares folders by identity, never by name, and a
    // listing returns each folder once, under its stored spelling.
    let s = setup();
    let nfc = "Gar\u{e9}";
    let nfd = "Gare\u{301}";
    let a = s.v.add_account(nfc);
    let listed: Vec<OsString> = n()
        .read_dir(&s.v.accounts_dir())
        .unwrap()
        .into_iter()
        .map(|e| e.name)
        .filter(|n| n.to_string_lossy().starts_with("Gar"))
        .collect();
    assert_eq!(listed, vec![OsString::from(nfc)]);
    let other_spelling = s.v.accounts_dir().join(nfd);
    match n().identity(&other_spelling) {
        Ok(id) => assert_eq!(id, n().identity(a.path()).unwrap()),
        Err(e) => {
            assert!(e.is_not_found());
            assert!(!cfg!(target_os = "macos") || n().case_sensitive_dir(a.path()).unwrap());
        }
    }
}

// ---------------------------------------------------------------------------------------
// Permissions and flags

#[test]
fn a_folder_without_write_permission_is_explained() {
    use std::os::unix::fs::PermissionsExt;
    if current_user().unwrap().elevated {
        eprintln!("running as root: permissions are not enforced; not run");
        return;
    }
    let s = setup();
    let p = s.main.settings();
    assert_eq!(
        explain(&p).unwrap(),
        DenialReason::Diagnosed {
            denial: Denial::Unknown
        }
    );
    let folder = s.main.path().to_path_buf();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    let result = explain(&p);
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        result.unwrap(),
        DenialReason::Diagnosed {
            denial: Denial::NoPermission
        }
    );
}

#[test]
fn the_owner_of_what_this_process_makes_is_this_user() {
    let s = setup();
    assert_eq!(owner(s.main.path()).unwrap(), current_user().unwrap().user);
}

/// Sets and clears BSD flags on paths, clearing them again on drop so the temp folder
/// can be removed.
#[cfg(target_os = "macos")]
struct Flags(Vec<PathBuf>);

#[cfg(target_os = "macos")]
impl Flags {
    fn set(&mut self, p: &Path, flags: u32) {
        let c = std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap();
        // SAFETY: NUL-terminated; lchflags acts on the object itself.
        assert_eq!(unsafe { libc::lchflags(c.as_ptr(), flags) }, 0);
        self.0.push(p.to_path_buf());
    }
}

#[cfg(target_os = "macos")]
impl Drop for Flags {
    fn drop(&mut self) {
        for p in &self.0 {
            let c = std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap();
            // SAFETY: as above.
            unsafe {
                libc::lchflags(c.as_ptr(), 0);
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
#[allow(unsafe_code)]
fn the_locked_flag_is_read_only_explained_and_clearable() {
    use linkstone_core::platform::unix::UF_IMMUTABLE;
    let s = setup();
    let file = s.main.path().join("bindings-cache.wtf");
    let mut flags = Flags(Vec::new());
    flags.set(&file, UF_IMMUTABLE);
    let info = n().file_info(&file).unwrap();
    assert!(info.attributes.read_only);
    assert_eq!(
        explain(&file).unwrap(),
        DenialReason::Locked { at: file.clone() }
    );
    assert!(n().clear_read_only(&file, info.identity).unwrap());
    assert!(!n().file_info(&file).unwrap().attributes.read_only);

    // A locked link is removed by clearing the flag on the link only (PM-03).
    let shared = s.v.shared_account("100#2", &s.main);
    flags.set(&shared.settings(), UF_IMMUTABLE);
    let main_before = Snapshot::take(&s.main.settings());
    let removed = n()
        .remove_dir_link(&shared.settings(), &stored(&shared.settings()))
        .unwrap();
    assert!(removed.cleared_read_only);
    assert_same(&main_before, &Snapshot::take(&s.main.settings()));
}

// ---------------------------------------------------------------------------------------
// Finder's .DS_Store, volume, processes

#[test]
fn a_ds_store_alone_does_not_make_a_folder_hold_settings_on_macos() {
    let s = setup();
    let a = s.v.empty_settings_account("100#2");
    write(s.v.guard(), &a.settings().join(".DS_Store"), b"finder");
    let expected = if cfg!(target_os = "macos") {
        Kind::RealEmpty
    } else {
        Kind::RealWithContent
    };
    assert_eq!(kind(&s, &a, &[]), expected);
    // Restore manifests leave it out on macOS (Finder rewrites it).
    let item = linkstone_core::restore::describe(
        &n(),
        &a.settings(),
        linkstone_core::model::EncodedPath::new("x"),
        "x",
    )
    .unwrap();
    assert_eq!(item.files, if cfg!(target_os = "macos") { 0 } else { 1 });
}

#[test]
fn the_temp_folder_volume_supports_links_and_has_space() {
    let s = setup();
    let vi = n().volume(s.install.root()).unwrap();
    eprintln!("temp volume: {vi:?}");
    assert!(vi.supports_links, "{vi:?}");
    assert!(!vi.is_remote);
    assert!(n().free_space(s.install.root()).unwrap() > 0);
    if cfg!(target_os = "macos") {
        assert_eq!(vi.fs_name.to_ascii_lowercase(), "apfs");
    }
}

#[test]
fn this_test_process_is_in_the_native_process_list() {
    let me = std::env::current_exe().unwrap();
    let list = NativeProcesses.running_processes().unwrap();
    let mine = n().identity(&me).unwrap();
    assert!(
        list.iter()
            .filter_map(|p| p.exe.as_deref())
            .any(|e| n().identity(e).is_ok_and(|id| id == mine)),
        "{} processes listed, none is this test",
        list.len()
    );
}
