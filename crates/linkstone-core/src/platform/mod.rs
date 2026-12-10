//! Everything that differs between Windows, macOS and Linux, or that tests must fake
//! (ARCHITECTURE 6.3). Code outside this module never calls `windows-sys`, `junction` or
//! `libc`, and never moves, writes or removes anything except through [`Fs`] and
//! [`LinkOps`], so the test kit can fail or "crash" any call.
//!
//! Every path given to these traits must be absolute and built from names as enumerated
//! (I-10): no `.` or `..` components. The Windows implementation adds the `\\?\` prefix
//! itself.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub mod denial;
pub mod location;
pub mod mounts;
pub mod processes;
pub mod session;
#[cfg(unix)]
pub mod unix;
#[cfg(windows)]
pub mod windows;

/// Same folder or file, by handle (I-1): volume serial and file ID on Windows
/// (`FILE_ID_INFO`, 128-bit IDs so ReFS works too), `(st_dev, st_ino)` on Unix.
/// Serialised as one string `"<volume hex>:<file hex>"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileIdentity {
    pub volume: u64,
    pub file: u128,
}

impl fmt::Display for FileIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}:{:032x}", self.volume, self.file)
    }
}

impl Serialize for FileIdentity {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for FileIdentity {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        let (v, f) = text
            .split_once(':')
            .ok_or_else(|| serde::de::Error::custom("identity must be \"volume:file\""))?;
        Ok(Self {
            volume: u64::from_str_radix(v, 16).map_err(serde::de::Error::custom)?,
            file: u128::from_str_radix(f, 16).map_err(serde::de::Error::custom)?,
        })
    }
}

/// File attributes that matter to Linkstone (PM-03, CP-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Attributes {
    pub read_only: bool,
    pub hidden: bool,
    pub system: bool,
    /// The raw platform value (Windows attributes, Unix mode bits), for reports.
    pub raw: u32,
    /// macOS: the user lock flags the object carries (`uchg`, Finder's "Locked", and
    /// `uappnd`), which refuse a rename, removal or write of the object itself. Always 0
    /// elsewhere. What [`Fs::restore_read_only`] puts back.
    #[serde(default)]
    pub lock_flags: u32,
}

/// What kind of directory link this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LinkKind {
    /// NTFS junction, tag `0xA0000003`.
    Junction,
    /// Windows symbolic link (tag `0xA000000C`) or a Unix symlink. `relative` is the
    /// Windows `SYMLINK_FLAG_RELATIVE` flag, or a Unix target not starting with `/`.
    Symlink { relative: bool },
}

/// A link as read from its own handle, never by following it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkInfo {
    pub kind: LinkKind,
    /// Reparse tag (Windows); 0 on Unix.
    pub tag: u32,
    /// The target exactly as stored: the substitute name on Windows (`\??\C:\...`), the
    /// `readlink` text on Unix. This is what the journal records and what removal checks.
    pub stored_target: OsString,
    /// The print name (Windows), if any. Informational; may be empty (EX-01).
    pub print_name: Option<OsString>,
    /// The first hop as an openable absolute path (relative targets resolved against the
    /// link's own folder), or `None` when the stored target cannot be turned into one
    /// (for example a relative junction, TESTED E5).
    pub target_path: Option<PathBuf>,
    /// The result of opening the path and following every link: the identity it lands
    /// on, or the OS error code (2, 3, 1921, 123, 267 mean broken, section 2 K6).
    pub resolves_to: Result<FileIdentity, i32>,
    /// Whether the followed target is a directory, when it could be opened.
    pub target_is_dir: Option<bool>,
    /// A junction whose target is a volume root (`\??\Volume{...}\` or `\??\C:\`):
    /// a mount point, never touched (K8).
    pub volume_root_target: bool,
    /// Attributes of the link object itself.
    pub attributes: Attributes,
    /// Identity of the link object itself (not followed).
    pub identity: FileIdentity,
}

/// What is at a path, read without following the last component (FAILURE-MODES 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    /// Nothing there (error 2 or 3).
    Absent,
    /// A plain directory with no reparse attribute.
    Directory {
        identity: FileIdentity,
        attributes: Attributes,
    },
    /// A plain file with no reparse attribute.
    File {
        identity: FileIdentity,
        len: u64,
        link_count: u32,
        attributes: Attributes,
    },
    /// A directory link: a junction, a directory symbolic link, or (Unix) any symlink. On
    /// Unix every symlink is reported here, whatever it leads to; one that does not lead
    /// to a folder is broken (K6), told by [`LinkInfo::target_is_dir`].
    DirLink(LinkInfo),
    /// A Windows symbolic link to a file (K7). Never returned on Unix.
    FileLink(LinkInfo),
    /// Any other reparse point (cloud placeholder, dedup, unknown): never touched (K8).
    OtherReparse { tag: u32, directory: bool },
    /// The read itself was refused (access denied, sharing violation): K9.
    Unreadable { code: i32 },
}

/// One entry of a directory listing, read without following links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    /// The name exactly as enumerated (I-10, FS-09): never trimmed or normalised.
    pub name: OsString,
    pub kind: EntryKind,
    pub len: u64,
    pub attributes: Attributes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Directory,
    File,
    /// A reparse point or symlink of any kind. Never descended into.
    Link,
}

/// Facts about one file or folder, read without following it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInfo {
    pub identity: FileIdentity,
    pub is_dir: bool,
    pub is_link: bool,
    pub len: u64,
    /// Last write time, for CP-03 and CP-05 only; never to decide "changed" (CP-14).
    pub modified: Option<jiff::Timestamp>,
    /// More than 1 means hard links exist (CP-10).
    pub link_count: u32,
    pub attributes: Attributes,
}

/// A held per-install lock (I-6). Dropping it releases the lock.
pub struct FileLock {
    _file: Option<std::fs::File>,
}

impl FileLock {
    pub(crate) fn from_file(file: std::fs::File) -> Self {
        Self { _file: Some(file) }
    }
    /// A lock that holds nothing, for fakes.
    pub fn detached() -> Self {
        Self { _file: None }
    }
}

impl fmt::Debug for FileLock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FileLock")
    }
}

/// What a link creation produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedLink {
    /// The target as stored, to be journalled and later passed to removal.
    pub stored_target: OsString,
    /// Identity of the new link object (I-11 temp item).
    pub link_identity: FileIdentity,
    /// Identity the new link resolves to (equals the target's).
    pub resolves_to: FileIdentity,
}

/// What an exact re-creation produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecreatedLink {
    /// Identity of the new link object (I-11 temp item).
    pub link_identity: FileIdentity,
    /// Where it leads now, if it can be followed; a link re-created to a missing target
    /// is broken, as it was before.
    pub resolves_to: Result<FileIdentity, i32>,
}

/// A file's SHA-256 (lower-case hex, as in restore manifests) and length.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FileDigest {
    pub sha256: String,
    pub len: u64,
}

/// What [`Fs::copy_file_fresh`] wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopiedFile {
    /// Identity of the new file (I-11 temp item).
    pub identity: FileIdentity,
    /// Digest of the bytes written, computed while writing.
    pub digest: FileDigest,
}

/// Files the system itself leaves in folders a person browses, which are not settings:
/// Finder's `.DS_Store` on macOS. Always `false` elsewhere. They count as content
/// nowhere (a folder holding only one is empty, K2) and are left out of restore
/// manifests, because Finder rewrites them whenever the folder is opened.
pub fn is_system_litter(name: &std::ffi::OsStr) -> bool {
    cfg!(target_os = "macos") && name == ".DS_Store"
}

/// Chunk size for streamed reads.
pub const STREAM_CHUNK: usize = 1 << 20;

/// Lower-case hex of a SHA-256 digest.
pub fn digest_of(bytes: &[u8]) -> FileDigest {
    use sha2::Digest;
    FileDigest {
        sha256: hex(&sha2::Sha256::digest(bytes)),
        len: bytes.len() as u64,
    }
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from(DIGITS[usize::from(b >> 4)]));
        s.push(char::from(DIGITS[usize::from(b & 0xF)]));
    }
    s
}

/// Stream `src` into an optional `dst`, hashing what passes through. Shared by both
/// implementations once each has opened its files with its own no-follow rules.
pub(crate) fn stream(
    op: &'static str,
    path: &Path,
    mut src: impl std::io::Read,
    mut dst: Option<&mut std::fs::File>,
) -> Result<FileDigest, PlatformError> {
    use sha2::Digest;
    use std::io::Write;
    let mut hasher = sha2::Sha256::new();
    let mut buf = vec![0u8; STREAM_CHUNK];
    let mut len = 0u64;
    loop {
        let n = match src.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(PlatformError::from_io(op, path, &e)),
        };
        hasher.update(&buf[..n]);
        if let Some(d) = dst.as_deref_mut() {
            d.write_all(&buf[..n])
                .map_err(|e| PlatformError::from_io(op, path, &e))?;
        }
        len += n as u64;
    }
    Ok(FileDigest {
        sha256: hex(&hasher.finalize()),
        len,
    })
}

/// What a link removal did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovedLink {
    /// The read-only attribute was set on the link object and cleared first (PM-03).
    pub cleared_read_only: bool,
}

/// Facts about the volume a path is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VolumeInfo {
    /// Volume serial as `GetVolumeInformationByHandleW` reports it (32-bit) on Windows,
    /// `st_dev` on Unix. Not the same number as [`FileIdentity::volume`] on Windows.
    pub serial: u64,
    /// "NTFS", "ReFS", "exFAT", "apfs"...
    pub fs_name: String,
    /// The volume reports reparse point (Windows) or symlink support (FS-01).
    pub supports_links: bool,
    /// A network drive or share (FS-03).
    pub is_remote: bool,
    /// Removable media (FS-04).
    pub is_removable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CloudProvider {
    OneDrive,
    Dropbox,
    GoogleDrive,
    ICloud,
    /// Cloud placeholder attributes found, provider not known (FS-14).
    Unknown,
}

/// A running process, as a process probe reports it.
///
/// `short_name`, `thread_names` and `command_words` are what a game run through Wine
/// shows on Linux (DECISIONS 2026-12-10 night, 6; L5-1): there `exe` is the Wine loader,
/// never `Wow.exe`. They are the kernel's raw bytes, not guaranteed to be UTF-8, so they
/// are kept as bytes and never decoded; [`processes::process_is_program`] compares them
/// with a program name byte by byte, ignoring ASCII case only. They are empty on Windows
/// and macOS, where `name` and `exe` already say what the program is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunningProcess {
    /// The image name, such as `Wow.exe`. On Linux the last name of `exe` when it can be
    /// read (under Wine that is the loader, such as `wine64-preloader`), else the short
    /// name.
    pub name: OsString,
    /// The full image path, or `None` when it could not be read (treated as running,
    /// LK-03).
    pub exe: Option<PathBuf>,
    /// Linux: the process's short name as the kernel keeps it (`/proc/<pid>/comm`, the
    /// trailing newline removed): at most [`processes::SHORT_NAME_MAX`] bytes, cut there
    /// by the kernel. Wine sets it to the Windows program's file name (`Wow.exe`).
    /// `None` when unreadable or empty, and always on Windows and macOS.
    pub short_name: Option<Vec<u8>>,
    /// Linux: the short names of the process's other threads (`/proc/<pid>/task/*/comm`),
    /// each once, none equal to `short_name`, from at most
    /// [`processes::THREADS_LOOKED_AT`] threads (L5-1). A program that renames its main
    /// thread may leave its own name here. Empty for a kernel thread, when unreadable, and
    /// always on Windows and macOS.
    pub thread_names: Vec<Vec<u8>>,
    /// Linux: the words of the command line (`/proc/<pid>/cmdline` split at its NULs, empty
    /// words left out), at most [`processes::COMMAND_WORDS_MAX`] of them, from the first
    /// [`processes::COMMAND_LINE_CAP`] bytes (L5-1). Under Wine 10 the first is the path
    /// the program was started with (a Windows, `Z:\` or Unix path); other launchers may
    /// put the loader first and the program later. Empty when unreadable, for kernel
    /// threads, and always on Windows and macOS.
    pub command_words: Vec<Vec<u8>>,
}

/// Directory links: create at a temporary name, inspect, remove a verified one.
pub trait LinkOps: Send + Sync {
    /// Create a directory link at `temp` pointing at `target` (Windows: a junction to the
    /// final path of `target`, FS-06; Unix: a relative symlink, MAC.md 3). `temp` must not
    /// exist: "already exists" is an error, never "carry on" (A-04, I-5). The new link is
    /// verified to resolve to `target`'s identity before this returns.
    fn create_dir_link(&self, temp: &Path, target: &Path) -> Result<CreatedLink, PlatformError>;

    /// Read what is at `path` without following it (FAILURE-MODES section 2 raw facts).
    /// Turning this into K0-K9 needs context and is done by [`crate::classify`].
    fn inspect(&self, path: &Path) -> Result<Node, PlatformError>;

    /// Remove a directory link only if it is a junction or a directory symbolic link (any
    /// symlink on Unix), not a volume root, and its stored target equals
    /// `expected_stored_target` exactly. Windows checks and deletes through the link's own
    /// handle; Unix checks relative to the pinned parent folder and confirms the same
    /// object by device and inode just before `unlinkat` (a short window remains, N3-9).
    /// Clears read-only (Windows) or the Locked flag (macOS) on the link object first if
    /// set (I-7, PM-03). Never touches the target.
    fn remove_dir_link(
        &self,
        link: &Path,
        expected_stored_target: &std::ffi::OsStr,
    ) -> Result<RemovedLink, PlatformError>;

    /// Re-create, at the temporary name `temp`, a directory link exactly as it was
    /// recorded (`kind`, `stored_target` and `print_name` from its [`LinkInfo`]), for
    /// bring back (section 4: "re-create the recorded link"). The target need not exist,
    /// so a broken link comes back broken. The only check is that what was written reads
    /// back identically. `temp` must not exist (A-04); never call it on the final name
    /// (I-5). Windows re-creates junctions only (a directory symbolic link needs
    /// Developer Mode and is replaced by a junction, EX-13); Unix re-creates symlinks
    /// only; other kinds, and a junction to a volume root, are refused. An empty stored
    /// text (a link macOS lets other tools make) is never re-created: refused as
    /// [`PlatformErrorKind::Unsupported`] on Unix and [`PlatformErrorKind::BadPath`] on
    /// Windows. An implementation that cannot do it says so with
    /// [`fallback::recreate_dir_link`].
    fn recreate_dir_link(
        &self,
        temp: &Path,
        kind: LinkKind,
        stored_target: &std::ffi::OsStr,
        print_name: Option<&std::ffi::OsStr>,
    ) -> Result<RecreatedLink, PlatformError>;
}

/// Identity by handle and the I-2 component walk.
pub trait Identity: Send + Sync {
    /// Identity following every link (I-1).
    fn identity(&self, path: &Path) -> Result<FileIdentity, PlatformError>;
    /// Identity of the object at `path` itself, not following a final link.
    fn identity_no_follow(&self, path: &Path) -> Result<FileIdentity, PlatformError>;
    /// Check `from` and every component of `path` below it, without following links:
    /// each must be a plain directory (I-2). `path` must start with `from`. Fails with
    /// [`PlatformErrorKind::ComponentIsLink`] or [`PlatformErrorKind::ComponentNotDirectory`]
    /// naming the first bad component.
    fn require_real_components(&self, path: &Path, from: &Path) -> Result<(), PlatformError>;
    /// The final path of an existing folder or file after following every link
    /// (`GetFinalPathNameByHandleW`, DOS form, with `\\?\`; `realpath` on Unix) (FS-06).
    fn final_path(&self, path: &Path) -> Result<PathBuf, PlatformError>;
}

/// Volume and drive facts (FS-01 to FS-05, FS-13, FS-14).
pub trait VolumeProbe: Send + Sync {
    fn volume(&self, path: &Path) -> Result<VolumeInfo, PlatformError>;
    /// Bytes free for the current user on the volume holding `path`.
    fn free_space(&self, path: &Path) -> Result<u64, PlatformError>;
    /// Cloud placeholder attributes on `path` or any of its ancestors. The real
    /// implementations look at attributes only; known sync roots are the scan crate's.
    fn cloud_sync(&self, path: &Path) -> Option<CloudProvider>;
    /// Whether the folder `path` treats names case-sensitively (EX-25: then
    /// `SavedVariables` and `savedvariables` can both exist). Windows: the per-folder
    /// flag; a volume that has no such flag reports `false`. macOS: the volume's
    /// setting. Linux: always `true`. The default, for implementations that cannot
    /// tell, is an [`PlatformErrorKind::Unsupported`] error, which callers must treat
    /// as "refuse".
    fn case_sensitive_dir(&self, path: &Path) -> Result<bool, PlatformError> {
        Err(PlatformError::new(
            "case_sensitive_dir",
            Some(path),
            PlatformErrorKind::Unsupported,
            None,
        ))
    }
}

/// Running processes. The real implementation belongs to the scan crate; the test kit
/// has a fake.
pub trait ProcessProbe: Send + Sync {
    /// The running processes. A probe may answer from a list it read a moment ago.
    fn running_processes(&self) -> Result<Vec<RunningProcess>, PlatformError>;

    /// The running processes read now, never a list kept from before (L5-5): for the
    /// checks made while a change runs. The default is [`Self::running_processes`], right
    /// for every probe that keeps nothing.
    fn running_processes_now(&self) -> Result<Vec<RunningProcess>, PlatformError> {
        self.running_processes()
    }
}

/// A probe whose every answer is read now: [`ProcessProbe::running_processes_now`] of the
/// probe inside (L5-5). Wrap a platform's probe in this for checks that must not see a
/// list from before, such as the engine's checks during a run.
pub struct FreshProcesses(pub Arc<dyn ProcessProbe>);

impl ProcessProbe for FreshProcesses {
    fn running_processes(&self) -> Result<Vec<RunningProcess>, PlatformError> {
        self.0.running_processes_now()
    }
}

pub trait Clock: Send + Sync {
    fn now(&self) -> jiff::Timestamp;
}

/// The real clock.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> jiff::Timestamp {
        jiff::Timestamp::now()
    }
}

/// Every move, copy, write, sync, read and removal the core will ever do. One call is
/// one injection point for the test kit's fault injection (ARCHITECTURE 7.2).
pub trait Fs: Send + Sync {
    /// Same-volume move of a file or folder that fails if `to` exists. Never replaces,
    /// never copies (MOVEFILE without REPLACE_EXISTING or COPY_ALLOWED; Linux
    /// RENAME_NOREPLACE; macOS RENAME_EXCL; on a Unix volume without either, the fallback
    /// in `platform::unix::move_exclusive_fallback`). Write-through. Cross-volume fails
    /// ([`PlatformErrorKind::NotSameDevice`]) and is never retried as copy (MC-07, FS-05).
    fn move_exclusive(&self, from: &Path, to: &Path) -> Result<(), PlatformError>;
    /// The one deliberate replace: rename a verified temp file over `target`, with
    /// write-through (CP rules, I-5). Files only.
    fn replace_file(&self, temp: &Path, target: &Path) -> Result<(), PlatformError>;
    /// Create a new file (fails if the name exists, including a link at the name, which is
    /// never followed), write `bytes`, flush to disk. Normal attributes (CP-09). Returns
    /// the new file's identity.
    fn write_new_file(&self, path: &Path, bytes: &[u8]) -> Result<FileIdentity, PlatformError>;
    /// Append `bytes` to one of Linkstone's own files (created if absent) and flush to
    /// disk before returning (I-4). A link at the name is refused, never followed (N3-8:
    /// [`PlatformErrorKind::ComponentIsLink`]).
    fn append_sync(&self, path: &Path, bytes: &[u8]) -> Result<(), PlatformError>;
    /// Create one folder; fails if the name exists. Not recursive.
    fn create_dir(&self, path: &Path) -> Result<FileIdentity, PlatformError>;
    fn read_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError>;
    /// Read one of Linkstone's own files (journal, manifests, link lists) without
    /// following a link at its name (N3-8): a link there fails with
    /// [`PlatformErrorKind::ComponentIsLink`], which the engine treats as look-only. An
    /// implementation that cannot tell says so with [`fallback::read_own_file`].
    fn read_own_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError>;
    /// List a folder without following links in it. Names as enumerated.
    fn read_dir(&self, path: &Path) -> Result<Vec<DirEntry>, PlatformError>;
    /// Facts about `path` itself, not following a final link.
    fn file_info(&self, path: &Path) -> Result<FileInfo, PlatformError>;
    /// Make a rename in `dir` durable (Unix `fsync` on the folder; a no-op on Windows,
    /// where moves are write-through).
    fn sync_dir(&self, dir: &Path) -> Result<(), PlatformError>;
    /// Clear read-only (Windows attribute; Unix write bit; macOS Locked flag) on the object
    /// whose identity is `expected` (CP-08, after the user said "Replace it"), acting on
    /// that object itself, never through a link. Returns whether anything was set.
    fn clear_read_only(&self, path: &Path, expected: FileIdentity) -> Result<bool, PlatformError>;
    /// Put back on the object whose identity is `expected` the read-only that
    /// [`Fs::clear_read_only`] cleared, as `before` (its attributes read before that) had
    /// it: the Windows attribute, the Unix mode bits, the macOS lock flags. Acts on the
    /// object itself, never through a link; adds nothing `before` did not have. For a
    /// rollback after the user said "Replace it" and the change was put back. An
    /// implementation that cannot says so with [`fallback::restore_read_only`].
    fn restore_read_only(
        &self,
        path: &Path,
        expected: FileIdentity,
        before: &Attributes,
    ) -> Result<(), PlatformError>;
    /// Whether `name` is a file the system itself leaves in folders (see
    /// [`is_system_litter`]): never content, never counted or hashed, never a reason to
    /// call a folder changed or not empty; it moves with its folder. The platforms answer
    /// [`is_system_litter`]; a wrapper forwards it; a test double may widen it to
    /// exercise the macOS paths.
    fn is_system_litter(&self, name: &std::ffi::OsStr) -> bool;
    /// Remove a file Linkstone created, only if its identity is `expected` (I-11).
    fn remove_own_file(&self, path: &Path, expected: FileIdentity) -> Result<(), PlatformError>;
    /// Remove an empty folder Linkstone created, only if its identity is `expected` and it
    /// is empty (I-11). Never recursive.
    fn remove_own_empty_dir(
        &self,
        path: &Path,
        expected: FileIdentity,
    ) -> Result<(), PlatformError>;
    /// Open (creating if needed) and lock `path` exclusively, with no sharing on Windows
    /// (I-6). Fails with [`PlatformErrorKind::SharingViolation`] or
    /// [`PlatformErrorKind::Locked`] when another holder has it, and with
    /// [`PlatformErrorKind::ComponentIsLink`] when the name is a link (never followed or
    /// created through, N3-8).
    fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError>;
    /// Whether another holder has the lock at `path` (I-6), for look-only screens and
    /// `--check` mode. Never creates the file: an absent file means "not held".
    ///
    /// Neither OS can be asked without touching the lock. Windows opens the file for
    /// reading (the holder opened it with no sharing, so that fails with 32 while held);
    /// Unix takes a shared lock. Either is dropped at once, but for that instant another
    /// window's [`Fs::try_lock`] fails as if a second window were working; it then says
    /// "already working in another window" and the user tries again. Nothing is changed
    /// and the answer given here is always correct. An implementation that cannot tell
    /// says so with [`fallback::lock_held`].
    fn lock_held(&self, path: &Path) -> Result<bool, PlatformError>;

    /// SHA-256 and length of a file, read in chunks of [`STREAM_CHUNK`] so nothing is
    /// held whole in memory (CP-05, CP-14, manifests). Never follows a link: a link,
    /// reparse point or folder at `path` is refused with [`PlatformErrorKind::BadPath`].
    /// [`fallback::hash_file`] reads the whole file through [`Fs::read_file`].
    fn hash_file(&self, path: &Path) -> Result<FileDigest, PlatformError>;

    /// Copy `from` into a new file `to` in chunks: `to` must not exist (it is created
    /// exclusively), is written with normal attributes and never by a system copy call
    /// (CP-09), and is flushed to disk before this returns. Returns the new file's
    /// identity and the digest of what was written, so the caller can compare it with the
    /// source's digest without reading again (CP-05). `from` is never followed if it is a
    /// link (refused with [`PlatformErrorKind::BadPath`]). If it fails part-way, a partial
    /// file may be left at `to`; the caller named it, so it finds it there and removes
    /// it with [`Fs::remove_own_file`] after reading its identity (I-11).
    /// [`fallback::copy_file_fresh`] goes through [`Fs::read_file`] and
    /// [`Fs::write_new_file`].
    fn copy_file_fresh(&self, from: &Path, to: &Path) -> Result<CopiedFile, PlatformError>;
}

/// What an [`Fs`] or [`LinkOps`] that cannot do better says it does instead, by name.
///
/// The traits have no default methods: a wrapper that left a method at a default would
/// silently skip its own checks and the platform's (it happened twice: `read_own_file`
/// and `restore_read_only`). Every implementation writes every method, forwarding it or
/// calling one of these on purpose, and the build fails when one is missing.
///
/// A wrapper that forwards every method builds:
///
/// ```
/// use std::path::Path;
/// use linkstone_core::platform::*;
/// struct Wrapper(Native);
/// impl Fs for Wrapper {
///     fn move_exclusive(&self, a: &Path, b: &Path) -> Result<(), PlatformError> { self.0.move_exclusive(a, b) }
///     fn replace_file(&self, a: &Path, b: &Path) -> Result<(), PlatformError> { self.0.replace_file(a, b) }
///     fn write_new_file(&self, p: &Path, b: &[u8]) -> Result<FileIdentity, PlatformError> { self.0.write_new_file(p, b) }
///     fn append_sync(&self, p: &Path, b: &[u8]) -> Result<(), PlatformError> { self.0.append_sync(p, b) }
///     fn create_dir(&self, p: &Path) -> Result<FileIdentity, PlatformError> { self.0.create_dir(p) }
///     fn read_file(&self, p: &Path) -> Result<Vec<u8>, PlatformError> { self.0.read_file(p) }
///     fn read_own_file(&self, p: &Path) -> Result<Vec<u8>, PlatformError> { self.0.read_own_file(p) }
///     fn read_dir(&self, p: &Path) -> Result<Vec<DirEntry>, PlatformError> { self.0.read_dir(p) }
///     fn file_info(&self, p: &Path) -> Result<FileInfo, PlatformError> { self.0.file_info(p) }
///     fn sync_dir(&self, p: &Path) -> Result<(), PlatformError> { self.0.sync_dir(p) }
///     fn clear_read_only(&self, p: &Path, e: FileIdentity) -> Result<bool, PlatformError> { self.0.clear_read_only(p, e) }
///     fn restore_read_only(&self, p: &Path, e: FileIdentity, b: &Attributes) -> Result<(), PlatformError> { self.0.restore_read_only(p, e, b) }
///     fn remove_own_file(&self, p: &Path, e: FileIdentity) -> Result<(), PlatformError> { self.0.remove_own_file(p, e) }
///     fn remove_own_empty_dir(&self, p: &Path, e: FileIdentity) -> Result<(), PlatformError> { self.0.remove_own_empty_dir(p, e) }
///     fn try_lock(&self, p: &Path) -> Result<FileLock, PlatformError> { self.0.try_lock(p) }
///     fn lock_held(&self, p: &Path) -> Result<bool, PlatformError> { self.0.lock_held(p) }
///     fn hash_file(&self, p: &Path) -> Result<FileDigest, PlatformError> { self.0.hash_file(p) }
///     fn copy_file_fresh(&self, a: &Path, b: &Path) -> Result<CopiedFile, PlatformError> { self.0.copy_file_fresh(a, b) }
///     fn is_system_litter(&self, n: &std::ffi::OsStr) -> bool { self.0.is_system_litter(n) }
/// }
/// ```
///
/// One that leaves a method out does not (this is the test that it stays so):
///
/// ```compile_fail
/// use std::path::Path;
/// use linkstone_core::platform::*;
/// struct Wrapper(Native);
/// impl Fs for Wrapper {
///     fn move_exclusive(&self, a: &Path, b: &Path) -> Result<(), PlatformError> { self.0.move_exclusive(a, b) }
///     fn replace_file(&self, a: &Path, b: &Path) -> Result<(), PlatformError> { self.0.replace_file(a, b) }
///     fn write_new_file(&self, p: &Path, b: &[u8]) -> Result<FileIdentity, PlatformError> { self.0.write_new_file(p, b) }
///     fn append_sync(&self, p: &Path, b: &[u8]) -> Result<(), PlatformError> { self.0.append_sync(p, b) }
///     fn create_dir(&self, p: &Path) -> Result<FileIdentity, PlatformError> { self.0.create_dir(p) }
///     fn read_file(&self, p: &Path) -> Result<Vec<u8>, PlatformError> { self.0.read_file(p) }
///     fn read_own_file(&self, p: &Path) -> Result<Vec<u8>, PlatformError> { self.0.read_own_file(p) }
///     fn read_dir(&self, p: &Path) -> Result<Vec<DirEntry>, PlatformError> { self.0.read_dir(p) }
///     fn file_info(&self, p: &Path) -> Result<FileInfo, PlatformError> { self.0.file_info(p) }
///     fn sync_dir(&self, p: &Path) -> Result<(), PlatformError> { self.0.sync_dir(p) }
///     fn clear_read_only(&self, p: &Path, e: FileIdentity) -> Result<bool, PlatformError> { self.0.clear_read_only(p, e) }
///     fn restore_read_only(&self, p: &Path, e: FileIdentity, b: &Attributes) -> Result<(), PlatformError> { self.0.restore_read_only(p, e, b) }
///     fn remove_own_file(&self, p: &Path, e: FileIdentity) -> Result<(), PlatformError> { self.0.remove_own_file(p, e) }
///     fn remove_own_empty_dir(&self, p: &Path, e: FileIdentity) -> Result<(), PlatformError> { self.0.remove_own_empty_dir(p, e) }
///     fn try_lock(&self, p: &Path) -> Result<FileLock, PlatformError> { self.0.try_lock(p) }
///     fn lock_held(&self, p: &Path) -> Result<bool, PlatformError> { self.0.lock_held(p) }
///     fn hash_file(&self, p: &Path) -> Result<FileDigest, PlatformError> { self.0.hash_file(p) }
///     fn copy_file_fresh(&self, a: &Path, b: &Path) -> Result<CopiedFile, PlatformError> { self.0.copy_file_fresh(a, b) }
///     // is_system_litter left out: the build fails.
/// }
/// ```
pub mod fallback {
    use std::path::Path;

    use super::{
        Attributes, CopiedFile, FileDigest, FileIdentity, Fs, LinkKind, PlatformError,
        PlatformErrorKind, RecreatedLink, digest_of,
    };

    fn unsupported<T>(op: &'static str, path: &Path) -> Result<T, PlatformError> {
        Err(PlatformError::new(
            op,
            Some(path),
            PlatformErrorKind::Unsupported,
            None,
        ))
    }

    /// Reads through [`Fs::read_file`], which may follow a link at the name.
    pub fn read_own_file<F: Fs + ?Sized>(fs: &F, path: &Path) -> Result<Vec<u8>, PlatformError> {
        fs.read_file(path)
    }

    /// Cannot put read-only back: [`PlatformErrorKind::Unsupported`].
    pub fn restore_read_only(
        path: &Path,
        _expected: FileIdentity,
        _before: &Attributes,
    ) -> Result<(), PlatformError> {
        unsupported("restore_read_only", path)
    }

    /// Cannot tell: [`PlatformErrorKind::Unsupported`].
    pub fn lock_held(path: &Path) -> Result<bool, PlatformError> {
        unsupported("lock_held", path)
    }

    /// The whole file through [`Fs::read_file`], held in memory.
    pub fn hash_file<F: Fs + ?Sized>(fs: &F, path: &Path) -> Result<FileDigest, PlatformError> {
        Ok(digest_of(&fs.read_file(path)?))
    }

    /// Through [`Fs::read_file`] and [`Fs::write_new_file`], held in memory.
    pub fn copy_file_fresh<F: Fs + ?Sized>(
        fs: &F,
        from: &Path,
        to: &Path,
    ) -> Result<CopiedFile, PlatformError> {
        let bytes = fs.read_file(from)?;
        let identity = fs.write_new_file(to, &bytes)?;
        Ok(CopiedFile {
            identity,
            digest: digest_of(&bytes),
        })
    }

    /// Cannot re-create a link: [`PlatformErrorKind::Unsupported`].
    pub fn recreate_dir_link(
        temp: &Path,
        _kind: LinkKind,
        _stored_target: &std::ffi::OsStr,
        _print_name: Option<&std::ffi::OsStr>,
    ) -> Result<RecreatedLink, PlatformError> {
        unsupported("recreate_dir_link", temp)
    }
}

/// Where detection looks; filled by the scan crate.
#[derive(Debug, Clone, Default)]
pub struct Locations {
    pub product_db: Vec<PathBuf>,
    pub preferences_dir: Option<PathBuf>,
}

/// The whole seam in one value. Cheap to clone.
#[derive(Clone)]
pub struct Platform {
    pub fs: Arc<dyn Fs>,
    pub links: Arc<dyn LinkOps>,
    pub identity: Arc<dyn Identity>,
    pub volumes: Arc<dyn VolumeProbe>,
    pub processes: Arc<dyn ProcessProbe>,
    pub clock: Arc<dyn Clock>,
    pub locations: Locations,
}

impl Platform {
    /// The real platform for this OS with the system clock. The process probe is
    /// supplied by the caller (the scan crate owns the real one).
    pub fn native(processes: Arc<dyn ProcessProbe>) -> Self {
        let n = Arc::new(Native::default());
        Self {
            fs: n.clone(),
            links: n.clone(),
            identity: n.clone(),
            volumes: n,
            processes,
            clock: Arc::new(SystemClock),
            locations: Locations::default(),
        }
    }
}

/// The real implementation for this OS: implements [`Fs`], [`LinkOps`], [`Identity`] and
/// [`VolumeProbe`].
#[cfg(windows)]
pub type Native = windows::WindowsPlatform;
#[cfg(unix)]
pub type Native = unix::UnixPlatform;

/// Why a platform call failed. `code` is the raw OS error when there was one.
///
/// Its display is for error details, which reach the player's "Copy report": paths in it
/// are shortened to their last two names ([`crate::model::short_path`]). The fields keep
/// the full paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformError {
    pub op: &'static str,
    pub path: Option<PathBuf>,
    pub kind: PlatformErrorKind,
    pub code: Option<i32>,
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use crate::model::short_path;
        let path = self.path.as_deref().map(short_path);
        write!(f, "{} failed on {path:?}: ", self.op)?;
        match &self.kind {
            PlatformErrorKind::ComponentIsLink { at } => {
                write!(f, "ComponentIsLink {{ at: {:?} }}", short_path(at))?;
            }
            PlatformErrorKind::ComponentNotDirectory { at } => {
                write!(f, "ComponentNotDirectory {{ at: {:?} }}", short_path(at))?;
            }
            PlatformErrorKind::TargetMismatch { found } => write!(
                f,
                "TargetMismatch {{ found: {:?} }}",
                short_path(Path::new(found))
            )?,
            other => write!(f, "{other:?}")?,
        }
        write!(f, " (os error {:?})", self.code)
    }
}

impl std::error::Error for PlatformError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformErrorKind {
    /// 2, 3 / ENOENT.
    NotFound,
    /// 80, 183 / EEXIST.
    AlreadyExists,
    /// 5 / EACCES, EPERM. Ambiguous on Windows (PM-01): a file open inside, a working
    /// folder inside, or a real permission problem.
    AccessDenied,
    /// 32, 33: a handle on the item itself without the needed sharing.
    SharingViolation,
    /// A lock held by someone else (I-6).
    Locked,
    /// 17 / EXDEV (MC-07, FS-05).
    NotSameDevice,
    /// 39, 112 / ENOSPC (FS-13).
    DiskFull,
    /// 145 / ENOTEMPTY.
    DirectoryNotEmpty,
    /// 267 / ENOTDIR.
    NotADirectory,
    /// 123: a name or stored target the OS rejects.
    InvalidName,
    /// 1921 / ELOOP (EX-12).
    LinkLoop,
    /// 1314: creating a symbolic link needs Developer Mode or admin (EX-13).
    PrivilegeNotHeld,
    /// I-2: a component on the path is a link. `at` names it.
    ComponentIsLink { at: PathBuf },
    /// I-2: a component on the path is not a folder.
    ComponentNotDirectory { at: PathBuf },
    /// Removal refused: the item is not a junction or directory symbolic link (I-7).
    NotALink,
    /// Removal refused: a reparse tag Linkstone never touches (K8).
    UnexpectedTag(u32),
    /// Removal refused: a junction to a volume root (K8).
    VolumeRootTarget,
    /// Removal refused: the stored target differs from what the journal says (I-7, UN-06).
    TargetMismatch { found: OsString },
    /// Removal refused: the item's identity differs from what the journal says (I-11).
    IdentityMismatch { found: FileIdentity },
    /// A newly made link did not resolve to the target (I-5 verify step).
    LinkVerifyFailed,
    /// A relative or otherwise unusable path was passed in (I-10).
    BadPath,
    /// Not available on this platform.
    Unsupported,
    /// Anything else; see `code`.
    Other,
}

impl PlatformError {
    pub fn new(
        op: &'static str,
        path: Option<&Path>,
        kind: PlatformErrorKind,
        code: Option<i32>,
    ) -> Self {
        Self {
            op,
            path: path.map(Path::to_path_buf),
            kind,
            code,
        }
    }

    /// From a raw OS error code, mapped to a kind for this platform.
    pub fn from_code(op: &'static str, path: &Path, code: i32) -> Self {
        Self::new(op, Some(path), kind_from_code(code), Some(code))
    }

    pub fn from_io(op: &'static str, path: &Path, err: &std::io::Error) -> Self {
        match err.raw_os_error() {
            Some(code) => Self::from_code(op, path, code),
            None => {
                let kind = match err.kind() {
                    std::io::ErrorKind::NotFound => PlatformErrorKind::NotFound,
                    std::io::ErrorKind::AlreadyExists => PlatformErrorKind::AlreadyExists,
                    std::io::ErrorKind::PermissionDenied => PlatformErrorKind::AccessDenied,
                    _ => PlatformErrorKind::Other,
                };
                Self::new(op, Some(path), kind, None)
            }
        }
    }

    pub fn is_not_found(&self) -> bool {
        self.kind == PlatformErrorKind::NotFound
    }
}

/// Map a raw OS error code to a kind.
pub fn kind_from_code(code: i32) -> PlatformErrorKind {
    #[cfg(windows)]
    {
        match code {
            2 | 3 => PlatformErrorKind::NotFound,
            5 => PlatformErrorKind::AccessDenied,
            32 | 33 => PlatformErrorKind::SharingViolation,
            17 => PlatformErrorKind::NotSameDevice,
            39 | 112 => PlatformErrorKind::DiskFull,
            145 => PlatformErrorKind::DirectoryNotEmpty,
            80 | 183 => PlatformErrorKind::AlreadyExists,
            267 => PlatformErrorKind::NotADirectory,
            123 => PlatformErrorKind::InvalidName,
            1921 => PlatformErrorKind::LinkLoop,
            1314 => PlatformErrorKind::PrivilegeNotHeld,
            _ => PlatformErrorKind::Other,
        }
    }
    #[cfg(unix)]
    {
        match code {
            libc::ENOENT => PlatformErrorKind::NotFound,
            libc::EACCES | libc::EPERM => PlatformErrorKind::AccessDenied,
            libc::EXDEV => PlatformErrorKind::NotSameDevice,
            libc::ENOSPC => PlatformErrorKind::DiskFull,
            libc::ENOTEMPTY => PlatformErrorKind::DirectoryNotEmpty,
            libc::EEXIST => PlatformErrorKind::AlreadyExists,
            libc::ENOTDIR => PlatformErrorKind::NotADirectory,
            libc::ELOOP => PlatformErrorKind::LinkLoop,
            libc::EWOULDBLOCK => PlatformErrorKind::Locked,
            _ => PlatformErrorKind::Other,
        }
    }
}

/// OS error codes for which a followed open means "broken link" (K6, section 2).
pub fn is_broken_link_code(code: i32) -> bool {
    #[cfg(windows)]
    {
        matches!(code, 2 | 3 | 1921 | 123 | 267)
    }
    #[cfg(unix)]
    {
        matches!(code, libc::ENOENT | libc::ELOOP | libc::ENOTDIR)
    }
}

/// Reject relative paths and `.`/`..` components (I-10). Shared by both implementations.
pub(crate) fn require_plain_absolute(op: &'static str, path: &Path) -> Result<(), PlatformError> {
    use std::path::Component;
    if !path.is_absolute() {
        return Err(PlatformError::new(
            op,
            Some(path),
            PlatformErrorKind::BadPath,
            None,
        ));
    }
    for c in path.components() {
        if matches!(c, Component::CurDir | Component::ParentDir) {
            return Err(PlatformError::new(
                op,
                Some(path),
                PlatformErrorKind::BadPath,
                None,
            ));
        }
    }
    Ok(())
}
