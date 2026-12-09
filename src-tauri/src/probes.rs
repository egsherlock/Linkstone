//! The real process and session probes, with a short memory: one scan evaluates every
//! version and each evaluation asks for the process list, which is the slow part.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use linkstone_core::platform::{PlatformError, ProcessProbe, RunningProcess};
use linkstone_scan::checks::{Session, SessionProbe, SystemProcesses, SystemSession};

/// The process list, reused for up to `ttl`. A failed read is never reused: it counts as
/// "game running" (LK-03) and the next call tries again.
pub struct CachedProcesses {
    ttl: Duration,
    last: Mutex<Option<(Instant, Vec<RunningProcess>)>>,
}

impl CachedProcesses {
    pub fn new(ttl: Duration) -> Self {
        CachedProcesses {
            ttl,
            last: Mutex::new(None),
        }
    }
}

impl ProcessProbe for CachedProcesses {
    fn running_processes(&self) -> Result<Vec<RunningProcess>, PlatformError> {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, list)) = last.as_ref()
            && at.elapsed() < self.ttl
        {
            return Ok(list.clone());
        }
        let list = SystemProcesses.running_processes()?;
        *last = Some((Instant::now(), list.clone()));
        Ok(list)
    }
}

/// Who Linkstone runs as, judged per game settings folder, reused for up to `ttl`.
pub struct CachedSession {
    ttl: Duration,
    last: Mutex<HashMap<PathBuf, (Instant, Session)>>,
}

impl CachedSession {
    pub fn new(ttl: Duration) -> Self {
        CachedSession {
            ttl,
            last: Mutex::new(HashMap::new()),
        }
    }
}

impl SessionProbe for CachedSession {
    fn session(&self, folder: &Path) -> Session {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, s)) = last.get(folder)
            && at.elapsed() < self.ttl
        {
            return *s;
        }
        let s = SystemSession.session(folder);
        last.insert(folder.to_path_buf(), (Instant::now(), s));
        s
    }
}
