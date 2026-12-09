//! Detection for chosen settings groups (`docs/COPY-OPTIONS.md`, bug 5 in
//! `docs/IMPROVEMENTS.md`): only a chosen group's own values on the main count as
//! "changed"; the flags the game rewrites each session, settings in groups not chosen and
//! names that must not travel never do; a group switched off stops being watched.

use std::sync::Arc;

use jiff::Timestamp;
use linkstone_core::model::{AccountId, ShareSet, VersionId};
use linkstone_core::platform::Platform;
use linkstone_engine::{
    AccountInput, ExecOptions, NotRunning, NullSink, Request, RequestKind, SettingGroups,
    SettingsGroup, VersionInput, exec, plan,
};
use linkstone_scan::checks::{self, CheckOptions, FixedSession, Session};
use linkstone_scan::detect::{Locations, ScanOptions, Version};
use linkstone_scan::settings::Preferences;
use linkstone_scan::status::{self, Status, StatusInput, VersionStatus};
use linkstone_scan::watch;
use linkstone_testkit::{FakeClock, FakeInstall, FakeProcesses};

const MAIN: &str = "100#1";
const FILE: &str = "config-cache.wtf";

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

fn run(p: &Platform, v: &Version, req: Request) {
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
    .unwrap();
}

fn status_of(st: &VersionStatus, account: &str) -> Status {
    st.row(&AccountId(account.into())).unwrap().status
}

fn no_files() -> ShareSet {
    ShareSet {
        keybinds: false,
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    }
}

fn camera_and_nameplates() -> SettingGroups {
    SettingGroups {
        camera: true,
        nameplates: true,
        ..SettingGroups::default()
    }
}

fn main_settings(zoom: &str, seen: &str, chat: &str) -> Vec<u8> {
    format!(
        "SET cameraDistanceMaxZoomFactor \"{zoom}\"\r\nSET nameplateShowAll \"1\"\r\nSET seenRegionalChatDisabled \"{seen}\"\r\nSET flaggedTutorials \"{seen}\"\r\nSET chatStyle \"{chat}\"\r\n"
    )
    .into_bytes()
}

fn setup() -> (Platform, FakeInstall, linkstone_testkit::Version, Version) {
    let p = platform();
    let install = FakeInstall::new();
    let fake = install.version("_retail_", "wow", "Wow.exe");
    let m = fake.add_account(MAIN);
    m.write(FILE, &main_settings("2.6", "0", "im"));
    fake.add_account("100#2");
    fake.add_account("100#3");
    let v = the_version(&p, &install);
    run(
        &p,
        &v,
        Request::new(RequestKind::Link)
            .with_share(no_files())
            .with_settings(camera_and_nameplates()),
    );
    (p, install, fake, v)
}

#[test]
fn only_a_chosen_settings_change_on_the_main_needs_an_update() {
    let (p, _install, fake, v) = setup();
    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3"] {
        assert_eq!(status_of(&st, a), Status::Linked, "{a}");
    }
    // The game rewrites "seen" flags each session: not a change.
    fake.account(MAIN)
        .write(FILE, &main_settings("2.6", "1", "im"));
    // A setting in a group not chosen: not a change.
    fake.account(MAIN)
        .write(FILE, &main_settings("2.6", "1", "classic"));
    // The game rewrites the file in its own order and endings: not a change.
    fake.account(MAIN).write(
        FILE,
        b"SET chatStyle \"classic\"\nSET NAMEPLATESHOWALL \"1\"\nSET flaggedTutorials \"9\"\nSET cameraDistanceMaxZoomFactor \"2.6\"\n",
    );
    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3"] {
        assert_eq!(status_of(&st, a), Status::Linked, "{a}");
    }
    assert!(st.watch.as_ref().unwrap().settings_changed.is_empty());

    // A chosen setting changes: Needs update, named by group.
    fake.account(MAIN)
        .write(FILE, &main_settings("1.5", "1", "classic"));
    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3"] {
        assert_eq!(status_of(&st, a), Status::NeedsUpdate, "{a}");
    }
    let w = st.watch.as_ref().unwrap();
    assert_eq!(w.settings_changed, vec![SettingsGroup::Camera]);
    assert!(w.main_changed.contains(&watch::Thing::GameSettings));

    // An Update brings them in line again.
    run(
        &p,
        &v,
        Request::new(RequestKind::Update)
            .with_share(no_files())
            .with_settings(camera_and_nameplates()),
    );
    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3"] {
        assert_eq!(status_of(&st, a), Status::Linked, "{a}");
    }
}

#[test]
fn a_group_switched_off_is_no_longer_watched() {
    let (p, _install, fake, v) = setup();
    fake.account(MAIN)
        .write(FILE, &main_settings("1.5", "0", "im"));
    // With the app's switches now: camera off.
    let history = linkstone_scan::history::read(p.fs.as_ref(), &v.path);
    let main = v.account(MAIN).unwrap();
    let w = watch::evaluate_with(
        p.fs.as_ref(),
        &v,
        main,
        &history,
        &[SettingsGroup::Nameplates],
    );
    assert!(w.settings_changed.is_empty(), "{w:?}");
    let w = watch::evaluate_with(p.fs.as_ref(), &v, main, &history, &[SettingsGroup::Camera]);
    assert_eq!(w.settings_changed, vec![SettingsGroup::Camera]);

    // Through status, with the app's switches: Linked.
    let st = evaluate_on(&p, &v, &[SettingsGroup::Nameplates]);
    for a in ["100#2", "100#3"] {
        assert_eq!(status_of(&st, a), Status::Linked, "{a}");
    }
    assert_eq!(
        status_of(&evaluate_on(&p, &v, &[SettingsGroup::Camera]), "100#2"),
        Status::NeedsUpdate
    );

    // Without the app's switches, from the journal: the latest run that wrote chose
    // nameplates only.
    fake.account(MAIN).write(
        FILE,
        b"SET cameraDistanceMaxZoomFactor \"1.5\"\r\nSET nameplateShowAll \"0\"\r\n",
    );
    run(
        &p,
        &v,
        Request::new(RequestKind::Update)
            .with_share(no_files())
            .with_settings(SettingGroups {
                nameplates: true,
                ..SettingGroups::default()
            }),
    );
    fake.account(MAIN).write(
        FILE,
        b"SET cameraDistanceMaxZoomFactor \"0.5\"\r\nSET nameplateShowAll \"0\"\r\n",
    );
    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3"] {
        assert_eq!(status_of(&st, a), Status::Linked, "{a}");
    }
}

fn evaluate_on(p: &Platform, v: &Version, on: &[SettingsGroup]) -> VersionStatus {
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
    status::evaluate_with(
        p,
        v,
        &StatusInput {
            prefs: &prefs,
            checks: &c,
            now: Timestamp::now(),
        },
        Some(on),
    )
}
