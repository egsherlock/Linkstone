//! Streamed hashing and copying (CP-05, CP-09, CP-14, I-11, FS-13).
#![cfg(windows)]

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use linkstone_core::platform::{Fs, Identity, Native, PlatformErrorKind, STREAM_CHUNK, digest_of};
use linkstone_core::restore::sha256_hex;
use linkstone_testkit::raw::set_read_only;
use linkstone_testkit::tree::{junction, mkdir, write};
use linkstone_testkit::{FaultyPlatform, Snapshot, TestDir, assert_same, ops};

fn n() -> Native {
    Native::default()
}

fn bytes(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

#[test]
fn digests_match_the_whole_file_path() {
    let t = TestDir::new();
    for (i, len) in [
        0,
        1,
        4096,
        STREAM_CHUNK - 1,
        STREAM_CHUNK,
        STREAM_CHUNK + 1,
        3 * STREAM_CHUNK + 12345,
    ]
    .into_iter()
    .enumerate()
    {
        let p = t.join(format!("f{i}"));
        let data = bytes(len, i as u64 + 7);
        write(t.guard(), &p, &data);
        let d = n().hash_file(&p).unwrap();
        assert_eq!(d.len, len as u64);
        assert_eq!(d, digest_of(&n().read_file(&p).unwrap()), "len {len}");
        assert_eq!(d.sha256, sha256_hex(&data));
    }
}

#[test]
fn a_streamed_copy_writes_fresh_and_reports_what_it_wrote() {
    // CP-09: a read-only source gives a copy with normal attributes.
    let t = TestDir::new();
    let src = t.join("bindings-cache.wtf");
    let data = bytes(2 * STREAM_CHUNK + 99, 3);
    write(t.guard(), &src, &data);
    set_read_only(&src, true).unwrap();
    let src_before = Snapshot::take(t.path());
    let key = Path::new("bindings-cache.wtf");
    let dst = t.join("bindings-cache.wtf.linkstone-1.tmp");
    let copied = n().copy_file_fresh(&src, &dst).unwrap();
    assert_eq!(copied.digest, n().hash_file(&src).unwrap());
    assert_eq!(copied.identity, n().identity_no_follow(&dst).unwrap());
    assert_eq!(n().read_file(&dst).unwrap(), data);
    let info = n().file_info(&dst).unwrap();
    assert!(!info.attributes.read_only && !info.attributes.hidden);
    assert!(n().file_info(&src).unwrap().attributes.read_only);
    // The source is untouched.
    assert_eq!(
        Snapshot::take(t.path()).entries.get(key),
        src_before.entries.get(key)
    );
    set_read_only(&src, false).unwrap();
}

#[test]
fn an_existing_destination_is_refused_and_untouched() {
    let t = TestDir::new();
    let src = t.join("src");
    let dst = t.join("dst");
    write(t.guard(), &src, b"new");
    write(t.guard(), &dst, b"old");
    let before = Snapshot::take(t.path());
    assert_eq!(
        n().copy_file_fresh(&src, &dst).unwrap_err().kind,
        PlatformErrorKind::AlreadyExists
    );
    assert_same(&before, &Snapshot::take(t.path()));
}

#[test]
fn links_and_folders_are_refused_never_followed() {
    let t = TestDir::new();
    let real = t.join("real");
    mkdir(t.guard(), &real);
    write(t.guard(), &real.join("f"), b"x");
    let link = t.join("link");
    junction(t.guard(), &link, &real);
    for p in [&real, &link] {
        assert_eq!(
            n().hash_file(p).unwrap_err().kind,
            PlatformErrorKind::BadPath
        );
        assert_eq!(
            n().copy_file_fresh(p, &t.join("out")).unwrap_err().kind,
            PlatformErrorKind::BadPath
        );
    }
    let file_link = t.join("file link");
    if std::os::windows::fs::symlink_file(
        linkstone_testkit::tree::os_path(&real.join("f")),
        linkstone_testkit::tree::os_path(&file_link),
    )
    .is_ok()
    {
        assert_eq!(
            n().hash_file(&file_link).unwrap_err().kind,
            PlatformErrorKind::BadPath
        );
    }
    assert!(!t.path().join("out").exists());
}

#[test]
fn odd_names_hash_and_copy() {
    let t = TestDir::new();
    let mut names: Vec<OsString> = ["trailing dot.", "trailing space ", "CON", "#[x] %TEMP%"]
        .iter()
        .map(OsString::from)
        .collect();
    names.push(OsString::from_wide(&[0x41, 0xD800, 0x42]));
    for (i, name) in names.iter().enumerate() {
        let src = t.path().join(name);
        let data = bytes(1000 + i, i as u64 + 1);
        write(t.guard(), &src, &data);
        let mut out = name.clone();
        out.push(".copy");
        let dst = t.path().join(out);
        let c = n().copy_file_fresh(&src, &dst).unwrap();
        assert_eq!(c.digest, n().hash_file(&src).unwrap(), "{name:?}");
        assert_eq!(n().read_file(&dst).unwrap(), data);
    }
}

#[test]
fn a_copy_failing_part_way_leaves_a_partial_file_the_caller_can_remove() {
    // CP-04, I-11: the caller named the destination, finds it, reads its identity,
    // removes it.
    let t = TestDir::new();
    let src = t.join("src");
    write(t.guard(), &src, &bytes(3 * STREAM_CHUNK, 9));
    let dst = t.join("dst.linkstone-1.tmp");
    let faulty = Arc::new(FaultyPlatform::native());
    faulty.inject_partial_copy(1, PlatformErrorKind::DiskFull);
    let e = faulty.copy_file_fresh(&src, &dst).unwrap_err();
    assert_eq!(e.kind, PlatformErrorKind::DiskFull);
    let info = n().file_info(&dst).unwrap();
    assert_eq!(info.len, (3 * STREAM_CHUNK / 2) as u64);
    n().remove_own_file(&dst, n().identity_no_follow(&dst).unwrap())
        .unwrap();
    // The second call is not affected.
    faulty.copy_file_fresh(&src, &dst).unwrap();
    let names: Vec<&str> = faulty.log().iter().map(|c| c.op).collect();
    assert_eq!(names, vec![ops::COPY_FILE_FRESH, ops::COPY_FILE_FRESH]);
    faulty.hash_file(&src).unwrap();
    assert_eq!(faulty.log().last().unwrap().op, ops::HASH_FILE);
}

/// 500 files, 120 MB, largest 15 MB. Run with
/// `cargo test -p linkstone-core --test streaming -- --ignored --nocapture` (add
/// `--release` for the release build).
#[test]
#[ignore = "timing, run by hand"]
fn hash_speed_on_a_main_sized_folder() {
    let t = TestDir::new();
    let dir = t.join("SavedVariables");
    mkdir(t.guard(), &dir);
    let total: usize = 120 * 1024 * 1024;
    let largest = 15 * 1024 * 1024;
    let each = (total - largest) / 499;
    let mut paths: Vec<PathBuf> = Vec::new();
    for i in 0..500 {
        let len = if i == 0 { largest } else { each };
        let p = dir.join(format!("Addon{i:03}.lua"));
        write(t.guard(), &p, &bytes(len, i as u64 + 11));
        paths.push(p);
    }
    let start = Instant::now();
    let mut sum = 0u64;
    for p in &paths {
        sum += n().hash_file(p).unwrap().len;
    }
    let streamed = start.elapsed();
    let start = Instant::now();
    for p in &paths {
        let _ = digest_of(&n().read_file(p).unwrap());
    }
    let whole = start.elapsed();
    eprintln!(
        "hashed {} files, {:.1} MB: hash_file {:.2} s, read_file + hash {:.2} s",
        paths.len(),
        sum as f64 / 1_048_576.0,
        streamed.as_secs_f64(),
        whole.as_secs_f64()
    );
}
