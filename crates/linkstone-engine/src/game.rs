//! "Is this version's game running?" (LK-01 to LK-03). Supplied by the caller; the
//! engine asks before a run, before and after each account, and right before the step
//! that puts a link in place (I-9, LK-02).

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use linkstone_core::platform::processes::process_is_program;
use linkstone_core::platform::{Identity, ProcessProbe};

pub trait GameCheck: Send + Sync {
    /// Whether the game for this version is running. Must answer `true` whenever it
    /// cannot tell (LK-03): failing safe is the caller's duty.
    fn is_running(&self) -> bool;

    /// Called while the game is running, between checks. Return `false` to give up: the
    /// run stops and nothing more is changed. The default waits two seconds.
    fn wait(&self) -> bool {
        std::thread::sleep(Duration::from_secs(2));
        true
    }
}

/// A game check from the process list: a process counts as this version's game when its
/// image is the version's exe by file identity (LK-01), when it carries the exe's name
/// and its path cannot be read (LK-03), or when its short name, a thread's short name or
/// the last part of any of its command-line words is the exe's name, wherever it runs
/// from (a game run through Wine on Linux, DECISIONS 2026-12-10 night 6, L5-1; only
/// Linux's probe fills those fields). A
/// failed process query counts as running. The app's own check is the scan crate's
/// `checks::game_running`, which follows the same rule with every program name of the
/// version's product.
pub struct ProcessGameCheck {
    processes: Arc<dyn ProcessProbe>,
    identity: Arc<dyn Identity>,
    exe_names: Vec<OsString>,
    /// `exe_names` as text, for the by-name match.
    program_names: Vec<String>,
    exe: PathBuf,
}

impl ProcessGameCheck {
    /// `exe` is the version's own executable, e.g. `<version>\Wow.exe`.
    pub fn new(
        processes: Arc<dyn ProcessProbe>,
        identity: Arc<dyn Identity>,
        exe: PathBuf,
    ) -> Self {
        let mut exe_names = Vec::new();
        if let Some(name) = exe.file_name() {
            exe_names.push(name.to_os_string());
            // ARM64 builds add "-arm64" (RESEARCH "Finding installs").
            if let (Some(stem), Some(ext)) = (exe.file_stem(), exe.extension()) {
                let mut arm = stem.to_os_string();
                arm.push("-arm64.");
                arm.push(ext);
                exe_names.push(arm);
            }
        }
        let program_names = exe_names
            .iter()
            .filter_map(|n| n.to_str().map(str::to_string))
            .collect();
        Self {
            processes,
            identity,
            exe_names,
            program_names,
            exe,
        }
    }
}

impl GameCheck for ProcessGameCheck {
    fn is_running(&self) -> bool {
        let list = match self.processes.running_processes() {
            Ok(l) => l,
            Err(_) => return true,
        };
        let ours = self.identity.identity(&self.exe).ok();
        for p in list {
            if process_is_program(&p, &self.program_names) {
                return true;
            }
            let name_matches = self.exe_names.iter().any(|n| {
                n.to_string_lossy()
                    .eq_ignore_ascii_case(&p.name.to_string_lossy())
            });
            match &p.exe {
                None if name_matches => return true,
                None => {}
                Some(path) => match (ours, self.identity.identity(path)) {
                    (Some(a), Ok(b)) if a == b => return true,
                    // The image could not be opened: fail safe on a matching name.
                    (_, Err(_)) if name_matches => return true,
                    (None, _) if name_matches => return true,
                    _ => {}
                },
            }
        }
        false
    }
}

/// A game check that always says "not running". For tests and tools only.
#[derive(Debug, Default, Clone, Copy)]
pub struct NotRunning;

impl GameCheck for NotRunning {
    fn is_running(&self) -> bool {
        false
    }
    fn wait(&self) -> bool {
        false
    }
}
