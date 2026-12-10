//! Fault injection over the real [`Fs`] and [`LinkOps`] (ARCHITECTURE 7.2).
//!
//! Every call through a [`FaultyPlatform`] is counted (1-based) and logged. A rule can
//! make the Nth call, or the Nth call of a named operation, fail with a chosen error, or
//! "crash": stop dead by unwinding with a [`SimulatedCrash`] payload, leaving the disk
//! exactly as it is, with no cleanup run (records already flushed stay, later ones never
//! happen). A test runs once with no rules to count the calls, then for every k in
//! 1..=N runs again on a fresh tree with a crash at k.
//!
//! ```no_run
//! use std::sync::Arc;
//! use linkstone_testkit::{FaultyPlatform, Fault, catch_crash};
//! let faulty = Arc::new(FaultyPlatform::native());
//! faulty.inject_at(3, Fault::Crash);
//! let platform = faulty.platform();
//! let outcome = catch_crash(|| { /* run the engine with `platform` */ });
//! assert!(outcome.is_err());
//! ```

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Once};

use linkstone_core::platform::{
    Attributes, CreatedLink, DirEntry, FileIdentity, FileInfo, FileLock, Fs, LinkKind, LinkOps,
    Native, Node, Platform, PlatformError, PlatformErrorKind, RecreatedLink, RemovedLink,
};
use linkstone_core::platform::{CopiedFile, FileDigest};

use crate::fakes::{FakeClock, FakeProcesses};

/// Operation names, as logged and as used by [`FaultyPlatform::inject_named`]. They equal
/// the trait method names.
pub mod ops {
    pub const MOVE_EXCLUSIVE: &str = "move_exclusive";
    pub const REPLACE_FILE: &str = "replace_file";
    pub const WRITE_NEW_FILE: &str = "write_new_file";
    pub const APPEND_SYNC: &str = "append_sync";
    pub const CREATE_DIR: &str = "create_dir";
    pub const READ_FILE: &str = "read_file";
    pub const READ_DIR: &str = "read_dir";
    pub const FILE_INFO: &str = "file_info";
    pub const SYNC_DIR: &str = "sync_dir";
    pub const CLEAR_READ_ONLY: &str = "clear_read_only";
    pub const REMOVE_OWN_FILE: &str = "remove_own_file";
    pub const REMOVE_OWN_EMPTY_DIR: &str = "remove_own_empty_dir";
    pub const TRY_LOCK: &str = "try_lock";
    pub const CREATE_DIR_LINK: &str = "create_dir_link";
    pub const INSPECT: &str = "inspect";
    pub const REMOVE_DIR_LINK: &str = "remove_dir_link";
    pub const LOCK_HELD: &str = "lock_held";
    pub const RECREATE_DIR_LINK: &str = "recreate_dir_link";
    pub const HASH_FILE: &str = "hash_file";
    pub const READ_OWN_FILE: &str = "read_own_file";
    pub const COPY_FILE_FRESH: &str = "copy_file_fresh";
    pub const RESTORE_READ_ONLY: &str = "restore_read_only";

    /// Operations that change the disk. Crash enumeration usually needs only these.
    pub const MUTATING: &[&str] = &[
        MOVE_EXCLUSIVE,
        REPLACE_FILE,
        WRITE_NEW_FILE,
        APPEND_SYNC,
        CREATE_DIR,
        SYNC_DIR,
        CLEAR_READ_ONLY,
        RESTORE_READ_ONLY,
        REMOVE_OWN_FILE,
        REMOVE_OWN_EMPTY_DIR,
        CREATE_DIR_LINK,
        REMOVE_DIR_LINK,
        RECREATE_DIR_LINK,
        COPY_FILE_FRESH,
    ];
}

/// What happens at a matching call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// Return this error without doing anything.
    Fail(PlatformErrorKind, Option<i32>),
    /// Stop dead before the call does anything.
    Crash,
    /// Do the call, then stop dead before its result is returned.
    CrashAfter,
}

impl Fault {
    /// Disk full, with the platform's own code (FS-13).
    pub fn disk_full() -> Self {
        #[cfg(windows)]
        let code = Some(112);
        #[cfg(not(windows))]
        let code = None;
        Fault::Fail(PlatformErrorKind::DiskFull, code)
    }
    /// A sharing violation (Windows 32; Unix has no such error, so no code).
    pub fn sharing_violation() -> Self {
        #[cfg(windows)]
        let code = Some(32);
        #[cfg(not(windows))]
        let code = None;
        Fault::Fail(PlatformErrorKind::SharingViolation, code)
    }
    /// The destination exists (Windows 183, Unix EEXIST).
    pub fn already_exists() -> Self {
        #[cfg(windows)]
        let code = Some(183);
        #[cfg(not(windows))]
        let code = Some(17);
        Fault::Fail(PlatformErrorKind::AlreadyExists, code)
    }
    /// Access denied, with the platform's own code (PM-01).
    pub fn access_denied() -> Self {
        #[cfg(windows)]
        let code = Some(5);
        #[cfg(not(windows))]
        let code = None;
        Fault::Fail(PlatformErrorKind::AccessDenied, code)
    }
}

/// Which call a rule applies to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trigger {
    /// The Nth call of any operation (1-based), counting only the operations selected by
    /// [`FaultyPlatform::count_only`] if set.
    Call(usize),
    /// The Nth call (1-based) of the named operation.
    Named { op: &'static str, nth: usize },
}

/// The unwind payload of a simulated crash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimulatedCrash {
    pub call: usize,
    pub op: &'static str,
    pub path: Option<PathBuf>,
    /// The call itself was carried out before the crash ([`Fault::CrashAfter`]).
    pub after: bool,
}

/// One logged call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// 1-based position among counted calls; 0 when not counted.
    pub n: usize,
    pub op: &'static str,
    pub path: PathBuf,
}

#[derive(Default)]
struct State {
    counted: usize,
    named: HashMap<&'static str, usize>,
    log: Vec<Call>,
    rules: Vec<(Trigger, Fault)>,
    count_only: Option<Vec<&'static str>>,
    partial_copies: Vec<(usize, PlatformErrorKind)>,
    moves: Vec<(PathBuf, PathBuf)>,
    litter: HashSet<OsString>,
    locked: HashSet<FileIdentity>,
    /// [`FaultyPlatform::make_read_only_before`] (with the guard: the OS's own read-only)
    /// and [`FaultyPlatform::lock_like_macos_before`] (without: the fake Locked flag):
    /// (operation, nth, guard, file).
    read_only_before: Vec<(&'static str, usize, Option<crate::Guard>, PathBuf)>,
}

/// How the fake Locked flag of [`FaultyPlatform::lock_like_macos`] shows in
/// [`Attributes::lock_flags`]. A bit no real platform reports (macOS reports only
/// `UF_IMMUTABLE` 0x2 and `UF_APPEND` 0x4 there), so that on a Mac the wrapper never
/// mistakes the real Locked flag for its own fake and strips it from the attributes it
/// hands to the real [`Fs::restore_read_only`].
pub const FAKE_LOCK_FLAG: u32 = 0x8000_0000;

/// Wraps an [`Fs`] and a [`LinkOps`] with counting and fault injection.
pub struct FaultyPlatform {
    fs: Arc<dyn Fs>,
    links: Arc<dyn LinkOps>,
    state: Mutex<State>,
}

enum Action {
    Run,
    Fail(PlatformError),
    Crash(SimulatedCrash),
    CrashAfter(SimulatedCrash),
}

impl FaultyPlatform {
    pub fn new(fs: Arc<dyn Fs>, links: Arc<dyn LinkOps>) -> Self {
        Self {
            fs,
            links,
            state: Mutex::new(State::default()),
        }
    }

    /// Over the real platform of this OS.
    pub fn native() -> Self {
        let n = Arc::new(Native::default());
        Self::new(n.clone(), n)
    }

    /// Over the real Unix platform, except that every move takes the path used on
    /// volumes without an exclusive rename (`platform::unix::move_exclusive_fallback`).
    #[cfg(unix)]
    pub fn native_without_exclusive_rename() -> Self {
        Self::new(
            Arc::new(crate::portable::NoExclusiveRename::default()),
            Arc::new(Native::default()),
        )
    }

    /// A [`Platform`] whose `fs` and `links` go through this wrapper, with the real
    /// identity and volume probes, a [`FakeClock`] and an empty [`FakeProcesses`].
    pub fn platform(self: &Arc<Self>) -> Platform {
        let n = Arc::new(Native::default());
        Platform {
            fs: self.clone(),
            links: self.clone(),
            identity: n.clone(),
            volumes: n,
            processes: Arc::new(FakeProcesses::new()),
            clock: Arc::new(FakeClock::default()),
            locations: Default::default(),
        }
    }

    /// Count (and number) only these operations, e.g. [`ops::MUTATING`]. Others are
    /// still logged with `n = 0` and never fault by [`Trigger::Call`].
    pub fn count_only(&self, ops: &[&'static str]) {
        self.lock().count_only = Some(ops.to_vec());
    }

    pub fn inject(&self, trigger: Trigger, fault: Fault) {
        self.lock().rules.push((trigger, fault));
    }

    /// Shorthand for `inject(Trigger::Call(n), fault)`.
    pub fn inject_at(&self, n: usize, fault: Fault) {
        self.inject(Trigger::Call(n), fault);
    }

    /// Shorthand for `inject(Trigger::Named { op, nth }, fault)`.
    pub fn inject_named(&self, op: &'static str, nth: usize, fault: Fault) {
        self.inject(Trigger::Named { op, nth }, fault);
    }

    /// Make the `nth` call (1-based) of [`Fs::copy_file_fresh`] fail part-way: the
    /// first half of the source is written to the destination as a new file, then the
    /// call returns `kind` (for example [`PlatformErrorKind::DiskFull`], FS-13). The
    /// partial file is left for the caller to find (CP-04).
    pub fn inject_partial_copy(&self, nth: usize, kind: PlatformErrorKind) {
        self.lock().partial_copies.push((nth, kind));
    }

    /// Make [`Fs::is_system_litter`] true for `name` as well as the OS's own litter, so
    /// the macOS handling of Finder's `.DS_Store` can be exercised on any OS.
    pub fn treat_as_litter(&self, name: impl Into<OsString>) {
        self.lock().litter.insert(name.into());
    }

    /// Give the file at `path` a fake macOS Locked flag (`uchg`), which travels with the
    /// file by identity: it is reported as read-only with [`FAKE_LOCK_FLAG`], and a
    /// rename of it, [`Fs::remove_own_file`] or [`Fs::remove_own_empty_dir`] on it, or
    /// [`Fs::replace_file`] onto it fails
    /// with access denied until [`Fs::clear_read_only`] is called on it.
    /// [`Fs::restore_read_only`] with that flag in `before` puts it back.
    pub fn lock_like_macos(&self, path: &Path) {
        let id = self
            .fs
            .file_info(path)
            .unwrap_or_else(|e| panic!("lock_like_macos {}: {e:?}", path.display()))
            .identity;
        self.lock().locked.insert(id);
    }

    /// Make the file at `path` read-only the way this OS does it
    /// ([`crate::portable::set_read_only`]) right before the `nth` call (1-based) of `op`
    /// runs: someone locking a file part-way through a run. Happens once; `path` is
    /// checked against `guard` like every test kit write.
    pub fn make_read_only_before(
        &self,
        op: &'static str,
        nth: usize,
        guard: &crate::Guard,
        path: &Path,
    ) {
        let p = guard.check(path);
        self.lock()
            .read_only_before
            .push((op, nth, Some(guard.clone()), p));
    }

    /// As [`FaultyPlatform::make_read_only_before`], with the fake macOS Locked flag of
    /// [`FaultyPlatform::lock_like_macos`] instead of the OS's own read-only.
    pub fn lock_like_macos_before(&self, op: &'static str, nth: usize, path: &Path) {
        self.lock()
            .read_only_before
            .push((op, nth, None, path.to_path_buf()));
    }

    /// Whether the file at `path` carries the fake Locked flag now.
    pub fn is_locked_like_macos(&self, path: &Path) -> bool {
        self.fs
            .file_info(path)
            .is_ok_and(|i| self.lock().locked.contains(&i.identity))
    }

    fn locked_at(&self, path: &Path) -> bool {
        self.is_locked_like_macos(path)
    }

    fn refused(op: &'static str, path: &Path) -> PlatformError {
        #[cfg(windows)]
        let code = Some(5);
        #[cfg(not(windows))]
        let code = Some(1); // EPERM, as macOS refuses a Locked file
        PlatformError::new(op, Some(path), PlatformErrorKind::AccessDenied, code)
    }

    fn with_lock(&self, mut a: Attributes, id: FileIdentity) -> Attributes {
        if self.lock().locked.contains(&id) {
            a.read_only = true;
            a.lock_flags |= FAKE_LOCK_FLAG;
        }
        a
    }

    /// Drop all rules and reset the counters and log.
    pub fn reset(&self) {
        let mut s = self.lock();
        let count_only = s.count_only.take();
        *s = State::default();
        s.count_only = count_only;
    }

    /// Calls counted so far.
    pub fn calls(&self) -> usize {
        self.lock().counted
    }

    pub fn log(&self) -> Vec<Call> {
        self.lock().log.clone()
    }

    /// Source and destination of every `move_exclusive` call so far, in order (the log
    /// records only the source).
    pub fn moves(&self) -> Vec<(PathBuf, PathBuf)> {
        self.lock().moves.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn before(&self, op: &'static str, path: &Path) -> Action {
        let (action, read_only) = self.decide(op, path);
        match read_only {
            Some((Some(guard), p)) => crate::portable::set_read_only(&guard, &p, true),
            Some((None, p)) => self.lock_like_macos(&p),
            None => {}
        }
        action
    }

    fn decide(
        &self,
        op: &'static str,
        path: &Path,
    ) -> (Action, Option<(Option<crate::Guard>, PathBuf)>) {
        let mut s = self.lock();
        let counted = s.count_only.as_ref().is_none_or(|only| only.contains(&op));
        let n = if counted {
            s.counted += 1;
            s.counted
        } else {
            0
        };
        let nth = {
            let e = s.named.entry(op).or_insert(0);
            *e += 1;
            *e
        };
        s.log.push(Call {
            n,
            op,
            path: path.to_path_buf(),
        });
        let read_only = s
            .read_only_before
            .iter()
            .position(|(o, k, ..)| *o == op && *k == nth)
            .map(|i| {
                let (_, _, g, p) = s.read_only_before.remove(i);
                (g, p)
            });
        let rule = s.rules.iter().find(|(t, _)| match t {
            Trigger::Call(k) => counted && *k == n,
            Trigger::Named { op: o, nth: k } => *o == op && *k == nth,
        });
        let crash = |after| SimulatedCrash {
            call: n,
            op,
            path: Some(path.to_path_buf()),
            after,
        };
        let action = match rule.map(|(_, f)| f.clone()) {
            None => Action::Run,
            Some(Fault::Fail(kind, code)) => {
                Action::Fail(PlatformError::new(op, Some(path), kind, code))
            }
            Some(Fault::Crash) => Action::Crash(crash(false)),
            Some(Fault::CrashAfter) => Action::CrashAfter(crash(true)),
        };
        (action, read_only)
    }

    fn run<T>(
        &self,
        op: &'static str,
        path: &Path,
        f: impl FnOnce() -> Result<T, PlatformError>,
    ) -> Result<T, PlatformError> {
        match self.before(op, path) {
            Action::Run => f(),
            Action::Fail(e) => Err(e),
            Action::Crash(c) => crash(c),
            Action::CrashAfter(c) => {
                let _ = f();
                crash(c)
            }
        }
    }
}

fn crash(c: SimulatedCrash) -> ! {
    install_quiet_hook();
    std::panic::panic_any(c)
}

static HOOK: Once = Once::new();

/// Keep simulated crashes out of the test output; every other panic prints as usual.
fn install_quiet_hook() {
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if info.payload().downcast_ref::<SimulatedCrash>().is_none() {
                previous(info);
            }
        }));
    });
}

/// Run `f`; a [`SimulatedCrash`] comes back as `Err`, any other panic carries on.
pub fn catch_crash<T>(f: impl FnOnce() -> T) -> Result<T, SimulatedCrash> {
    install_quiet_hook();
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(v) => Ok(v),
        Err(payload) => match payload.downcast::<SimulatedCrash>() {
            Ok(c) => Err(*c),
            Err(other) => std::panic::resume_unwind(other),
        },
    }
}

impl Fs for FaultyPlatform {
    fn move_exclusive(&self, from: &Path, to: &Path) -> Result<(), PlatformError> {
        self.lock()
            .moves
            .push((from.to_path_buf(), to.to_path_buf()));
        self.run(ops::MOVE_EXCLUSIVE, from, || {
            if self.locked_at(from) {
                return Err(Self::refused(ops::MOVE_EXCLUSIVE, from));
            }
            self.fs.move_exclusive(from, to)
        })
    }
    fn replace_file(&self, temp: &Path, target: &Path) -> Result<(), PlatformError> {
        self.run(ops::REPLACE_FILE, temp, || {
            if self.locked_at(target) {
                return Err(Self::refused(ops::REPLACE_FILE, target));
            }
            self.fs.replace_file(temp, target)
        })
    }
    fn write_new_file(&self, path: &Path, bytes: &[u8]) -> Result<FileIdentity, PlatformError> {
        self.run(ops::WRITE_NEW_FILE, path, || {
            self.fs.write_new_file(path, bytes)
        })
    }
    fn append_sync(&self, path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
        self.run(ops::APPEND_SYNC, path, || self.fs.append_sync(path, bytes))
    }
    fn create_dir(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        self.run(ops::CREATE_DIR, path, || self.fs.create_dir(path))
    }
    fn read_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.run(ops::READ_FILE, path, || self.fs.read_file(path))
    }
    fn read_dir(&self, path: &Path) -> Result<Vec<DirEntry>, PlatformError> {
        self.run(ops::READ_DIR, path, || self.fs.read_dir(path))
    }
    fn file_info(&self, path: &Path) -> Result<FileInfo, PlatformError> {
        self.run(ops::FILE_INFO, path, || {
            self.fs.file_info(path).map(|mut i| {
                i.attributes = self.with_lock(i.attributes, i.identity);
                i
            })
        })
    }
    fn sync_dir(&self, dir: &Path) -> Result<(), PlatformError> {
        self.run(ops::SYNC_DIR, dir, || self.fs.sync_dir(dir))
    }
    fn clear_read_only(&self, path: &Path, expected: FileIdentity) -> Result<bool, PlatformError> {
        self.run(ops::CLEAR_READ_ONLY, path, || {
            let was_locked = self
                .fs
                .file_info(path)
                .is_ok_and(|i| i.identity == expected)
                && self.lock().locked.remove(&expected);
            Ok(self.fs.clear_read_only(path, expected)? || was_locked)
        })
    }
    fn restore_read_only(
        &self,
        path: &Path,
        expected: FileIdentity,
        before: &Attributes,
    ) -> Result<(), PlatformError> {
        self.run(ops::RESTORE_READ_ONLY, path, || {
            let mut real = *before;
            if before.lock_flags & FAKE_LOCK_FLAG != 0 {
                if self
                    .fs
                    .file_info(path)
                    .is_ok_and(|i| i.identity == expected)
                {
                    self.lock().locked.insert(expected);
                }
                real.lock_flags &= !FAKE_LOCK_FLAG;
            }
            self.fs.restore_read_only(path, expected, &real)
        })
    }
    fn is_system_litter(&self, name: &OsStr) -> bool {
        self.lock().litter.contains(name) || self.fs.is_system_litter(name)
    }
    fn remove_own_file(&self, path: &Path, expected: FileIdentity) -> Result<(), PlatformError> {
        self.run(ops::REMOVE_OWN_FILE, path, || {
            if self.lock().locked.contains(&expected) {
                return Err(Self::refused(ops::REMOVE_OWN_FILE, path));
            }
            self.fs.remove_own_file(path, expected)
        })
    }
    fn remove_own_empty_dir(
        &self,
        path: &Path,
        expected: FileIdentity,
    ) -> Result<(), PlatformError> {
        self.run(ops::REMOVE_OWN_EMPTY_DIR, path, || {
            if self.lock().locked.contains(&expected) {
                return Err(Self::refused(ops::REMOVE_OWN_EMPTY_DIR, path));
            }
            self.fs.remove_own_empty_dir(path, expected)
        })
    }
    fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError> {
        self.run(ops::TRY_LOCK, path, || self.fs.try_lock(path))
    }
    fn lock_held(&self, path: &Path) -> Result<bool, PlatformError> {
        self.run(ops::LOCK_HELD, path, || self.fs.lock_held(path))
    }
    fn hash_file(&self, path: &Path) -> Result<FileDigest, PlatformError> {
        self.run(ops::HASH_FILE, path, || self.fs.hash_file(path))
    }
    fn read_own_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.run(ops::READ_OWN_FILE, path, || self.fs.read_own_file(path))
    }
    fn copy_file_fresh(&self, from: &Path, to: &Path) -> Result<CopiedFile, PlatformError> {
        self.run(ops::COPY_FILE_FRESH, from, || {
            let partial = {
                let s = self.lock();
                let nth = s.named.get(ops::COPY_FILE_FRESH).copied().unwrap_or(0);
                s.partial_copies
                    .iter()
                    .find(|(n, _)| *n == nth)
                    .map(|(_, k)| k.clone())
            };
            match partial {
                Some(kind) => {
                    let bytes = self.fs.read_file(from)?;
                    self.fs.write_new_file(to, &bytes[..bytes.len() / 2])?;
                    Err(PlatformError::new(
                        ops::COPY_FILE_FRESH,
                        Some(to),
                        kind,
                        None,
                    ))
                }
                None => self.fs.copy_file_fresh(from, to),
            }
        })
    }
}

impl LinkOps for FaultyPlatform {
    fn create_dir_link(&self, temp: &Path, target: &Path) -> Result<CreatedLink, PlatformError> {
        self.run(ops::CREATE_DIR_LINK, temp, || {
            self.links.create_dir_link(temp, target)
        })
    }
    fn inspect(&self, path: &Path) -> Result<Node, PlatformError> {
        self.run(ops::INSPECT, path, || {
            self.links.inspect(path).map(|n| match n {
                Node::File {
                    identity,
                    len,
                    link_count,
                    attributes,
                } => Node::File {
                    identity,
                    len,
                    link_count,
                    attributes: self.with_lock(attributes, identity),
                },
                other => other,
            })
        })
    }
    fn remove_dir_link(&self, link: &Path, expected: &OsStr) -> Result<RemovedLink, PlatformError> {
        self.run(ops::REMOVE_DIR_LINK, link, || {
            self.links.remove_dir_link(link, expected)
        })
    }
    fn recreate_dir_link(
        &self,
        temp: &Path,
        kind: LinkKind,
        stored_target: &OsStr,
        print_name: Option<&OsStr>,
    ) -> Result<RecreatedLink, PlatformError> {
        self.run(ops::RECREATE_DIR_LINK, temp, || {
            self.links
                .recreate_dir_link(temp, kind, stored_target, print_name)
        })
    }
}
