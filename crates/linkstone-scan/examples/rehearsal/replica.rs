//! The replica: a faithful copy of each source version's `WTF` tree inside one fresh
//! test folder, and the guarded platform every change to it goes through.
//!
//! [`GuardedPlatform`] wraps the real platform. Every path it is asked to change (both
//! ends of a move, a link's own path and its target) goes through the test kit's
//! [`Guard::check`] first, which panics unless the path lies inside the test folder, as
//! written and after following links; the release profile aborts on a panic, so the call
//! never happens. Reads outside the test folder are refused with an error and counted.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use linkstone_core::platform::{
    CloudProvider, CopiedFile, CreatedLink, DirEntry, FileDigest, FileIdentity, FileInfo, FileLock,
    Fs, Identity, LinkKind, LinkOps, Native, Node, Platform, PlatformError, PlatformErrorKind,
    RecreatedLink, RemovedLink, SystemClock, VolumeInfo, VolumeProbe,
};
use linkstone_testkit::{FakeProcesses, Guard, TestDir};

use crate::source::{self, Kind, Listing, SourceRead, comparable, inside};

// ---------------------------------------------------------------------------------------
// The guarded platform

pub struct GuardedPlatform {
    native: Native,
    guard: Guard,
    canonical_root: PathBuf,
    reads_outside: AtomicUsize,
}

impl GuardedPlatform {
    pub fn new(guard: Guard) -> Self {
        let canonical_root = std::fs::canonicalize(guard.root())
            .map(|p| PathBuf::from(strip_verbatim(&p)))
            .unwrap_or_else(|_| guard.root().to_path_buf());
        Self {
            native: Native::default(),
            guard,
            canonical_root,
            reads_outside: AtomicUsize::new(0),
        }
    }

    pub fn reads_outside(&self) -> usize {
        self.reads_outside.load(Ordering::SeqCst)
    }

    /// The same place spelled from the guard's root, when `p` lies inside the test folder
    /// in any spelling (with `\\?\`, other case, or through the canonical root).
    fn respelled(&self, p: &Path) -> Option<PathBuf> {
        let root = self.guard.root();
        inside(p, root)
            .or_else(|| inside(p, &self.canonical_root))
            .map(|rel| {
                if rel.as_os_str().is_empty() {
                    root.to_path_buf()
                } else {
                    root.join(rel)
                }
            })
    }

    /// Before any change: panics unless `p` is inside the test folder.
    pub fn write_check(&self, p: &Path) {
        match self.respelled(p) {
            Some(q) => {
                self.guard.check(&q);
            }
            // Not inside in any spelling: the guard panics on the path as given.
            None => {
                self.guard.check(p);
                unreachable!("the guard accepted a path outside the test folder");
            }
        }
    }

    /// Before any read: an error unless `p` is inside the test folder.
    fn read_check(&self, op: &'static str, p: &Path) -> Result<(), PlatformError> {
        if self.respelled(p).is_some() {
            Ok(())
        } else {
            self.reads_outside.fetch_add(1, Ordering::SeqCst);
            Err(PlatformError::new(
                op,
                Some(p),
                PlatformErrorKind::AccessDenied,
                None,
            ))
        }
    }

    /// A stored link target (`\??\C:\...` or a plain path) must lead inside.
    fn stored_target_check(&self, stored: &OsStr) {
        let s = stored.to_string_lossy();
        let plain = s.strip_prefix(r"\??\").unwrap_or(&s);
        self.write_check(Path::new(plain));
    }
}

fn strip_verbatim(p: &Path) -> String {
    let s = p.as_os_str().to_string_lossy();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

impl Fs for GuardedPlatform {
    fn move_exclusive(&self, from: &Path, to: &Path) -> Result<(), PlatformError> {
        self.write_check(from);
        self.write_check(to);
        self.native.move_exclusive(from, to)
    }
    fn replace_file(&self, temp: &Path, target: &Path) -> Result<(), PlatformError> {
        self.write_check(temp);
        self.write_check(target);
        self.native.replace_file(temp, target)
    }
    fn write_new_file(&self, path: &Path, bytes: &[u8]) -> Result<FileIdentity, PlatformError> {
        self.write_check(path);
        self.native.write_new_file(path, bytes)
    }
    fn append_sync(&self, path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
        self.write_check(path);
        self.native.append_sync(path, bytes)
    }
    fn create_dir(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        self.write_check(path);
        self.native.create_dir(path)
    }
    fn read_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.read_check("read_file", path)?;
        self.native.read_file(path)
    }
    fn read_dir(&self, path: &Path) -> Result<Vec<DirEntry>, PlatformError> {
        self.read_check("read_dir", path)?;
        self.native.read_dir(path)
    }
    fn file_info(&self, path: &Path) -> Result<FileInfo, PlatformError> {
        self.read_check("file_info", path)?;
        self.native.file_info(path)
    }
    fn sync_dir(&self, dir: &Path) -> Result<(), PlatformError> {
        self.write_check(dir);
        self.native.sync_dir(dir)
    }
    fn clear_read_only(&self, path: &Path, expected: FileIdentity) -> Result<bool, PlatformError> {
        self.write_check(path);
        self.native.clear_read_only(path, expected)
    }
    fn remove_own_file(&self, path: &Path, expected: FileIdentity) -> Result<(), PlatformError> {
        self.write_check(path);
        self.native.remove_own_file(path, expected)
    }
    fn remove_own_empty_dir(
        &self,
        path: &Path,
        expected: FileIdentity,
    ) -> Result<(), PlatformError> {
        self.write_check(path);
        self.native.remove_own_empty_dir(path, expected)
    }
    fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError> {
        self.write_check(path);
        self.native.try_lock(path)
    }
    fn lock_held(&self, path: &Path) -> Result<bool, PlatformError> {
        self.write_check(path);
        self.native.lock_held(path)
    }
    fn hash_file(&self, path: &Path) -> Result<FileDigest, PlatformError> {
        self.read_check("hash_file", path)?;
        self.native.hash_file(path)
    }
    fn copy_file_fresh(&self, from: &Path, to: &Path) -> Result<CopiedFile, PlatformError> {
        self.read_check("copy_file_fresh", from)?;
        self.write_check(to);
        self.native.copy_file_fresh(from, to)
    }
    fn read_own_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.read_check("read_own_file", path)?;
        self.native.read_own_file(path)
    }
    fn restore_read_only(
        &self,
        path: &Path,
        expected: FileIdentity,
        before: &linkstone_core::platform::Attributes,
    ) -> Result<(), PlatformError> {
        self.write_check(path);
        self.native.restore_read_only(path, expected, before)
    }
    fn is_system_litter(&self, name: &std::ffi::OsStr) -> bool {
        self.native.is_system_litter(name)
    }
}

impl LinkOps for GuardedPlatform {
    fn create_dir_link(&self, temp: &Path, target: &Path) -> Result<CreatedLink, PlatformError> {
        self.write_check(temp);
        self.write_check(target);
        self.native.create_dir_link(temp, target)
    }
    fn inspect(&self, path: &Path) -> Result<Node, PlatformError> {
        self.read_check("inspect", path)?;
        self.native.inspect(path)
    }
    fn remove_dir_link(&self, link: &Path, expected: &OsStr) -> Result<RemovedLink, PlatformError> {
        self.write_check(link);
        self.native.remove_dir_link(link, expected)
    }
    fn recreate_dir_link(
        &self,
        temp: &Path,
        kind: LinkKind,
        stored_target: &OsStr,
        print_name: Option<&OsStr>,
    ) -> Result<RecreatedLink, PlatformError> {
        self.write_check(temp);
        self.stored_target_check(stored_target);
        self.native
            .recreate_dir_link(temp, kind, stored_target, print_name)
    }
}

impl Identity for GuardedPlatform {
    fn identity(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        self.read_check("identity", path)?;
        self.native.identity(path)
    }
    fn identity_no_follow(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        self.read_check("identity_no_follow", path)?;
        self.native.identity_no_follow(path)
    }
    fn require_real_components(&self, path: &Path, from: &Path) -> Result<(), PlatformError> {
        self.read_check("require_real_components", path)?;
        self.read_check("require_real_components", from)?;
        self.native.require_real_components(path, from)
    }
    fn final_path(&self, path: &Path) -> Result<PathBuf, PlatformError> {
        self.read_check("final_path", path)?;
        self.native.final_path(path)
    }
}

impl VolumeProbe for GuardedPlatform {
    fn volume(&self, path: &Path) -> Result<VolumeInfo, PlatformError> {
        self.read_check("volume", path)?;
        self.native.volume(path)
    }
    fn free_space(&self, path: &Path) -> Result<u64, PlatformError> {
        self.read_check("free_space", path)?;
        self.native.free_space(path)
    }
    fn cloud_sync(&self, path: &Path) -> Option<CloudProvider> {
        if self.read_check("cloud_sync", path).is_err() {
            return Some(CloudProvider::Unknown);
        }
        self.native.cloud_sync(path)
    }
    fn case_sensitive_dir(&self, path: &Path) -> Result<bool, PlatformError> {
        self.read_check("case_sensitive_dir", path)?;
        self.native.case_sensitive_dir(path)
    }
}

// ---------------------------------------------------------------------------------------
// The replica

pub struct Replica {
    /// Removed, with everything in it, when the replica is dropped (the test kit's own
    /// cleanup; nothing here deletes anything).
    pub dir: TestDir,
    /// `<temp>/World of Warcraft`.
    pub root: PathBuf,
    pub guarded: Arc<GuardedPlatform>,
    pub processes: Arc<FakeProcesses>,
    stand_ins: usize,
}

impl Replica {
    pub fn new() -> Self {
        let dir = TestDir::new();
        let guarded = Arc::new(GuardedPlatform::new(dir.guard().clone()));
        let root = dir.join("World of Warcraft");
        guarded
            .create_dir(&root)
            .unwrap_or_else(|e| panic!("create the replica root: {:?}", e.kind));
        Self {
            dir,
            root,
            guarded,
            processes: Arc::new(FakeProcesses::new()),
            stand_ins: 0,
        }
    }

    /// The platform every rehearsal step uses: the guarded platform for files, links,
    /// identities and volumes, a scripted process list and the system clock.
    pub fn platform(&self) -> Platform {
        Platform {
            fs: self.guarded.clone(),
            links: self.guarded.clone(),
            identity: self.guarded.clone(),
            volumes: self.guarded.clone(),
            processes: self.processes.clone(),
            clock: Arc::new(SystemClock),
            locations: Default::default(),
        }
    }

    /// Copy one small file from the source as a new file here.
    pub fn copy_small(&self, src: &dyn SourceRead, from: &Path, to: &Path) -> Result<(), String> {
        let (bytes, _) = source::read_source(src, from).map_err(|e| io_text("read", &e))?;
        self.guarded
            .write_new_file(to, &bytes)
            .map_err(|e| format!("write failed: {:?}", e.kind))?;
        Ok(())
    }

    /// Build `<root>/<folder>/WTF/...` from the source listing, then set every time.
    pub fn build_version(
        &mut self,
        src: &dyn SourceRead,
        source_version: &Path,
        folder: &OsStr,
        listing: &Listing,
        exe_names: &[OsString],
    ) -> Result<BuildStats, String> {
        let mut stats = BuildStats::default();
        let version = self.root.join(folder);
        let g = self.guarded.clone();
        let mk = |p: &Path| {
            g.create_dir(p)
                .map(|_| ())
                .map_err(|e| format!("create folder failed: {:?}", e.kind))
        };
        mk(&version)?;
        let flavor = source_version.join(".flavor.info");
        if matches!(src.inspect(&flavor), Ok(Node::File { .. })) {
            self.copy_small(src, &flavor, &version.join(".flavor.info"))?;
            stats.marker_files += 1;
        }
        for exe in exe_names {
            g.write_new_file(&version.join(exe), b"")
                .map_err(|e| format!("exe placeholder failed: {:?}", e.kind))?;
            stats.exe_placeholders += 1;
        }
        let wtf_src = source_version.join("WTF");
        let wtf = version.join("WTF");
        let mut links: Vec<(&PathBuf, &Kind)> = Vec::new();
        for (rel, e) in &listing.entries {
            let to = if rel.as_os_str().is_empty() {
                wtf.clone()
            } else {
                wtf.join(rel)
            };
            match &e.kind {
                Kind::Folder => {
                    mk(&to)?;
                    stats.folders += 1;
                }
                Kind::File { len, sha256 } => {
                    let (bytes, digest) = source::read_source(src, &wtf_src.join(rel))
                        .map_err(|e| io_text("read a source file", &e))?;
                    if &digest != sha256 || bytes.len() as u64 != *len {
                        return Err("a source file changed between listing and copying".to_string());
                    }
                    g.write_new_file(&to, &bytes)
                        .map_err(|e| format!("write failed: {:?}", e.kind))?;
                    stats.files += 1;
                    stats.bytes += *len;
                }
                Kind::Link { .. } => links.push((rel, &e.kind)),
                Kind::Other { .. } => stats.others_skipped += 1,
            }
        }
        for (rel, kind) in links {
            let Kind::Link {
                kind: link_kind,
                target_path,
                resolves,
                stored_target,
            } = kind
            else {
                continue;
            };
            let at = wtf.join(rel);
            let shape = self.make_link(
                &at,
                *link_kind,
                stored_target,
                target_path.as_deref(),
                *resolves,
                source_version,
                &version,
            )?;
            match &shape {
                Shape::Inside { .. } => stats.links_inside += 1,
                Shape::StandIn => stats.links_stand_in += 1,
                Shape::Broken => stats.links_broken += 1,
            }
            if shape.kind_changed(*link_kind, &self.guarded, &at) {
                stats.links_kind_changed += 1;
            }
            stats.shapes.push((rel.clone(), shape));
        }
        // Times last, children before parents, so creating entries does not move them.
        for (rel, e) in listing.entries.iter().rev() {
            let Some(t) = e.modified else { continue };
            if matches!(e.kind, Kind::Other { .. }) {
                continue;
            }
            let p = if rel.as_os_str().is_empty() {
                wtf.clone()
            } else {
                wtf.join(rel)
            };
            set_modified(&self.guarded, &p, t).map_err(|e| io_text("set a time", &e))?;
        }
        Ok(stats)
    }

    #[allow(clippy::too_many_arguments)]
    fn make_link(
        &mut self,
        at: &Path,
        kind: LinkKind,
        stored: &OsStr,
        target_path: Option<&Path>,
        resolves: bool,
        source_version: &Path,
        version: &Path,
    ) -> Result<Shape, String> {
        let rel = target_path.and_then(|t| inside(t, source_version));
        let (target, shape) = match rel {
            Some(rel) => (version.join(&rel), Shape::Inside { rel, resolves }),
            None if resolves => {
                self.stand_ins += 1;
                let base = self.dir.join("Stand-ins");
                if !matches!(self.guarded.inspect(&base), Ok(Node::Directory { .. })) {
                    self.guarded
                        .create_dir(&base)
                        .map_err(|e| format!("stand-in folder failed: {:?}", e.kind))?;
                }
                let s = base.join(self.stand_ins.to_string());
                self.guarded
                    .create_dir(&s)
                    .map_err(|e| format!("stand-in folder failed: {:?}", e.kind))?;
                (s, Shape::StandIn)
            }
            None => {
                self.stand_ins += 1;
                (
                    self.dir.join("Gone").join(self.stand_ins.to_string()),
                    Shape::Broken,
                )
            }
        };
        // A relative symbolic link inside the version keeps its relative text; anything
        // else is stored as an absolute path into the replica.
        if let LinkKind::Symlink { relative } = kind
            && try_symlink_dir(
                &self.guarded,
                at,
                if relative && matches!(shape, Shape::Inside { .. }) {
                    PathBuf::from(stored)
                } else {
                    target.clone()
                },
            )
        {
            return Ok(shape);
        }
        let mut nt = OsString::from(r"\??\");
        nt.push(target.as_os_str());
        self.guarded
            .recreate_dir_link(at, LinkKind::Junction, &nt, Some(target.as_os_str()))
            .map_err(|e| format!("link re-creation failed: {:?}", e.kind))?;
        Ok(shape)
    }
}

/// Where a re-created link leads, as recorded for the report and the verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    /// To the same relative place inside the version folder.
    Inside { rel: PathBuf, resolves: bool },
    /// Outside the version and reachable: now an empty stand-in inside the test folder.
    StandIn,
    /// Outside the version and not reachable, or not readable as a path: broken.
    Broken,
}

impl Shape {
    fn kind_changed(&self, wanted: LinkKind, g: &GuardedPlatform, at: &Path) -> bool {
        match g.inspect(at) {
            Ok(Node::DirLink(l)) => {
                std::mem::discriminant(&l.kind) != std::mem::discriminant(&wanted)
            }
            _ => true,
        }
    }
}

#[derive(Debug, Default)]
pub struct BuildStats {
    pub folders: u64,
    pub files: u64,
    pub bytes: u64,
    pub links_inside: u64,
    pub links_stand_in: u64,
    pub links_broken: u64,
    pub links_kind_changed: u64,
    pub others_skipped: u64,
    pub marker_files: u64,
    pub exe_placeholders: u64,
    pub shapes: Vec<(PathBuf, Shape)>,
}

fn io_text(what: &str, e: &std::io::Error) -> String {
    format!(
        "{what} failed: {:?} (os error {:?})",
        e.kind(),
        e.raw_os_error()
    )
}

#[cfg(windows)]
fn try_symlink_dir(g: &GuardedPlatform, at: &Path, target: PathBuf) -> bool {
    g.write_check(at);
    if target.is_absolute() {
        g.write_check(&target);
    }
    let link = linkstone_testkit::tree::os_path(at);
    std::os::windows::fs::symlink_dir(&target, &link).is_ok()
}

#[cfg(unix)]
fn try_symlink_dir(g: &GuardedPlatform, at: &Path, target: PathBuf) -> bool {
    g.write_check(at);
    if target.is_absolute() {
        g.write_check(&target);
    }
    std::os::unix::fs::symlink(&target, at).is_ok()
}

/// Set the last write time of the object at `p` itself (a link is not followed).
#[cfg(windows)]
fn set_modified(g: &GuardedPlatform, p: &Path, t: jiff::Timestamp) -> std::io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    g.write_check(p);
    let f = std::fs::OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .share_mode(0x7)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(linkstone_testkit::tree::os_path(p))?;
    f.set_modified(system_time(t))
}

#[cfg(unix)]
fn set_modified(g: &GuardedPlatform, p: &Path, t: jiff::Timestamp) -> std::io::Result<()> {
    g.write_check(p);
    if std::fs::symlink_metadata(p)?.file_type().is_symlink() {
        return Ok(());
    }
    std::fs::File::open(p)?.set_modified(system_time(t))
}

fn system_time(t: jiff::Timestamp) -> std::time::SystemTime {
    let ns = t.as_nanosecond();
    let d = std::time::Duration::from_nanos(ns.unsigned_abs() as u64);
    if ns >= 0 {
        std::time::UNIX_EPOCH + d
    } else {
        std::time::UNIX_EPOCH - d
    }
}

// ---------------------------------------------------------------------------------------
// Verification

/// Compare the replica's listing with the source's: the same relative entries, kinds,
/// sizes, hashes and times; every link the shape recorded when it was made. Returns the
/// problems found, without names.
pub fn verify(
    source: &Listing,
    replica: &Listing,
    shapes: &[(PathBuf, Shape)],
    replica_version: &Path,
    stand_in_root: &Path,
    kind_changes_allowed: bool,
) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    let mut add = |s: &str| problems.push(s.to_string());
    for (rel, s) in &source.entries {
        let r = replica.entries.get(rel);
        match (&s.kind, r) {
            (Kind::Other { .. }, None) => {}
            (Kind::Other { .. }, Some(_)) => add("an entry of another kind was copied"),
            (_, None) => add(&format!("{} missing in the replica", s.kind.word())),
            (Kind::Folder, Some(r)) => {
                if r.kind != Kind::Folder {
                    add("folder became another kind");
                } else if r.modified != s.modified {
                    add("folder time differs");
                }
            }
            (Kind::File { .. }, Some(r)) => {
                if r.kind != s.kind {
                    add("file size or content differs");
                } else if r.modified != s.modified {
                    add("file time differs");
                }
            }
            (
                Kind::Link {
                    kind: sk,
                    resolves: sres,
                    ..
                },
                Some(r),
            ) => {
                let Kind::Link {
                    kind: rk,
                    target_path,
                    resolves: rres,
                    ..
                } = &r.kind
                else {
                    add("link became another kind");
                    continue;
                };
                if sk != rk && !kind_changes_allowed {
                    add("link kind differs");
                }
                let shape = shapes.iter().find(|(p, _)| p == rel).map(|(_, s)| s);
                let ok = match shape {
                    Some(Shape::Inside { rel: t, resolves }) => {
                        target_path
                            .as_deref()
                            .and_then(|tp| inside(tp, replica_version))
                            .is_some_and(|got| comparable(&got) == comparable(t))
                            && rres == resolves
                            && rres == sres
                    }
                    Some(Shape::StandIn) => {
                        *rres
                            && target_path
                                .as_deref()
                                .is_some_and(|tp| inside(tp, stand_in_root).is_some())
                    }
                    Some(Shape::Broken) => !*rres,
                    None => false,
                };
                if !ok {
                    add("link leads somewhere other than recorded");
                }
                if r.modified != s.modified {
                    add("link time differs");
                }
            }
        }
    }
    for (rel, r) in &replica.entries {
        if !source.entries.contains_key(rel) {
            add(&format!("extra {} in the replica", r.kind.word()));
        }
    }
    if !replica.unreadable.is_empty() {
        add("replica entries could not be read");
    }
    let mut counted: std::collections::BTreeMap<String, usize> = Default::default();
    for p in problems {
        *counted.entry(p).or_default() += 1;
    }
    counted
        .into_iter()
        .map(|(p, n)| format!("{p} ({n})"))
        .collect()
}
