//! Fixtures that mean the same thing on every OS, each made the way that OS does it.
//!
//! | Fixture | Windows | macOS | Linux |
//! |---|---|---|---|
//! | [`set_read_only`] | read-only attribute | Locked flag (`uchg`) | write bits cleared |
//! | [`link_like_linkstone`] | junction, absolute | symlink, relative text | symlink, relative text |
//! | [`DeniedWrites`] | (none) | folder mode 0555 | folder mode 0555 |
//!
//! Every path goes through [`Guard::check`] first.

use std::path::{Component, Path, PathBuf};

use crate::guard::Guard;
use crate::tree::{Account, Version, mkdir, write};

/// Make `path` read-only the way this OS does it, or undo that. On macOS this is the
/// Locked flag, which also refuses renames and removal until cleared: always undo it
/// before the test ends, or the temp folder cannot be cleaned up.
pub fn set_read_only(guard: &Guard, path: &Path, on: bool) {
    let p = guard.check(path);
    #[cfg(windows)]
    {
        crate::raw::set_read_only(&p, on).unwrap_or_else(|e| panic!("read-only {p:?}: {e}"));
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let c = std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap();
        let flags: libc::c_uint = if on { 0x2 } else { 0 }; // UF_IMMUTABLE
        // SAFETY: NUL-terminated path; lchflags acts on the object itself.
        let rc = unsafe { libc::lchflags(c.as_ptr(), flags) };
        assert_eq!(rc, 0, "lchflags {p:?}: {}", std::io::Error::last_os_error());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use std::os::unix::fs::PermissionsExt;
        let md = std::fs::symlink_metadata(&p).unwrap();
        let mode = md.permissions().mode();
        let mode = if on { mode & !0o222 } else { mode | 0o200 };
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode))
            .unwrap_or_else(|e| panic!("chmod {p:?}: {e}"));
    }
}

/// The text Linkstone would store for a link at `link` to `target` on Unix: relative
/// from the link's own folder (MAC.md 3).
pub fn relative_text(link: &Path, target: &Path) -> PathBuf {
    let from: Vec<Component> = link.parent().expect("a parent").components().collect();
    let to: Vec<Component> = target.components().collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut out = PathBuf::new();
    for _ in common..from.len() {
        out.push("..");
    }
    for c in &to[common..] {
        out.push(c.as_os_str());
    }
    out
}

/// A link at `link` to `target` stored as Linkstone itself would store it: an absolute
/// junction on Windows, a symlink with relative text on Unix. `tree::junction` is the
/// other tools' way (absolute text everywhere).
pub fn link_like_linkstone(guard: &Guard, link: &Path, target: &Path) {
    #[cfg(windows)]
    {
        crate::tree::junction(guard, link, target);
    }
    #[cfg(unix)]
    {
        let l = guard.check(link);
        guard.check(target);
        std::os::unix::fs::symlink(relative_text(&l, target), &l)
            .unwrap_or_else(|e| panic!("symlink {l:?}: {e}"));
    }
}

/// Finder's `.DS_Store` in `dir` (on every OS; only macOS treats it as litter).
pub fn ds_store(guard: &Guard, dir: &Path) -> PathBuf {
    let p = dir.join(".DS_Store");
    write(guard, &p, b"\0\0\0\x01Bud1 finder view settings");
    p
}

/// A folder whose contents cannot be renamed or removed by this user (mode 0555), put
/// back to 0755 when dropped. Unix only: the counterpart of Windows' deny-delete ACL
/// (PM-01 permission). Has no effect for root, which tests should check first.
#[cfg(unix)]
pub struct DeniedWrites(PathBuf);

#[cfg(unix)]
impl DeniedWrites {
    pub fn new(guard: &Guard, dir: &Path) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let d = guard.check(dir);
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
        Self(d)
    }
}

#[cfg(unix)]
impl Drop for DeniedWrites {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

/// Whether this process runs as root (permissions are then not enforced on Unix).
pub fn is_root() -> bool {
    #[cfg(unix)]
    {
        // SAFETY: geteuid cannot fail.
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(not(unix))]
    {
        false
    }
}

impl Version {
    /// An account whose `SavedVariables` is a symlink with empty text. Only macOS allows
    /// one (Linux and Windows refuse): `None` elsewhere.
    pub fn empty_text_link_account(&self, name: impl AsRef<std::ffi::OsStr>) -> Option<Account> {
        let a = self.add_account_without_settings(name);
        #[cfg(unix)]
        {
            let p = self.guard().check(&a.settings());
            std::os::unix::fs::symlink("", &p).ok()?;
            Some(a)
        }
        #[cfg(not(unix))]
        {
            let _ = a;
            None
        }
    }

    /// A minimal macOS app bundle `<version>/<bundle>/Contents/MacOS/<exe>` with an empty
    /// binary; returns the binary's path. The folders are made on every OS.
    pub fn app_bundle(&self, bundle: &str, exe: &str) -> PathBuf {
        let g = self.guard();
        let b = self.path().join(bundle);
        mkdir(g, &b);
        mkdir(g, &b.join("Contents"));
        mkdir(g, &b.join("Contents").join("MacOS"));
        let bin = b.join("Contents").join("MacOS").join(exe);
        write(g, &bin, b"");
        bin
    }
}

impl Account {
    /// Finder's `.DS_Store` in this account's `SavedVariables`.
    pub fn ds_store_in_settings(&self, guard: &Guard) -> PathBuf {
        ds_store(guard, &self.settings())
    }
}

/// The real Unix `Fs`, except that `move_exclusive` always takes the fallback used on
/// volumes without an exclusive rename. Every other call goes to the real platform.
#[cfg(unix)]
#[derive(Debug, Default, Clone, Copy)]
pub struct NoExclusiveRename(linkstone_core::platform::Native);

#[cfg(unix)]
mod no_exclusive_rename {
    use std::path::Path;

    use linkstone_core::platform::{
        Attributes, CopiedFile, DirEntry, FileDigest, FileIdentity, FileInfo, FileLock, Fs,
        PlatformError,
    };

    use super::NoExclusiveRename;

    impl Fs for NoExclusiveRename {
        fn move_exclusive(&self, from: &Path, to: &Path) -> Result<(), PlatformError> {
            linkstone_core::platform::unix::move_exclusive_fallback(from, to)
        }
        fn replace_file(&self, temp: &Path, target: &Path) -> Result<(), PlatformError> {
            self.0.replace_file(temp, target)
        }
        fn write_new_file(&self, path: &Path, bytes: &[u8]) -> Result<FileIdentity, PlatformError> {
            self.0.write_new_file(path, bytes)
        }
        fn append_sync(&self, path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
            self.0.append_sync(path, bytes)
        }
        fn create_dir(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
            self.0.create_dir(path)
        }
        fn read_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
            self.0.read_file(path)
        }
        fn read_own_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
            self.0.read_own_file(path)
        }
        fn read_dir(&self, path: &Path) -> Result<Vec<DirEntry>, PlatformError> {
            self.0.read_dir(path)
        }
        fn file_info(&self, path: &Path) -> Result<FileInfo, PlatformError> {
            self.0.file_info(path)
        }
        fn sync_dir(&self, dir: &Path) -> Result<(), PlatformError> {
            self.0.sync_dir(dir)
        }
        fn clear_read_only(
            &self,
            path: &Path,
            expected: FileIdentity,
        ) -> Result<bool, PlatformError> {
            self.0.clear_read_only(path, expected)
        }
        fn restore_read_only(
            &self,
            path: &Path,
            expected: FileIdentity,
            before: &Attributes,
        ) -> Result<(), PlatformError> {
            self.0.restore_read_only(path, expected, before)
        }
        fn is_system_litter(&self, name: &std::ffi::OsStr) -> bool {
            self.0.is_system_litter(name)
        }
        fn remove_own_file(
            &self,
            path: &Path,
            expected: FileIdentity,
        ) -> Result<(), PlatformError> {
            self.0.remove_own_file(path, expected)
        }
        fn remove_own_empty_dir(
            &self,
            path: &Path,
            expected: FileIdentity,
        ) -> Result<(), PlatformError> {
            self.0.remove_own_empty_dir(path, expected)
        }
        fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError> {
            self.0.try_lock(path)
        }
        fn lock_held(&self, path: &Path) -> Result<bool, PlatformError> {
            self.0.lock_held(path)
        }
        fn hash_file(&self, path: &Path) -> Result<FileDigest, PlatformError> {
            self.0.hash_file(path)
        }
        fn copy_file_fresh(&self, from: &Path, to: &Path) -> Result<CopiedFile, PlatformError> {
            self.0.copy_file_fresh(from, to)
        }
    }
}
