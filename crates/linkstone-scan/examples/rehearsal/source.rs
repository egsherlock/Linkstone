//! The source side: a game install the rehearsal copies and must never change.
//!
//! Everything here is read-only by construction:
//! - [`SourceRead`] is the only way the rest of the program reaches a source path. It
//!   offers four calls: list a folder, read a path's facts, inspect a link, open a file
//!   for reading. None of them can change anything.
//! - [`ReadOnlySource`] implements it with OS handles that carry read access only: the
//!   platform's `read_dir`, `file_info` and `inspect` (each opens with attribute-read
//!   access, never following a link), and a file open with read access alone, full
//!   sharing (read, write, delete: the program never locks anything) and no link
//!   following. No handle with write, delete or write-attribute access is ever opened on
//!   a source path.
//! - [`read_only_platform`] is what detection is given for the source: its `Fs` and
//!   `LinkOps` refuse every changing call with an error (and count it, so the report shows
//!   any attempt), and pass the reads through.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use jiff::Timestamp;
use linkstone_core::platform::{
    CopiedFile, CreatedLink, DirEntry, FileDigest, FileIdentity, FileInfo, FileLock, Fs, LinkKind,
    LinkOps, Native, Node, Platform, PlatformError, PlatformErrorKind, RecreatedLink, RemovedLink,
    SystemClock,
};
use linkstone_testkit::FakeProcesses;
use sha2::{Digest, Sha256};

/// The four read calls the rehearsal may make on a source path.
pub trait SourceRead {
    /// The entries of a folder, without following links in it.
    fn list(&self, dir: &Path) -> Result<Vec<DirEntry>, PlatformError>;
    /// Facts about the object at `path` itself (a link is not followed).
    fn metadata(&self, path: &Path) -> Result<FileInfo, PlatformError>;
    /// What is at `path`, read from its own handle (a link is not followed).
    fn inspect(&self, path: &Path) -> Result<Node, PlatformError>;
    /// A plain file opened for reading only, with full sharing, never through a link.
    fn open_read(&self, path: &Path) -> std::io::Result<File>;
}

/// The one implementation. The platform value is private and only its three read calls
/// are used.
pub struct ReadOnlySource {
    native: Native,
}

impl ReadOnlySource {
    pub fn new() -> Self {
        Self {
            native: Native::default(),
        }
    }
}

impl SourceRead for ReadOnlySource {
    fn list(&self, dir: &Path) -> Result<Vec<DirEntry>, PlatformError> {
        self.native.read_dir(dir)
    }
    fn metadata(&self, path: &Path) -> Result<FileInfo, PlatformError> {
        self.native.file_info(path)
    }
    fn inspect(&self, path: &Path) -> Result<Node, PlatformError> {
        self.native.inspect(path)
    }
    fn open_read(&self, path: &Path) -> std::io::Result<File> {
        let mut o = std::fs::OpenOptions::new();
        o.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            const SHARE_READ_WRITE_DELETE: u32 = 0x1 | 0x2 | 0x4;
            const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
            const FILE_FLAG_SEQUENTIAL_SCAN: u32 = 0x0800_0000;
            o.share_mode(SHARE_READ_WRITE_DELETE)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_SEQUENTIAL_SCAN);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.custom_flags(libc_o_nofollow());
        }
        o.open(linkstone_testkit::tree::os_path(path))
    }
}

#[cfg(unix)]
fn libc_o_nofollow() -> i32 {
    // O_NOFOLLOW: 0x20000 on Linux, 0x100 on macOS.
    if cfg!(target_os = "macos") {
        0x100
    } else {
        0x20000
    }
}

/// SHA-256 and length of a source file, streamed in 1 MiB chunks.
pub fn hash_source(src: &dyn SourceRead, path: &Path) -> std::io::Result<(String, u64)> {
    let mut f = src.open_read(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut len = 0u64;
    loop {
        let n = match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        h.update(&buf[..n]);
        len += n as u64;
    }
    Ok((hex(&h.finalize()), len))
}

/// The whole of a source file, for copying. Hashed as it is read.
pub fn read_source(src: &dyn SourceRead, path: &Path) -> std::io::Result<(Vec<u8>, String)> {
    let mut f = src.open_read(path)?;
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    let digest = hex(&Sha256::digest(&bytes));
    Ok((bytes, digest))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------------------
// Listings

/// What one entry of a listing is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Folder,
    File {
        len: u64,
        sha256: String,
    },
    /// A directory link, never followed.
    Link {
        kind: LinkKind,
        stored_target: OsString,
        /// The first hop as an absolute path, when the stored target gives one.
        target_path: Option<PathBuf>,
        /// The link could be followed to a folder.
        resolves: bool,
    },
    /// A file link, another reparse point, or something that could not be read.
    Other {
        what: &'static str,
    },
}

impl Kind {
    pub fn word(&self) -> &'static str {
        match self {
            Kind::Folder => "folder",
            Kind::File { .. } => "file",
            Kind::Link { .. } => "link",
            Kind::Other { .. } => "other",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    /// Last write time of the object itself.
    pub modified: Option<Timestamp>,
}

/// Every entry under a `WTF` folder (the folder itself under the empty path), keyed by
/// path relative to it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    pub entries: BTreeMap<PathBuf, Entry>,
    /// Entries that could not be read at all, by relative path.
    pub unreadable: Vec<PathBuf>,
}

impl Listing {
    pub fn files(&self) -> (u64, u64) {
        let mut n = 0;
        let mut bytes = 0;
        for e in self.entries.values() {
            if let Kind::File { len, .. } = e.kind {
                n += 1;
                bytes += len;
            }
        }
        (n, bytes)
    }
    pub fn count(&self, word: &str) -> usize {
        self.entries
            .values()
            .filter(|e| e.kind.word() == word)
            .count()
    }
}

/// List `wtf` and everything below it through `src`, hashing every file.
pub fn list_tree(src: &dyn SourceRead, wtf: &Path) -> Listing {
    let mut out = Listing::default();
    match src.metadata(wtf) {
        Ok(info) => {
            out.entries.insert(
                PathBuf::new(),
                Entry {
                    kind: Kind::Folder,
                    modified: info.modified,
                },
            );
        }
        Err(_) => {
            out.unreadable.push(PathBuf::new());
            return out;
        }
    }
    walk(src, wtf, PathBuf::new(), &mut out, 0);
    out
}

fn walk(src: &dyn SourceRead, dir: &Path, rel: PathBuf, out: &mut Listing, depth: usize) {
    if depth > 64 {
        out.unreadable.push(rel);
        return;
    }
    let entries = match src.list(dir) {
        Ok(e) => e,
        Err(_) => {
            out.unreadable.push(rel);
            return;
        }
    };
    for e in entries {
        let path = dir.join(&e.name);
        let r = rel.join(&e.name);
        let modified = src.metadata(&path).ok().and_then(|i| i.modified);
        let kind = match src.inspect(&path) {
            Ok(Node::Directory { .. }) => {
                out.entries.insert(
                    r.clone(),
                    Entry {
                        kind: Kind::Folder,
                        modified,
                    },
                );
                walk(src, &path, r, out, depth + 1);
                continue;
            }
            Ok(Node::File { .. }) => match hash_source(src, &path) {
                Ok((sha256, len)) => Kind::File { len, sha256 },
                Err(_) => {
                    out.unreadable.push(r);
                    continue;
                }
            },
            Ok(Node::DirLink(l)) => Kind::Link {
                kind: l.kind,
                stored_target: l.stored_target,
                target_path: l.target_path,
                resolves: l.resolves_to.is_ok() && l.target_is_dir == Some(true),
            },
            Ok(Node::FileLink(_)) => Kind::Other { what: "file link" },
            Ok(Node::OtherReparse { .. }) => Kind::Other {
                what: "other reparse point",
            },
            Ok(Node::Unreadable { .. }) | Ok(Node::Absent) | Err(_) => {
                out.unreadable.push(r);
                continue;
            }
        };
        out.entries.insert(r, Entry { kind, modified });
    }
}

/// One difference between two listings, without names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Difference {
    /// "file", "folder", "link", "other".
    pub kind: &'static str,
    /// "missing", "new", "kind", "size", "content", "modified time", "link target".
    pub nature: &'static str,
}

/// Every difference between `before` and `after`, entry by entry.
pub fn compare(before: &Listing, after: &Listing) -> Vec<Difference> {
    let mut out = Vec::new();
    for (p, b) in &before.entries {
        let Some(a) = after.entries.get(p) else {
            out.push(Difference {
                kind: b.kind.word(),
                nature: "missing",
            });
            continue;
        };
        if a.kind.word() != b.kind.word() {
            out.push(Difference {
                kind: b.kind.word(),
                nature: "kind",
            });
            continue;
        }
        match (&b.kind, &a.kind) {
            (
                Kind::File {
                    len: l1,
                    sha256: h1,
                },
                Kind::File {
                    len: l2,
                    sha256: h2,
                },
            ) => {
                if l1 != l2 {
                    out.push(Difference {
                        kind: "file",
                        nature: "size",
                    });
                } else if h1 != h2 {
                    out.push(Difference {
                        kind: "file",
                        nature: "content",
                    });
                }
            }
            (
                Kind::Link {
                    kind: k1,
                    stored_target: t1,
                    ..
                },
                Kind::Link {
                    kind: k2,
                    stored_target: t2,
                    ..
                },
            ) => {
                if k1 != k2 || t1 != t2 {
                    out.push(Difference {
                        kind: "link",
                        nature: "link target",
                    });
                }
            }
            (Kind::Other { what: w1 }, Kind::Other { what: w2 }) if w1 != w2 => {
                out.push(Difference {
                    kind: "other",
                    nature: "kind",
                });
            }
            _ => {}
        }
        if a.modified != b.modified {
            out.push(Difference {
                kind: b.kind.word(),
                nature: "modified time",
            });
        }
    }
    for (p, a) in &after.entries {
        if !before.entries.contains_key(p) {
            out.push(Difference {
                kind: a.kind.word(),
                nature: "new",
            });
        }
    }
    if before.unreadable.len() != after.unreadable.len() {
        out.push(Difference {
            kind: "other",
            nature: "unreadable count",
        });
    }
    out
}

/// Differences grouped as "file content 2, link missing 1".
pub fn summarise(diffs: &[Difference]) -> String {
    let mut m: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for d in diffs {
        *m.entry((d.kind, d.nature)).or_default() += 1;
    }
    m.iter()
        .map(|((k, n), c)| format!("{k} {n} {c}"))
        .collect::<Vec<_>>()
        .join(", ")
}

// ---------------------------------------------------------------------------------------
// Paths

/// Components of an absolute path for comparison: without the `\\?\` prefix, ASCII
/// letters folded on Windows (names there compare without case).
pub fn comparable(p: &Path) -> Vec<OsString> {
    let s = p.as_os_str().to_string_lossy();
    let trimmed = s.strip_prefix(r"\\?\").unwrap_or(&s).to_string();
    let p = PathBuf::from(trimmed);
    p.components()
        .filter(|c| !matches!(c, Component::CurDir))
        .map(|c| {
            let o = c.as_os_str();
            if cfg!(windows) {
                OsString::from(o.to_string_lossy().to_ascii_lowercase())
            } else {
                o.to_os_string()
            }
        })
        .collect()
}

/// `target` relative to `base`, when it lies inside it (compared component by
/// component, see [`comparable`]). The relative part keeps `target`'s own spelling.
pub fn inside(target: &Path, base: &Path) -> Option<PathBuf> {
    let t = comparable(target);
    let b = comparable(base);
    if t.len() < b.len() || t[..b.len()] != b[..] {
        return None;
    }
    let raw = target.as_os_str().to_string_lossy();
    let trimmed = PathBuf::from(raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string());
    // Rebuild from the original components so names keep their exact form.
    let comps: Vec<&OsStr> = trimmed.components().map(|c| c.as_os_str()).collect();
    let mut rel = PathBuf::new();
    for c in comps.iter().skip(b.len()) {
        rel.push(c);
    }
    Some(rel)
}

// ---------------------------------------------------------------------------------------
// The platform detection gets for the source

/// Counts every refused change, so the report can show that none was attempted.
#[derive(Default)]
pub struct Refusals(AtomicUsize);

impl Refusals {
    pub fn count(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

struct ReadOnlyFs {
    native: Native,
    refusals: Arc<Refusals>,
}

impl ReadOnlyFs {
    fn refuse<T>(&self, op: &'static str, path: &Path) -> Result<T, PlatformError> {
        self.refusals.0.fetch_add(1, Ordering::SeqCst);
        Err(PlatformError::new(
            op,
            Some(path),
            PlatformErrorKind::Unsupported,
            None,
        ))
    }
}

impl Fs for ReadOnlyFs {
    fn move_exclusive(&self, from: &Path, _to: &Path) -> Result<(), PlatformError> {
        self.refuse("move_exclusive", from)
    }
    fn replace_file(&self, temp: &Path, _target: &Path) -> Result<(), PlatformError> {
        self.refuse("replace_file", temp)
    }
    fn write_new_file(&self, path: &Path, _bytes: &[u8]) -> Result<FileIdentity, PlatformError> {
        self.refuse("write_new_file", path)
    }
    fn append_sync(&self, path: &Path, _bytes: &[u8]) -> Result<(), PlatformError> {
        self.refuse("append_sync", path)
    }
    fn create_dir(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        self.refuse("create_dir", path)
    }
    fn read_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.native.read_file(path)
    }
    fn read_dir(&self, path: &Path) -> Result<Vec<DirEntry>, PlatformError> {
        self.native.read_dir(path)
    }
    fn file_info(&self, path: &Path) -> Result<FileInfo, PlatformError> {
        self.native.file_info(path)
    }
    fn sync_dir(&self, dir: &Path) -> Result<(), PlatformError> {
        self.refuse("sync_dir", dir)
    }
    fn clear_read_only(&self, path: &Path, _e: FileIdentity) -> Result<bool, PlatformError> {
        self.refuse("clear_read_only", path)
    }
    fn remove_own_file(&self, path: &Path, _e: FileIdentity) -> Result<(), PlatformError> {
        self.refuse("remove_own_file", path)
    }
    fn remove_own_empty_dir(&self, path: &Path, _e: FileIdentity) -> Result<(), PlatformError> {
        self.refuse("remove_own_empty_dir", path)
    }
    fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError> {
        self.refuse("try_lock", path)
    }
    fn lock_held(&self, path: &Path) -> Result<bool, PlatformError> {
        // Asking takes the lock for an instant (see the trait): refused here too.
        self.refuse("lock_held", path)
    }
    fn hash_file(&self, path: &Path) -> Result<FileDigest, PlatformError> {
        self.native.hash_file(path)
    }
    fn copy_file_fresh(&self, from: &Path, _to: &Path) -> Result<CopiedFile, PlatformError> {
        self.refuse("copy_file_fresh", from)
    }
    fn read_own_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.native.read_own_file(path)
    }
    fn restore_read_only(
        &self,
        path: &Path,
        _e: FileIdentity,
        _before: &linkstone_core::platform::Attributes,
    ) -> Result<(), PlatformError> {
        self.refuse("restore_read_only", path)
    }
    fn is_system_litter(&self, name: &std::ffi::OsStr) -> bool {
        self.native.is_system_litter(name)
    }
}

impl LinkOps for ReadOnlyFs {
    fn create_dir_link(&self, temp: &Path, _target: &Path) -> Result<CreatedLink, PlatformError> {
        self.refuse("create_dir_link", temp)
    }
    fn inspect(&self, path: &Path) -> Result<Node, PlatformError> {
        self.native.inspect(path)
    }
    fn remove_dir_link(&self, link: &Path, _t: &OsStr) -> Result<RemovedLink, PlatformError> {
        self.refuse("remove_dir_link", link)
    }
    fn recreate_dir_link(
        &self,
        temp: &Path,
        _kind: LinkKind,
        _stored_target: &OsStr,
        _print_name: Option<&OsStr>,
    ) -> Result<RecreatedLink, PlatformError> {
        self.refuse("recreate_dir_link", temp)
    }
}

/// The platform detection is given for the source: reads pass through, every change is
/// refused and counted. Identity and volume facts are read-only by nature.
pub fn read_only_platform(refusals: Arc<Refusals>) -> Platform {
    let ro = Arc::new(ReadOnlyFs {
        native: Native::default(),
        refusals,
    });
    let n = Arc::new(Native::default());
    Platform {
        fs: ro.clone(),
        links: ro,
        identity: n.clone(),
        volumes: n,
        processes: Arc::new(FakeProcesses::new()),
        clock: Arc::new(SystemClock),
        locations: Default::default(),
    }
}
