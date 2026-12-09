//! The rehearsal's Findings A and B end to end: the engine links, updates and brings back
//! on a fake install, then detection's `status::evaluate` must tell the truth.
//!
//! A: a copied thing whose file was already identical to the main's (or absent on both
//! sides) is recorded as confirmed (`Csame`), so a later change on the main reads "Needs
//! update". B: after bringing back an update, the account reads against the copy before
//! it, so it reads "Needs update", and "copies keep changing back" is not said.

use std::sync::Arc;

use jiff::Timestamp;
use linkstone_core::model::{AccountId, ShareSet, VersionId};
use linkstone_core::platform::Platform;
use linkstone_engine::{
    AccountInput, ExecOptions, NotRunning, NullSink, Request, RequestKind, VersionInput, exec, plan,
};
use linkstone_scan::checks::{self, CheckOptions, FixedSession, Session};
use linkstone_scan::detect::{Locations, ScanOptions, Version};
use linkstone_scan::settings::Preferences;
use linkstone_scan::status::{self, Note, Status, StatusInput, VersionStatus};
use linkstone_testkit::{FakeClock, FakeInstall, FakeProcesses};

const MAIN: &str = "100#1";
const BINDS: &[u8] = b"bind W MOVEFORWARD\r\n";

fn platform() -> Platform {
    let mut p = Platform::native(Arc::new(FakeProcesses::new()));
    p.clock = Arc::new(FakeClock::default());
    p
}

fn the_version(p: &Platform, install: &FakeInstall) -> Version {
    let scan = linkstone_scan::scan(
        p,
        &Locations {
            product_dbs: vec![],
            extra_roots: vec![install.root().to_path_buf()],
            preferences_dir: None,
        },
        &ScanOptions::new(Timestamp::now()),
    );
    scan.versions().next().expect("one version").clone()
}

fn evaluate(p: &Platform, v: &Version) -> VersionStatus {
    let mut prefs = Preferences::default();
    prefs.version_mut(&v.id).main = Some(MAIN.into());
    let session = FixedSession(Session::normal());
    let c = checks::blockers(
        p,
        v,
        &CheckOptions {
            sync_roots: &[],
            session: &session,
            need_bytes: None,
        },
    );
    status::evaluate(
        p,
        v,
        &StatusInput {
            prefs: &prefs,
            checks: &c,
            now: Timestamp::now(),
        },
    )
}

fn input(v: &Version) -> VersionInput {
    VersionInput {
        id: VersionId("retail".into()),
        folder: v.path.clone(),
        name: "Retail".into(),
        product: Some("wow".into()),
        accounts: v
            .accounts
            .iter()
            .map(|a| AccountInput {
                id: AccountId(a.folder_name.to_string_lossy().into_owned()),
                folder: a.folder_name.clone(),
                label: a.folder_name.to_string_lossy().into_owned(),
            })
            .collect(),
        main: Some(AccountId(MAIN.into())),
    }
}

fn run(p: &Platform, v: &Version, req: Request) -> linkstone_engine::ExecReport {
    let i = input(v);
    let pl = plan(p, &i, &req, &NotRunning).unwrap();
    assert!(pl.can_apply(), "{:?} {:?}", pl.blockers, pl.questions);
    exec(
        p,
        &i,
        &pl,
        &NotRunning,
        &NullSink,
        &ExecOptions {
            retry_delays: vec![],
        },
    )
    .unwrap()
}

fn status_of(st: &VersionStatus, account: &str) -> Status {
    st.row(&AccountId(account.into())).unwrap().status
}

/// A file taken away by the player: moved out to the fixture's own "Elsewhere" folder.
fn take_away(install: &FakeInstall, path: &std::path::Path) {
    use linkstone_core::platform::{Fs, Native};
    let g = install.guard();
    let to = install.elsewhere().join(format!(
        "{}-{}",
        path.parent()
            .and_then(|p| p.file_name())
            .unwrap()
            .to_string_lossy(),
        path.file_name().unwrap().to_string_lossy()
    ));
    Native::default()
        .move_exclusive(&g.check(path), &g.check(&to))
        .unwrap();
}

/// The old tool's shape: three accounts linked to the main, keybinds copied byte for
/// byte (account 2 and 3), account 4 without a keybinds file, like the main's macros
/// (absent on both sides).
fn old_tool_setup() -> (FakeInstall, linkstone_testkit::Version) {
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    let m = v.add_account(MAIN);
    m.write("bindings-cache.wtf", BINDS);
    take_away(&install, &m.path().join("macros-cache.txt"));
    for name in ["100#2", "100#3"] {
        let a = v.shared_account(name, &m);
        a.write("bindings-cache.wtf", BINDS);
        take_away(&install, &a.path().join("macros-cache.txt"));
    }
    let a = v.shared_account("100#4", &m);
    take_away(&install, &a.path().join("bindings-cache.wtf"));
    take_away(&install, &a.path().join("macros-cache.txt"));
    (install, v)
}

#[test]
fn finding_a_identical_files_are_recorded_and_a_later_main_change_needs_an_update() {
    let p = platform();
    let (install, fake) = old_tool_setup();
    let v = the_version(&p, &install);
    let share = ShareSet {
        hud_layout: false,
        ..ShareSet::default()
    };
    run(&p, &v, Request::new(RequestKind::Link).with_share(share));
    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3", "100#4"] {
        assert_eq!(status_of(&st, a), Status::Linked, "{a}");
    }
    // A second link adds no second confirmation for the same facts.
    let journal_len = |p: &Platform| {
        linkstone_core::platform::Fs::read_file(
            p.fs.as_ref(),
            &v.path.join("Linkstone").join("journal.jsonl"),
        )
        .unwrap()
        .len()
    };
    let before = journal_len(&p);
    let r = run(&p, &v, Request::new(RequestKind::Link).with_share(share));
    assert!(r.done.is_empty(), "{r:?}");
    assert_eq!(journal_len(&p), before, "nothing new to record");

    // The account's own file changing (the game rewrites it at logout) is not an update.
    fake.account("100#2").write(
        "bindings-cache.wtf",
        b"bind W MOVEFORWARD\r\nbind X SIT\r\n",
    );
    let st = evaluate(&p, &v);
    assert_eq!(status_of(&st, "100#2"), Status::Linked);

    // The main's keybinds change: every account that has had them confirmed or copied
    // needs an update, and an Update copies to all of them.
    fake.account(MAIN).write(
        "bindings-cache.wtf",
        b"bind W MOVEFORWARD\r\nbind 1 ACTION1\r\n",
    );
    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3", "100#4"] {
        assert_eq!(status_of(&st, a), Status::NeedsUpdate, "{a}");
    }
    // Macros: absent on both sides, then the main gains them.
    fake.account(MAIN)
        .write("macros-cache.txt", b"MACRO 1 \"Charge\"\r\nEND\r\n");
    let st = evaluate(&p, &v);
    let w = st.watch.as_ref().unwrap();
    assert!(
        w.main_changed
            .contains(&linkstone_scan::watch::Thing::Macros),
        "{:?}",
        w.main_changed
    );
    let r = run(&p, &v, Request::new(RequestKind::Update).with_share(share));
    assert_eq!(r.done.len(), 3, "{r:?}");
    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3", "100#4"] {
        assert_eq!(status_of(&st, a), Status::Linked, "{a}");
    }
}

#[test]
fn finding_b_after_bringing_back_an_update_accounts_need_an_update_again() {
    let p = platform();
    let (install, fake) = old_tool_setup();
    let v = the_version(&p, &install);
    let share = ShareSet {
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    };
    run(&p, &v, Request::new(RequestKind::Link).with_share(share));
    fake.account(MAIN).write(
        "bindings-cache.wtf",
        b"bind W MOVEFORWARD\r\nbind 1 ACTION1\r\n",
    );
    let up = run(&p, &v, Request::new(RequestKind::Update).with_share(share));
    assert_eq!(up.done.len(), 3);
    assert_eq!(status_of(&evaluate(&p, &v), "100#2"), Status::Linked);
    let back = run(&p, &v, Request::new(RequestKind::BringBack { from: up.op }));
    assert_eq!(back.done.len(), 3, "{back:?}");
    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3", "100#4"] {
        assert_eq!(status_of(&st, a), Status::NeedsUpdate, "{a}");
        assert!(
            !st.row(&AccountId(a.into()))
                .unwrap()
                .notes
                .contains(&Note::CopiesKeepChangingBack),
            "{a}: changing back said because of a bring back"
        );
    }
    // An Update brings them back up to date.
    let r = run(&p, &v, Request::new(RequestKind::Update).with_share(share));
    assert_eq!(r.done.len(), 3, "{r:?}");
    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3", "100#4"] {
        assert_eq!(status_of(&st, a), Status::Linked, "{a}");
    }
}
