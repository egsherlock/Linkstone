//! Unix implementation, for macOS and Linux (both release targets; on Linux the game
//! runs through Wine and Linkstone works on the files inside the Wine prefix, DECISIONS
//! 2026-12-10 night, 6): relative symlinks built beside P and renamed into place,
//! exclusive renames, identity by `(st_dev, st_ino)` (MAC.md 3, FAILURE-MODES "macOS
//! outline").
//!
//! Every symlink is reported as a [`Node::DirLink`], whatever it points at: on Unix there
//! is one kind of link, and a link at P that does not lead to a folder is broken (K6),
//! never a stray file to be moved aside (that would put a link into a restore point).
//!
//! macOS-only code is kept small and cites the Apple manual page it follows; it is
//! type-checked on Windows and run only by the macOS CI runner.

#![allow(unsafe_code)]

use std::ffi::{CString, OsStr, OsString};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

use super::{
    Attributes, CloudProvider, CreatedLink, DirEntry, EntryKind, FileIdentity, FileInfo, FileLock,
    Fs, Identity, LinkInfo, LinkKind, LinkOps, Node, PlatformError, PlatformErrorKind,
    RecreatedLink, RemovedLink, VolumeInfo, VolumeProbe,
};
use super::{CopiedFile, FileDigest};

/// The real Unix platform.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnixPlatform;

fn io_err(op: &'static str, path: &Path, e: &std::io::Error) -> PlatformError {
    PlatformError::from_io(op, path, e)
}

fn last_err(op: &'static str, path: &Path) -> PlatformError {
    io_err(op, path, &std::io::Error::last_os_error())
}

fn ident(md: &std::fs::Metadata) -> FileIdentity {
    FileIdentity {
        volume: md.dev(),
        file: u128::from(md.ino()),
    }
}

// ---------------------------------------------------------------------------------------
// macOS file flags (chflags(2)). Values from <sys/stat.h>; the libc crate does not export
// all of them for every Apple target, so they are spelled out.

/// `UF_IMMUTABLE` ("uchg", Finder's "Locked"): the owner may clear it.
pub const UF_IMMUTABLE: u32 = 0x0000_0002;
/// `UF_APPEND` ("uappnd").
pub const UF_APPEND: u32 = 0x0000_0004;
/// `UF_HIDDEN`: hidden in Finder.
pub const UF_HIDDEN: u32 = 0x0000_8000;
/// `SF_IMMUTABLE` ("schg"): only the super-user may clear it.
pub const SF_IMMUTABLE: u32 = 0x0002_0000;
/// `SF_APPEND` ("sappnd").
pub const SF_APPEND: u32 = 0x0004_0000;
/// `SF_RESTRICTED`: protected by System Integrity Protection.
pub const SF_RESTRICTED: u32 = 0x0008_0000;
/// `SF_DATALESS`: a cloud placeholder whose contents are not on this Mac (FS-14).
pub const SF_DATALESS: u32 = 0x4000_0000;

/// The BSD file flags of `md` (`st_flags`); always 0 off macOS.
fn flags_of(md: &std::fs::Metadata) -> u32 {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt as _;
        md.st_flags()
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = md;
        0
    }
}

/// Read-only means "cannot be replaced or removed as it is": no write bit for anyone, or
/// on macOS the user-immutable flag (Finder's "Locked"). `system` marks flags only an
/// administrator can clear (schg, SIP). Linux sets neither from flags.
fn attrs(md: &std::fs::Metadata) -> Attributes {
    let flags = flags_of(md);
    Attributes {
        read_only: md.permissions().mode() & 0o222 == 0 || flags & (UF_IMMUTABLE | UF_APPEND) != 0,
        hidden: flags & UF_HIDDEN != 0,
        system: flags & (SF_IMMUTABLE | SF_APPEND | SF_RESTRICTED) != 0,
        raw: md.mode(),
        lock_flags: flags & (UF_IMMUTABLE | UF_APPEND),
    }
}

fn cstr(op: &'static str, path: &Path) -> Result<CString, PlatformError> {
    cstr_os(op, path, path.as_os_str())
}

fn cstr_os(op: &'static str, path: &Path, s: &OsStr) -> Result<CString, PlatformError> {
    CString::new(s.as_bytes())
        .map_err(|_| PlatformError::new(op, Some(path), PlatformErrorKind::BadPath, None))
}

/// `target` relative to `from_dir`, lexically: both are built from the same version
/// folder, so `../<main>/SavedVariables` for an account link (MAC.md 3).
fn relative_to(from_dir: &Path, target: &Path) -> Option<PathBuf> {
    let a: Vec<Component> = from_dir.components().collect();
    let b: Vec<Component> = target.components().collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if common == 0 {
        return None;
    }
    let mut out = PathBuf::new();
    for _ in common..a.len() {
        out.push("..");
    }
    for c in &b[common..] {
        out.push(c.as_os_str());
    }
    Some(out)
}

/// A stored target resolved lexically against the link's folder.
fn resolve_stored(link: &Path, stored: &OsStr) -> Option<PathBuf> {
    if stored.is_empty() {
        return None;
    }
    let stored = Path::new(stored);
    if stored.is_absolute() {
        return Some(stored.to_path_buf());
    }
    let mut base = link.parent()?.to_path_buf();
    for c in stored.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                base.pop();
            }
            other => base.push(other.as_os_str()),
        }
    }
    Some(base)
}

// ---------------------------------------------------------------------------------------
// A pinned parent folder: the checks and the unlink of a link happen relative to one
// open folder descriptor, so a parent renamed or swapped by someone else mid-way cannot
// redirect them (the Unix stand-in for Windows' single handle, I-7).

struct DirFd(std::fs::File);

impl DirFd {
    fn open(op: &'static str, dir: &Path) -> Result<Self, PlatformError> {
        use std::os::unix::fs::OpenOptionsExt;
        OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_CLOEXEC)
            .open(dir)
            .map(DirFd)
            .map_err(|e| io_err(op, dir, &e))
    }

    fn fd(&self) -> libc::c_int {
        self.0.as_raw_fd()
    }

    /// `fstatat(AT_SYMLINK_NOFOLLOW)`: the entry itself, never followed.
    fn lstat(
        &self,
        op: &'static str,
        path: &Path,
        name: &CString,
    ) -> Result<libc::stat, PlatformError> {
        // SAFETY: zeroed stat is a valid out buffer.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        // SAFETY: valid fd, NUL-terminated name, valid out pointer.
        let rc =
            unsafe { libc::fstatat(self.fd(), name.as_ptr(), &mut st, libc::AT_SYMLINK_NOFOLLOW) };
        if rc != 0 {
            return Err(last_err(op, path));
        }
        Ok(st)
    }

    /// `readlinkat`: the stored text, byte for byte.
    fn readlink(
        &self,
        op: &'static str,
        path: &Path,
        name: &CString,
    ) -> Result<OsString, PlatformError> {
        let mut cap = 4096usize;
        loop {
            let mut buf = vec![0u8; cap];
            // SAFETY: `buf` holds `cap` bytes; readlinkat writes at most that many.
            let n =
                unsafe { libc::readlinkat(self.fd(), name.as_ptr(), buf.as_mut_ptr().cast(), cap) };
            if n < 0 {
                return Err(last_err(op, path));
            }
            let n = n as usize;
            if n < cap {
                buf.truncate(n);
                return Ok(OsString::from_vec(buf));
            }
            if cap >= 1 << 20 {
                return Err(PlatformError::new(
                    op,
                    Some(path),
                    PlatformErrorKind::BadPath,
                    None,
                ));
            }
            cap *= 4;
        }
    }
}

fn is_link_mode(mode: libc::mode_t) -> bool {
    mode & libc::S_IFMT == libc::S_IFLNK
}

// ---------------------------------------------------------------------------------------
// LinkOps

impl UnixPlatform {
    fn link_node(&self, path: &Path, md: &std::fs::Metadata) -> Result<Node, PlatformError> {
        let stored = std::fs::read_link(path)
            .map_err(|e| io_err("inspect", path, &e))?
            .into_os_string();
        let relative = !Path::new(&stored).is_absolute();
        // An empty text leads nowhere. macOS lets one be made (Linux refuses); whatever
        // the OS would answer when following it, it is a broken link (K6), so it is never
        // followed.
        let (resolves_to, target_is_dir) = if stored.is_empty() {
            (Err(libc::ENOENT), None)
        } else {
            match std::fs::metadata(path) {
                Ok(t) => (Ok(ident(&t)), Some(t.is_dir())),
                Err(e) => (Err(e.raw_os_error().unwrap_or(libc::ENOENT)), None),
            }
        };
        // Always a directory link: classify turns one that leads to a file into K6.
        Ok(Node::DirLink(LinkInfo {
            kind: LinkKind::Symlink { relative },
            tag: 0,
            target_path: resolve_stored(path, &stored),
            stored_target: stored,
            print_name: None,
            resolves_to,
            target_is_dir,
            volume_root_target: false,
            attributes: attrs(md),
            identity: ident(md),
        }))
    }
}

impl LinkOps for UnixPlatform {
    fn create_dir_link(&self, temp: &Path, target: &Path) -> Result<CreatedLink, PlatformError> {
        const OP: &str = "create_dir_link";
        super::require_plain_absolute(OP, temp)?;
        super::require_plain_absolute(OP, target)?;
        let target_id = self.identity(target)?;
        let parent = parent_of(OP, temp)?;
        let rel = relative_to(parent, target)
            .ok_or_else(|| PlatformError::new(OP, Some(temp), PlatformErrorKind::BadPath, None))?;
        // symlink(2) fails with EEXIST when `temp` exists (A-04).
        std::os::unix::fs::symlink(&rel, temp).map_err(|e| io_err(OP, temp, &e))?;
        fsync_dir(parent)?;
        match self.inspect(temp)? {
            Node::DirLink(info) if info.resolves_to == Ok(target_id) => Ok(CreatedLink {
                stored_target: info.stored_target,
                link_identity: info.identity,
                resolves_to: target_id,
            }),
            _ => Err(PlatformError::new(
                OP,
                Some(temp),
                PlatformErrorKind::LinkVerifyFailed,
                None,
            )),
        }
    }

    fn inspect(&self, path: &Path) -> Result<Node, PlatformError> {
        super::require_plain_absolute("inspect", path)?;
        let md = match std::fs::symlink_metadata(path) {
            Ok(md) => md,
            Err(e) => {
                return match e.raw_os_error() {
                    Some(libc::ENOENT) | Some(libc::ENOTDIR) => Ok(Node::Absent),
                    Some(c @ (libc::EACCES | libc::EPERM)) => Ok(Node::Unreadable { code: c }),
                    _ => Err(io_err("inspect", path, &e)),
                };
            }
        };
        let ft = md.file_type();
        if ft.is_symlink() {
            self.link_node(path, &md)
        } else if ft.is_dir() {
            Ok(Node::Directory {
                identity: ident(&md),
                attributes: attrs(&md),
            })
        } else {
            Ok(Node::File {
                identity: ident(&md),
                len: md.len(),
                link_count: u32::try_from(md.nlink()).unwrap_or(u32::MAX),
                attributes: attrs(&md),
            })
        }
    }

    fn remove_dir_link(
        &self,
        link: &Path,
        expected_stored_target: &OsStr,
    ) -> Result<RemovedLink, PlatformError> {
        const OP: &str = "remove_dir_link";
        let refuse = |kind| PlatformError::new(OP, Some(link), kind, None);
        let name = link
            .file_name()
            .ok_or_else(|| refuse(PlatformErrorKind::BadPath))?;
        let cname = cstr_os(OP, link, name)?;
        let dir = DirFd::open(OP, parent_of(OP, link)?)?;
        let st = dir.lstat(OP, link, &cname)?;
        if !is_link_mode(st.st_mode) {
            return Err(refuse(PlatformErrorKind::NotALink));
        }
        let stored = dir.readlink(OP, link, &cname)?;
        if stored.as_os_str() != expected_stored_target {
            return Err(refuse(PlatformErrorKind::TargetMismatch { found: stored }));
        }
        // A locked link (uchg set with `chflags -h`) refuses unlink with EPERM: clear the
        // flag on the link object only, as PM-03 does for a read-only junction.
        let cleared_read_only = clear_link_lock(OP, link, &dir, &cname, &st)?;
        // N3-9: the name must still be this same symlink object (device and inode)
        // immediately before the unlink; a file or folder renamed onto the name meanwhile
        // is refused. A window remains between this check and `unlinkat`: Unix has no call
        // that removes a name only if it still refers to a given inode, so a concurrent
        // writer in the account folder could still swap the entry in that instant.
        let again = dir.lstat(OP, link, &cname)?;
        if !is_link_mode(again.st_mode) || again.st_dev != st.st_dev || again.st_ino != st.st_ino {
            return Err(refuse(PlatformErrorKind::NotALink));
        }
        // SAFETY: valid fd and NUL-terminated name; flag 0 removes a non-directory entry,
        // and unlink never follows a symlink.
        if unsafe { libc::unlinkat(dir.fd(), cname.as_ptr(), 0) } != 0 {
            return Err(last_err(OP, link));
        }
        fsync_dir(parent_of(OP, link)?)?;
        Ok(RemovedLink { cleared_read_only })
    }

    fn recreate_dir_link(
        &self,
        temp: &Path,
        kind: LinkKind,
        stored_target: &OsStr,
        _print_name: Option<&OsStr>,
    ) -> Result<RecreatedLink, PlatformError> {
        const OP: &str = "recreate_dir_link";
        super::require_plain_absolute(OP, temp)?;
        if !matches!(kind, LinkKind::Symlink { .. }) || stored_target.is_empty() {
            return Err(PlatformError::new(
                OP,
                Some(temp),
                PlatformErrorKind::Unsupported,
                None,
            ));
        }
        // symlink(2) stores the bytes as given and fails with EEXIST if `temp` exists.
        std::os::unix::fs::symlink(stored_target, temp).map_err(|e| io_err(OP, temp, &e))?;
        fsync_dir(parent_of(OP, temp)?)?;
        match self.inspect(temp)? {
            Node::DirLink(info) if info.stored_target.as_os_str() == stored_target => {
                Ok(RecreatedLink {
                    link_identity: info.identity,
                    resolves_to: info.resolves_to,
                })
            }
            _ => Err(PlatformError::new(
                OP,
                Some(temp),
                PlatformErrorKind::LinkVerifyFailed,
                None,
            )),
        }
    }
}

/// Clear the user-immutable flag on a link object; true if it was set. A system flag
/// cannot be cleared by a user: refused as access denied. N3-9: the link itself is opened
/// (macOS `O_SYMLINK`, open(2)) relative to the pinned folder, confirmed by device and
/// inode to be the object that was checked, and changed through that descriptor
/// (`fchflags`, chflags(2)), so a swap of the name cannot redirect it.
#[cfg(target_os = "macos")]
fn clear_link_lock(
    op: &'static str,
    link: &Path,
    dir: &DirFd,
    name: &CString,
    st: &libc::stat,
) -> Result<bool, PlatformError> {
    let flags = st.st_flags;
    if flags & (SF_IMMUTABLE | SF_APPEND | SF_RESTRICTED) != 0 {
        return Err(PlatformError::new(
            op,
            Some(link),
            PlatformErrorKind::AccessDenied,
            None,
        ));
    }
    if flags & (UF_IMMUTABLE | UF_APPEND) == 0 {
        return Ok(false);
    }
    // SAFETY: valid folder fd and NUL-terminated name; O_SYMLINK opens the link itself.
    let fd = unsafe {
        libc::openat(
            dir.fd(),
            name.as_ptr(),
            libc::O_RDONLY | libc::O_SYMLINK | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(last_err(op, link));
    }
    // SAFETY: `fd` was just opened and is owned here.
    let file = unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(fd) };
    let md = file.metadata().map_err(|e| io_err(op, link, &e))?;
    if md.dev() != st.st_dev as u64 || md.ino() != st.st_ino || !md.file_type().is_symlink() {
        return Err(PlatformError::new(
            op,
            Some(link),
            PlatformErrorKind::NotALink,
            None,
        ));
    }
    // SAFETY: valid descriptor of the verified link.
    if unsafe { libc::fchflags(file.as_raw_fd(), flags & !(UF_IMMUTABLE | UF_APPEND)) } != 0 {
        return Err(last_err(op, link));
    }
    Ok(true)
}

/// Linux links carry no flags that block their removal.
#[cfg(not(target_os = "macos"))]
fn clear_link_lock(
    _op: &'static str,
    _link: &Path,
    _dir: &DirFd,
    _name: &CString,
    _st: &libc::stat,
) -> Result<bool, PlatformError> {
    Ok(false)
}

/// Open one of Linkstone's own files (lock, journal, manifests, temp files) without ever
/// following a link at its name (N3-8): `O_NOFOLLOW` refuses one with ELOOP, reported as
/// [`PlatformErrorKind::ComponentIsLink`] (the engine's look-only "moved by another
/// tool"), and `O_CLOEXEC` keeps the descriptor out of any child process.
fn open_own(
    op: &'static str,
    path: &Path,
    opts: &mut OpenOptions,
) -> Result<std::fs::File, PlatformError> {
    use std::os::unix::fs::OpenOptionsExt;
    super::require_plain_absolute(op, path)?;
    let f = opts
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
        .map_err(|e| match e.raw_os_error() {
            Some(libc::ELOOP) => PlatformError::new(
                op,
                Some(path),
                PlatformErrorKind::ComponentIsLink {
                    at: path.to_path_buf(),
                },
                Some(libc::ELOOP),
            ),
            _ => io_err(op, path, &e),
        })?;
    Ok(f)
}

// ---------------------------------------------------------------------------------------
// Identity

impl Identity for UnixPlatform {
    /// `(st_dev, st_ino)` after following links. On macOS an APFS firmlink (for example
    /// `/Applications` into `/System/Volumes/Data/Applications`) is not a symlink: both
    /// spellings reach the same inode on the Data volume and give the same identity.
    fn identity(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        std::fs::metadata(path)
            .map(|m| ident(&m))
            .map_err(|e| io_err("identity", path, &e))
    }

    fn identity_no_follow(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        std::fs::symlink_metadata(path)
            .map(|m| ident(&m))
            .map_err(|e| io_err("identity_no_follow", path, &e))
    }

    fn require_real_components(&self, path: &Path, from: &Path) -> Result<(), PlatformError> {
        const OP: &str = "require_real_components";
        let rest = path
            .strip_prefix(from)
            .map_err(|_| PlatformError::new(OP, Some(path), PlatformErrorKind::BadPath, None))?;
        let check = |p: &Path| -> Result<(), PlatformError> {
            let md = std::fs::symlink_metadata(p).map_err(|e| io_err(OP, p, &e))?;
            if md.file_type().is_symlink() {
                return Err(PlatformError::new(
                    OP,
                    Some(path),
                    PlatformErrorKind::ComponentIsLink {
                        at: p.to_path_buf(),
                    },
                    None,
                ));
            }
            if !md.is_dir() {
                return Err(PlatformError::new(
                    OP,
                    Some(path),
                    PlatformErrorKind::ComponentNotDirectory {
                        at: p.to_path_buf(),
                    },
                    None,
                ));
            }
            Ok(())
        };
        let mut current = from.to_path_buf();
        check(&current)?;
        for c in rest.components() {
            current.push(c);
            check(&current)?;
        }
        Ok(())
    }

    fn final_path(&self, path: &Path) -> Result<PathBuf, PlatformError> {
        std::fs::canonicalize(path).map_err(|e| io_err("final_path", path, &e))
    }
}

// ---------------------------------------------------------------------------------------
// VolumeProbe

/// File systems a game folder may be on. macOS: an allow list, APFS and HFS+ only
/// (MAC.md 9): exFAT and FAT store symlinks as placeholder files other systems read as
/// plain files, NTFS is read-only, and network file systems are unreliable for links.
/// Linux: a refuse list, [`super::mounts::refused`]: the FAT family, NTFS in every form
/// (`fuseblk` included) and every FUSE type.
pub fn fs_supports_links(fs_name: &str) -> bool {
    if cfg!(target_os = "macos") {
        let lower = fs_name.to_ascii_lowercase();
        matches!(lower.as_str(), "apfs" | "hfs")
    } else {
        !super::mounts::refused(fs_name)
    }
}

/// Linux: the file system type, whether it is a network one, and whether it is mounted
/// where removable disks go, for the folder `path` whose device is `dev` and whose
/// `statfs` magic number is `magic`. The type comes from `/proc/self/mountinfo`, the
/// mount whose point holds the folder's real path (links followed) most closely, when
/// that mount point is on the same device as the folder; otherwise (mountinfo
/// unreadable, or a btrfs subvolume or other nested file system that is not itself a
/// mount) from the magic number, and the folder is then not called removable.
#[cfg(not(target_os = "macos"))]
fn linux_volume_facts(path: &Path, dev: u64, magic: i64) -> (String, bool, bool) {
    use super::mounts;
    const MOUNTINFO_CAP: u64 = 16 << 20;
    let from_mountinfo = || -> Option<(String, bool)> {
        use std::io::Read;
        let real = std::fs::canonicalize(path).ok()?;
        let mut text = Vec::new();
        std::fs::File::open("/proc/self/mountinfo")
            .ok()?
            .take(MOUNTINFO_CAP)
            .read_to_end(&mut text)
            .ok()?;
        let entries = mounts::parse(&text);
        let m = mounts::mount_for(&entries, real.as_os_str().as_bytes())?;
        let mp = Path::new(OsStr::from_bytes(&m.mount_point));
        // The mount point must be the same file system as the folder: a nested btrfs
        // subvolume or a stale entry is left to the magic number.
        if std::fs::metadata(mp).ok()?.dev() != dev {
            return None;
        }
        Some((
            m.fs_type.clone(),
            mounts::is_removable_mount(&m.mount_point),
        ))
    };
    let (name, removable) =
        from_mountinfo().unwrap_or_else(|| (mounts::name_from_magic(magic).to_string(), false));
    let remote = mounts::is_network(&name);
    (name, remote, removable)
}

impl VolumeProbe for UnixPlatform {
    fn volume(&self, path: &Path) -> Result<VolumeInfo, PlatformError> {
        const OP: &str = "volume";
        let md = std::fs::metadata(path).map_err(|e| io_err(OP, path, &e))?;
        let c = cstr(OP, path)?;
        // SAFETY: zeroed statfs is a valid out buffer; `c` is NUL-terminated.
        let mut st: libc::statfs = unsafe { std::mem::zeroed() };
        // SAFETY: as above.
        let rc = unsafe { libc::statfs(c.as_ptr(), &mut st) };
        if rc != 0 {
            return Err(last_err(OP, path));
        }
        // macOS statfs(2): f_fstypename is the file system's name ("apfs", "hfs",
        // "msdos", "exfat", "smbfs"...), MNT_LOCAL is clear for network mounts, and
        // f_mntonname is where it is mounted: anything under /Volumes is an external or
        // removable disk or a disk image (FS-04).
        #[cfg(target_os = "macos")]
        let (fs_name, is_remote, is_removable) = {
            let text = |raw: &[libc::c_char]| {
                let bytes: Vec<u8> = raw
                    .iter()
                    .take_while(|&&ch| ch != 0)
                    .map(|&ch| ch as u8)
                    .collect();
                String::from_utf8_lossy(&bytes).into_owned()
            };
            let local = st.f_flags & (libc::MNT_LOCAL as u32) != 0;
            let mounted_on = text(&st.f_mntonname);
            (
                text(&st.f_fstypename),
                !local,
                mounted_on.starts_with("/Volumes/"),
            )
        };
        #[cfg(not(target_os = "macos"))]
        let (fs_name, is_remote, is_removable) = {
            // statfs(2) magic numbers are 32-bit; f_type is signed and its width varies
            // by architecture, so only the low 32 bits are read.
            #[allow(clippy::unnecessary_cast)]
            let magic = (st.f_type as i64) & 0xFFFF_FFFF;
            linux_volume_facts(path, md.dev(), magic)
        };
        Ok(VolumeInfo {
            serial: md.dev(),
            supports_links: fs_supports_links(&fs_name) && !is_remote,
            fs_name,
            is_remote,
            is_removable,
        })
    }

    /// `statvfs` space available to this user. On APFS this leaves out "purgeable" space
    /// that Finder counts as available (local snapshots, caches), so it can be lower
    /// than Finder shows: the safe side for a "not enough space" refusal (UN-03).
    fn free_space(&self, path: &Path) -> Result<u64, PlatformError> {
        let c = cstr("free_space", path)?;
        // SAFETY: zeroed statvfs is a valid out buffer; `c` is NUL-terminated.
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        // SAFETY: as above.
        let rc = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
        if rc != 0 {
            return Err(last_err("free_space", path));
        }
        #[allow(clippy::unnecessary_cast)]
        Ok((st.f_bavail as u64).saturating_mul(st.f_frsize as u64))
    }

    /// macOS: `pathconf(_PC_CASE_SENSITIVE)` (pathconf(2)); APFS is case-insensitive
    /// unless formatted otherwise. Linux: `true`: its file systems compare names exactly
    /// (ext4's and f2fs's per-folder casefold is not looked at: in such a folder two
    /// names that differ only in case cannot both exist, so `true` errs on the side of
    /// looking for them).
    fn case_sensitive_dir(&self, path: &Path) -> Result<bool, PlatformError> {
        #[cfg(target_os = "macos")]
        {
            let c = cstr("case_sensitive_dir", path)?;
            // SAFETY: `c` is NUL-terminated.
            let r = unsafe { libc::pathconf(c.as_ptr(), libc::_PC_CASE_SENSITIVE) };
            if r < 0 {
                return Err(last_err("case_sensitive_dir", path));
            }
            Ok(r == 1)
        }
        #[cfg(not(target_os = "macos"))]
        {
            std::fs::metadata(path).map_err(|e| io_err("case_sensitive_dir", path, &e))?;
            Ok(true)
        }
    }

    /// Cloud folders by location under the user's home (iCloud Drive, iCloud Desktop &
    /// Documents, File Provider folders in `~/Library/CloudStorage`) and, on macOS, the
    /// dataless placeholder flag on the path or any folder above it (FS-14, MAC.md 9).
    fn cloud_sync(&self, path: &Path) -> Option<CloudProvider> {
        #[cfg(target_os = "macos")]
        {
            let mut p = Some(path);
            while let Some(cur) = p {
                if std::fs::symlink_metadata(cur).is_ok_and(|m| flags_of(&m) & SF_DATALESS != 0) {
                    return Some(CloudProvider::Unknown);
                }
                p = cur.parent();
            }
        }
        let home = std::env::home_dir()?;
        cloud_by_location(path, &home)
    }
}

/// Which cloud service keeps `path`, judged by where it is under `home` (macOS layout;
/// on Linux these folders do not normally exist, so it answers `None`: Linux sync
/// clients' folders such as `~/Dropbox` are not recognised here).
pub fn cloud_by_location(path: &Path, home: &Path) -> Option<CloudProvider> {
    let library = home.join("Library");
    if path.starts_with(library.join("Mobile Documents")) {
        return Some(CloudProvider::ICloud);
    }
    if let Ok(rest) = path.strip_prefix(library.join("CloudStorage")) {
        let first = rest.components().next()?.as_os_str().to_string_lossy();
        return Some(if first.starts_with("OneDrive") {
            CloudProvider::OneDrive
        } else if first.starts_with("Dropbox") {
            CloudProvider::Dropbox
        } else if first.starts_with("GoogleDrive") {
            CloudProvider::GoogleDrive
        } else {
            CloudProvider::Unknown
        });
    }
    // iCloud Desktop & Documents keeps a mirror folder in iCloud Drive while it is on.
    let icloud = library.join("Mobile Documents").join("com~apple~CloudDocs");
    for folder in ["Desktop", "Documents"] {
        if path.starts_with(home.join(folder)) && icloud.join(folder).is_dir() {
            return Some(CloudProvider::ICloud);
        }
    }
    None
}

// ---------------------------------------------------------------------------------------
// Moves

fn rename_errno_means_unsupported(errno: i32) -> bool {
    // Linux renameat2: EINVAL when the file system does not support RENAME_NOREPLACE,
    // ENOSYS on kernels before 3.15. macOS renamex_np: ENOTSUP when the volume does not
    // support RENAME_EXCL (rename(2) man page).
    errno == libc::EINVAL
        || errno == libc::ENOSYS
        || errno == libc::ENOTSUP
        || errno == libc::EOPNOTSUPP
}

/// Rename that fails if `to` exists.
fn rename_exclusive(from: &Path, to: &Path) -> Result<(), PlatformError> {
    const OP: &str = "move_exclusive";
    let f = cstr(OP, from)?;
    let t = cstr(OP, to)?;
    // macOS: renamex_np(2) with RENAME_EXCL ("fail if the destination exists").
    #[cfg(target_os = "macos")]
    // SAFETY: both strings are NUL-terminated.
    let rc = unsafe { libc::renamex_np(f.as_ptr(), t.as_ptr(), libc::RENAME_EXCL) };
    #[cfg(target_os = "linux")]
    // SAFETY: both strings are NUL-terminated; AT_FDCWD for both directories.
    let rc = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            f.as_ptr(),
            libc::AT_FDCWD,
            t.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let rc: i32 = {
        let _ = (&f, &t);
        -1
    };
    if rc == 0 {
        return Ok(());
    }
    let e = std::io::Error::last_os_error();
    match e.raw_os_error() {
        Some(errno)
            if rename_errno_means_unsupported(errno)
                || cfg!(not(any(target_os = "macos", target_os = "linux"))) =>
        {
            rename_exclusive_fallback(from, to, &f, &t)
        }
        _ => Err(io_err(OP, from, &e)),
    }
}

/// [`Fs::move_exclusive`] as it behaves on a volume without an exclusive rename: the
/// fallback below, then the folders flushed. Public so tests can run whole operations
/// through it on volumes that do support the real call.
pub fn move_exclusive_fallback(from: &Path, to: &Path) -> Result<(), PlatformError> {
    const OP: &str = "move_exclusive";
    super::require_plain_absolute(OP, from)?;
    super::require_plain_absolute(OP, to)?;
    rename_exclusive_fallback(from, to, &cstr(OP, from)?, &cstr(OP, to)?)?;
    fsync_dir(parent_of(OP, to)?)?;
    let from_parent = parent_of(OP, from)?;
    if from_parent != parent_of(OP, to)? {
        fsync_dir(from_parent)?;
    }
    Ok(())
}

/// For file systems without an exclusive rename. Never loses data. Residual risk (N3-9):
/// interrupted between `linkat` and `unlink`, a file or link has two names, so a restore
/// point could share it with the live folder; the engine's recovery sees the same object
/// at both names of a recorded move and removes the destination name by identity. No
/// call makes the two steps one on such a volume.
/// - a file or a symlink: `linkat` makes the new name, which fails atomically if it
///   exists, then the old name is unlinked (both names briefly point at the same object);
/// - a folder: the destination is checked absent, then `rename(2)`. If something appears
///   there in between, rename(2) refuses a non-empty folder (ENOTEMPTY/EEXIST) and any
///   non-folder (ENOTDIR); the one thing it can replace is an empty folder, which holds
///   nothing.
fn rename_exclusive_fallback(
    from: &Path,
    to: &Path,
    f: &CString,
    t: &CString,
) -> Result<(), PlatformError> {
    const OP: &str = "move_exclusive";
    let md = std::fs::symlink_metadata(from).map_err(|e| io_err(OP, from, &e))?;
    if md.is_dir() {
        match std::fs::symlink_metadata(to) {
            Ok(_) => {
                return Err(PlatformError::new(
                    OP,
                    Some(to),
                    PlatformErrorKind::AlreadyExists,
                    None,
                ));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(io_err(OP, to, &e)),
        }
        // SAFETY: both strings are NUL-terminated.
        if unsafe { libc::rename(f.as_ptr(), t.as_ptr()) } != 0 {
            return Err(last_err(OP, from));
        }
        return Ok(());
    }
    // Flag 0: a symlink source is linked as itself, not followed (POSIX linkat).
    // SAFETY: both strings are NUL-terminated.
    if unsafe { libc::linkat(libc::AT_FDCWD, f.as_ptr(), libc::AT_FDCWD, t.as_ptr(), 0) } != 0 {
        return Err(last_err(OP, from));
    }
    // SAFETY: NUL-terminated; unlink never follows a symlink.
    if unsafe { libc::unlink(f.as_ptr()) } != 0 {
        return Err(last_err(OP, from));
    }
    Ok(())
}

/// Open a plain file for reading; O_NOFOLLOW refuses a symlink at the last component.
fn open_plain_file(op: &'static str, path: &Path) -> Result<std::fs::File, PlatformError> {
    use std::os::unix::fs::OpenOptionsExt;
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|e| match e.raw_os_error() {
            Some(libc::ELOOP) => {
                PlatformError::new(op, Some(path), PlatformErrorKind::BadPath, None)
            }
            _ => io_err(op, path, &e),
        })?;
    let md = f.metadata().map_err(|e| io_err(op, path, &e))?;
    if !md.is_file() {
        return Err(PlatformError::new(
            op,
            Some(path),
            PlatformErrorKind::BadPath,
            None,
        ));
    }
    Ok(f)
}

// ---------------------------------------------------------------------------------------
// Durability

/// Flush a file (or folder) to stable storage. macOS: `fcntl(F_FULLFSYNC)`, because
/// fsync(2) there only hands data to the drive, whose cache may still lose it on power
/// loss (fsync(2) and fcntl(2) man pages); a file system that does not support it (some
/// network or FAT volumes, refused anyway) falls back to fsync. Elsewhere: fsync.
fn full_sync(op: &'static str, path: &Path, f: &std::fs::File) -> Result<(), PlatformError> {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: valid open descriptor.
        if unsafe { libc::fcntl(f.as_raw_fd(), libc::F_FULLFSYNC) } == 0 {
            return Ok(());
        }
    }
    f.sync_all().map_err(|e| io_err(op, path, &e))
}

fn fsync_dir(path: &Path) -> Result<(), PlatformError> {
    let d = std::fs::File::open(path).map_err(|e| io_err("sync_dir", path, &e))?;
    full_sync("sync_dir", path, &d)
}

fn parent_of<'a>(op: &'static str, path: &'a Path) -> Result<&'a Path, PlatformError> {
    path.parent()
        .ok_or_else(|| PlatformError::new(op, Some(path), PlatformErrorKind::BadPath, None))
}

fn checked_md(
    op: &'static str,
    path: &Path,
    expected: FileIdentity,
) -> Result<std::fs::Metadata, PlatformError> {
    let md = std::fs::symlink_metadata(path).map_err(|e| io_err(op, path, &e))?;
    let found = ident(&md);
    if found != expected {
        return Err(PlatformError::new(
            op,
            Some(path),
            PlatformErrorKind::IdentityMismatch { found },
            None,
        ));
    }
    Ok(md)
}

// ---------------------------------------------------------------------------------------
// Fs

impl Fs for UnixPlatform {
    fn move_exclusive(&self, from: &Path, to: &Path) -> Result<(), PlatformError> {
        super::require_plain_absolute("move_exclusive", from)?;
        super::require_plain_absolute("move_exclusive", to)?;
        rename_exclusive(from, to)?;
        fsync_dir(parent_of("move_exclusive", to)?)?;
        let from_parent = parent_of("move_exclusive", from)?;
        if from_parent != parent_of("move_exclusive", to)? {
            fsync_dir(from_parent)?;
        }
        Ok(())
    }

    fn replace_file(&self, temp: &Path, target: &Path) -> Result<(), PlatformError> {
        const OP: &str = "replace_file";
        let md = std::fs::symlink_metadata(temp).map_err(|e| io_err(OP, temp, &e))?;
        if !md.file_type().is_file() {
            return Err(PlatformError::new(
                OP,
                Some(temp),
                PlatformErrorKind::BadPath,
                None,
            ));
        }
        #[allow(
            clippy::disallowed_methods,
            reason = "the one deliberate replace (CP rules)"
        )]
        std::fs::rename(temp, target).map_err(|e| io_err(OP, temp, &e))?;
        fsync_dir(parent_of(OP, target)?)
    }

    fn write_new_file(&self, path: &Path, bytes: &[u8]) -> Result<FileIdentity, PlatformError> {
        const OP: &str = "write_new_file";
        // Exclusive creation (O_EXCL) never follows a link at the name; it fails with
        // EEXIST (already exists).
        let mut f = open_own(OP, path, OpenOptions::new().write(true).create_new(true))?;
        f.write_all(bytes).map_err(|e| io_err(OP, path, &e))?;
        full_sync(OP, path, &f)?;
        let md = f.metadata().map_err(|e| io_err(OP, path, &e))?;
        fsync_dir(parent_of(OP, path)?)?;
        Ok(ident(&md))
    }

    fn append_sync(&self, path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
        const OP: &str = "append_sync";
        let existed = std::fs::symlink_metadata(path).is_ok();
        // N3-8: a journal that is a link is refused, never appended through.
        let mut f = open_own(OP, path, OpenOptions::new().append(true).create(true))?;
        f.write_all(bytes).map_err(|e| io_err(OP, path, &e))?;
        full_sync(OP, path, &f)?;
        if !existed {
            fsync_dir(parent_of(OP, path)?)?;
        }
        Ok(())
    }

    fn create_dir(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        super::require_plain_absolute("create_dir", path)?;
        std::fs::create_dir(path).map_err(|e| io_err("create_dir", path, &e))?;
        fsync_dir(parent_of("create_dir", path)?)?;
        self.identity_no_follow(path)
    }

    fn read_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        std::fs::read(path).map_err(|e| io_err("read_file", path, &e))
    }

    fn read_own_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        use std::io::Read;
        const OP: &str = "read_own_file";
        let mut f = open_own(OP, path, OpenOptions::new().read(true))?;
        let mut out = Vec::new();
        f.read_to_end(&mut out).map_err(|e| io_err(OP, path, &e))?;
        Ok(out)
    }

    fn read_dir(&self, path: &Path) -> Result<Vec<DirEntry>, PlatformError> {
        const OP: &str = "read_dir";
        let mut out = Vec::new();
        for entry in std::fs::read_dir(path).map_err(|e| io_err(OP, path, &e))? {
            let entry = entry.map_err(|e| io_err(OP, path, &e))?;
            let md = std::fs::symlink_metadata(entry.path()).map_err(|e| io_err(OP, path, &e))?;
            let ft = md.file_type();
            let kind = if ft.is_symlink() {
                EntryKind::Link
            } else if ft.is_dir() {
                EntryKind::Directory
            } else {
                EntryKind::File
            };
            out.push(DirEntry {
                name: entry.file_name(),
                kind,
                len: if kind == EntryKind::File { md.len() } else { 0 },
                attributes: attrs(&md),
            });
        }
        Ok(out)
    }

    fn file_info(&self, path: &Path) -> Result<FileInfo, PlatformError> {
        let md = std::fs::symlink_metadata(path).map_err(|e| io_err("file_info", path, &e))?;
        let modified = md
            .modified()
            .ok()
            .and_then(|t| jiff::Timestamp::try_from(t).ok());
        Ok(FileInfo {
            identity: ident(&md),
            is_dir: md.is_dir(),
            is_link: md.file_type().is_symlink(),
            len: md.len(),
            modified,
            link_count: u32::try_from(md.nlink()).unwrap_or(u32::MAX),
            attributes: attrs(&md),
        })
    }

    fn sync_dir(&self, dir: &Path) -> Result<(), PlatformError> {
        fsync_dir(dir)
    }

    /// Clears the owner's write bit and, on macOS, the user-immutable ("Locked") flag
    /// (chflags(2)), on the object itself. A system flag (schg, SIP) cannot be cleared by
    /// a user and is refused as access denied (CP-08: only after the user said "Replace
    /// it"). N3-9: the object is opened without following a link, confirmed by device and
    /// inode to be `expected`, and changed through that descriptor (`fchflags`, `fchmod`),
    /// so a swap of the name cannot redirect the change. A link carries no mode that
    /// matters; on macOS its flags are changed through an `O_SYMLINK` descriptor.
    fn clear_read_only(&self, path: &Path, expected: FileIdentity) -> Result<bool, PlatformError> {
        use std::os::unix::fs::OpenOptionsExt;
        const OP: &str = "clear_read_only";
        let first = checked_md(OP, path, expected)?;
        let is_link = first.file_type().is_symlink();
        #[cfg(target_os = "macos")]
        let follow_flag = if is_link {
            libc::O_SYMLINK
        } else {
            libc::O_NOFOLLOW
        };
        #[cfg(not(target_os = "macos"))]
        let follow_flag = {
            if is_link {
                return Ok(false);
            }
            libc::O_NOFOLLOW
        };
        let f = OpenOptions::new()
            .read(true)
            .custom_flags(follow_flag | libc::O_CLOEXEC)
            .open(path)
            .map_err(|e| io_err(OP, path, &e))?;
        let md = f.metadata().map_err(|e| io_err(OP, path, &e))?;
        if ident(&md) != expected {
            return Err(PlatformError::new(
                OP,
                Some(path),
                PlatformErrorKind::IdentityMismatch { found: ident(&md) },
                None,
            ));
        }
        let mut changed = false;
        #[cfg(target_os = "macos")]
        {
            let flags = flags_of(&md);
            if flags & (SF_IMMUTABLE | SF_APPEND | SF_RESTRICTED) != 0 {
                return Err(PlatformError::new(
                    OP,
                    Some(path),
                    PlatformErrorKind::AccessDenied,
                    None,
                ));
            }
            if flags & (UF_IMMUTABLE | UF_APPEND) != 0 {
                // SAFETY: valid descriptor of the verified object.
                if unsafe { libc::fchflags(f.as_raw_fd(), flags & !(UF_IMMUTABLE | UF_APPEND)) }
                    != 0
                {
                    return Err(last_err(OP, path));
                }
                changed = true;
            }
        }
        let mode = md.permissions().mode();
        if mode & 0o200 == 0 && !is_link {
            // File::set_permissions is fchmod(2) on this descriptor.
            f.set_permissions(std::fs::Permissions::from_mode(mode | 0o200))
                .map_err(|e| io_err(OP, path, &e))?;
            changed = true;
        }
        Ok(changed)
    }

    /// The mode bits first (a Locked object refuses `fchmod`), then the lock flags, both
    /// through one descriptor opened without following a link and confirmed to be
    /// `expected` (N3-9). Only write bits `before` lacked are taken away and only lock
    /// flags it had are set. A link is left as it is.
    fn restore_read_only(
        &self,
        path: &Path,
        expected: FileIdentity,
        before: &Attributes,
    ) -> Result<(), PlatformError> {
        use std::os::unix::fs::OpenOptionsExt;
        const OP: &str = "restore_read_only";
        let first = checked_md(OP, path, expected)?;
        if first.file_type().is_symlink() {
            return Ok(());
        }
        let f = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(path)
            .map_err(|e| io_err(OP, path, &e))?;
        let md = f.metadata().map_err(|e| io_err(OP, path, &e))?;
        if ident(&md) != expected {
            return Err(PlatformError::new(
                OP,
                Some(path),
                PlatformErrorKind::IdentityMismatch { found: ident(&md) },
                None,
            ));
        }
        let mode = md.permissions().mode();
        let lost = mode & 0o222 & !before.raw;
        if lost != 0 {
            // File::set_permissions is fchmod(2) on this descriptor.
            f.set_permissions(std::fs::Permissions::from_mode((mode & !lost) & 0o7777))
                .map_err(|e| io_err(OP, path, &e))?;
        }
        #[cfg(target_os = "macos")]
        {
            let flags = flags_of(&md);
            let add = before.lock_flags & (UF_IMMUTABLE | UF_APPEND) & !flags;
            // SAFETY: valid descriptor of the verified object.
            if add != 0 && unsafe { libc::fchflags(f.as_raw_fd(), flags | add) } != 0 {
                return Err(last_err(OP, path));
            }
        }
        Ok(())
    }

    fn is_system_litter(&self, name: &OsStr) -> bool {
        super::is_system_litter(name)
    }

    fn remove_own_file(&self, path: &Path, expected: FileIdentity) -> Result<(), PlatformError> {
        const OP: &str = "remove_own_file";
        let md = checked_md(OP, path, expected)?;
        if md.is_dir() {
            return Err(PlatformError::new(
                OP,
                Some(path),
                PlatformErrorKind::BadPath,
                None,
            ));
        }
        #[allow(
            clippy::disallowed_methods,
            reason = "own temp file with checked identity, I-11"
        )]
        std::fs::remove_file(path).map_err(|e| io_err(OP, path, &e))
    }

    fn remove_own_empty_dir(
        &self,
        path: &Path,
        expected: FileIdentity,
    ) -> Result<(), PlatformError> {
        const OP: &str = "remove_own_empty_dir";
        let md = checked_md(OP, path, expected)?;
        if !md.is_dir() {
            return Err(PlatformError::new(
                OP,
                Some(path),
                PlatformErrorKind::BadPath,
                None,
            ));
        }
        // rmdir(2) fails on a folder that is not empty (on macOS also when Finder has
        // left a .DS_Store in it; the caller then leaves the folder, never empties it).
        #[allow(clippy::disallowed_methods, reason = "own empty temp folder, I-11")]
        std::fs::remove_dir(path).map_err(|e| io_err(OP, path, &e))
    }

    /// An advisory `flock(2)` lock (std's `File::try_lock` on Linux and macOS). flock
    /// locks belong to the open file, so closing some other descriptor of the same file
    /// does not drop them (unlike `fcntl` record locks). Over network mounts they may be
    /// local only, which is one reason network folders are refused.
    fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError> {
        const OP: &str = "try_lock";
        // N3-8: a lock file that is a link is refused, never followed or created through.
        let f = open_own(
            OP,
            path,
            OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false),
        )?;
        match f.try_lock() {
            Ok(()) => Ok(FileLock::from_file(f)),
            Err(std::fs::TryLockError::WouldBlock) => Err(PlatformError::new(
                OP,
                Some(path),
                PlatformErrorKind::Locked,
                None,
            )),
            Err(std::fs::TryLockError::Error(e)) => Err(io_err(OP, path, &e)),
        }
    }

    fn hash_file(&self, path: &Path) -> Result<FileDigest, PlatformError> {
        let f = open_plain_file("hash_file", path)?;
        super::stream("hash_file", path, f, None)
    }

    /// A fresh file: opened new with mode 0666 less the umask, so no flags, no extended
    /// attributes and no `com.apple.quarantine` come from the source (a process only
    /// quarantines files it creates if its own Info.plist sets LSFileQuarantineEnabled,
    /// which Linkstone does not).
    fn copy_file_fresh(&self, from: &Path, to: &Path) -> Result<CopiedFile, PlatformError> {
        const OP: &str = "copy_file_fresh";
        let src = open_plain_file(OP, from)?;
        let mut dst = open_own(OP, to, OpenOptions::new().write(true).create_new(true))?;
        let digest = super::stream(OP, from, src, Some(&mut dst))?;
        full_sync(OP, to, &dst)?;
        let md = dst.metadata().map_err(|e| io_err(OP, to, &e))?;
        fsync_dir(parent_of(OP, to)?)?;
        Ok(CopiedFile {
            identity: ident(&md),
            digest,
        })
    }

    fn lock_held(&self, path: &Path) -> Result<bool, PlatformError> {
        const OP: &str = "lock_held";
        // Read-only and without `create`: an absent lock file is never created here. A
        // link is refused (N3-8).
        let f = match open_own(OP, path, OpenOptions::new().read(true)) {
            Ok(f) => f,
            Err(e) if e.kind == PlatformErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e),
        };
        // flock cannot be queried: take a shared lock and let it go at once (see the
        // trait's doc for the instant in which another taker is refused).
        match f.try_lock_shared() {
            Ok(()) => {
                drop(f);
                Ok(false)
            }
            Err(std::fs::TryLockError::WouldBlock) => Ok(true),
            Err(std::fs::TryLockError::Error(e)) => Err(io_err(OP, path, &e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_target_between_accounts() {
        let rel = relative_to(
            Path::new("/g/_retail_/WTF/Account/B"),
            Path::new("/g/_retail_/WTF/Account/A/SavedVariables"),
        )
        .unwrap();
        assert_eq!(rel, PathBuf::from("../A/SavedVariables"));
    }

    #[test]
    fn stored_relative_target_resolves() {
        let p = resolve_stored(
            Path::new("/g/WTF/Account/B/SavedVariables"),
            OsStr::new("../A/SavedVariables"),
        )
        .unwrap();
        assert_eq!(p, PathBuf::from("/g/WTF/Account/A/SavedVariables"));
        assert_eq!(resolve_stored(Path::new("/g/x"), OsStr::new("")), None);
    }

    /// The fallback used where the file system has no exclusive rename, exercised
    /// directly (Linux and macOS volumes both support the real call).
    #[test]
    fn the_rename_fallback_never_replaces_anything() {
        let temp = tempfile::Builder::new()
            .prefix("linkstone-test-")
            .tempdir()
            .unwrap();
        let d = temp.path().to_path_buf();
        let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).unwrap();
        // File onto a free name, then onto a taken name.
        let a = d.join("a");
        let b = d.join("b");
        std::fs::write(&a, b"A").unwrap();
        rename_exclusive_fallback(&a, &b, &c(&a), &c(&b)).unwrap();
        assert!(!a.exists());
        assert_eq!(std::fs::read(&b).unwrap(), b"A");
        std::fs::write(&a, b"A2").unwrap();
        let e = rename_exclusive_fallback(&a, &b, &c(&a), &c(&b)).unwrap_err();
        assert_eq!(e.kind, PlatformErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&b).unwrap(), b"A");
        // A symlink moves as itself, never followed.
        let l = d.join("l");
        let l2 = d.join("l2");
        std::os::unix::fs::symlink("../elsewhere", &l).unwrap();
        rename_exclusive_fallback(&l, &l2, &c(&l), &c(&l2)).unwrap();
        assert_eq!(
            std::fs::read_link(&l2).unwrap(),
            PathBuf::from("../elsewhere")
        );
        // A folder onto a taken name.
        let f1 = d.join("f1");
        let f2 = d.join("f2");
        std::fs::create_dir(&f1).unwrap();
        std::fs::create_dir(&f2).unwrap();
        std::fs::write(f2.join("keep"), b"k").unwrap();
        let e = rename_exclusive_fallback(&f1, &f2, &c(&f1), &c(&f2)).unwrap_err();
        assert_eq!(e.kind, PlatformErrorKind::AlreadyExists);
        assert!(f2.join("keep").exists());
    }

    #[test]
    fn unsupported_rename_errors_are_recognised() {
        assert!(rename_errno_means_unsupported(libc::EINVAL));
        assert!(rename_errno_means_unsupported(libc::ENOSYS));
        assert!(!rename_errno_means_unsupported(libc::EEXIST));
        assert!(!rename_errno_means_unsupported(libc::EXDEV));
    }

    #[test]
    fn file_system_acceptance() {
        assert!(!fs_supports_links("exfat"));
        assert!(!fs_supports_links("msdos"));
        assert!(fs_supports_links("apfs"));
        assert_eq!(fs_supports_links("ext4"), !cfg!(target_os = "macos"));
        // Linux: NTFS in every form and every FUSE type are refused too; macOS refuses
        // everything but APFS and HFS+ anyway.
        for t in [
            "ntfs",
            "ntfs3",
            "ntfs-3g",
            "fuseblk",
            "fuse",
            "fuse.sshfs",
            "vfat",
        ] {
            assert!(!fs_supports_links(t), "{t}");
        }
        for t in ["btrfs", "xfs", "zfs", "f2fs", "overlay", "ecryptfs"] {
            assert_eq!(fs_supports_links(t), !cfg!(target_os = "macos"), "{t}");
        }
    }

    /// The real volume probe on this Linux machine: the type it names for `/` and for
    /// the temp folder is the one `/proc/self/mountinfo` gives for the mount holding
    /// them (or, where that mount is not the same device, the magic number's name).
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_volume_names_come_from_mountinfo() {
        let text = std::fs::read("/proc/self/mountinfo").unwrap();
        let entries = crate::platform::mounts::parse(&text);
        assert!(!entries.is_empty());
        let temp = tempfile::Builder::new()
            .prefix("linkstone-test-")
            .tempdir()
            .unwrap();
        for p in [Path::new("/"), temp.path()] {
            let vi = UnixPlatform.volume(p).unwrap();
            let real = std::fs::canonicalize(p).unwrap();
            let m =
                crate::platform::mounts::mount_for(&entries, real.as_os_str().as_bytes()).unwrap();
            let same_dev = std::fs::metadata(OsStr::from_bytes(&m.mount_point))
                .unwrap()
                .dev()
                == std::fs::metadata(p).unwrap().dev();
            eprintln!(
                "{p:?}: {vi:?}; mount {:?} {}",
                String::from_utf8_lossy(&m.mount_point),
                m.fs_type
            );
            if same_dev {
                assert_eq!(vi.fs_name, m.fs_type);
            }
            assert_eq!(
                vi.is_remote,
                crate::platform::mounts::is_network(&vi.fs_name)
            );
            assert_eq!(
                vi.supports_links,
                !vi.is_remote && !crate::platform::mounts::refused(&vi.fs_name)
            );
        }
    }

    #[test]
    fn cloud_folders_by_location() {
        let home = Path::new("/Users/someone");
        let at = |s: &str| cloud_by_location(&home.join(s), home);
        assert_eq!(
            at("Library/Mobile Documents/com~apple~CloudDocs/Games"),
            Some(CloudProvider::ICloud)
        );
        assert_eq!(
            at("Library/CloudStorage/OneDrive-Personal/WoW"),
            Some(CloudProvider::OneDrive)
        );
        assert_eq!(
            at("Library/CloudStorage/Dropbox/WoW"),
            Some(CloudProvider::Dropbox)
        );
        assert_eq!(
            at("Library/CloudStorage/GoogleDrive-a@b/WoW"),
            Some(CloudProvider::GoogleDrive)
        );
        assert_eq!(
            at("Library/CloudStorage/Box-Box/WoW"),
            Some(CloudProvider::Unknown)
        );
        assert_eq!(at("Games/World of Warcraft"), None);
        assert_eq!(
            cloud_by_location(Path::new("/Applications/World of Warcraft"), home),
            None
        );
    }
}
