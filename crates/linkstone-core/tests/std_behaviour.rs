//! Pins what the Rust standard library actually does on this Windows (FAILURE-MODES
//! section 7). The core relies on none of it; these tests exist so that a change in std
//! is noticed. Each test records the observed behaviour as an assertion.
#![cfg(windows)]

use linkstone_core::platform::{LinkOps, Native, Node};
use linkstone_testkit::TestDir;
use linkstone_testkit::raw::{nt_target, set_mount_point, set_read_only};
use linkstone_testkit::tree::{junction, mkdir, os_path, write};

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "pinning std::fs::rename's behaviour, FAILURE-MODES 7; never used by the core"
)]
fn std_rename_replaces_an_existing_file() {
    let t = TestDir::new();
    let a = t.join("a");
    let b = t.join("b");
    write(t.guard(), &a, b"A");
    write(t.guard(), &b, b"B");
    std::fs::rename(&a, &b).unwrap();
    assert_eq!(std::fs::read(&b).unwrap(), b"A");
    assert!(!a.exists());
}

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "pinning std::fs::copy's behaviour, FAILURE-MODES 7 and CP-09"
)]
fn std_copy_carries_the_read_only_attribute() {
    let t = TestDir::new();
    let a = t.join("a");
    write(t.guard(), &a, b"A");
    set_read_only(&a, true).unwrap();
    let b = t.join("b");
    std::fs::copy(&a, &b).unwrap();
    assert!(std::fs::metadata(&b).unwrap().permissions().readonly());
    set_read_only(&a, false).unwrap();
    set_read_only(&b, false).unwrap();
}

#[test]
fn std_symlink_metadata_reports_a_junction_as_a_symlink() {
    // Observed: true. The core does not rely on it (it reads the reparse tag).
    let t = TestDir::new();
    let target = t.join("target");
    mkdir(t.guard(), &target);
    let link = t.join("link");
    junction(t.guard(), &link, &target);
    let md = std::fs::symlink_metadata(&link).unwrap();
    assert!(md.file_type().is_symlink());
    assert!(!md.file_type().is_dir());
}

#[test]
fn std_read_link_on_a_junction_returns_the_substitute_name_without_its_prefix() {
    // Observed: the substitute name with its `\??\` prefix removed, never the print name.
    // The core reads the stored names itself.
    let t = TestDir::new();
    let target = t.join("target");
    mkdir(t.guard(), &target);
    let link = t.join("link");
    mkdir(t.guard(), &link);
    let print: Vec<u16> = "PRINT NAME".encode_utf16().collect();
    set_mount_point(&link, &nt_target(&target), &print).unwrap();
    let read = std::fs::read_link(&link).unwrap();
    let stored = match Native::default().inspect(&link).unwrap() {
        Node::DirLink(l) => l.stored_target,
        other => panic!("{other:?}"),
    };
    let without_prefix = stored.to_string_lossy().replacen(r"\??\", "", 1);
    assert_eq!(
        read.to_string_lossy(),
        without_prefix,
        "std returned {read:?}"
    );
}

#[test]
fn std_metadata_on_a_broken_link_fails_with_not_found() {
    // Matches TESTED E4 (follow-open gives 2 or 3).
    let t = TestDir::new();
    let link = t.join("broken");
    junction(t.guard(), &link, &t.path().join("gone"));
    let e = std::fs::metadata(&link).unwrap_err();
    assert!(matches!(e.raw_os_error(), Some(2 | 3)), "{e:?}");
    // And a plain "exists" check says false here (unlike .NET's Directory.Exists, E4).
    assert!(!link.exists());
    assert!(std::fs::symlink_metadata(&link).is_ok());
}

#[test]
fn std_adds_the_long_path_prefix_itself_for_long_absolute_paths() {
    // Observed: std's own path conversion adds \\?\ to long absolute paths, so a
    // 300-character path works without it. The core adds the prefix itself anyway (I-10).
    let t = TestDir::new();
    let mut deep = t.path().to_path_buf();
    while deep.as_os_str().len() < 300 {
        deep.push("a fairly long folder name for the test");
        std::fs::create_dir(&deep).unwrap();
    }
    std::fs::write(deep.join("f.txt"), b"x").unwrap();
    assert_eq!(std::fs::read(deep.join("f.txt")).unwrap(), b"x");
}

#[test]
fn std_without_the_prefix_trims_a_trailing_dot() {
    // FS-09, TESTED E13: a name ending in a dot is created with the prefix, and a plain
    // short path without it reaches a different (trimmed) name.
    let t = TestDir::new();
    let dotted = t.join("name.");
    std::fs::create_dir(os_path(&dotted)).unwrap();
    std::fs::write(os_path(&dotted.join("f")), b"x").unwrap();
    // Without the prefix "name." is read as "name", which does not exist.
    assert!(std::fs::read(dotted.join("f")).is_err());
    assert!(std::fs::read(os_path(&dotted.join("f"))).is_ok());
}
