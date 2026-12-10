//! The game-running check sees a game run through Wine (DECISIONS 2026-12-10 night 6),
//! through the test kit's fake process lists, on every OS. On Linux the real probe fills
//! a process's short name, its threads' short names and its command-line words; the fakes
//! give them here.
//!
//! The rule is `checks::game_running`, which the app uses for every question "is this
//! version's game running?". The engine and the backup are driven here the way the app
//! drives them: through a game check that asks `checks::game_running`.

use std::ffi::OsString;
use std::sync::Arc;

use jiff::Timestamp;
use linkstone_core::model::{AccountId, VersionId};
use linkstone_core::platform::Platform;
use linkstone_engine::{
    AccountInput, Blocker, EngineError, ExecOptions, GameCheck, NullSink, ProcessGameCheck,
    Request, RequestKind, VersionInput, exec, plan,
};
use linkstone_scan::checks::{self, RunningBecause};
use linkstone_scan::codes::VersionCode;
use linkstone_scan::detect::{Locations, ScanOptions, Version};
use linkstone_testkit::{FakeClock, FakeInstall, FakeProcesses};

const RETAIL_WORD: &str = r"C:\Program Files (x86)\World of Warcraft\_retail_\Wow.exe";
const CLASSIC_WORD: &str = r"C:\Program Files (x86)\World of Warcraft\_classic_\WowClassic.exe";

fn platform(procs: Arc<FakeProcesses>) -> Platform {
    let mut p = Platform::native(procs);
    p.clock = Arc::new(FakeClock::default());
    p
}

fn versions(p: &Platform, install: &FakeInstall) -> Vec<Version> {
    linkstone_scan::scan(
        p,
        &Locations {
            product_dbs: vec![],
            extra_roots: vec![install.root().to_path_buf()],
            preferences_dir: None,
        },
        &ScanOptions::new(Timestamp::now()),
    )
    .versions()
    .cloned()
    .collect()
}

fn of(vs: &[Version], code: VersionCode) -> &Version {
    vs.iter().find(|v| v.code == code).expect("version")
}

/// Retail and Classic in one fake install.
fn two_versions() -> (FakeInstall, Arc<FakeProcesses>, Platform, Vec<Version>) {
    let install = FakeInstall::new();
    install.version("_retail_", "wow", "Wow.exe");
    install.version("_classic_", "wow_classic", "WowClassic.exe");
    let procs = Arc::new(FakeProcesses::new());
    let p = platform(procs.clone());
    let vs = versions(&p, &install);
    (install, procs, p, vs)
}

fn wine(short: &str, word: Option<&str>) -> linkstone_core::platform::RunningProcess {
    FakeProcesses::wine(
        "/usr/bin/wine64-preloader",
        Some(short.as_bytes()),
        word.map(str::as_bytes),
    )
}

#[test]
fn a_wine_game_counts_as_running_for_its_own_version_only() {
    let (_install, procs, p, vs) = two_versions();
    let (retail, classic) = (of(&vs, VersionCode::Wow), of(&vs, VersionCode::WowClassic));
    let running = |v: &Version| checks::game_running(&p, v);
    assert!(!running(retail).running && !running(classic).running);

    // Short name `Wow.exe` under the Wine loader: Retail, not Classic.
    procs.set(vec![wine("Wow.exe", None)]);
    let g = running(retail);
    assert_eq!(
        (g.running, g.because),
        (true, Some(RunningBecause::ProgramName))
    );
    assert!(!running(classic).running);

    // `WowClassic.exe`: Classic, not Retail.
    procs.set(vec![wine("WowClassic.exe", None)]);
    assert!(running(classic).running);
    assert!(!running(retail).running);

    // Without regard to case.
    procs.set(vec![wine("wow.exe", None)]);
    assert!(running(retail).running);
    procs.set(vec![wine("WOWCLASSIC.EXE", None)]);
    assert!(running(classic).running);

    // The command word alone, with a short name that says nothing.
    procs.set(vec![wine("wine64-preloade", Some(RETAIL_WORD))]);
    assert_eq!(running(retail).because, Some(RunningBecause::ProgramName));
    assert!(!running(classic).running);
    procs.set(vec![FakeProcesses::wine_program(CLASSIC_WORD)]);
    assert!(running(classic).running);
    assert!(!running(retail).running);
    // A `Z:` or Unix spelling of the same program.
    procs.set(vec![wine("x", Some("/home/me/Games/wow/_retail_/Wow.exe"))]);
    assert!(running(retail).running);

    // A process whose name merely holds the text.
    for name in ["NotWow.exe", "Wow.exe.bak", "MyWow.exe", "Wow.exe2"] {
        procs.set(vec![wine(name, Some(&format!(r"C:\Games\{name}")))]);
        assert!(!running(retail).running, "{name}");
        assert!(!running(classic).running, "{name}");
    }
    // Battle.net itself is not the game.
    procs.set(vec![FakeProcesses::wine_program(
        r"C:\Program Files (x86)\Battle.net\Battle.net.exe",
    )]);
    assert!(!running(retail).running);

    // Another user's Wine game whose image cannot be read: still found by name.
    procs.set(vec![FakeProcesses::unreadable_wine(
        Some(b"Wow.exe"),
        Some(RETAIL_WORD.as_bytes()),
    )]);
    assert!(running(retail).running);
    assert!(!running(classic).running);

    // The process list cannot be read: everything counts as running.
    procs.then_fail();
    assert_eq!(running(retail).because, Some(RunningBecause::ProbeFailed));
    procs.then_fail();
    assert!(running(classic).running);

    // Gone: nothing runs.
    procs.set(Vec::new());
    assert!(!running(retail).running && !running(classic).running);
}

/// L5-1: every shape Wine, Proton or a renamed main thread may leave, through the app's
/// rule and the engine's.
#[test]
fn every_kind_of_evidence_alone_finds_a_wine_game() {
    let (install, procs, p, vs) = two_versions();
    let (retail, classic) = (of(&vs, VersionCode::Wow), of(&vs, VersionCode::WowClassic));
    let running = |v: &Version| checks::game_running(&p, v).running;
    let engine = ProcessGameCheck::new(
        procs.clone(),
        p.identity.clone(),
        install.root().join("_retail_").join("Wow.exe"),
    );
    let both = |list: Vec<linkstone_core::platform::RunningProcess>| {
        procs.set(list);
        (running(retail), engine.is_running(), running(classic))
    };

    // The loader as the first command word, `C:\...\Wow.exe` the second.
    let loader_first =
        FakeProcesses::wine("/usr/bin/wine64", Some(b"wine64"), Some(b"/usr/bin/wine64"));
    let loader_first = linkstone_core::platform::RunningProcess {
        command_words: vec![
            b"/usr/bin/wine64".to_vec(),
            RETAIL_WORD.as_bytes().to_vec(),
            b"-launcherlogin".to_vec(),
        ],
        ..loader_first
    };
    assert_eq!(both(vec![loader_first]), (true, true, false));
    assert_eq!(
        both(vec![FakeProcesses::wine_loader_first(RETAIL_WORD)]),
        (true, true, false)
    );
    assert_eq!(
        both(vec![FakeProcesses::wine_loader_first(CLASSIC_WORD)]),
        (false, false, true)
    );

    // The main thread renamed `MainThrd`; the program only in the command line.
    assert_eq!(
        both(vec![wine("MainThrd", Some(RETAIL_WORD))]),
        (true, true, false)
    );

    // The main thread shows the loader, the command line has no program, and another
    // thread is named `Wow.exe`.
    assert_eq!(
        both(vec![FakeProcesses::wine_renamed_main_thread(
            b"wine64-preloade",
            b"Wow.exe"
        )]),
        (true, true, false)
    );

    // A text editor with a document whose name only holds the program's name.
    let editor = linkstone_core::platform::RunningProcess {
        command_words: vec![
            b"/usr/bin/gedit".to_vec(),
            b"/home/x/notes about Wow.exe.txt".to_vec(),
        ],
        ..FakeProcesses::wine("/usr/bin/gedit", Some(b"gedit"), None)
    };
    assert_eq!(both(vec![editor.clone()]), (false, false, false));

    // A later argument that is exactly a path ending in `Wow.exe` counts: over-blocking
    // on purpose, for as long as that process lives.
    let viewer = linkstone_core::platform::RunningProcess {
        command_words: vec![
            b"/usr/bin/less".to_vec(),
            b"/home/x/World of Warcraft/_retail_/Wow.exe".to_vec(),
        ],
        ..editor
    };
    assert_eq!(both(vec![viewer]), (true, true, false));
}

#[test]
fn the_engines_own_process_check_follows_the_same_rule() {
    let (install, procs, p, vs) = two_versions();
    let retail = of(&vs, VersionCode::Wow);
    let check = ProcessGameCheck::new(
        procs.clone(),
        p.identity.clone(),
        install.root().join("_retail_").join("Wow.exe"),
    );
    assert!(!check.is_running());
    procs.set(vec![wine("wow.exe", None)]);
    assert!(check.is_running());
    procs.set(vec![wine("x", Some(RETAIL_WORD))]);
    assert!(check.is_running());
    procs.set(vec![wine("WowClassic.exe", Some(CLASSIC_WORD))]);
    assert!(!check.is_running());
    procs.set(vec![wine("NotWow.exe", Some(r"C:\x\Wow.exe.bak"))]);
    assert!(!check.is_running());
    procs.then_fail();
    assert!(check.is_running());
    let _ = retail;
}

/// The app's game check: `checks::game_running`, and no waiting (the person gave up).
struct AppLikeGame<'a> {
    platform: &'a Platform,
    version: &'a Version,
}

impl GameCheck for AppLikeGame<'_> {
    fn is_running(&self) -> bool {
        checks::game_running(self.platform, self.version).running
    }
    fn wait(&self) -> bool {
        false
    }
}

fn input(v: &Version) -> VersionInput {
    let accounts: Vec<AccountInput> = v
        .accounts
        .iter()
        .map(|a| AccountInput {
            id: a.id.clone(),
            folder: a.folder_name.clone(),
            label: a.licence_name.clone(),
        })
        .collect();
    VersionInput {
        id: VersionId(v.id.0.clone()),
        folder: v.path.clone(),
        name: "Retail".into(),
        product: Some(v.code.code().into()),
        main: Some(AccountId("100#1".into())),
        accounts,
    }
}

fn fast() -> ExecOptions {
    ExecOptions {
        retry_delays: vec![],
    }
}

#[test]
fn with_a_wine_game_running_nothing_changes_and_once_it_closes_everything_proceeds() {
    let install = FakeInstall::new();
    let fake = install.version("_retail_", "wow", "Wow.exe");
    let main = fake.add_account("100#1");
    fake.add_account("100#2");
    fake.add_account("100#3");
    let procs = Arc::new(FakeProcesses::new());
    let p = platform(procs.clone());
    let vs = versions(&p, &install);
    let v = of(&vs, VersionCode::Wow);
    let game = AppLikeGame {
        platform: &p,
        version: v,
    };
    let i = input(v);
    let link = Request::new(RequestKind::Link);
    let game_proc = || vec![FakeProcesses::wine_program(RETAIL_WORD)];

    // A plan made while the game is closed; then the game starts.
    let early = plan(&p, &i, &link, &game).unwrap();
    assert!(early.can_apply(), "{:?}", early.blockers);
    procs.set(game_proc());

    // Plan: refused with "the game is running".
    let refused = plan(&p, &i, &link, &game).unwrap();
    assert!(refused.blockers.contains(&Blocker::GameRunning));
    assert!(!refused.can_apply());

    // Run: the plan made before is refused; nothing changes.
    let before = linkstone_testkit::Snapshot::take(&fake.accounts_dir());
    let e = exec(&p, &i, &early, &game, &NullSink, &fast()).unwrap_err();
    assert!(matches!(e, EngineError::Cancelled), "{e:?}");
    assert_eq!(
        linkstone_testkit::Snapshot::take(&fake.accounts_dir()),
        before
    );

    // A backup stops.
    let dest = install.elsewhere();
    let times = linkstone_backup::NativeTimes;
    let parts = linkstone_backup::Parts::new(&p, &times);
    let backup = |running: bool| linkstone_backup::Request {
        version_folder: v.path.clone(),
        destination_parent: dest.clone(),
        label: "Retail".into(),
        game_running: running,
        account_labels: Vec::<(OsString, String)>::new(),
        backup_id: "test".into(),
        reason: linkstone_backup::Reason::ByHand,
    };
    let bp = linkstone_backup::plan(&parts, &backup(checks::game_running(&p, v).running));
    assert!(
        bp.blockers
            .contains(&linkstone_backup::Blocker::GameRunning)
    );
    assert!(!bp.can_run());

    // The game closes: the link runs.
    procs.set(Vec::new());
    let ok = plan(&p, &i, &link, &game).unwrap();
    assert!(ok.can_apply(), "{:?}", ok.blockers);
    let r = exec(&p, &i, &ok, &game, &NullSink, &fast()).unwrap();
    assert_eq!(r.done.len(), 2, "{r:?}");

    // Undo while the game runs again: refused, then allowed once it closes.
    procs.set(game_proc());
    let undo = Request::new(RequestKind::BringBack { from: r.op });
    let refused = plan(&p, &i, &undo, &game).unwrap();
    assert!(refused.blockers.contains(&Blocker::GameRunning));
    procs.set(Vec::new());
    let undo_plan = plan(&p, &i, &undo, &game).unwrap();
    assert!(undo_plan.can_apply(), "{:?}", undo_plan.blockers);
    procs.set(game_proc());
    let e = exec(&p, &i, &undo_plan, &game, &NullSink, &fast()).unwrap_err();
    assert!(matches!(e, EngineError::Cancelled), "{e:?}");
    procs.set(Vec::new());
    let back = exec(&p, &i, &undo_plan, &game, &NullSink, &fast()).unwrap();
    assert_eq!(back.done.len(), 2, "{back:?}");

    // And the backup runs.
    let bp = linkstone_backup::plan(&parts, &backup(checks::game_running(&p, v).running));
    assert!(bp.can_run(), "{:?}", bp.blockers);
    let _ = main;
}
