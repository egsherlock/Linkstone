//! "Back up everything now" on fake installs built by the test kit in temp folders. The
//! destination is always inside the same test folder, so the kit's guard applies.
//!
//! Runs on Windows, Linux and macOS. The test kit's `junction` makes a junction on
//! Windows and a symlink with absolute text on Unix; cases that exist on one family only
//! are gated one by one with the reason beside them.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use jiff::Timestamp;
use linkstone_backup::{
    BackupOutcome, BackupPlan, Blocker, End, HOW_TO_FILE, LinkRole, MANIFEST_FILE, Manifest,
    NativeTimes, Parts, Reason, Request, SetTimes, SkipReason, plan, run,
};
use linkstone_core::platform::{
    CopiedFile, CreatedLink, DirEntry, FileDigest, FileIdentity, FileInfo, FileLock, Fs, LinkKind,
    LinkOps, Native, Node, PlatformError, PlatformErrorKind, RecreatedLink, RemovedLink,
    VolumeInfo, VolumeProbe,
};
use linkstone_testkit::portable::set_read_only;
use linkstone_testkit::tree::{junction, mkdir, write};
use linkstone_testkit::{Account, FakeClock, FakeInstall, Fault, FaultyPlatform, Version, ops};

// ---------------------------------------------------------------------------------------
// Fixture

struct Fx {
    install: FakeInstall,
    v: Version,
    dest: PathBuf,
}

impl Fx {
    fn new(build: impl FnOnce(&Version, &FakeInstall)) -> Fx {
        let install = FakeInstall::new();
        let v = install.version("_retail_", "wow", "Wow.exe");
        build(&v, &install);
        let dest = install.test_dir().join("Backups");
        mkdir(install.guard(), &dest);
        Fx { install, v, dest }
    }

    fn simple() -> Fx {
        Fx::new(|v, _| {
            let main = v.add_account("123456789#1");
            main.add_character("Argent Dawn", "Zoë");
            v.add_account("123456789#2");
        })
    }

    fn request(&self) -> Request {
        Request {
            version_folder: self.v.path().to_path_buf(),
            destination_parent: self.dest.clone(),
            label: "Retail".into(),
            game_running: false,
            account_labels: vec![
                ("123456789#1".into(), "WoW1".into()),
                ("123456789#2".into(), "WoW2".into()),
            ],
            backup_id: "backup-test-1".into(),
            reason: Reason::ByHand,
        }
    }

    fn src_wtf(&self) -> PathBuf {
        self.v.path().join("WTF")
    }

    /// Every entry of the destination folder, by name.
    fn dest_names(&self) -> Vec<String> {
        let mut v: Vec<String> = Native::default()
            .read_dir(&self.dest)
            .unwrap()
            .into_iter()
            .map(|e| e.name.to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }
}

fn clock() -> FakeClock {
    FakeClock::default()
}

struct Env {
    native: Native,
    clock: FakeClock,
    times: NativeTimes,
}

impl Env {
    fn new() -> Env {
        Env {
            native: Native::default(),
            clock: clock(),
            times: NativeTimes,
        }
    }
    fn parts(&self) -> Parts<'_> {
        Parts {
            fs: &self.native,
            links: &self.native,
            identity: &self.native,
            volumes: &self.native,
            clock: &self.clock,
            times: &self.times,
        }
    }
}

fn backup(fx: &Fx) -> (BackupPlan, BackupOutcome) {
    let env = Env::new();
    let p = plan(&env.parts(), &fx.request());
    assert!(p.can_run(), "blockers: {:?}", p.blockers);
    let o = run(&env.parts(), &p, &mut |_| {}, &|| false);
    (p, o)
}

// ---------------------------------------------------------------------------------------
// Listings: names, kinds, sizes, hashes, times, attributes; links never followed

#[derive(Debug, Clone, PartialEq, Eq)]
enum Item {
    Dir {
        modified: Option<Timestamp>,
    },
    File {
        len: u64,
        sha: String,
        modified: Option<Timestamp>,
        read_only: bool,
        hidden: bool,
    },
    Link {
        stored: OsString,
    },
    Other,
}

fn listing(root: &Path) -> BTreeMap<PathBuf, Item> {
    let n = Native::default();
    let mut out = BTreeMap::new();
    fn walk(n: &Native, dir: &Path, rel: PathBuf, out: &mut BTreeMap<PathBuf, Item>) {
        for e in n.read_dir(dir).unwrap() {
            let p = dir.join(&e.name);
            let r = rel.join(&e.name);
            let info = n.file_info(&p).ok();
            let item = match n.inspect(&p).unwrap() {
                Node::Directory { .. } => {
                    out.insert(
                        r.clone(),
                        Item::Dir {
                            modified: info.and_then(|i| i.modified),
                        },
                    );
                    walk(n, &p, r, out);
                    continue;
                }
                Node::File {
                    len, attributes, ..
                } => Item::File {
                    len,
                    sha: n.hash_file(&p).unwrap().sha256,
                    modified: info.and_then(|i| i.modified),
                    read_only: attributes.read_only,
                    hidden: attributes.hidden,
                },
                Node::DirLink(l) | Node::FileLink(l) => Item::Link {
                    stored: l.stored_target,
                },
                _ => Item::Other,
            };
            out.insert(r, item);
        }
    }
    walk(&n, root, PathBuf::new(), &mut out);
    out
}

/// The backup's `WTF` against the source's, entry by entry: every folder and file with
/// the same name, size, hash and modified time, normal attributes; no link copied; no
/// extra entry.
fn assert_faithful(src: &Path, copy: &Path) {
    let n = Native::default();
    assert_eq!(
        n.file_info(src).unwrap().modified,
        n.file_info(copy).unwrap().modified,
        "the WTF folder's own time"
    );
    let s = listing(src);
    let c = listing(copy);
    for (rel, item) in &s {
        match item {
            Item::Dir { modified } => match c.get(rel) {
                Some(Item::Dir { modified: m }) => assert_eq!(m, modified, "folder time {rel:?}"),
                other => panic!("folder {rel:?} in the copy is {other:?}"),
            },
            Item::File {
                len, sha, modified, ..
            } => match c.get(rel) {
                Some(Item::File {
                    len: l,
                    sha: h,
                    modified: m,
                    read_only,
                    hidden,
                }) => {
                    assert_eq!((l, h), (len, sha), "file content {rel:?}");
                    assert_eq!(m, modified, "file time {rel:?}");
                    assert!(!read_only && !hidden, "attributes carried onto {rel:?}");
                }
                other => panic!("file {rel:?} in the copy is {other:?}"),
            },
            Item::Link { .. } | Item::Other => {
                assert!(!c.contains_key(rel), "link {rel:?} was copied")
            }
        }
    }
    for rel in c.keys() {
        assert!(s.contains_key(rel), "extra entry {rel:?} in the copy");
    }
}

fn manifest_of(folder: &Path) -> Manifest {
    serde_json::from_slice(&std::fs::read(folder.join(MANIFEST_FILE)).unwrap()).unwrap()
}

/// The ledger names exactly what is in the folder the run made: every folder and file
/// with its identity, every whole file with its length and SHA-256, the part-written file
/// (if any) by identity; no more and no less. With no folder made, the ledger is empty.
fn assert_ledger_exact(o: &BackupOutcome) {
    use linkstone_core::platform::Identity;
    let l = &o.ledger;
    let Some(folder) = &o.folder else {
        assert!(l.is_empty(), "no folder, yet a ledger: {l:?}");
        return;
    };
    let n = Native::default();
    assert_eq!(
        Some(n.identity_no_follow(folder).unwrap()),
        l.folder_identity,
        "the folder's identity"
    );
    assert_eq!(
        l.folder_name.as_ref().map(|x| x.as_os_str().to_os_string()),
        folder.file_name().map(OsStr::to_os_string),
        "the folder's name"
    );
    let mut dirs: BTreeMap<PathBuf, FileIdentity> = BTreeMap::new();
    let mut files: BTreeMap<PathBuf, (FileIdentity, u64, String)> = BTreeMap::new();
    fn walk(
        n: &Native,
        dir: &Path,
        rel: PathBuf,
        dirs: &mut BTreeMap<PathBuf, FileIdentity>,
        files: &mut BTreeMap<PathBuf, (FileIdentity, u64, String)>,
    ) {
        for e in n.read_dir(dir).unwrap() {
            let p = dir.join(&e.name);
            let r = rel.join(&e.name);
            match n.inspect(&p).unwrap() {
                Node::Directory { identity, .. } => {
                    dirs.insert(r.clone(), identity);
                    walk(n, &p, r, dirs, files);
                }
                Node::File { identity, len, .. } => {
                    files.insert(r, (identity, len, n.hash_file(&p).unwrap().sha256));
                }
                other => panic!("{r:?} in the backup is {other:?}"),
            }
        }
    }
    walk(&n, folder, PathBuf::new(), &mut dirs, &mut files);
    let ledger_dirs: BTreeMap<PathBuf, FileIdentity> = l
        .folders
        .iter()
        .map(|f| (f.path.to_path_buf(), f.identity))
        .collect();
    assert_eq!(ledger_dirs.len(), l.folders.len(), "a folder listed twice");
    assert_eq!(ledger_dirs, dirs, "folders");
    let mut ledger_files: BTreeMap<PathBuf, (FileIdentity, u64, String)> = l
        .files
        .iter()
        .map(|f| (f.path.to_path_buf(), (f.identity, f.len, f.sha256.clone())))
        .collect();
    assert_eq!(ledger_files.len(), l.files.len(), "a file listed twice");
    if let Some(p) = &l.partial {
        let (id, _, _) = files
            .remove(&p.path.to_path_buf())
            .unwrap_or_else(|| panic!("the partial file {:?} is not there", p.path));
        assert_eq!(id, p.identity, "the partial file's identity");
        assert!(!ledger_files.contains_key(&p.path.to_path_buf()));
    }
    assert_eq!(
        std::mem::take(&mut ledger_files),
        files,
        "files (identity, length, SHA-256)"
    );
}

fn final_folder(o: &BackupOutcome) -> PathBuf {
    assert_eq!(o.end, End::Complete, "outcome: {o:?}");
    let f = o.folder.clone().unwrap();
    let name = f.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with("Linkstone backup - Retail - "), "{name}");
    assert!(!name.ends_with("(unfinished)"), "{name}");
    f
}

// ---------------------------------------------------------------------------------------
// Faithful copies

#[test]
fn a_faithful_copy_with_manifest_and_note() {
    let fx = Fx::simple();
    let before = listing(fx.install.root());
    let (p, o) = backup(&fx);
    let f = final_folder(&o);
    assert_faithful(&fx.src_wtf(), &f.join("WTF"));
    assert_eq!(listing(fx.install.root()), before, "the source changed");
    assert_eq!(o.files_copied, p.files);
    assert_eq!(o.bytes_copied, p.bytes);
    assert_eq!(o.files_not_copied, 0);
    let m = manifest_of(&f);
    assert_eq!(m.total_files, p.files);
    assert_eq!(
        m.source.version_folder.unwrap().as_os_str(),
        OsStr::new("_retail_")
    );
    assert_eq!(
        m.source.game_folder.unwrap().as_os_str(),
        OsStr::new("World of Warcraft")
    );
    let json = String::from_utf8(std::fs::read(f.join(MANIFEST_FILE)).unwrap()).unwrap();
    let temp = std::env::temp_dir();
    assert!(
        !json.contains(&*temp.to_string_lossy().replace('\\', "\\\\")),
        "the manifest names a path above the game folder"
    );
    let note = std::fs::read_to_string(f.join(HOW_TO_FILE)).unwrap();
    assert!(note.contains("To put it back"));
    // Exactly the tree, the manifest and the note.
    let mut names: Vec<_> = std::fs::read_dir(&f)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            OsString::from(HOW_TO_FILE),
            OsString::from(MANIFEST_FILE),
            OsString::from("WTF")
        ]
    );
    assert_eq!(fx.dest_names().len(), 1);
    assert_ledger_exact(&o);
    // Every copied file, the manifest and the note are in the ledger; the manifest's
    // fingerprint is the one returned.
    assert_eq!(o.ledger.files.len() as u64, o.files_copied + 2);
    assert!(o.ledger.partial.is_none());
    assert_eq!(
        Some(
            Native::default()
                .hash_file(&f.join(MANIFEST_FILE))
                .unwrap()
                .sha256
        ),
        o.manifest_sha256
    );
    for mf in &m.files {
        let rel = Path::new("WTF").join(mf.path.as_path());
        let lf = o
            .ledger
            .files
            .iter()
            .find(|x| x.path.as_path() == rel)
            .unwrap_or_else(|| panic!("{rel:?} not in the ledger"));
        assert_eq!((lf.len, &lf.sha256), (mf.bytes, &mf.sha256));
    }
}

#[test]
fn eight_accounts_linked_to_a_main_copy_the_main_once() {
    let fx = Fx::new(|v, _| {
        let main = v.add_account("123456789#1");
        main.add_character("Argent Dawn", "Zoë");
        for n in 2..=9 {
            v.shared_account(format!("123456789#{n}"), &main);
        }
    });
    let (p, o) = backup(&fx);
    let f = final_folder(&o);
    assert_faithful(&fx.src_wtf(), &f.join("WTF"));
    assert_eq!(p.links.len(), 8);
    assert!(p.links.iter().all(|l| matches!(
        &l.role,
        LinkRole::AccountSettings { target, .. } if target.as_os_str() == "123456789#1"
    )));
    assert_eq!(o.links_recorded, 8);
    let copies = listing(&f.join("WTF"))
        .keys()
        .filter(|k| k.file_name() == Some(OsStr::new("WeakAuras.lua")))
        .count();
    assert_eq!(copies, 1, "the main's settings are copied once");
    let note = std::fs::read_to_string(f.join(HOW_TO_FILE)).unwrap();
    assert!(
        note.contains("WoW2's addon settings were a link to WoW1's, so they are in WoW1's folder in this backup"),
        "{note}"
    );
    assert_eq!(manifest_of(&f).links.len(), 8);
}

#[test]
fn outside_broken_account_folder_and_loop_links_are_recorded_not_followed() {
    let fx = Fx::new(|v, _| {
        let main = v.add_account("123456789#1");
        v.outside_shared_account("123456789#2");
        v.broken_link_account("123456789#3");
        v.account_folder_link("123456789#4", &main);
        v.loop_accounts("123456789#5", "123456789#6");
    });
    let before = listing(fx.install.root());
    let (p, o) = backup(&fx);
    let f = final_folder(&o);
    assert_faithful(&fx.src_wtf(), &f.join("WTF"));
    assert_eq!(p.links.len(), 5, "{:?}", p.links);
    assert!(
        p.links
            .iter()
            .any(|l| matches!(l.role, LinkRole::AccountFolder { .. }))
    );
    assert!(p.links.iter().filter(|l| !l.resolves).count() >= 3);
    let note = std::fs::read_to_string(f.join(HOW_TO_FILE)).unwrap();
    assert!(note.contains("outside the game folder"), "{note}");
    assert!(note.contains("no longer exists"), "{note}");
    assert!(note.contains("whole account folder was a link"), "{note}");
    assert_eq!(listing(fx.install.root()), before);
    // The outside folder's files are not in the backup.
    assert!(
        !listing(&f)
            .keys()
            .any(|k| k.to_string_lossy().contains("outside"))
    );
}

#[test]
fn odd_names_are_carried_exactly() {
    let names = [
        "trailing dot.",
        "trailing space ",
        "a#b 'c'.lua",
        "Гильдия банк.lua",
        "日本語メモ.lua",
        "Ünïcödé.lua",
    ];
    let fx = Fx::new(|v, _| {
        let main = v.add_account("123456789#1");
        for n in names {
            main.write_setting(n, n.as_bytes());
        }
        mkdir(v.guard(), &main.settings().join("folder. "));
        main.write_setting(Path::new("folder. ").join("inner ."), b"x");
    });
    let (_, o) = backup(&fx);
    let f = final_folder(&o);
    assert_faithful(&fx.src_wtf(), &f.join("WTF"));
    let got = listing(
        &f.join("WTF")
            .join("Account")
            .join("123456789#1")
            .join("SavedVariables"),
    );
    for n in names {
        assert!(got.contains_key(Path::new(n)), "{n:?} missing");
    }
}

#[test]
fn read_only_source_files_are_copied_with_normal_attributes_and_stay_read_only() {
    let fx = Fx::simple();
    let file = fx.v.account("123456789#1").settings().join("WeakAuras.lua");
    set_read_only(fx.install.guard(), &file, true);
    let (_, o) = backup(&fx);
    let f = final_folder(&o);
    assert_faithful(&fx.src_wtf(), &f.join("WTF"));
    match Native::default().inspect(&file).unwrap() {
        Node::File { attributes, .. } => assert!(attributes.read_only),
        other => panic!("{other:?}"),
    }
    set_read_only(fx.install.guard(), &file, false);
}

// ---------------------------------------------------------------------------------------
// Refusals

fn blockers_for(fx: &Fx, req: Request) -> Vec<Blocker> {
    let env = Env::new();
    let p = plan(&env.parts(), &req);
    let o = run(&env.parts(), &p, &mut |_| {}, &|| false);
    assert!(matches!(o.end, End::Refused { .. }), "{o:?}");
    assert!(o.folder.is_none());
    assert!(o.ledger.is_empty(), "{:?}", o.ledger);
    assert!(o.manifest_sha256.is_none());
    let _ = fx;
    p.blockers
}

#[test]
fn every_refusal() {
    let fx = Fx::simple();
    let before = listing(fx.install.root());
    let base = fx.request();
    let with = |f: &dyn Fn(&mut Request)| {
        let mut r = base.clone();
        f(&mut r);
        r
    };

    let b = blockers_for(&fx, with(&|r| r.game_running = true));
    assert_eq!(b, vec![Blocker::GameRunning]);

    let b = blockers_for(
        &fx,
        with(&|r| r.destination_parent = fx.dest.join("missing")),
    );
    assert_eq!(b, vec![Blocker::DestinationMissing]);

    let file = fx.dest.join("a file");
    write(fx.install.guard(), &file, b"x");
    let b = blockers_for(&fx, with(&|r| r.destination_parent = file.clone()));
    assert_eq!(b, vec![Blocker::DestinationNotAPlainFolder]);

    for inside in [
        fx.v.path().to_path_buf(),
        fx.v.path().join("WTF"),
        fx.v.accounts_dir(),
        fx.install.root().to_path_buf(),
    ] {
        let b = blockers_for(&fx, with(&|r| r.destination_parent = inside.clone()));
        assert!(
            b.contains(&Blocker::DestinationInsideGame),
            "{inside:?}: {b:?}"
        );
    }

    // A destination that is a link, and one reached through a link into the game.
    let link = fx.install.test_dir().join("Shortcut");
    junction(fx.install.guard(), &link, fx.install.root());
    let b = blockers_for(&fx, with(&|r| r.destination_parent = link.clone()));
    assert_eq!(b, vec![Blocker::DestinationNotAPlainFolder]);
    let b = blockers_for(&fx, with(&|r| r.destination_parent = link.join("_retail_")));
    assert!(b.contains(&Blocker::DestinationInsideGame), "{b:?}");

    // Relative and `..` destinations.
    let b = blockers_for(
        &fx,
        with(&|r| r.destination_parent = PathBuf::from("Backups")),
    );
    assert_eq!(b, vec![Blocker::DestinationNotAPlainFolder]);
    let b = blockers_for(
        &fx,
        with(&|r| r.destination_parent = fx.dest.join("..").join("Backups")),
    );
    assert_eq!(b, vec![Blocker::DestinationNotAPlainFolder]);

    // Read-only destination folder.
    // (Unix: the folder's write bits cleared, or the Locked flag on macOS: refused.
    // Windows: the attribute does not stop writes into a folder, so it is not refused,
    // R6-14; that case is `a_read_only_attribute_on_a_windows_folder_is_not_refused`.)
    #[cfg(not(windows))]
    {
        set_read_only(fx.install.guard(), &fx.dest, true);
        let b = blockers_for(&fx, base.clone());
        set_read_only(fx.install.guard(), &fx.dest, false);
        assert_eq!(b, vec![Blocker::DestinationReadOnly]);
    }

    // No source, no settings folder, a settings folder that is a link.
    let b = blockers_for(
        &fx,
        with(&|r| r.version_folder = fx.install.root().join("_ptr_")),
    );
    assert!(b.contains(&Blocker::SourceMissing), "{b:?}");
    let ptr = fx.install.root().join("_ptr_");
    mkdir(fx.install.guard(), &ptr);
    let b = blockers_for(&fx, with(&|r| r.version_folder = ptr.clone()));
    assert_eq!(b, vec![Blocker::NoSettingsFolder]);
    let beta = fx.install.root().join("_beta_");
    mkdir(fx.install.guard(), &beta);
    junction(fx.install.guard(), &beta.join("WTF"), &fx.src_wtf());
    let b = blockers_for(&fx, with(&|r| r.version_folder = beta.clone()));
    assert_eq!(b, vec![Blocker::SourceIsLink]);

    // Not enough space.
    struct Small(Native);
    impl VolumeProbe for Small {
        fn volume(&self, p: &Path) -> Result<VolumeInfo, PlatformError> {
            self.0.volume(p)
        }
        fn free_space(&self, _p: &Path) -> Result<u64, PlatformError> {
            Ok(10 << 20)
        }
        fn cloud_sync(&self, _p: &Path) -> Option<linkstone_core::platform::CloudProvider> {
            None
        }
    }
    let env = Env::new();
    let small = Small(Native::default());
    let mut parts = env.parts();
    parts.volumes = &small;
    let p = plan(&parts, &base);
    assert!(matches!(
        p.blockers.as_slice(),
        [Blocker::NotEnoughSpace { free, .. }] if *free == 10 << 20
    ));
    assert!(matches!(
        run(&parts, &p, &mut |_| {}, &|| false).end,
        End::Refused { .. }
    ));

    // Nothing was made anywhere, and the source is as it was (the test's own _ptr_ and
    // _beta_ folders aside).
    assert_eq!(fx.dest_names(), vec!["a file".to_string()]);
    let mut after = listing(fx.install.root());
    after.retain(|k, _| !k.starts_with("_ptr_") && !k.starts_with("_beta_"));
    assert_eq!(after, before);
}

// ---------------------------------------------------------------------------------------
// Faults, cancel, changes mid-copy, disk full

/// The destination holds only "(unfinished)" folders, and the outcome names one when a
/// folder was made.
fn assert_unfinished(fx: &Fx, o: &BackupOutcome) {
    assert!(!o.complete());
    for n in fx.dest_names() {
        assert!(
            n.ends_with(" (unfinished)"),
            "a final-named folder exists: {n}"
        );
    }
    if let Some(f) = &o.folder {
        assert!(f.exists(), "the reported folder is not there");
        assert!(f.to_string_lossy().ends_with(" (unfinished)"));
    }
}

#[test]
fn a_fault_at_each_write_call_leaves_the_source_and_reports_the_unfinished_folder() {
    let count = {
        let fx = Fx::simple();
        let faulty = Arc::new(FaultyPlatform::native());
        faulty.count_only(ops::MUTATING);
        let env = Env::new();
        let mut parts = env.parts();
        parts.fs = faulty.as_ref();
        parts.links = faulty.as_ref();
        let p = plan(&parts, &fx.request());
        let o = run(&parts, &p, &mut |_| {}, &|| false);
        assert!(o.complete());
        faulty.calls()
    };
    assert!(count > 10, "only {count} changing calls");
    for k in 1..=count {
        let fx = Fx::simple();
        let before = listing(fx.install.root());
        let faulty = Arc::new(FaultyPlatform::native());
        faulty.count_only(ops::MUTATING);
        faulty.inject_at(k, Fault::Fail(PlatformErrorKind::Other, Some(1117)));
        let env = Env::new();
        let mut parts = env.parts();
        parts.fs = faulty.as_ref();
        parts.links = faulty.as_ref();
        let p = plan(&parts, &fx.request());
        let o = run(&parts, &p, &mut |_| {}, &|| false);
        assert!(matches!(o.end, End::Stopped { .. }), "call {k}: {o:?}");
        assert_unfinished(&fx, &o);
        assert_ledger_exact(&o);
        assert_eq!(o.folder.is_some(), k > 1, "call {k}");
        assert_eq!(
            listing(fx.install.root()),
            before,
            "call {k}: source changed"
        );
    }
}

#[test]
fn a_time_that_cannot_be_set_stops_the_run_unfinished() {
    struct Failing;
    impl SetTimes for Failing {
        fn set_modified(&self, p: &Path, _t: Timestamp) -> Result<(), PlatformError> {
            Err(PlatformError::new(
                "set_modified",
                Some(p),
                PlatformErrorKind::AccessDenied,
                Some(5),
            ))
        }
    }
    let fx = Fx::simple();
    let env = Env::new();
    let mut parts = env.parts();
    parts.times = &Failing;
    let p = plan(&parts, &fx.request());
    let o = run(&parts, &p, &mut |_| {}, &|| false);
    assert_unfinished(&fx, &o);
    assert!(o.folder.is_some());
    assert_ledger_exact(&o);
}

#[test]
fn cancel_between_files_stops_unfinished() {
    let fx = Fx::simple();
    let env = Env::new();
    let done = Cell::new(0u64);
    let p = plan(&env.parts(), &fx.request());
    let o = run(
        &env.parts(),
        &p,
        &mut |pr| {
            assert!(!pr.current.contains(':'), "absolute path in progress");
            done.set(pr.files_done)
        },
        &|| done.get() >= 3,
    );
    assert_eq!(o.end, End::Cancelled);
    assert_eq!(o.files_copied, 3);
    assert_unfinished(&fx, &o);
    assert_ledger_exact(&o);
    assert!(o.manifest_sha256.is_none());
}

#[test]
fn a_second_run_never_reuses_an_unfinished_folder() {
    let fx = Fx::simple();
    let env = Env::new();
    let p = plan(&env.parts(), &fx.request());
    let first = run(&env.parts(), &p, &mut |_| {}, &|| true);
    let left = first.folder.clone().unwrap();
    let before = listing(&left);
    let (_, second) = backup(&fx);
    let f = final_folder(&second);
    assert_ne!(f, left);
    assert_eq!(listing(&left), before, "the unfinished folder was touched");
    assert_eq!(fx.dest_names().len(), 2);
    // Same plan time: the final name is numbered rather than clashing with it.
    let name = f.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.ends_with(" (2)"), "{name}");
}

#[test]
fn a_destination_that_fills_up_stops_unfinished_with_the_part_copy_reported() {
    let fx = Fx::simple();
    let before = listing(fx.install.root());
    let faulty = Arc::new(FaultyPlatform::native());
    faulty.inject_partial_copy(3, PlatformErrorKind::DiskFull);
    let env = Env::new();
    let mut parts = env.parts();
    parts.fs = faulty.as_ref();
    parts.links = faulty.as_ref();
    let p = plan(&parts, &fx.request());
    let o = run(&parts, &p, &mut |_| {}, &|| false);
    assert!(matches!(o.end, End::Stopped { .. }), "{o:?}");
    assert_unfinished(&fx, &o);
    assert!(o.partial_file.is_some());
    assert!(o.ledger.partial.is_some(), "the part copy is described");
    assert_ledger_exact(&o);
    assert_eq!(o.files_copied, 2);
    assert_eq!(listing(fx.install.root()), before);
}

/// R6-6: a file someone else put at the manifest's name inside the unfinished folder
/// (the name already taken) stops the run, and the ledger never claims that file: it is
/// not this run's, and a ledger is what a removal would one day trust.
#[test]
fn a_name_already_taken_is_never_claimed_in_the_ledger() {
    let fx = Fx::simple();
    let env = Env::new();
    let p = plan(&env.parts(), &fx.request());
    // After the first file, a file appears at the manifest's name in the new folder.
    let placed = Cell::new(false);
    let o = run(
        &env.parts(),
        &p,
        &mut |_| {
            if !placed.replace(true) {
                let n = fx.dest_names();
                assert_eq!(n.len(), 1, "{n:?}");
                write(
                    fx.install.guard(),
                    &fx.dest.join(&n[0]).join(MANIFEST_FILE),
                    b"someone else's\n",
                );
            }
        },
        &|| false,
    );
    assert!(matches!(o.end, End::Stopped { .. }), "{o:?}");
    assert!(o.ledger.partial.is_none(), "{:?}", o.ledger.partial);
    assert!(
        !o.ledger
            .files
            .iter()
            .any(|f| f.path.as_path() == Path::new(MANIFEST_FILE)),
        "the manifest name is claimed"
    );
    let folder = o.folder.clone().unwrap();
    assert_eq!(
        std::fs::read(folder.join(MANIFEST_FILE)).unwrap(),
        b"someone else's\n",
        "the other file is left exactly as it was"
    );
    assert_unfinished(&fx, &o);
}

/// R6-14: on Windows the read-only attribute on a folder does not stop files being
/// written into it (shell folders such as Documents carry it), so it is not refused and
/// the backup is made.
#[cfg(windows)]
#[test]
fn a_read_only_attribute_on_a_windows_folder_is_not_refused() {
    let fx = Fx::simple();
    set_read_only(fx.install.guard(), &fx.dest, true);
    let env = Env::new();
    let p = plan(&env.parts(), &fx.request());
    let blockers = p.blockers.clone();
    let o = run(&env.parts(), &p, &mut |_| {}, &|| false);
    set_read_only(fx.install.guard(), &fx.dest, false);
    assert!(blockers.is_empty(), "{blockers:?}");
    final_folder(&o);
    assert_ledger_exact(&o);
}

// ---------------------------------------------------------------------------------------
// A spy over the real platform: counts every changing call that names a source path, and
// can change a source file right after it is copied.

type Hook = Box<dyn Fn(&Path) + Send + Sync>;

struct Spy {
    n: Native,
    source: PathBuf,
    changing_on_source: AtomicUsize,
    changing: AtomicUsize,
    after_copy: Mutex<Option<Hook>>,
}

impl Spy {
    fn new(source: &Path) -> Spy {
        Spy {
            n: Native::default(),
            source: source.to_path_buf(),
            changing_on_source: AtomicUsize::new(0),
            changing: AtomicUsize::new(0),
            after_copy: Mutex::new(None),
        }
    }
    fn change(&self, paths: &[&Path]) {
        self.changing.fetch_add(1, Ordering::SeqCst);
        if paths.iter().any(|p| p.starts_with(&self.source)) {
            self.changing_on_source.fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl Fs for Spy {
    fn move_exclusive(&self, from: &Path, to: &Path) -> Result<(), PlatformError> {
        self.change(&[from, to]);
        self.n.move_exclusive(from, to)
    }
    fn replace_file(&self, temp: &Path, target: &Path) -> Result<(), PlatformError> {
        self.change(&[temp, target]);
        self.n.replace_file(temp, target)
    }
    fn write_new_file(&self, path: &Path, bytes: &[u8]) -> Result<FileIdentity, PlatformError> {
        self.change(&[path]);
        self.n.write_new_file(path, bytes)
    }
    fn append_sync(&self, path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
        self.change(&[path]);
        self.n.append_sync(path, bytes)
    }
    fn create_dir(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        self.change(&[path]);
        self.n.create_dir(path)
    }
    fn read_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.n.read_file(path)
    }
    fn read_dir(&self, path: &Path) -> Result<Vec<DirEntry>, PlatformError> {
        self.n.read_dir(path)
    }
    fn file_info(&self, path: &Path) -> Result<FileInfo, PlatformError> {
        self.n.file_info(path)
    }
    fn sync_dir(&self, dir: &Path) -> Result<(), PlatformError> {
        self.change(&[dir]);
        self.n.sync_dir(dir)
    }
    fn clear_read_only(&self, path: &Path, e: FileIdentity) -> Result<bool, PlatformError> {
        self.change(&[path]);
        self.n.clear_read_only(path, e)
    }
    fn remove_own_file(&self, path: &Path, e: FileIdentity) -> Result<(), PlatformError> {
        self.change(&[path]);
        self.n.remove_own_file(path, e)
    }
    fn remove_own_empty_dir(&self, path: &Path, e: FileIdentity) -> Result<(), PlatformError> {
        self.change(&[path]);
        self.n.remove_own_empty_dir(path, e)
    }
    fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError> {
        self.change(&[path]);
        self.n.try_lock(path)
    }
    fn lock_held(&self, path: &Path) -> Result<bool, PlatformError> {
        self.change(&[path]);
        self.n.lock_held(path)
    }
    fn hash_file(&self, path: &Path) -> Result<FileDigest, PlatformError> {
        self.n.hash_file(path)
    }
    fn copy_file_fresh(&self, from: &Path, to: &Path) -> Result<CopiedFile, PlatformError> {
        self.change(&[to]);
        let r = self.n.copy_file_fresh(from, to);
        if let Some(h) = self.after_copy.lock().unwrap().as_ref() {
            h(from);
        }
        r
    }
    fn read_own_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.n.read_own_file(path)
    }
    fn restore_read_only(
        &self,
        path: &Path,
        expected: FileIdentity,
        before: &linkstone_core::platform::Attributes,
    ) -> Result<(), PlatformError> {
        self.change(&[path]);
        self.n.restore_read_only(path, expected, before)
    }
    fn is_system_litter(&self, name: &std::ffi::OsStr) -> bool {
        self.n.is_system_litter(name)
    }
}

impl LinkOps for Spy {
    fn create_dir_link(&self, temp: &Path, target: &Path) -> Result<CreatedLink, PlatformError> {
        self.change(&[temp, target]);
        self.n.create_dir_link(temp, target)
    }
    fn inspect(&self, path: &Path) -> Result<Node, PlatformError> {
        self.n.inspect(path)
    }
    fn remove_dir_link(&self, link: &Path, t: &OsStr) -> Result<RemovedLink, PlatformError> {
        self.change(&[link]);
        self.n.remove_dir_link(link, t)
    }
    fn recreate_dir_link(
        &self,
        temp: &Path,
        kind: LinkKind,
        stored: &OsStr,
        print: Option<&OsStr>,
    ) -> Result<RecreatedLink, PlatformError> {
        self.change(&[temp]);
        self.n.recreate_dir_link(temp, kind, stored, print)
    }
}

struct SpyTimes<'a>(&'a Spy);
impl SetTimes for SpyTimes<'_> {
    fn set_modified(&self, p: &Path, t: Timestamp) -> Result<(), PlatformError> {
        self.0.change(&[p]);
        NativeTimes.set_modified(p, t)
    }
}

fn run_with_spy(fx: &Fx, spy: &Spy) -> BackupOutcome {
    let env = Env::new();
    let times = SpyTimes(spy);
    let parts = Parts {
        fs: spy,
        links: spy,
        identity: &env.native,
        volumes: &env.native,
        clock: &env.clock,
        times: &times,
    };
    let p = plan(&parts, &fx.request());
    run(&parts, &p, &mut |_| {}, &|| false)
}

#[test]
fn no_changing_call_is_ever_made_on_a_source_path() {
    let fx = Fx::new(|v, _| {
        let main = v.add_account("123456789#1");
        main.add_character("Argent Dawn", "Zoë");
        v.shared_account("123456789#2", &main);
        v.outside_shared_account("123456789#3");
        v.broken_link_account("123456789#4");
    });
    let spy = Spy::new(fx.install.root());
    let o = run_with_spy(&fx, &spy);
    final_folder(&o);
    assert!(spy.changing.load(Ordering::SeqCst) > 10);
    assert_eq!(spy.changing_on_source.load(Ordering::SeqCst), 0);
}

fn change_settings_file(guard: &linkstone_testkit::Guard, main: &Account, n: usize) -> Hook {
    let target = main.settings().join("Details.lua");
    let guard = guard.clone();
    let left = AtomicUsize::new(n);
    Box::new(move |from: &Path| {
        if from == target && left.load(Ordering::SeqCst) > 0 {
            left.fetch_sub(1, Ordering::SeqCst);
            let mut b = std::fs::read(&target).unwrap();
            b.extend_from_slice(b"-- the game wrote more\n");
            write(&guard, &target, &b);
        }
    })
}

#[test]
fn a_file_that_keeps_changing_is_skipped_and_reported() {
    let fx = Fx::simple();
    let main = fx.v.account("123456789#1");
    let spy = Spy::new(fx.install.root());
    *spy.after_copy.lock().unwrap() = Some(change_settings_file(fx.install.guard(), &main, 2));
    let o = run_with_spy(&fx, &spy);
    let f = final_folder(&o);
    assert_ledger_exact(&o);
    assert_eq!(o.files_not_copied, 1);
    assert_eq!(o.removed_own_files, 2);
    assert!(
        o.skipped
            .iter()
            .any(|s| s.reason == SkipReason::ChangedWhileCopying)
    );
    let copy = f
        .join("WTF")
        .join("Account")
        .join("123456789#1")
        .join("SavedVariables");
    assert!(!copy.join("Details.lua").exists());
    assert!(copy.join("WeakAuras.lua").exists());
    let note = std::fs::read_to_string(f.join(HOW_TO_FILE)).unwrap();
    assert!(note.contains("kept changing"), "{note}");
    let name = f.file_name().unwrap().to_string_lossy().into_owned();
    assert!(!name.contains("(unfinished)") && !name.contains("partial"));
}

#[test]
fn a_file_that_changes_once_is_copied_again() {
    let fx = Fx::simple();
    let main = fx.v.account("123456789#1");
    let spy = Spy::new(fx.install.root());
    *spy.after_copy.lock().unwrap() = Some(change_settings_file(fx.install.guard(), &main, 1));
    let o = run_with_spy(&fx, &spy);
    let f = final_folder(&o);
    assert_ledger_exact(&o);
    assert_eq!(o.files_not_copied, 0);
    assert_eq!(o.removed_own_files, 1);
    assert_faithful(&fx.src_wtf(), &f.join("WTF"));
}

// ---------------------------------------------------------------------------------------
// Timing: `cargo test --release -p linkstone-backup -- --ignored --nocapture`

#[test]
#[ignore = "120 MB: run in release for the timing"]
fn timing_a_120_mb_main() {
    let fx = Fx::new(|v, _| {
        let main = v.add_account("123456789#1");
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        for i in 0..500u32 {
            let len = if i < 5 { 16 << 20 } else { 84_733 };
            let mut b = Vec::with_capacity(len + 8);
            while b.len() < len {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                b.extend_from_slice(&x.to_le_bytes());
            }
            b.truncate(len);
            main.write_setting(format!("Addon{i:03}.lua"), &b);
        }
        for n in 2..=9 {
            v.shared_account(format!("123456789#{n}"), &main);
        }
    });
    let env = Env::new();
    let t = std::time::Instant::now();
    let p = plan(&env.parts(), &fx.request());
    let planned = t.elapsed();
    let o = run(&env.parts(), &p, &mut |_| {}, &|| false);
    let ran = t.elapsed() - planned;
    let f = final_folder(&o);
    println!(
        "120 MB main: {} files, {:.1} MB; plan {:.2} s, run {:.2} s ({:.0} MB/s, every file read twice and the copy once)",
        o.files_copied,
        o.bytes_copied as f64 / 1_048_576.0,
        planned.as_secs_f64(),
        ran.as_secs_f64(),
        o.bytes_copied as f64 / 1_048_576.0 / ran.as_secs_f64()
    );
    assert_faithful(&fx.src_wtf(), &f.join("WTF"));
}

/// Outside the test folder, planning and running read only the destination's own
/// ancestors (the identity walk of N3-5, which stops at the first it cannot read).
#[test]
fn reads_outside_the_test_folder_are_only_the_destinations_ancestors() {
    use linkstone_core::platform::Identity;
    struct Seen {
        n: Native,
        paths: Mutex<Vec<PathBuf>>,
    }
    impl Identity for Seen {
        fn identity(&self, p: &Path) -> Result<FileIdentity, PlatformError> {
            self.paths.lock().unwrap().push(p.to_path_buf());
            self.n.identity(p)
        }
        fn identity_no_follow(&self, p: &Path) -> Result<FileIdentity, PlatformError> {
            self.paths.lock().unwrap().push(p.to_path_buf());
            self.n.identity_no_follow(p)
        }
        fn require_real_components(&self, p: &Path, from: &Path) -> Result<(), PlatformError> {
            self.paths.lock().unwrap().push(from.to_path_buf());
            self.n.require_real_components(p, from)
        }
        fn final_path(&self, p: &Path) -> Result<PathBuf, PlatformError> {
            self.paths.lock().unwrap().push(p.to_path_buf());
            self.n.final_path(p)
        }
    }
    let fx = Fx::simple();
    let seen = Seen {
        n: Native::default(),
        paths: Mutex::new(Vec::new()),
    };
    let env = Env::new();
    let mut parts = env.parts();
    parts.identity = &seen;
    let p = plan(&parts, &fx.request());
    let o = run(&parts, &p, &mut |_| {}, &|| false);
    final_folder(&o);
    let root = fx.install.test_dir().path();
    for p in seen.paths.lock().unwrap().iter() {
        assert!(
            p.starts_with(root) || fx.dest.starts_with(p),
            "read outside the test folder that is not an ancestor of the destination: {p:?}"
        );
    }
}

/// `listing` with one folder's own modified time left out: making and removing an entry
/// inside a folder moves that folder's time, which is not a change to anything in it.
fn without_time_of(mut l: BTreeMap<PathBuf, Item>, folder: &Path) -> BTreeMap<PathBuf, Item> {
    if let Some(Item::Dir { modified }) = l.get_mut(folder) {
        *modified = None;
    }
    l
}

// ---------------------------------------------------------------------------------------
// N3-5: every spelling of a destination inside the game is refused

#[test]
fn destination_spellings_inside_the_game_are_refused() {
    let fx = Fx::simple();
    let base = fx.request();
    let refused = |dest: PathBuf| {
        let mut r = base.clone();
        r.destination_parent = dest.clone();
        let b = blockers_for(&fx, r);
        assert!(
            b.contains(&Blocker::DestinationInsideGame),
            "{dest:?}: {b:?}"
        );
    };
    // A link outside the game that leads to a folder inside it (a junction on Windows, a
    // symlinked parent on Unix), at several depths.
    let link = fx.install.test_dir().join("Shortcut");
    junction(fx.install.guard(), &link, &fx.v.accounts_dir());
    refused(link.join("123456789#1"));
    refused(link.join("123456789#1").join("SavedVariables"));
    // Another case: refused where the volume ignores case (Windows, macOS by default);
    // where it does not (Linux), that spelling is another, missing folder.
    let root = fx.install.test_dir().path();
    let rel =
        fx.v.accounts_dir()
            .strip_prefix(root)
            .unwrap()
            .to_path_buf();
    let upper = root.join(rel.to_string_lossy().to_uppercase());
    if std::fs::symlink_metadata(&upper).is_ok() {
        refused(upper);
    } else {
        let mut r = base.clone();
        r.destination_parent = upper;
        assert_eq!(blockers_for(&fx, r), vec![Blocker::DestinationMissing]);
    }
    #[cfg(windows)]
    {
        // Windows only: the `\\?\` prefix and 8.3 short names do not exist on Unix.
        let verbatim =
            linkstone_core::platform::windows::verbatim_path(&fx.v.accounts_dir()).unwrap();
        refused(verbatim);
        match linkstone_testkit::raw::short_path(&fx.v.path().join("WTF")) {
            Some(short) => refused(short),
            None => println!("this volume makes no 8.3 names; that spelling is not tested"),
        }
    }
}

/// A share that hands out other identities, a remote volume and no final path: the plan
/// cannot tell, so the run looks from the game's side once its folder exists, finds it,
/// removes that empty folder by identity and copies nothing.
#[test]
fn a_remote_spelling_the_plan_cannot_see_through_is_caught_from_the_games_side() {
    use linkstone_core::platform::{CloudProvider, Identity};
    let fx = Fx::simple();
    let share = fx.install.test_dir().join("Share");
    junction(fx.install.guard(), &share, fx.install.root());
    struct Remote {
        n: Native,
        share: PathBuf,
    }
    impl Remote {
        fn made_up(&self, p: &Path) -> Option<FileIdentity> {
            p.starts_with(&self.share).then_some(FileIdentity {
                volume: 0xDEAD,
                file: p.as_os_str().len() as u128,
            })
        }
    }
    impl Identity for Remote {
        fn identity(&self, p: &Path) -> Result<FileIdentity, PlatformError> {
            self.made_up(p).map_or_else(|| self.n.identity(p), Ok)
        }
        fn identity_no_follow(&self, p: &Path) -> Result<FileIdentity, PlatformError> {
            self.made_up(p)
                .map_or_else(|| self.n.identity_no_follow(p), Ok)
        }
        fn require_real_components(&self, p: &Path, from: &Path) -> Result<(), PlatformError> {
            self.n.require_real_components(p, from)
        }
        fn final_path(&self, p: &Path) -> Result<PathBuf, PlatformError> {
            if p.starts_with(&self.share) {
                Err(PlatformError::new(
                    "final_path",
                    Some(p),
                    PlatformErrorKind::Unsupported,
                    None,
                ))
            } else {
                self.n.final_path(p)
            }
        }
    }
    impl VolumeProbe for Remote {
        fn volume(&self, p: &Path) -> Result<VolumeInfo, PlatformError> {
            let mut v = self.n.volume(p)?;
            v.is_remote = p.starts_with(&self.share);
            Ok(v)
        }
        fn free_space(&self, p: &Path) -> Result<u64, PlatformError> {
            self.n.free_space(p)
        }
        fn cloud_sync(&self, _p: &Path) -> Option<CloudProvider> {
            None
        }
    }
    let remote = Remote {
        n: Native::default(),
        share: share.clone(),
    };
    let env = Env::new();
    let mut parts = env.parts();
    parts.identity = &remote;
    parts.volumes = &remote;
    let mut req = fx.request();
    req.destination_parent = share.join("_retail_").join("WTF").join("Account");
    let p = plan(&parts, &req);
    assert!(
        p.can_run(),
        "the plan was expected not to see it: {:?}",
        p.blockers
    );
    let before = listing(fx.install.root());
    let o = run(&parts, &p, &mut |_| {}, &|| false);
    assert_eq!(
        o.end,
        End::Refused {
            blockers: vec![Blocker::DestinationInsideGame]
        }
    );
    assert!(o.folder.is_none());
    assert!(
        o.ledger.is_empty(),
        "the folder made was removed: {:?}",
        o.ledger
    );
    assert_eq!(o.files_copied, 0);
    // Through the share the empty folder was made, found and removed: only the Account
    // folder's own time moved.
    let account = Path::new("_retail_").join("WTF").join("Account");
    assert_eq!(
        without_time_of(listing(fx.install.root()), &account),
        without_time_of(before, &account),
        "the game folder changed"
    );
}

// ---------------------------------------------------------------------------------------
// N3-6: the unfinished folder moved during the run

#[test]
fn an_unfinished_folder_moved_into_the_game_mid_run_receives_nothing_more() {
    let fx = Fx::simple();
    let moved_to = fx.v.accounts_dir().join("moved here");
    let spy = Spy::new(fx.install.root());
    let copies = AtomicUsize::new(0);
    let dest = fx.dest.clone();
    let guard = fx.install.guard().clone();
    let to = moved_to.clone();
    let count_at_move = Arc::new(Mutex::new(0usize));
    let at_move = count_at_move.clone();
    *spy.after_copy.lock().unwrap() = Some(Box::new(move |_from: &Path| {
        if copies.fetch_add(1, Ordering::SeqCst) + 1 != 3 {
            return;
        }
        let n = Native::default();
        let name = n
            .read_dir(&dest)
            .unwrap()
            .into_iter()
            .find(|e| e.name.to_string_lossy().ends_with("(unfinished)"))
            .unwrap()
            .name;
        let old = dest.join(&name);
        n.move_exclusive(&guard.check(&old), &guard.check(&to))
            .unwrap();
        junction(&guard, &old, &to);
        *at_move.lock().unwrap() = listing(&to).len();
    }));
    let before_game: BTreeMap<PathBuf, Item> = listing(fx.install.root());
    let o = run_with_spy(&fx, &spy);
    assert!(matches!(o.end, End::Stopped { .. }), "{o:?}");
    let reported = o.moved_to.clone().expect("where it went");
    assert_eq!(
        std::fs::canonicalize(&reported).unwrap(),
        std::fs::canonicalize(&moved_to).unwrap()
    );
    assert_eq!(
        listing(&moved_to).len(),
        *count_at_move.lock().unwrap(),
        "entries were written after the folder moved"
    );
    // Nothing else in the game changed: everything outside the moved folder is as it was.
    let mut after = listing(fx.install.root());
    let rel = moved_to
        .strip_prefix(fx.install.root())
        .unwrap()
        .to_path_buf();
    after.retain(|k, _| !k.starts_with(&rel));
    let account = rel.parent().unwrap().to_path_buf();
    assert_eq!(
        without_time_of(after, &account),
        without_time_of(before_game, &account)
    );
}

// ---------------------------------------------------------------------------------------
// The manifest, version 2

#[test]
fn a_version_2_manifest_round_trips_with_its_id_and_reason() {
    let fx = Fx::simple();
    let (_, o) = backup(&fx);
    let f = final_folder(&o);
    let m = manifest_of(&f);
    assert_eq!(m.format_version, 2);
    assert_eq!(m.format_version, linkstone_backup::MANIFEST_FORMAT_VERSION);
    assert_eq!(m.backup_id.as_deref(), Some("backup-test-1"));
    assert_eq!(m.reason, Some(Reason::ByHand));
    let json = serde_json::to_string(&m).unwrap();
    assert!(json.contains("\"backupId\":\"backup-test-1\""), "{json}");
    assert!(json.contains("\"reason\":\"byHand\""), "{json}");
    let back: Manifest = serde_json::from_str(&json).unwrap();
    assert_eq!(back, m);
    for r in [Reason::ByHand, Reason::BeforeChange, Reason::Scheduled] {
        let t = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<Reason>(&t).unwrap(), r);
    }
}

#[test]
fn a_version_1_manifest_still_reads() {
    let v1 = r#"{
      "format": "linkstone-backup",
      "formatVersion": 1,
      "label": "Retail",
      "madeAt": "2026-12-09T14:03:27Z",
      "source": { "gameFolder": null, "versionFolder": null, "copiedFolder": "WTF" },
      "files": [],
      "links": [],
      "skipped": [],
      "totalFiles": 0,
      "totalBytes": 0
    }"#;
    let m: Manifest = serde_json::from_str(v1).unwrap();
    assert_eq!(m.format_version, 1);
    assert_eq!(m.backup_id, None);
    assert_eq!(m.reason, None);
    assert_eq!(m.label, "Retail");
    // Written again, it stays a version 1 manifest with nothing added.
    let again = serde_json::to_string(&m).unwrap();
    assert!(
        !again.contains("backupId") && !again.contains("reason"),
        "{again}"
    );
}

/// The ledger survives being written down and read back (the app keeps one per backup).
#[test]
fn a_ledger_round_trips() {
    let fx = Fx::simple();
    let (_, o) = backup(&fx);
    final_folder(&o);
    let json = serde_json::to_string(&o.ledger).unwrap();
    let back: linkstone_backup::Ledger = serde_json::from_str(&json).unwrap();
    assert_eq!(back, o.ledger);
    assert!(json.contains("folderIdentity"), "{json}");
}

// ---------------------------------------------------------------------------------------
// Finder's litter, on every OS

/// `.DS_Store` is Finder's view settings, not the game's: on macOS it is left out and
/// listed as skipped (not as "could not be copied"); elsewhere it is an ordinary file
/// someone put there and is copied like any other.
#[test]
fn finders_ds_store_is_left_out_on_macos_and_copied_elsewhere() {
    let fx = Fx::simple();
    let main = fx.v.account("123456789#1");
    linkstone_testkit::portable::ds_store(fx.install.guard(), &main.settings());
    let (p, o) = backup(&fx);
    let f = final_folder(&o);
    let copied = f
        .join("WTF")
        .join("Account")
        .join("123456789#1")
        .join("SavedVariables")
        .join(".DS_Store")
        .exists();
    let litter = p
        .skipped
        .iter()
        .filter(|s| s.reason == SkipReason::SystemLitter)
        .count();
    if cfg!(target_os = "macos") {
        assert!(!copied);
        assert_eq!(litter, 1);
        assert_eq!(o.files_not_copied, 0);
    } else {
        assert!(copied);
        assert_eq!(litter, 0);
        assert_faithful(&fx.src_wtf(), &f.join("WTF"));
    }
}

// ---------------------------------------------------------------------------------------
// Unix: symlinks, permissions and unreadable files

/// Every kind of symlink at every depth is recorded and never followed: relative text
/// (as Linkstone makes them), absolute text (other tools), one to a file, a broken one,
/// one deep inside a character folder, and an empty-text one where the OS allows it
/// (macOS).
#[cfg(unix)]
#[test]
fn unix_symlinks_at_every_depth_are_recorded_and_never_followed() {
    use linkstone_testkit::portable::link_like_linkstone;
    let mut empty_text = false;
    let fx = Fx::new(|v, install| {
        let g = install.guard();
        let main = v.add_account("123456789#1");
        let c = main.add_character("Argent Dawn", "Zoë");
        // Relative text, as Linkstone stores it on Unix.
        let two = v.add_account_without_settings("123456789#2");
        link_like_linkstone(g, &two.settings(), &main.settings());
        // Absolute text, as other tools store it.
        v.shared_account("123456789#3", &main);
        // A link to a file, deep inside a settings folder.
        std::os::unix::fs::symlink(
            main.settings().join("WeakAuras.lua"),
            g.check(&main.settings().join("link to a file.lua")),
        )
        .unwrap();
        // A broken link, deep inside a character folder.
        std::os::unix::fs::symlink(install.test_dir().join("Gone"), g.check(&c.join("broken")))
            .unwrap();
        // An empty-text link: macOS only.
        empty_text = v.empty_text_link_account("123456789#4").is_some();
    });
    let before = listing(fx.install.root());
    let (p, o) = backup(&fx);
    let f = final_folder(&o);
    assert_faithful(&fx.src_wtf(), &f.join("WTF"));
    let expected = 4 + usize::from(empty_text);
    assert_eq!(p.links.len(), expected, "{:#?}", p.links);
    let roles = p
        .links
        .iter()
        .filter(|l| matches!(l.role, LinkRole::AccountSettings { .. }))
        .count();
    assert_eq!(
        roles, 2,
        "relative and absolute account links both understood"
    );
    assert!(p.links.iter().any(|l| !l.resolves), "the broken link");
    assert_eq!(listing(fx.install.root()), before);
    let note = std::fs::read_to_string(f.join(HOW_TO_FILE)).unwrap();
    assert!(
        note.contains("WoW2's addon settings were a link to WoW1's"),
        "{note}"
    );
}

/// Modified times are carried over; permission bits are not (as on Windows, where no
/// read-only attribute is carried): every copy is a normal file the owner can change,
/// so the backup can be put back.
#[cfg(unix)]
#[test]
fn unix_times_are_kept_and_copies_are_normal_files() {
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::simple();
    let main = fx.v.account("123456789#1");
    let narrow = main.settings().join("WeakAuras.lua");
    let read_only = main.settings().join("Details.lua");
    std::fs::set_permissions(
        fx.install.guard().check(&narrow),
        std::fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    std::fs::set_permissions(
        fx.install.guard().check(&read_only),
        std::fs::Permissions::from_mode(0o444),
    )
    .unwrap();
    let (_, o) = backup(&fx);
    let f = final_folder(&o);
    assert_faithful(&fx.src_wtf(), &f.join("WTF"));
    let copy = f
        .join("WTF")
        .join("Account")
        .join("123456789#1")
        .join("SavedVariables");
    for name in ["WeakAuras.lua", "Details.lua"] {
        let mode = std::fs::metadata(copy.join(name))
            .unwrap()
            .permissions()
            .mode();
        assert_ne!(mode & 0o200, 0, "{name}: the owner cannot write the copy");
    }
    // The source keeps its own permissions.
    let m = std::fs::metadata(&read_only).unwrap().permissions().mode();
    assert_eq!(m & 0o777, 0o444);
    std::fs::set_permissions(&read_only, std::fs::Permissions::from_mode(0o644)).unwrap();
}

/// A file and a folder this user may not read are "not copied" and the run carries on.
/// Skipped as root, which reads everything.
#[cfg(unix)]
#[test]
fn unix_unreadable_source_entries_are_not_copied_and_the_run_continues() {
    use std::os::unix::fs::PermissionsExt;
    if linkstone_testkit::portable::is_root() {
        println!("running as root: permissions are not enforced; case not tested");
        return;
    }
    let fx = Fx::simple();
    let main = fx.v.account("123456789#1");
    let file = fx
        .install
        .guard()
        .check(&main.settings().join("Details.lua"));
    let dir = fx.install.guard().check(&main.path().join("Argent Dawn"));
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).unwrap();
    let env = Env::new();
    let p = plan(&env.parts(), &fx.request());
    let o = run(&env.parts(), &p, &mut |_| {}, &|| false);
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let f = final_folder(&o);
    assert_eq!(o.files_not_copied, 2, "{:?}", o.skipped);
    assert!(
        o.skipped
            .iter()
            .all(|s| matches!(s.reason, SkipReason::Unreadable { .. })),
        "{:?}",
        o.skipped
    );
    assert!(
        f.join("WTF")
            .join("Account")
            .join("123456789#1")
            .join("SavedVariables")
            .join("WeakAuras.lua")
            .exists()
    );
    let note = std::fs::read_to_string(f.join(HOW_TO_FILE)).unwrap();
    assert!(note.contains("could not be read"), "{note}");
}
