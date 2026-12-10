//! The game-running check against a real Wine process, for CI on Linux (DECISIONS
//! 2026-12-10 night 6 and 8). Ignored by default; nothing is launched from here.
//!
//! CI starts a real Wine process named after a game program (such as `Wow.exe`), from a
//! folder outside the repository, then runs
//! `cargo test -p linkstone-scan --test wine_live -- --ignored` with:
//!
//! - `LINKSTONE_LIVE_WINE_PROGRAM=Wow.exe`: the real process list must hold a process that
//!   `process_is_program` takes for that name, and `checks::game_running` must report a
//!   fake install's version of that program as running through the real probe;
//! - `LINKSTONE_LIVE_WINE_ABSENT=Wow.exe`: the opposite, after the process has ended.
//!
//! With `LINKSTONE_LIVE_WINE_PROGRAM` set, two more tests prove that each kind of
//! evidence alone finds the real process (L5-1): its command line with its short names
//! blanked, and its short names with its command line blanked. Every test prints which
//! evidence matched: the main short name, another thread's short name, which command word.
//!
//! With neither set it does nothing and says so.
#![cfg(target_os = "linux")]

use std::sync::Arc;

use jiff::Timestamp;
use linkstone_core::platform::processes::{
    command_word_last_part, command_word_matches, process_is_program, program_evidence,
    short_name_matches,
};
use linkstone_core::platform::{Platform, ProcessProbe, RunningProcess};
use linkstone_scan::checks::{self, SystemProcesses};
use linkstone_scan::codes::VersionCode;
use linkstone_scan::detect::{Locations, ScanOptions};
use linkstone_testkit::FakeInstall;

const PRESENT: &str = "LINKSTONE_LIVE_WINE_PROGRAM";
const ABSENT: &str = "LINKSTONE_LIVE_WINE_ABSENT";

/// The first version whose program names include `program`, as the test kit's folder
/// name, code and executable.
fn version_for(program: &str) -> (&'static str, &'static str, String) {
    let code = VersionCode::ALL
        .into_iter()
        .find(|c| {
            c.exe_names()
                .iter()
                .any(|e| e.eq_ignore_ascii_case(program))
        })
        .unwrap_or_else(|| panic!("{program} is not a game program name"));
    (code.folder(), code.code(), program.to_string())
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Prints what the process shows and which evidence matched `program` (L5-1).
fn describe(p: &RunningProcess, program: &str) {
    println!(
        "process: image {:?}, short name {:?}, other threads {:?}",
        p.exe,
        p.short_name.as_deref().map(lossy),
        p.thread_names.iter().map(|t| lossy(t)).collect::<Vec<_>>()
    );
    for (i, w) in p.command_words.iter().enumerate() {
        println!(
            "  command word {i}: {:?} (last part {:?}){}",
            lossy(w),
            lossy(command_word_last_part(w)),
            if command_word_matches(w, program) {
                " matches"
            } else {
                ""
            }
        );
    }
    let mains = p
        .short_name
        .as_deref()
        .is_some_and(|s| short_name_matches(s, program));
    let threads: Vec<_> = p
        .thread_names
        .iter()
        .filter(|t| short_name_matches(t, program))
        .map(|t| lossy(t))
        .collect();
    println!(
        "  evidence: main short name {mains}; threads {threads:?}; first found {:?}",
        program_evidence(p, &[program])
    );
}

/// The real processes the list takes for `program`, failing if there are none.
fn real_matches(program: &str) -> Vec<RunningProcess> {
    let list = SystemProcesses
        .running_processes()
        .expect("the real process list");
    let matching: Vec<_> = list
        .into_iter()
        .filter(|p| process_is_program(p, &[program]))
        .collect();
    assert!(!matching.is_empty(), "no process taken for {program}");
    matching
}

fn check(program: &str, expect_running: bool) {
    let list = SystemProcesses
        .running_processes()
        .expect("the real process list");
    let matching: Vec<_> = list
        .iter()
        .filter(|p| process_is_program(p, &[program]))
        .collect();
    for p in &matching {
        describe(p, program);
    }
    println!(
        "{} processes listed; {} taken for {program}",
        list.len(),
        matching.len()
    );
    assert_eq!(
        !matching.is_empty(),
        expect_running,
        "expected {program} to be {}",
        if expect_running { "running" } else { "absent" }
    );

    // A fake install's version of that program, judged through the real probe.
    let (folder, code, exe) = version_for(program);
    let install = FakeInstall::new();
    install.version(folder, code, &exe);
    let platform = Platform::native(Arc::new(SystemProcesses));
    let scan = linkstone_scan::scan(
        &platform,
        &Locations {
            product_dbs: vec![],
            extra_roots: vec![install.root().to_path_buf()],
            preferences_dir: None,
        },
        &ScanOptions::new(Timestamp::now()),
    );
    let v = scan.versions().next().expect("the fake version");
    let g = checks::game_running(&platform, v);
    println!("game_running for {code}: {g:?}");
    assert_eq!(g.running, expect_running, "{g:?}");
}

/// L5-1: the real process, with its short names (main and every thread) blanked, is still
/// taken for the program from its command line alone.
#[test]
#[ignore = "needs a real Wine process started by CI; see the file's notes"]
fn the_command_line_alone_finds_the_real_wine_process() {
    let Some(program) = std::env::var(PRESENT).ok().filter(|s| !s.is_empty()) else {
        println!("{PRESENT} is not set: nothing checked");
        return;
    };
    let found: Vec<_> = real_matches(&program)
        .into_iter()
        .map(|p| RunningProcess {
            short_name: None,
            thread_names: Vec::new(),
            ..p
        })
        .inspect(|p| describe(p, &program))
        .filter(|p| process_is_program(p, &[program.as_str()]))
        .collect();
    assert!(
        !found.is_empty(),
        "with its short names blanked, no real process is taken for {program}"
    );
}

/// L5-1: the real process, with its command words blanked, is still taken for the program
/// from its short names alone (the main thread's or another thread's).
#[test]
#[ignore = "needs a real Wine process started by CI; see the file's notes"]
fn the_short_names_alone_find_the_real_wine_process() {
    let Some(program) = std::env::var(PRESENT).ok().filter(|s| !s.is_empty()) else {
        println!("{PRESENT} is not set: nothing checked");
        return;
    };
    let found: Vec<_> = real_matches(&program)
        .into_iter()
        .map(|p| RunningProcess {
            command_words: Vec::new(),
            ..p
        })
        .inspect(|p| describe(p, &program))
        .filter(|p| process_is_program(p, &[program.as_str()]))
        .collect();
    assert!(
        !found.is_empty(),
        "with its command words blanked, no real process is taken for {program}"
    );
}

#[test]
#[ignore = "needs a real Wine process started by CI; see the file's notes"]
fn a_real_wine_process_is_seen_by_the_game_check() {
    let present = std::env::var(PRESENT).ok().filter(|s| !s.is_empty());
    let absent = std::env::var(ABSENT).ok().filter(|s| !s.is_empty());
    if present.is_none() && absent.is_none() {
        println!("neither {PRESENT} nor {ABSENT} is set: nothing checked");
        return;
    }
    if let Some(program) = present {
        check(&program, true);
    }
    if let Some(program) = absent {
        check(&program, false);
    }
}
