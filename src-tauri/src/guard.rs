//! The look-only guarantee of phase 1, enforced in code rather than by convention.
//!
//! - [`ReadOnlyFs`] and [`ReadOnlyLinks`] wrap the real platform for everything that reads
//!   game folders: every write, move, removal, link change and lock is refused before it
//!   reaches the OS. Detection only reads, so it never notices; anything that tried to
//!   write would get an "access denied" error instead.
//! - [`ScopedFs`] is the only writable `Fs` the app holds: it passes writes through only for
//!   paths inside Linkstone's own data folder (preferences), and refuses the rest.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use linkstone_core::platform::{
    CreatedLink, DirEntry, FileIdentity, FileInfo, FileLock, Fs, LinkOps, Node, PlatformError,
    PlatformErrorKind, RemovedLink,
};

fn refused(op: &'static str, path: &Path) -> PlatformError {
    log::warn!("refused {op}: this build only reads game folders");
    PlatformError::new(op, Some(path), PlatformErrorKind::AccessDenied, None)
}

/// Reads pass through; every change is refused.
pub struct ReadOnlyFs(pub Arc<dyn Fs>);

impl Fs for ReadOnlyFs {
    fn move_exclusive(&self, from: &Path, _to: &Path) -> Result<(), PlatformError> {
        Err(refused("move_exclusive", from))
    }
    fn replace_file(&self, _temp: &Path, target: &Path) -> Result<(), PlatformError> {
        Err(refused("replace_file", target))
    }
    fn write_new_file(&self, path: &Path, _bytes: &[u8]) -> Result<FileIdentity, PlatformError> {
        Err(refused("write_new_file", path))
    }
    fn append_sync(&self, path: &Path, _bytes: &[u8]) -> Result<(), PlatformError> {
        Err(refused("append_sync", path))
    }
    fn create_dir(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        Err(refused("create_dir", path))
    }
    fn read_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.0.read_file(path)
    }
    fn read_dir(&self, path: &Path) -> Result<Vec<DirEntry>, PlatformError> {
        self.0.read_dir(path)
    }
    fn file_info(&self, path: &Path) -> Result<FileInfo, PlatformError> {
        self.0.file_info(path)
    }
    fn sync_dir(&self, dir: &Path) -> Result<(), PlatformError> {
        Err(refused("sync_dir", dir))
    }
    fn clear_read_only(&self, path: &Path, _expected: FileIdentity) -> Result<bool, PlatformError> {
        Err(refused("clear_read_only", path))
    }
    fn remove_own_file(&self, path: &Path, _expected: FileIdentity) -> Result<(), PlatformError> {
        Err(refused("remove_own_file", path))
    }
    fn remove_own_empty_dir(
        &self,
        path: &Path,
        _expected: FileIdentity,
    ) -> Result<(), PlatformError> {
        Err(refused("remove_own_empty_dir", path))
    }
    /// Refused too: on a missing lock file the real call would create one. The cost is that
    /// "another Linkstone window holds this version" is never reported in phase 1, when no
    /// Linkstone takes locks anyway; the single-instance plugin covers a second window.
    fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError> {
        Err(refused("try_lock", path))
    }
    /// A read: asks whether another window holds the lock without taking it or creating
    /// the lock file, so "another Linkstone window is working on this version" can show.
    fn lock_held(&self, path: &Path) -> Result<bool, PlatformError> {
        self.0.lock_held(path)
    }
}

/// Inspection passes through; creating and removing links is refused.
pub struct ReadOnlyLinks(pub Arc<dyn LinkOps>);

impl LinkOps for ReadOnlyLinks {
    fn create_dir_link(&self, temp: &Path, _target: &Path) -> Result<CreatedLink, PlatformError> {
        Err(refused("create_dir_link", temp))
    }
    fn inspect(&self, path: &Path) -> Result<Node, PlatformError> {
        self.0.inspect(path)
    }
    fn remove_dir_link(
        &self,
        link: &Path,
        _expected_stored_target: &OsStr,
    ) -> Result<RemovedLink, PlatformError> {
        Err(refused("remove_dir_link", link))
    }
}

/// Writes only inside `root` (Linkstone's own data folder). Reads anywhere.
pub struct ScopedFs {
    inner: Arc<dyn Fs>,
    root: PathBuf,
}

impl ScopedFs {
    pub fn new(inner: Arc<dyn Fs>, root: PathBuf) -> Self {
        ScopedFs { inner, root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// `path` is `root` or below it, compared component by component, with no `.` or `..`
    /// anywhere (the platform layer requires names as enumerated anyway).
    pub fn allows(&self, path: &Path) -> bool {
        let clean = |p: &Path| {
            p.is_absolute()
                && !p
                    .components()
                    .any(|c| matches!(c, Component::CurDir | Component::ParentDir))
        };
        if !clean(path) || !clean(&self.root) {
            return false;
        }
        let same = |a: &OsStr, b: &OsStr| {
            if cfg!(windows) {
                a.eq_ignore_ascii_case(b)
            } else {
                a == b
            }
        };
        let mut p = path.components();
        for r in self.root.components() {
            match p.next() {
                Some(c) if same(c.as_os_str(), r.as_os_str()) => {}
                _ => return false,
            }
        }
        true
    }

    fn check(&self, op: &'static str, path: &Path) -> Result<(), PlatformError> {
        if self.allows(path) {
            Ok(())
        } else {
            Err(refused(op, path))
        }
    }
}

impl Fs for ScopedFs {
    fn move_exclusive(&self, from: &Path, to: &Path) -> Result<(), PlatformError> {
        self.check("move_exclusive", from)?;
        self.check("move_exclusive", to)?;
        self.inner.move_exclusive(from, to)
    }
    fn replace_file(&self, temp: &Path, target: &Path) -> Result<(), PlatformError> {
        self.check("replace_file", temp)?;
        self.check("replace_file", target)?;
        self.inner.replace_file(temp, target)
    }
    fn write_new_file(&self, path: &Path, bytes: &[u8]) -> Result<FileIdentity, PlatformError> {
        self.check("write_new_file", path)?;
        self.inner.write_new_file(path, bytes)
    }
    fn append_sync(&self, path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
        self.check("append_sync", path)?;
        self.inner.append_sync(path, bytes)
    }
    /// Folders above `root` may be created too (the data folder's parents), never anything
    /// beside it.
    fn create_dir(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        let parent_of_root = self.root.starts_with(path) && path.is_absolute();
        if !parent_of_root {
            self.check("create_dir", path)?;
        }
        self.inner.create_dir(path)
    }
    fn read_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.inner.read_file(path)
    }
    fn read_dir(&self, path: &Path) -> Result<Vec<DirEntry>, PlatformError> {
        self.inner.read_dir(path)
    }
    fn file_info(&self, path: &Path) -> Result<FileInfo, PlatformError> {
        self.inner.file_info(path)
    }
    fn sync_dir(&self, dir: &Path) -> Result<(), PlatformError> {
        self.check("sync_dir", dir)?;
        self.inner.sync_dir(dir)
    }
    fn clear_read_only(&self, path: &Path, expected: FileIdentity) -> Result<bool, PlatformError> {
        self.check("clear_read_only", path)?;
        self.inner.clear_read_only(path, expected)
    }
    fn remove_own_file(&self, path: &Path, expected: FileIdentity) -> Result<(), PlatformError> {
        self.check("remove_own_file", path)?;
        self.inner.remove_own_file(path, expected)
    }
    fn remove_own_empty_dir(
        &self,
        path: &Path,
        expected: FileIdentity,
    ) -> Result<(), PlatformError> {
        self.check("remove_own_empty_dir", path)?;
        self.inner.remove_own_empty_dir(path, expected)
    }
    fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError> {
        self.check("try_lock", path)?;
        self.inner.try_lock(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(r"C:\Users\X\AppData\Local\io.example.app")
        } else {
            PathBuf::from("/home/x/.local/share/io.example.app")
        }
    }

    #[test]
    fn read_only_fs_reads_the_lock_but_never_takes_it() {
        let dir = linkstone_testkit::TestDir::new();
        let real = linkstone_core::platform::Native::default();
        let ro = ReadOnlyFs(Arc::new(linkstone_core::platform::Native::default()));
        let lock = dir.join("lock");
        // No lock file: not held, and none is created.
        assert!(!ro.lock_held(&lock).unwrap());
        assert!(!lock.exists());
        assert!(ro.try_lock(&lock).is_err());
        assert!(!lock.exists());
        // Another holder has it: the read-only wrapper sees that.
        let held = real.try_lock(&lock).unwrap();
        assert!(ro.lock_held(&lock).unwrap());
        assert!(ro.try_lock(&lock).is_err());
        drop(held);
        assert!(!ro.lock_held(&lock).unwrap());
    }

    #[test]
    fn scoped_fs_allows_only_its_own_folder() {
        let native: Arc<dyn Fs> = Arc::new(linkstone_core::platform::Native::default());
        let s = ScopedFs::new(native, root());
        assert!(s.allows(&root()));
        assert!(s.allows(&root().join("preferences.json")));
        assert!(!s.allows(&root().join("..").join("other")));
        assert!(!s.allows(&root().parent().unwrap().join("io.example.app2")));
        assert!(!s.allows(Path::new("relative/preferences.json")));
        if cfg!(windows) {
            assert!(s.allows(Path::new(
                r"c:\users\x\appdata\local\IO.EXAMPLE.APP\preferences.json"
            )));
            assert!(!s.allows(Path::new(
                r"C:\Program Files (x86)\World of Warcraft\_retail_\WTF"
            )));
        }
    }
}
