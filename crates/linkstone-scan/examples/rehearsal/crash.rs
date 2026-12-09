//! A simulated crash in the middle of a run.
//!
//! The release profile aborts on a panic, so the test kit's own crash (an unwinding
//! panic carrying `SimulatedCrash`) would end this program. The run is stopped dead
//! instead: it runs on its own thread over [`StopAt`], which sits on the test kit's
//! [`FaultyPlatform`] (counting and logging every changing call). At the chosen call the
//! thread releases the install lock, as the OS does when a process dies, tells the main
//! thread, and parks for the rest of the program. Nothing after that call runs: no
//! cleanup, no further journal record, no unwinding.

use std::ffi::OsStr;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use linkstone_core::platform::{
    CopiedFile, CreatedLink, DirEntry, FileDigest, FileIdentity, FileInfo, FileLock, Fs, LinkKind,
    LinkOps, Node, Platform, PlatformError, RecreatedLink, RemovedLink,
};
use linkstone_engine::{
    EngineError, ExecOptions, ExecReport, NotRunning, NullSink, Plan, VersionInput, exec,
};
use linkstone_testkit::{FaultyPlatform, ops};

pub enum Outcome {
    /// The run ended by itself before the stop point.
    Finished(Box<Result<ExecReport, EngineError>>),
    /// The run was stopped dead after this call (1-based among changing calls).
    Stopped { call: usize, op: &'static str },
}

enum Message {
    Finished(Box<Result<ExecReport, EngineError>>),
    Stopped { call: usize, op: &'static str },
}

struct StopAt {
    inner: Arc<FaultyPlatform>,
    /// Stop right after the first move that follows this many link creations.
    links_before_stop: usize,
    links_seen: AtomicUsize,
    tell: Mutex<Option<Sender<Message>>>,
    held_lock: Mutex<Option<FileLock>>,
}

impl StopAt {
    fn stop(&self, op: &'static str) -> ! {
        // The OS releases a dead process's lock.
        drop(
            self.held_lock
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .take(),
        );
        let call = self.inner.calls();
        if let Some(t) = self.tell.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            let _ = t.send(Message::Stopped { call, op });
        }
        loop {
            std::thread::park();
        }
    }

    fn armed(&self) -> bool {
        self.links_seen.load(Ordering::SeqCst) >= self.links_before_stop
    }
}

impl Fs for StopAt {
    fn move_exclusive(&self, from: &Path, to: &Path) -> Result<(), PlatformError> {
        let armed = self.armed();
        let r = self.inner.move_exclusive(from, to);
        if armed && r.is_ok() {
            self.stop(ops::MOVE_EXCLUSIVE);
        }
        r
    }
    fn replace_file(&self, temp: &Path, target: &Path) -> Result<(), PlatformError> {
        self.inner.replace_file(temp, target)
    }
    fn write_new_file(&self, path: &Path, bytes: &[u8]) -> Result<FileIdentity, PlatformError> {
        self.inner.write_new_file(path, bytes)
    }
    fn append_sync(&self, path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
        self.inner.append_sync(path, bytes)
    }
    fn create_dir(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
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
        self.inner.sync_dir(dir)
    }
    fn clear_read_only(&self, path: &Path, expected: FileIdentity) -> Result<bool, PlatformError> {
        self.inner.clear_read_only(path, expected)
    }
    fn remove_own_file(&self, path: &Path, expected: FileIdentity) -> Result<(), PlatformError> {
        self.inner.remove_own_file(path, expected)
    }
    fn remove_own_empty_dir(
        &self,
        path: &Path,
        expected: FileIdentity,
    ) -> Result<(), PlatformError> {
        self.inner.remove_own_empty_dir(path, expected)
    }
    fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError> {
        let real = self.inner.try_lock(path)?;
        *self.held_lock.lock().unwrap_or_else(|p| p.into_inner()) = Some(real);
        Ok(FileLock::detached())
    }
    fn lock_held(&self, path: &Path) -> Result<bool, PlatformError> {
        self.inner.lock_held(path)
    }
    fn hash_file(&self, path: &Path) -> Result<FileDigest, PlatformError> {
        self.inner.hash_file(path)
    }
    fn copy_file_fresh(&self, from: &Path, to: &Path) -> Result<CopiedFile, PlatformError> {
        self.inner.copy_file_fresh(from, to)
    }
    fn read_own_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        self.inner.read_own_file(path)
    }
    fn restore_read_only(
        &self,
        path: &Path,
        expected: FileIdentity,
        before: &linkstone_core::platform::Attributes,
    ) -> Result<(), PlatformError> {
        self.inner.restore_read_only(path, expected, before)
    }
    fn is_system_litter(&self, name: &std::ffi::OsStr) -> bool {
        self.inner.is_system_litter(name)
    }
}

impl LinkOps for StopAt {
    fn create_dir_link(&self, temp: &Path, target: &Path) -> Result<CreatedLink, PlatformError> {
        let r = self.inner.create_dir_link(temp, target);
        if r.is_ok() {
            self.links_seen.fetch_add(1, Ordering::SeqCst);
        }
        r
    }
    fn inspect(&self, path: &Path) -> Result<Node, PlatformError> {
        self.inner.inspect(path)
    }
    fn remove_dir_link(&self, link: &Path, expected: &OsStr) -> Result<RemovedLink, PlatformError> {
        self.inner.remove_dir_link(link, expected)
    }
    fn recreate_dir_link(
        &self,
        temp: &Path,
        kind: LinkKind,
        stored_target: &OsStr,
        print_name: Option<&OsStr>,
    ) -> Result<RecreatedLink, PlatformError> {
        self.inner
            .recreate_dir_link(temp, kind, stored_target, print_name)
    }
}

/// Apply `plan` over `base` (the replica's guarded platform), stopping dead right after
/// the first successful move that follows `links_before_stop` link creations.
pub fn run_with_stop(
    base: &Platform,
    input: &VersionInput,
    plan: &Plan,
    links_before_stop: usize,
) -> Outcome {
    let faulty = Arc::new(FaultyPlatform::new(base.fs.clone(), base.links.clone()));
    faulty.count_only(ops::MUTATING);
    let (tx, rx) = channel();
    let stop = Arc::new(StopAt {
        inner: faulty,
        links_before_stop,
        links_seen: AtomicUsize::new(0),
        tell: Mutex::new(Some(tx.clone())),
        held_lock: Mutex::new(None),
    });
    let mut platform = base.clone();
    platform.fs = stop.clone();
    platform.links = stop.clone();
    let input = input.clone();
    let plan = plan.clone();
    let runner = stop.clone();
    // Never joined when stopped: it stays parked until the program ends.
    let _handle = std::thread::spawn(move || {
        let r = exec(
            &platform,
            &input,
            &plan,
            &NotRunning,
            &NullSink,
            &ExecOptions::default(),
        );
        drop(
            runner
                .held_lock
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .take(),
        );
        let _ = tx.send(Message::Finished(Box::new(r)));
    });
    match rx.recv() {
        Ok(Message::Finished(r)) => Outcome::Finished(r),
        Ok(Message::Stopped { call, op }) => Outcome::Stopped { call, op },
        Err(_) => Outcome::Finished(Box::new(Err(EngineError::BadRequest(
            "the run's thread ended without a word".into(),
        )))),
    }
}
