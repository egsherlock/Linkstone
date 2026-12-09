//! Unix implementation (macOS, and Linux so core tests run on Linux CI): relative
//! symlinks built beside P and renamed into place, exclusive renames, identity by
//! `(st_dev, st_ino)` (MAC.md 3, FAILURE-MODES "macOS outline").
//!
//! Not compiled or run on the Windows development PC; it is first built by CI.

#![allow(unsafe_code)]

use std::ffi::{CString, OsStr};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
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

fn ident(md: &std::fs::Metadata) -> FileIdentity {
    FileIdentity {
        volume: md.dev(),
        file: u128::from(md.ino()),
    }
}

fn attrs(md: &std::fs::Metadata) -> Attributes {
    Attributes {
        read_only: md.permissions().mode() & 0o222 == 0,
        hidden: false,
        system: false,
        raw: md.mode(),
    }
}

fn cstr(op: &'static str, path: &Path) -> Result<CString, PlatformError> {
    CString::new(path.as_os_str().as_bytes())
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

impl UnixPlatform {
    fn link_node(&self, path: &Path, md: &std::fs::Metadata) -> Result<Node, PlatformError> {
        let stored = std::fs::read_link(path).map_err(|e| io_err("inspect", path, &e))?;
        let stored = stored.into_os_string();
        let relative = !Path::new(&stored).is_absolute();
        let (resolves_to, target_is_dir) = match std::fs::metadata(path) {
            Ok(t) => (Ok(ident(&t)), Some(t.is_dir())),
            Err(e) => (Err(e.raw_os_error().unwrap_or(libc::ENOENT)), None),
        };
        let info = LinkInfo {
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
        };
        // A symlink whose target cannot be reached is treated as a directory link so it
        // classifies as broken (K6) rather than as a stray file.
        if target_is_dir == Some(false) {
            Ok(Node::FileLink(info))
        } else {
            Ok(Node::DirLink(info))
        }
    }
}

impl LinkOps for UnixPlatform {
    fn create_dir_link(&self, temp: &Path, target: &Path) -> Result<CreatedLink, PlatformError> {
        const OP: &str = "create_dir_link";
        super::require_plain_absolute(OP, temp)?;
        super::require_plain_absolute(OP, target)?;
        let target_id = self.identity(target)?;
        let parent = temp
            .parent()
            .ok_or_else(|| PlatformError::new(OP, Some(temp), PlatformErrorKind::BadPath, None))?;
        let rel = relative_to(parent, target)
            .ok_or_else(|| PlatformError::new(OP, Some(temp), PlatformErrorKind::BadPath, None))?;
        // symlink(2) fails with EEXIST when `temp` exists (A-04).
        std::os::unix::fs::symlink(&rel, temp).map_err(|e| io_err(OP, temp, &e))?;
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
        let md = std::fs::symlink_metadata(link).map_err(|e| io_err(OP, link, &e))?;
        if !md.file_type().is_symlink() {
            return Err(refuse(PlatformErrorKind::NotALink));
        }
        let stored = std::fs::read_link(link).map_err(|e| io_err(OP, link, &e))?;
        if stored.as_os_str() != expected_stored_target {
            return Err(refuse(PlatformErrorKind::TargetMismatch {
                found: stored.into_os_string(),
            }));
        }
        // Unix has no handle-based unlink: the check above and the unlink below are two
        // calls. unlink(2) never follows the link and never touches the target.
        #[allow(clippy::disallowed_methods, reason = "verified link removal, I-7")]
        std::fs::remove_file(link).map_err(|e| io_err(OP, link, &e))?;
        Ok(RemovedLink {
            cleared_read_only: false,
        })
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
        // symlink(2) stores the text as given and fails with EEXIST if `temp` exists.
        std::os::unix::fs::symlink(stored_target, temp).map_err(|e| io_err(OP, temp, &e))?;
        match self.inspect(temp)? {
            Node::DirLink(info) | Node::FileLink(info)
                if info.stored_target.as_os_str() == stored_target =>
            {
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

impl Identity for UnixPlatform {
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
            let e = std::io::Error::last_os_error();
            return Err(io_err(OP, path, &e));
        }
        #[cfg(target_os = "macos")]
        let (fs_name, is_remote) = {
            let raw: Vec<u8> = st
                .f_fstypename
                .iter()
                .take_while(|&&ch| ch != 0)
                .map(|&ch| ch as u8)
                .collect();
            let name = String::from_utf8_lossy(&raw).into_owned();
            let local = st.f_flags & (libc::MNT_LOCAL as u32) != 0;
            (name, !local)
        };
        #[cfg(not(target_os = "macos"))]
        let (fs_name, is_remote) = {
            // Linux statfs magic numbers.
            #[allow(clippy::unnecessary_cast)]
            let magic = st.f_type as i64;
            let name = match magic {
                0xEF53 => "ext4",
                0x9123_683E => "btrfs",
                0x5846_5342 => "xfs",
                0x0102_1994 => "tmpfs",
                0x4d44 => "msdos",
                0x2011_BAB0 => "exfat",
                0x6969 => "nfs",
                0x517B => "smb",
                0xFF53_4D42 => "cifs",
                _ => "other",
            };
            let remote = matches!(magic, 0x6969 | 0x517B | 0xFF53_4D42);
            (name.to_string(), remote)
        };
        let lower = fs_name.to_ascii_lowercase();
        let supports_links = !matches!(lower.as_str(), "msdos" | "exfat" | "vfat" | "fat32");
        Ok(VolumeInfo {
            serial: md.dev(),
            fs_name,
            supports_links,
            is_remote,
            is_removable: false,
        })
    }

    fn free_space(&self, path: &Path) -> Result<u64, PlatformError> {
        let c = cstr("free_space", path)?;
        // SAFETY: zeroed statvfs is a valid out buffer; `c` is NUL-terminated.
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        // SAFETY: as above.
        let rc = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
        if rc != 0 {
            let e = std::io::Error::last_os_error();
            return Err(io_err("free_space", path, &e));
        }
        #[allow(clippy::unnecessary_cast)]
        Ok((st.f_bavail as u64).saturating_mul(st.f_frsize as u64))
    }

    fn case_sensitive_dir(&self, path: &Path) -> Result<bool, PlatformError> {
        #[cfg(target_os = "macos")]
        {
            let c = cstr("case_sensitive_dir", path)?;
            // SAFETY: `c` is NUL-terminated.
            let r = unsafe { libc::pathconf(c.as_ptr(), libc::_PC_CASE_SENSITIVE) };
            if r < 0 {
                let e = std::io::Error::last_os_error();
                return Err(io_err("case_sensitive_dir", path, &e));
            }
            Ok(r == 1)
        }
        #[cfg(not(target_os = "macos"))]
        {
            std::fs::metadata(path).map_err(|e| io_err("case_sensitive_dir", path, &e))?;
            Ok(true)
        }
    }

    fn cloud_sync(&self, _path: &Path) -> Option<CloudProvider> {
        // macOS File Provider placeholders are not visible as attributes here; known sync
        // roots (iCloud Drive, Dropbox, OneDrive, Google Drive) are the scan crate's.
        None
    }
}

/// Rename that fails if `to` exists.
fn rename_exclusive(from: &Path, to: &Path) -> Result<(), PlatformError> {
    const OP: &str = "move_exclusive";
    let f = cstr(OP, from)?;
    let t = cstr(OP, to)?;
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
        return Err(PlatformError::new(
            OP,
            Some(from),
            PlatformErrorKind::Unsupported,
            None,
        ));
    };
    if rc != 0 {
        let e = std::io::Error::last_os_error();
        return Err(io_err(OP, from, &e));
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

fn fsync_dir(path: &Path) -> Result<(), PlatformError> {
    let d = std::fs::File::open(path).map_err(|e| io_err("sync_dir", path, &e))?;
    d.sync_all().map_err(|e| io_err("sync_dir", path, &e))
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
        super::require_plain_absolute(OP, path)?;
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| io_err(OP, path, &e))?;
        f.write_all(bytes).map_err(|e| io_err(OP, path, &e))?;
        f.sync_all().map_err(|e| io_err(OP, path, &e))?;
        let md = f.metadata().map_err(|e| io_err(OP, path, &e))?;
        fsync_dir(parent_of(OP, path)?)?;
        Ok(ident(&md))
    }

    fn append_sync(&self, path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
        const OP: &str = "append_sync";
        super::require_plain_absolute(OP, path)?;
        let existed = path.exists();
        let mut f = OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .map_err(|e| io_err(OP, path, &e))?;
        f.write_all(bytes).map_err(|e| io_err(OP, path, &e))?;
        f.sync_all().map_err(|e| io_err(OP, path, &e))?;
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

    fn clear_read_only(&self, path: &Path, expected: FileIdentity) -> Result<bool, PlatformError> {
        const OP: &str = "clear_read_only";
        let md = checked_md(OP, path, expected)?;
        let mode = md.permissions().mode();
        if mode & 0o200 != 0 {
            return Ok(false);
        }
        let perms = std::fs::Permissions::from_mode(mode | 0o200);
        std::fs::set_permissions(path, perms).map_err(|e| io_err(OP, path, &e))?;
        Ok(true)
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
        // rmdir(2) fails on a folder that is not empty.
        #[allow(clippy::disallowed_methods, reason = "own empty temp folder, I-11")]
        std::fs::remove_dir(path).map_err(|e| io_err(OP, path, &e))
    }

    fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError> {
        const OP: &str = "try_lock";
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(|e| io_err(OP, path, &e))?;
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

    fn copy_file_fresh(&self, from: &Path, to: &Path) -> Result<CopiedFile, PlatformError> {
        const OP: &str = "copy_file_fresh";
        super::require_plain_absolute(OP, to)?;
        let src = open_plain_file(OP, from)?;
        let mut dst = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(to)
            .map_err(|e| io_err(OP, to, &e))?;
        let digest = super::stream(OP, from, src, Some(&mut dst))?;
        dst.sync_all().map_err(|e| io_err(OP, to, &e))?;
        let md = dst.metadata().map_err(|e| io_err(OP, to, &e))?;
        fsync_dir(parent_of(OP, to)?)?;
        Ok(CopiedFile {
            identity: ident(&md),
            digest,
        })
    }

    fn lock_held(&self, path: &Path) -> Result<bool, PlatformError> {
        const OP: &str = "lock_held";
        // Read-only and without `create`: an absent lock file is never created here.
        let f = match OpenOptions::new().read(true).open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(io_err(OP, path, &e)),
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
    }
}
