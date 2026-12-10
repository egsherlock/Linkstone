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

    /// A process with a readable image path, as Windows and macOS report one (no short
    /// name or command word).
    pub fn process(exe: impl Into<PathBuf>) -> RunningProcess {
        let exe = exe.into();
        RunningProcess {
            name: exe.file_name().map(OsString::from).unwrap_or_default(),
            exe: Some(exe),
            ..RunningProcess::default()
        }
    }

    /// A process whose image path cannot be read (LK-03).
    pub fn unreadable(name: &str) -> RunningProcess {
        RunningProcess {
            name: OsString::from(name),
            exe: None,
            ..RunningProcess::default()
        }
    }

    /// A program run through Wine, as Linux reports it (DECISIONS 2026-12-10 night, 6):
    /// the image is the Wine loader `loader` (such as `/usr/bin/wine64-preloader`), the
    /// short name `short_name` (`Wow.exe`; give it as the kernel would, at most 15 bytes)
    /// and the one command word `command_word`
    /// (`C:\Program Files (x86)\World of Warcraft\_retail_\Wow.exe`). Either may be `None`.
    pub fn wine(
        loader: impl Into<PathBuf>,
        short_name: Option<&[u8]>,
        command_word: Option<&[u8]>,
    ) -> RunningProcess {
        RunningProcess {
            short_name: short_name.map(<[u8]>::to_vec),
            command_words: command_word.map(|w| vec![w.to_vec()]).unwrap_or_default(),
            ..Self::process(loader)
        }
    }

    /// A program started through a launcher that keeps the loader as the first command
    /// word (L5-1): image `/usr/bin/wine64-preloader`, short name `wine64-preloade` (cut
    /// at 15 bytes), command words `wine64-preloader`, `wine64`, then `program_word`
    /// (`C:\...\Wow.exe`) and `-launcherlogin`. Only a later command word names the game.
    pub fn wine_loader_first(program_word: &str) -> RunningProcess {
        RunningProcess {
            short_name: Some(b"wine64-preloade".to_vec()),
            command_words: vec![
                b"wine64-preloader".to_vec(),
                b"wine64".to_vec(),
                program_word.as_bytes().to_vec(),
                b"-launcherlogin".to_vec(),
            ],
            ..Self::process("/usr/bin/wine64-preloader")
        }
    }

    /// A Wine process whose main thread was renamed to `main_name` and whose command line
    /// does not name the program (`wine64-preloader`, `wine64`), with the program's name
    /// `thread_name` only on another thread (L5-1), among other thread names.
    pub fn wine_renamed_main_thread(main_name: &[u8], thread_name: &[u8]) -> RunningProcess {
        RunningProcess {
            short_name: Some(main_name.to_vec()),
            thread_names: vec![
                b"worker".to_vec(),
                thread_name.to_vec(),
                b"RenderThread".to_vec(),
            ],
            command_words: vec![b"wine64-preloader".to_vec(), b"wine64".to_vec()],
            ..Self::process("/usr/bin/wine64-preloader")
        }
    }

    /// As [`FakeProcesses::wine`], with the loader at `/usr/bin/wine64-preloader` and the
    /// short name taken from the command word's last part, cut to 15 bytes as the
    /// kernel does: the usual look of a game started by Battle.net under Wine.
    pub fn wine_program(command_word: &str) -> RunningProcess {
        use linkstone_core::platform::processes::{SHORT_NAME_MAX, command_word_last_part};
        let last = command_word_last_part(command_word.as_bytes());
        let short = &last[..last.len().min(SHORT_NAME_MAX)];
        Self::wine(
            "/usr/bin/wine64-preloader",
            Some(short),
            Some(command_word.as_bytes()),
        )
    }

    /// A Linux process whose image cannot be read (another user's), with only its short
    /// name and command word.
    pub fn unreadable_wine(
        short_name: Option<&[u8]>,
        command_word: Option<&[u8]>,
    ) -> RunningProcess {
        RunningProcess {
            name: OsString::from(
                String::from_utf8_lossy(short_name.unwrap_or_default()).into_owned(),
            ),
            exe: None,
            short_name: short_name.map(<[u8]>::to_vec),
            thread_names: Vec::new(),
            command_words: command_word.map(|w| vec![w.to_vec()]).unwrap_or_default(),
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
