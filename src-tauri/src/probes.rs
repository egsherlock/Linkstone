//! The real process and session probes, with a short memory: one scan evaluates every
//! version and each evaluation asks for the process list, which is the slow part.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use linkstone_core::platform::{PlatformError, ProcessProbe, RunningProcess};
use linkstone_scan::checks::{Session, SessionProbe, SystemProcesses, SystemSession};

/// The process list, reused for up to `ttl` by `running_processes` (the status screen's
/// checks). A failed read is never reused: it counts as "game running" (LK-03) and the
/// next call tries again. `running_processes_now` always reads a new list (and keeps it
/// for the next `running_processes`): the engine's checks during a run use it (L5-5), as
/// on macOS and Linux nothing at the file level stops a change while the game runs.
pub struct CachedProcesses {
    ttl: Duration,
    inner: Arc<dyn ProcessProbe>,
    last: Mutex<Option<(Instant, Vec<RunningProcess>)>>,
}

impl CachedProcesses {
    pub fn new(ttl: Duration) -> Self {
        Self::over(ttl, Arc::new(SystemProcesses))
    }

    /// Over another probe (tests).
    pub fn over(ttl: Duration, inner: Arc<dyn ProcessProbe>) -> Self {
        CachedProcesses {
            ttl,
            inner,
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
        let list = self.inner.running_processes_now()?;
        *last = Some((Instant::now(), list.clone()));
        Ok(list)
    }

    fn running_processes_now(&self) -> Result<Vec<RunningProcess>, PlatformError> {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        match self.inner.running_processes_now() {
            Ok(list) => {
                *last = Some((Instant::now(), list.clone()));
                Ok(list)
            }
            Err(e) => {
                // A failed read leaves nothing to reuse.
                *last = None;
                Err(e)
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use linkstone_core::platform::FreshProcesses;
    use linkstone_testkit::FakeProcesses;

    /// L5-5: the status screen's reads reuse the list; reads "now" never do, and a
    /// `FreshProcesses` over the cache reads anew every time.
    #[test]
    fn reads_now_bypass_the_cache_and_status_reads_still_use_it() {
        let fake = Arc::new(FakeProcesses::new());
        let cached = Arc::new(CachedProcesses::over(
            Duration::from_secs(3600),
            fake.clone(),
        ));
        cached.running_processes().unwrap();
        cached.running_processes().unwrap();
        assert_eq!(fake.queries(), 1, "the status screen reuses the list");

        // The game starts: a read now sees it at once; the cached read then does too.
        fake.set(vec![FakeProcesses::process("/x/Wow.exe")]);
        assert!(
            cached.running_processes().unwrap().is_empty(),
            "still cached"
        );
        assert_eq!(cached.running_processes_now().unwrap().len(), 1);
        assert_eq!(fake.queries(), 2);
        assert_eq!(cached.running_processes().unwrap().len(), 1);
        assert_eq!(fake.queries(), 2);

        let fresh = FreshProcesses(cached.clone());
        fake.set(Vec::new());
        assert!(fresh.running_processes().unwrap().is_empty());
        assert!(fresh.running_processes().unwrap().is_empty());
        assert_eq!(fake.queries(), 4, "every fresh read asks the system");

        // A failed read now is an error (counted as running) and leaves nothing cached.
        fake.then_fail();
        assert!(fresh.running_processes().is_err());
        assert!(cached.running_processes().unwrap().is_empty());
        assert_eq!(fake.queries(), 6);
    }
}
