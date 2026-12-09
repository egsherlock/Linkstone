//! A fake clock and a fake process probe.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Mutex;

use linkstone_core::platform::{
    Clock, PlatformError, PlatformErrorKind, ProcessProbe, RunningProcess,
};

/// A clock that only moves when told. Starts at 2026-12-09T12:00:00Z.
#[derive(Debug)]
pub struct FakeClock {
    now: Mutex<jiff::Timestamp>,
}

impl FakeClock {
    pub fn at(t: jiff::Timestamp) -> Self {
        Self { now: Mutex::new(t) }
    }
    pub fn set(&self, t: jiff::Timestamp) {
        *self.now.lock().unwrap_or_else(|p| p.into_inner()) = t;
    }
    /// Move forward (or back, with a negative count) by whole seconds. Clock jumps are a
    /// case of their own (CR-06).
    pub fn advance_secs(&self, secs: i64) {
        let mut now = self.now.lock().unwrap_or_else(|p| p.into_inner());
        *now = now
            .checked_add(jiff::SignedDuration::from_secs(secs))
            .expect("clock stays in range");
    }
}

impl Default for FakeClock {
    fn default() -> Self {
        Self::at("2026-12-09T12:00:00Z".parse().expect("valid timestamp"))
    }
}

impl Clock for FakeClock {
    fn now(&self) -> jiff::Timestamp {
        *self.now.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// A process list for game-running tests (LK-01 to LK-03). Answers come from a queue of
/// scripted answers first, then the standing list.
#[derive(Debug, Default)]
pub struct FakeProcesses {
    standing: Mutex<Vec<RunningProcess>>,
    script: Mutex<VecDeque<Result<Vec<RunningProcess>, PlatformError>>>,
    queries: Mutex<usize>,
}

impl FakeProcesses {
    pub fn new() -> Self {
        Self::default()
    }

    /// A process with a readable image path.
    pub fn process(exe: impl Into<PathBuf>) -> RunningProcess {
        let exe = exe.into();
        RunningProcess {
            name: exe.file_name().map(OsString::from).unwrap_or_default(),
            exe: Some(exe),
        }
    }

    /// A process whose image path cannot be read (LK-03).
    pub fn unreadable(name: &str) -> RunningProcess {
        RunningProcess {
            name: OsString::from(name),
            exe: None,
        }
    }

    /// The answer every query gets once the script is used up.
    pub fn set(&self, list: Vec<RunningProcess>) {
        *self.standing.lock().unwrap_or_else(|p| p.into_inner()) = list;
    }

    /// The answer for the next unanswered query (LK-02: the game appears mid-run).
    pub fn then(&self, list: Vec<RunningProcess>) {
        self.script
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push_back(Ok(list));
    }

    /// The next unanswered query fails.
    pub fn then_fail(&self) {
        self.script
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push_back(Err(PlatformError::new(
                "running_processes",
                None,
                PlatformErrorKind::AccessDenied,
                None,
            )));
    }

    pub fn queries(&self) -> usize {
        *self.queries.lock().unwrap_or_else(|p| p.into_inner())
    }
}

impl ProcessProbe for FakeProcesses {
    fn running_processes(&self) -> Result<Vec<RunningProcess>, PlatformError> {
        *self.queries.lock().unwrap_or_else(|p| p.into_inner()) += 1;
        if let Some(next) = self
            .script
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .pop_front()
        {
            return next;
        }
        Ok(self
            .standing
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone())
    }
}
