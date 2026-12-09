//! The read-only guarantee, enforced in code rather than by convention. Every read of a
//! game folder goes through these wrappers in every build; only the `changes` build also
//! holds a writable platform, and only the engine uses it.
//!
//! - [`ReadOnlyFs`] and [`ReadOnlyLinks`] wrap the real platform for everything that reads
//!   game folders: every write, move, removal, link change and lock is refused before it
//!   reaches the OS. Detection only reads, so it never notices; anything that tried to
//!   write would get an "access denied" error instead.
//! - [`ScopedFs`] passes writes through only for paths inside Linkstone's own data folder
//!   (preferences), and refuses the rest.
//! - [`BackupFs`] and [`BackupTimes`] are the deliberate, narrow way round the read-only
//!   wrapper for "Back up everything now", which works in the look-only build too: writes
//!   go through only inside the one folder the user picked for the backup, and never
//!   anywhere inside a game install, even if the picked folder were inside one (the backup
//!   crate refuses that case too). Reads pass through to the real disk.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use linkstone_core::platform::{
    Attributes, CopiedFile, CreatedLink, DirEntry, FileDigest, FileIdentity, FileInfo, FileLock,
    Fs, LinkKind, LinkOps, Node, PlatformError, PlatformErrorKind, RecreatedLink, RemovedLink,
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
    /// A read that refuses a link at the name (N3-8).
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
        Err(refused("sync_dir", dir))
    }
    fn clear_read_only(&self, path: &Path, _expected: FileIdentity) -> Result<bool, PlatformError> {
        Err(refused("clear_read_only", path))
    }
    fn restore_read_only(
        &self,
        path: &Path,
        _expected: FileIdentity,
        _before: &Attributes,
    ) -> Result<(), PlatformError> {
        Err(refused("restore_read_only", path))
    }
    /// A judgement on a name only.
    fn is_system_litter(&self, name: &OsStr) -> bool {
        self.0.is_system_litter(name)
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
    /// Refused too: on a missing lock file the real call would create one. Reads ask
    /// [`Fs::lock_held`] instead (below); the `changes` build takes its locks through the
    /// engine's writable platform, never through this wrapper.
    fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError> {
        Err(refused("try_lock", path))
    }
    /// A read: asks whether another window holds the lock without taking it or creating
    /// the lock file, so "another Linkstone window is working on this version" can show.
    fn lock_held(&self, path: &Path) -> Result<bool, PlatformError> {
        self.0.lock_held(path)
    }
    /// A read.
    fn hash_file(&self, path: &Path) -> Result<FileDigest, PlatformError> {
        self.0.hash_file(path)
    }
    /// Writes a new file: refused.
    fn copy_file_fresh(&self, _from: &Path, to: &Path) -> Result<CopiedFile, PlatformError> {
        Err(refused("copy_file_fresh", to))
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
    fn recreate_dir_link(
        &self,
        temp: &Path,
        _kind: LinkKind,
        _stored_target: &OsStr,
        _print_name: Option<&OsStr>,
    ) -> Result<RecreatedLink, PlatformError> {
        Err(refused("recreate_dir_link", temp))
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
    /// A read that refuses a link at the name (N3-8).
    fn read_own_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.inner.read_own_file(path)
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
    fn restore_read_only(
        &self,
        path: &Path,
        expected: FileIdentity,
        before: &Attributes,
    ) -> Result<(), PlatformError> {
        self.check("restore_read_only", path)?;
        self.inner.restore_read_only(path, expected, before)
    }
    fn is_system_litter(&self, name: &OsStr) -> bool {
        self.inner.is_system_litter(name)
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
    /// A read: never creates the lock file.
    fn lock_held(&self, path: &Path) -> Result<bool, PlatformError> {
        self.inner.lock_held(path)
    }
    /// A read, streamed by the platform.
    fn hash_file(&self, path: &Path) -> Result<FileDigest, PlatformError> {
        self.inner.hash_file(path)
    }
    fn copy_file_fresh(&self, from: &Path, to: &Path) -> Result<CopiedFile, PlatformError> {
        self.check("copy_file_fresh", to)?;
        self.inner.copy_file_fresh(from, to)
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

/// `path` is `root` or below it, component by component (case-insensitively on Windows),
/// with no `.` or `..` anywhere.
fn within(path: &Path, root: &Path) -> bool {
    let clean = |p: &Path| {
        p.is_absolute()
            && !p
                .components()
                .any(|c| matches!(c, Component::CurDir | Component::ParentDir))
    };
    if !clean(path) || !clean(root) {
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
    root.components()
        .all(|r| p.next().is_some_and(|c| same(c.as_os_str(), r.as_os_str())))
}

/// Where a backup may write: inside `destination` and inside none of `games`.
#[derive(Clone, Debug)]
pub struct BackupScope {
    pub destination: PathBuf,
    /// Every game install root and version folder known to the scan.
    pub games: Vec<PathBuf>,
}

impl BackupScope {
    pub fn allows(&self, path: &Path) -> bool {
        within(path, &self.destination) && !self.games.iter().any(|g| within(path, g))
    }
    fn check(&self, op: &'static str, path: &Path) -> Result<(), PlatformError> {
        if self.allows(path) {
            Ok(())
        } else {
            log::warn!("refused {op}: a backup writes only inside the folder chosen for it");
            Err(PlatformError::new(
                op,
                Some(path),
                PlatformErrorKind::AccessDenied,
                None,
            ))
        }
    }
}

/// The real disk for one backup: reads anywhere (the backup crate only reads under the
/// game folder), writes only inside [`BackupScope`].
pub struct BackupFs {
    pub inner: Arc<dyn Fs>,
    pub scope: BackupScope,
}

impl Fs for BackupFs {
    fn move_exclusive(&self, from: &Path, to: &Path) -> Result<(), PlatformError> {
        self.scope.check("move_exclusive", from)?;
        self.scope.check("move_exclusive", to)?;
        self.inner.move_exclusive(from, to)
    }
    fn replace_file(&self, temp: &Path, target: &Path) -> Result<(), PlatformError> {
        self.scope.check("replace_file", temp)?;
        self.scope.check("replace_file", target)?;
        self.inner.replace_file(temp, target)
    }
    fn write_new_file(&self, path: &Path, bytes: &[u8]) -> Result<FileIdentity, PlatformError> {
        self.scope.check("write_new_file", path)?;
        self.inner.write_new_file(path, bytes)
    }
    fn append_sync(&self, path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
        self.scope.check("append_sync", path)?;
        self.inner.append_sync(path, bytes)
    }
    fn create_dir(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        self.scope.check("create_dir", path)?;
        self.inner.create_dir(path)
    }
    fn read_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.inner.read_file(path)
    }
    /// A read that refuses a link at the name (N3-8).
    fn read_own_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.inner.read_own_file(path)
    }
    fn read_dir(&self, path: &Path) -> Result<Vec<DirEntry>, PlatformError> {
        self.inner.read_dir(path)
    }
    fn file_info(&self, path: &Path) -> Result<FileInfo, PlatformError> {
        self.inner.file_info(path)
    }
    fn sync_dir(&self, dir: &Path) -> Result<(), PlatformError> {
        self.scope.check("sync_dir", dir)?;
        self.inner.sync_dir(dir)
    }
    fn clear_read_only(&self, path: &Path, expected: FileIdentity) -> Result<bool, PlatformError> {
        self.scope.check("clear_read_only", path)?;
        self.inner.clear_read_only(path, expected)
    }
    fn restore_read_only(
        &self,
        path: &Path,
        expected: FileIdentity,
        before: &Attributes,
    ) -> Result<(), PlatformError> {
        self.scope.check("restore_read_only", path)?;
        self.inner.restore_read_only(path, expected, before)
    }
    fn is_system_litter(&self, name: &OsStr) -> bool {
        self.inner.is_system_litter(name)
    }
    fn remove_own_file(&self, path: &Path, expected: FileIdentity) -> Result<(), PlatformError> {
        self.scope.check("remove_own_file", path)?;
        self.inner.remove_own_file(path, expected)
    }
    fn remove_own_empty_dir(
        &self,
        path: &Path,
        expected: FileIdentity,
    ) -> Result<(), PlatformError> {
        self.scope.check("remove_own_empty_dir", path)?;
        self.inner.remove_own_empty_dir(path, expected)
    }
    fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError> {
        self.scope.check("try_lock", path)?;
        self.inner.try_lock(path)
    }
    fn lock_held(&self, path: &Path) -> Result<bool, PlatformError> {
        self.inner.lock_held(path)
    }
    fn hash_file(&self, path: &Path) -> Result<FileDigest, PlatformError> {
        self.inner.hash_file(path)
    }
    fn copy_file_fresh(&self, from: &Path, to: &Path) -> Result<CopiedFile, PlatformError> {
        self.scope.check("copy_file_fresh", to)?;
        self.inner.copy_file_fresh(from, to)
    }
}

/// Setting a copy's modified time, only inside [`BackupScope`].
pub struct BackupTimes<'a> {
    pub inner: &'a dyn linkstone_backup::SetTimes,
    pub scope: BackupScope,
}

impl linkstone_backup::SetTimes for BackupTimes<'_> {
    fn set_modified(&self, path: &Path, t: jiff::Timestamp) -> Result<(), PlatformError> {
        self.scope.check("set_modified", path)?;
        self.inner.set_modified(path, t)
    }
}

#[cfg(test)]
mod backup_scope_tests {
    use super::*;

    #[test]
    fn a_backup_writes_only_in_its_folder_and_never_in_a_game() {
        let (dest, game) = if cfg!(windows) {
            (
                PathBuf::from(r"D:\Backups"),
                PathBuf::from(r"D:\Backups\World of Warcraft"),
            )
        } else {
            (PathBuf::from("/b"), PathBuf::from("/b/World of Warcraft"))
        };
        let scope = BackupScope {
            destination: dest.clone(),
            games: vec![game.clone()],
        };
        assert!(scope.allows(&dest.join("Retail backup")));
        assert!(!scope.allows(&game.join("_retail_").join("WTF")));
        assert!(!scope.allows(&dest.join("..").join("x")));
        assert!(!scope.allows(Path::new("relative")));
        if cfg!(windows) {
            assert!(!scope.allows(Path::new(r"C:\Elsewhere")));
        }
    }
}
