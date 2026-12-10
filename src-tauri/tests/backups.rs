//! Full backups through the command handlers, on fake installs built by
//! `linkstone-testkit` in temp folders: the record moved out of the settings file (an
//! over-cap one included), the backup folder (made only on first use, refusals, warnings),
//! `back_up_now` for one version and for all, the ledger and the record, the game opened
//! part-way, the page's states, a damaged or missing record, and a backup and a change
//! never overlapping. Runs in both builds; the overlap with a change needs `changes`.
//!
//! The person's user folder and Documents folder are folders inside the test folder;
//! nothing outside the temp folders is read or written, and every test that backs up
//! checks the game is unchanged.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use linkstone_app::app_prefs::{AppPrefs, BackupRecord};
use linkstone_app::core::{AppCore, CoreConfig};
use linkstone_app::wire::{
    BackupFolderState, BackupFolderWarning, BackupSetState, BackupSettingsChange, BackupsOverview,
    ErrorCode, HowOften, LinkSet, ProgressEvent, UiError,
};
use linkstone_backup::MANIFEST_FILE;
use linkstone_core::model::EncodedPath;
use linkstone_core::platform::{
    CloudProvider, Fs, Native, Platform, PlatformError, ProcessProbe, RunningProcess, VolumeInfo,
    VolumeProbe,
};
use linkstone_scan::checks::{FixedSession, Session, SyncRoot};
use linkstone_testkit::tree::{junction, mkdir};
use linkstone_testkit::{FakeInstall, Snapshot, Version};
use serde_json::{Value, json};

const LOGIN: &str = "123456789";

fn acc(n: u32) -> String {
    format!("{LOGIN}#{n}")
}

/// Reports Retail's `Wow.exe` as running while `running` is set; the process list
/// cannot be read while `unreadable` is set.
struct Game {
    running: AtomicBool,
    unreadable: AtomicBool,
    exe: PathBuf,
}

impl ProcessProbe for Game {
    fn running_processes(&self) -> Result<Vec<RunningProcess>, PlatformError> {
        if self.unreadable.load(Ordering::SeqCst) {
            return Err(PlatformError::new(
                "running_processes",
                None,
                linkstone_core::platform::PlatformErrorKind::Other,
                Some(5),
            ));
        }
        Ok(if self.running.load(Ordering::SeqCst) {
            vec![RunningProcess {
                name: "Wow.exe".into(),
                exe: Some(self.exe.clone()),
                ..RunningProcess::default()
            }]
        } else {
            Vec::new()
        })
    }
}

/// The real volume probe, with folders that report as removable or as a network share.
struct Volumes {
    n: Native,
    removable: Option<PathBuf>,
    network: Option<PathBuf>,
}

impl VolumeProbe for Volumes {
    fn volume(&self, p: &Path) -> Result<VolumeInfo, PlatformError> {
        let mut v = self.n.volume(p)?;
        if self.removable.as_ref().is_some_and(|r| p.starts_with(r)) {
            v.is_removable = true;
        }
        if self.network.as_ref().is_some_and(|r| p.starts_with(r)) {
            v.is_remote = true;
        }
        Ok(v)
    }
    fn free_space(&self, p: &Path) -> Result<u64, PlatformError> {
        self.n.free_space(p)
    }
    fn cloud_sync(&self, p: &Path) -> Option<CloudProvider> {
        self.n.cloud_sync(p)
    }
    fn case_sensitive_dir(&self, p: &Path) -> Result<bool, PlatformError> {
        self.n.case_sensitive_dir(p)
    }
}

struct Fx {
    install: FakeInstall,
    retail: Version,
    app_tmp: tempfile::TempDir,
    game: Arc<Game>,
    before: Snapshot,
}

impl Fx {
    /// Retail (WoW1 with characters, WoW2) and, with `classic`, Classic too.
    fn new(classic: bool) -> Fx {
        Self::with(classic, true)
    }

    /// As [`Fx::new`]; with `classic_live` false, Classic is an old install (Battle.net's
    /// build file lists it as not active).
    fn with(classic: bool, classic_live: bool) -> Fx {
        let install = FakeInstall::new();
        let mut build = String::from(
            "Branch!STRING:0|Active!DEC:1|Build Key!HEX:16|CDN Key!HEX:16|Version!STRING:0|Product!STRING:0\neu|1|0123|4567|12.1.7.71319|wow\n",
        );
        if classic {
            build.push_str(if classic_live {
                "eu|1|0123|4567|5.5.1.1|wow_classic\n"
            } else {
                "eu|0|0123|4567|5.5.1.1|wow_classic\n"
            });
        }
        std::fs::write(install.root().join(".build.info"), build).unwrap();
        let retail = install.version("_retail_", "wow", "Wow.exe");
        let one = retail.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        retail
            .add_account(acc(2))
            .add_character("Kazzak", "Embervale");
        if classic {
            let c = install.version("_classic_", "wow_classic", "WowClassic.exe");
            c.add_account(acc(1))
                .add_character("Mirage Raceway", "Oakhand");
        }
        mkdir(install.guard(), &install.test_dir().join("Home"));
        mkdir(
            install.guard(),
            &install.test_dir().join("Home").join("Documents"),
        );
        let game = Arc::new(Game {
            running: AtomicBool::new(false),
            unreadable: AtomicBool::new(false),
            exe: retail.path().join("Wow.exe"),
        });
        let before = Snapshot::take(install.root());
        Fx {
            install,
            retail,
            app_tmp: tempfile::tempdir().unwrap(),
            game,
            before,
        }
    }

    fn home(&self) -> PathBuf {
        self.install.test_dir().join("Home")
    }

    /// The person's Documents folder, as the system names it.
    fn documents(&self) -> PathBuf {
        self.home().join("Documents")
    }

    /// The default backup folder: in Documents.
    fn default_folder(&self) -> PathBuf {
        self.documents().join("Linkstone backups")
    }

    /// Where the default backup folder goes when Documents cannot be used.
    fn fallback_folder(&self) -> PathBuf {
        self.home().join("Linkstone backups")
    }

    fn app_dir(&self) -> PathBuf {
        self.app_tmp.path().join("io.example.linkstone")
    }

    fn config(&self) -> CoreConfig {
        let mut platform = Platform::native(self.game.clone());
        platform.processes = self.game.clone();
        CoreConfig {
            app_dir: self.app_dir(),
            product_dbs: Vec::new(),
            platform,
            session: Arc::new(FixedSession(Session::normal())),
            sync_roots: Vec::new(),
            user_profile: Some(self.home()),
            documents: Some(self.documents()),
            app_version: "0.1.0-test".into(),
            webview_version: None,
            run_from_zip: false,
            game_wait: Duration::from_millis(5),
        }
    }

    /// A start of the app that knows the install (recovery run, as the interface does).
    fn start_with(&self, f: impl FnOnce(&mut CoreConfig)) -> AppCore {
        let mut c = self.config();
        f(&mut c);
        let core = AppCore::new(c);
        let _ = core.add_picked_folder(self.install.root());
        let _ = core.recover_pending();
        core
    }

    fn start(&self) -> AppCore {
        self.start_with(|_| {})
    }

    fn retail_id(&self, core: &AppCore) -> String {
        core.scan(false)
            .versions
            .iter()
            .find(|v| v.code == linkstone_scan::VersionCode::Wow)
            .expect("Retail")
            .id
            .0
            .clone()
    }

    /// Nothing under the fake game folder changed, Linkstone's own journal and lock aside.
    fn assert_game_untouched(&self) {
        let mut after = Snapshot::take(self.install.root());
        let mut before = self.before.clone();
        for s in [&mut after, &mut before] {
            s.entries
                .retain(|p, _| !p.components().any(|c| c.as_os_str() == "Linkstone"));
        }
        let diff = before.diff(&after);
        assert!(diff.is_empty(), "the game folder changed: {diff:#?}");
    }

    fn read_json(&self, name: &str) -> Value {
        serde_json::from_slice(&std::fs::read(self.app_dir().join(name)).unwrap()).unwrap()
    }
}

/// As the interface receives it, every key camelCase.
fn to_json<T: serde::Serialize>(v: &T) -> Value {
    let j = serde_json::to_value(v).unwrap();
    fn camel(v: &Value) {
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    assert!(!k.contains('_'), "snake_case key {k}");
                    camel(x);
                }
            }
            Value::Array(a) => a.iter().for_each(camel),
            _ => {}
        }
    }
    camel(&j);
    j
}

fn assert_code(e: &UiError, code: ErrorCode, detail: Option<&str>) {
    assert_eq!(e.code, code, "{e:?}");
    if let Some(d) = detail {
        assert_eq!(e.detail.as_deref(), Some(d), "{e:?}");
    }
}

fn no_progress() -> impl Fn(ProgressEvent) + Send + Sync {
    |_| {}
}

/// The version line of a backup in the overview, wherever its set is.
fn line_of(o: &BackupsOverview, id: &str) -> linkstone_app::wire::BackupSetVersion {
    o.sets
        .iter()
        .chain(o.elsewhere.iter())
        .flat_map(|s| s.versions.iter())
        .find(|v| v.backup_id == id)
        .unwrap_or_else(|| panic!("{id} not in the overview"))
        .clone()
}

// ---------------------------------------------------------------------------------------
// The record moves out of app-settings.json

fn old_record(n: usize, version_id: &str, complete: bool) -> BackupRecord {
    let folder = PathBuf::from(if cfg!(windows) {
        r"D:\WoW backups"
    } else {
        "/Volumes/Backup/WoW backups"
    })
    .join(format!(
        "Linkstone backup - Retail - 2026-01-01 10.00.{n:05}"
    ));
    BackupRecord {
        id: format!("backup-old-{n:05}"),
        version_id: version_id.to_string(),
        folder: EncodedPath::from(folder.as_path()),
        when: format!("2026-01-01T10:{:02}:{:02}Z", (n / 60) % 60, n % 60),
        files: 10,
        files_total: if complete { 10 } else { 20 },
        bytes: 1000 + n as u64,
        complete,
    }
}

/// Settings with every value away from its default, and `n` old records.
fn old_settings_file(fx: &Fx, n: usize) -> AppPrefs {
    let app = AppPrefs {
        link: LinkSet {
            camera: true,
            macros: false,
            ..LinkSet::default()
        },
        include_old_accounts: true,
        backups: (0..n)
            .map(|i| old_record(i, "retail-id", i % 3 != 0))
            .collect(),
        ..AppPrefs::default()
    };
    std::fs::create_dir_all(fx.app_dir()).unwrap();
    std::fs::write(
        fx.app_dir().join("app-settings.json"),
        serde_json::to_vec_pretty(&app).unwrap(),
    )
    .unwrap();
    app
}

fn assert_settings_kept(core: &AppCore) {
    let s = core.get_settings();
    assert!(s.link.camera && !s.link.macros, "{s:?}");
    assert!(s.include_old_accounts, "{s:?}");
}

#[test]
fn old_records_move_out_of_the_settings_file_once() {
    let fx = Fx::new(false);
    let old = old_settings_file(&fx, 4);
    let core = fx.start();
    assert_settings_kept(&core);
    let rec = fx.read_json("backups.json");
    let records = rec["records"].as_array().unwrap();
    assert_eq!(records.len(), 4);
    for (r, o) in records.iter().zip(&old.backups) {
        assert_eq!(r["id"], json!(o.id));
        assert_eq!(r["migrated"], json!(true));
        assert_eq!(r["hasLedger"], json!(false), "a moved record has no ledger");
        assert_eq!(r["reason"], json!("byHand"));
    }
    // The first complete one of the version is marked first; no other.
    let firsts: Vec<&Value> = records
        .iter()
        .filter(|r| r["first"] == json!(true))
        .collect();
    assert_eq!(firsts.len(), 1);
    assert_eq!(firsts[0]["id"], json!(old.backups[1].id));
    let settings = fx.read_json("app-settings.json");
    assert!(settings.get("backups").is_none(), "{settings}");
    assert!(settings.get("backupSettings").is_some());
    // A second start adds nothing and keeps everything.
    drop(core);
    let core = fx.start();
    assert_settings_kept(&core);
    assert_eq!(
        fx.read_json("backups.json")["records"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    let o = core.backups_overview();
    assert_eq!(o.elsewhere.len(), 4, "they were made in another folder");
    assert!(o.sets.is_empty());
    assert_eq!(
        line_of(&o, &old.backups[0].id).state,
        BackupSetState::Missing
    );
    assert_eq!(to_json(&o)["record"], json!("ok"));
}

/// Years of records made the old settings file pass its 1 MiB cap, which used to mean
/// "defaults": the settings and the record would both have been lost. Now both survive.
#[test]
fn a_settings_file_over_its_cap_because_of_old_records_is_migrated_not_lost() {
    let fx = Fx::new(false);
    old_settings_file(&fx, 4000);
    let size = std::fs::metadata(fx.app_dir().join("app-settings.json"))
        .unwrap()
        .len();
    assert!(size > 2_000_000, "the file is only {size} bytes");
    let core = fx.start();
    assert_settings_kept(&core);
    assert_eq!(
        fx.read_json("backups.json")["records"]
            .as_array()
            .unwrap()
            .len(),
        4000
    );
    let small = std::fs::metadata(fx.app_dir().join("app-settings.json"))
        .unwrap()
        .len();
    assert!(
        small < 64 * 1024,
        "app-settings.json is still {small} bytes"
    );
    drop(core);
    // Started again: the small file is read normally, nothing is lost or doubled.
    let core = fx.start();
    assert_settings_kept(&core);
    let o = core.backups_overview();
    assert_eq!(o.elsewhere.len(), 4000);
    assert!(core.copy_report().contains("Backups recorded: 4000"));
}

// ---------------------------------------------------------------------------------------
// The backup folder

#[test]
fn the_default_folder_is_made_only_when_the_first_backup_needs_it() {
    let fx = Fx::new(false);
    let core = fx.start();
    let o = to_json(&core.backups_overview());
    assert_eq!(o["folder"]["state"], json!("ok"), "{o}");
    assert_eq!(o["folder"]["isDefault"], json!(true));
    assert_eq!(o["folder"]["willBeMade"], json!(true));
    assert_eq!(
        o["folder"]["path"],
        json!(fx.default_folder().to_string_lossy())
    );
    assert_eq!(o["record"], json!("ok"));
    assert_eq!(o["background"], json!({"on": false, "registered": false}));
    assert!(o.get("nextDue").is_none() && o.get("overdue").is_none() && o.get("running").is_none());
    assert_eq!(
        o["settings"],
        json!({"beforeChange": true, "scheduled": false, "howOften": "weekly", "keep": 5, "background": false})
    );
    assert!(!fx.default_folder().exists(), "looking made the folder");
    // The game running: nothing to back up, so the folder is still not made.
    fx.game.running.store(true, Ordering::SeqCst);
    let id = fx.retail_id(&core);
    let r = core
        .back_up_now(Some(vec![id.clone()]), &no_progress())
        .unwrap();
    assert_code(
        r.versions[0].error.as_ref().unwrap(),
        ErrorCode::GameRunning,
        None,
    );
    assert!(!fx.default_folder().exists());
    fx.game.running.store(false, Ordering::SeqCst);
    let r = core.back_up_now(Some(vec![id]), &no_progress()).unwrap();
    assert!(r.versions[0].error.is_none(), "{r:?}");
    assert!(fx.default_folder().is_dir());
    let o = to_json(&core.backups_overview());
    assert!(o["folder"].get("willBeMade").is_none(), "{o}");
    assert!(o["folder"]["bytesUsed"].as_u64().unwrap() > 0);
    fx.assert_game_untouched();
}

#[test]
fn folder_refusals() {
    let fx = Fx::new(false);
    let core = fx.start();
    let before = core.backups_overview().folder;
    // The game and anything in it, by any of its folders.
    for inside in [
        fx.install.root().to_path_buf(),
        fx.retail.path().to_path_buf(),
        fx.retail.path().join("WTF"),
    ] {
        let e = core.change_backup_folder(Some(inside.clone())).unwrap_err();
        assert_code(&e, ErrorCode::DestinationInsideGame, None);
    }
    // Linkstone's own data folder, and a folder inside it.
    let own = fx.app_dir().join("inside");
    std::fs::create_dir_all(&own).unwrap();
    for p in [fx.app_dir(), own] {
        let e = core.change_backup_folder(Some(p)).unwrap_err();
        assert_code(&e, ErrorCode::DestinationNotUsable, Some("insideAppData"));
    }
    // A folder that is a link (a junction on Windows, a symlink elsewhere).
    let real = fx.install.test_dir().join("Real");
    mkdir(fx.install.guard(), &real);
    let link = fx.install.test_dir().join("Link");
    junction(fx.install.guard(), &link, &real);
    let e = core.change_backup_folder(Some(link)).unwrap_err();
    assert_code(&e, ErrorCode::DestinationNotUsable, Some("isLink"));
    // A file, a missing folder, a relative path.
    let file = fx.install.test_dir().join("a file");
    linkstone_testkit::tree::write(fx.install.guard(), &file, b"x");
    let e = core.change_backup_folder(Some(file)).unwrap_err();
    assert_code(&e, ErrorCode::DestinationNotUsable, Some("notAPlainFolder"));
    let e = core
        .change_backup_folder(Some(fx.install.test_dir().join("Gone")))
        .unwrap_err();
    assert_code(&e, ErrorCode::DestinationNotUsable, Some("missing"));
    let e = core
        .change_backup_folder(Some(PathBuf::from("Backups")))
        .unwrap_err();
    assert_code(&e, ErrorCode::DestinationNotUsable, Some("notAPlainFolder"));
    // Nothing changed; a cancelled picker changes nothing either. (Free space moves
    // with every other test writing to the same drive, so it is left out.)
    let same = |a: &linkstone_app::wire::BackupFolderView| (a.path.clone(), a.state, a.is_default);
    assert_eq!(same(&core.backups_overview().folder), same(&before));
    let c = core.change_backup_folder(None).unwrap();
    assert!(!c.changed);
    assert_eq!(same(&c.folder), same(&before));
    // A good folder is taken.
    let c = core.change_backup_folder(Some(real.clone())).unwrap();
    assert!(c.changed);
    assert_eq!(c.folder.state, BackupFolderState::Ok);
    assert!(!c.folder.is_default);
    assert_eq!(
        core.backups_overview().settings.folder.as_deref(),
        Some(&*real.to_string_lossy())
    );
    fx.assert_game_untouched();
}

/// A chosen folder that later goes (an unplugged drive): the page says `missing` and a
/// backup is refused; nothing is made in its place.
#[test]
fn a_chosen_folder_that_goes_missing() {
    let fx = Fx::new(false);
    let core = fx.start();
    let chosen = fx.install.test_dir().join("Drive");
    mkdir(fx.install.guard(), &chosen);
    core.change_backup_folder(Some(chosen.clone())).unwrap();
    let away = fx.install.test_dir().join("Drive gone");
    Native::default().move_exclusive(&chosen, &away).unwrap();
    let o = core.backups_overview();
    assert_eq!(o.folder.state, BackupFolderState::Missing);
    let e = core.back_up_now(None, &no_progress()).unwrap_err();
    assert_code(&e, ErrorCode::DestinationNotUsable, Some("missing"));
    assert!(!chosen.exists(), "a missing folder was made again");
}

#[test]
fn folder_warnings() {
    let fx = Fx::new(false);
    let cloud = fx.install.test_dir().join("OneDrive");
    let removable = fx.install.test_dir().join("Stick");
    let network = fx.install.test_dir().join("Share");
    for p in [&cloud, &removable, &network] {
        mkdir(fx.install.guard(), p);
    }
    let core = fx.start_with(|c| {
        c.sync_roots = vec![SyncRoot {
            provider: CloudProvider::OneDrive,
            path: cloud.clone(),
        }];
        c.platform.volumes = Arc::new(Volumes {
            n: Native::default(),
            removable: Some(removable.clone()),
            network: Some(network.clone()),
        });
    });
    let has = |w: &[BackupFolderWarning], x: &BackupFolderWarning| w.contains(x);
    let c = core.change_backup_folder(Some(cloud.clone())).unwrap();
    assert!(
        has(
            &c.folder.warnings,
            &BackupFolderWarning::CloudSynced {
                service: Some("OneDrive".into())
            }
        ),
        "{:?}",
        c.folder.warnings
    );
    let c = core.change_backup_folder(Some(removable.clone())).unwrap();
    assert!(has(&c.folder.warnings, &BackupFolderWarning::Removable));
    let c = core.change_backup_folder(Some(network.clone())).unwrap();
    assert!(has(&c.folder.warnings, &BackupFolderWarning::Network));
    // Every test folder is on the same drive as the fake game.
    assert!(has(
        &c.folder.warnings,
        &BackupFolderWarning::SameDriveAsGame
    ));
    // Warnings never refuse: each was taken, and a backup runs there.
    assert_eq!(c.folder.state, BackupFolderState::Ok);
    let r = core.back_up_now(None, &no_progress()).unwrap();
    assert!(r.versions.iter().all(|v| v.error.is_none()), "{r:?}");
    let j = to_json(&c.folder);
    assert!(
        j["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["kind"] == "network")
    );
    fx.assert_game_untouched();
}

// ---------------------------------------------------------------------------------------
// Back up now

#[test]
fn back_up_now_one_version_then_all_with_one_set_id_ledgers_and_records() {
    let fx = Fx::new(true);
    let core = fx.start();
    assert_eq!(core.app_info().look_only, !linkstone_app::CHANGES);
    let retail = fx.retail_id(&core);
    assert_eq!(core.scan(false).versions.len(), 2);

    // One version.
    let r = core
        .back_up_now(Some(vec![retail.clone()]), &no_progress())
        .unwrap();
    assert_eq!(r.versions.len(), 1);
    let one = r.versions[0].result.clone().unwrap();
    let one_id = one.backup_id.clone().unwrap();
    assert!(one.unfinished.is_none() && one.cancelled.is_none() && one.game_started.is_none());
    let path = PathBuf::from(one.path.as_deref().unwrap());
    assert!(path.starts_with(fx.default_folder()) && path.is_dir());

    // All: every version on the rail, one set id, progress naming each version.
    let seen = Mutex::new(Vec::<String>::new());
    let on = |e: ProgressEvent| {
        if let ProgressEvent::BackupProgress { version_id, .. } = e {
            let v = version_id.expect("progress names the version");
            let mut s = seen.lock().unwrap();
            if s.last() != Some(&v) {
                s.push(v);
            }
        }
    };
    let all = core.back_up_now(None, &on).unwrap();
    assert_eq!(all.versions.len(), 2, "{all:?}");
    assert_eq!(seen.lock().unwrap().len(), 2);
    assert_ne!(all.set_id, r.set_id);
    let ids: Vec<String> = all
        .versions
        .iter()
        .map(|v| v.result.as_ref().unwrap().backup_id.clone().unwrap())
        .collect();

    // The record: complete, with every field, the same set id; first only once per version.
    let rec = fx.read_json("backups.json");
    let records = rec["records"].as_array().unwrap();
    assert_eq!(records.len(), 3);
    for r in records {
        assert_eq!(r["complete"], json!(true));
        assert_eq!(r["hasLedger"], json!(true));
        assert_eq!(r["reason"], json!("byHand"));
        for k in [
            "root",
            "rootIdentity",
            "folderName",
            "folderIdentity",
            "manifestSha256",
            "setId",
            "label",
        ] {
            assert!(!r[k].is_null(), "{k} missing in {r}");
        }
        // Each has its ledger, describing its own folder.
        let id = r["id"].as_str().unwrap();
        let ledger = linkstone_app::backups::read_ledger(&Native::default(), &fx.app_dir(), id)
            .expect("the ledger");
        assert_eq!(ledger.backup_id, id);
        assert_eq!(
            serde_json::to_value(ledger.ledger.folder_identity).unwrap(),
            r["folderIdentity"]
        );
        assert!(ledger.ledger.files.len() > 2);
        // The manifest's fingerprint is the one recorded, and it carries the id.
        let folder: EncodedPath = serde_json::from_value(r["folder"].clone()).unwrap();
        let manifest = folder.to_path_buf().join(MANIFEST_FILE);
        assert_eq!(
            json!(Native::default().hash_file(&manifest).unwrap().sha256),
            r["manifestSha256"]
        );
        let m: linkstone_backup::Manifest =
            serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
        assert_eq!(m.backup_id.as_deref(), Some(id));
        assert_eq!(m.format_version, 2);
    }
    let set_ids: Vec<&Value> = records[1..].iter().map(|r| &r["setId"]).collect();
    assert_eq!(set_ids[0], set_ids[1]);
    assert_eq!(set_ids[0], &json!(all.set_id));
    assert_eq!(records[0]["first"], json!(true));
    assert_eq!(records[1]["first"], json!(false), "Retail's second backup");
    assert_eq!(records[2]["first"], json!(true), "Classic's first");

    // The page: two sets in the folder, the newest last made; each version ok.
    let o = core.backups_overview();
    assert_eq!(o.sets.len(), 2);
    assert!(o.elsewhere.is_empty());
    assert_eq!(o.last_set.as_ref().unwrap().set_id, all.set_id);
    for id in ids.iter().chain([&one_id]) {
        assert_eq!(line_of(&o, id).state, BackupSetState::Ok);
    }
    // History: reason and first on backup entries.
    let h = to_json(&core.history(Some(&retail)).unwrap());
    let entries = h["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["reason"], json!("byHand"));
    assert!(entries[0].get("first").is_none(), "{h}");
    assert_eq!(entries[1]["first"], json!(true));
    // "Show in File Explorer" for one backup resolves by its id.
    assert_eq!(core.restore_point_folder(&one_id).unwrap(), path);
    assert_eq!(core.backup_root_folder().unwrap(), fx.default_folder());
    fx.assert_game_untouched();
}

/// DECISIONS 2026-12-09, late: "Back up now" with no list leaves hidden versions out and
/// takes an old install that is shown; a list given is honoured as it is.
#[test]
fn back_up_now_leaves_hidden_versions_out_and_takes_a_shown_old_install() {
    let fx = Fx::with(true, false);
    let core = fx.start();
    let scan = core.scan(false);
    assert_eq!(scan.versions.len(), 2);
    let old = scan.versions[1].clone();
    assert!(old.old_install && !old.hidden, "{old:?}");
    let old = old.id.0;
    let retail = fx.retail_id(&core);
    let backed_up = |r: &linkstone_app::wire::BackUpNowResult| -> Vec<String> {
        r.versions
            .iter()
            .filter(|v| v.result.is_some())
            .map(|v| v.version_id.clone())
            .collect()
    };

    // The old install is shown, so it is backed up with the rest.
    let all = core.back_up_now(None, &no_progress()).unwrap();
    assert_eq!(backed_up(&all), [retail.clone(), old.clone()], "{all:?}");

    // Hidden: left out of "Back up now" with no list.
    core.set_version_hidden(&old, true).unwrap();
    let shown = core.back_up_now(None, &no_progress()).unwrap();
    assert_eq!(shown.versions.len(), 1, "{shown:?}");
    assert_eq!(
        backed_up(&shown),
        std::slice::from_ref(&retail),
        "{shown:?}"
    );

    // A list given is honoured as it is, hidden or not.
    let named = core
        .back_up_now(Some(vec![old.clone()]), &no_progress())
        .unwrap();
    assert_eq!(backed_up(&named), std::slice::from_ref(&old), "{named:?}");

    // Retail hidden instead: only the old install.
    core.set_version_hidden(&old, false).unwrap();
    core.set_version_hidden(&retail, true).unwrap();
    let rest = core.back_up_now(None, &no_progress()).unwrap();
    assert_eq!(backed_up(&rest), [old], "{rest:?}");
    fx.assert_game_untouched();
}

/// "Back up now" with no list leaves an old install removed from the list out, as it
/// leaves out a hidden one; a list given is honoured as it is; put back, it is in again.
#[test]
fn back_up_now_leaves_a_removed_old_install_out() {
    let fx = Fx::with(true, false);
    let core = fx.start();
    let old = core.scan(false).versions[1].id.0.clone();
    let retail = fx.retail_id(&core);
    let backed_up = |r: &linkstone_app::wire::BackUpNowResult| -> Vec<String> {
        r.versions
            .iter()
            .filter(|v| v.result.is_some())
            .map(|v| v.version_id.clone())
            .collect()
    };
    core.set_version_removed(&old, true).unwrap();
    let shown = core.back_up_now(None, &no_progress()).unwrap();
    assert_eq!(shown.versions.len(), 1, "{shown:?}");
    assert_eq!(
        backed_up(&shown),
        std::slice::from_ref(&retail),
        "{shown:?}"
    );
    let named = core
        .back_up_now(Some(vec![old.clone()]), &no_progress())
        .unwrap();
    assert_eq!(backed_up(&named), std::slice::from_ref(&old), "{named:?}");
    core.set_version_removed(&old, false).unwrap();
    let all = core.back_up_now(None, &no_progress()).unwrap();
    assert_eq!(backed_up(&all), [retail, old], "{all:?}");
    fx.assert_game_untouched();
}

/// "Back up everything now" (a folder picked each time) is recorded the same way, with
/// its ledger, and listed apart from the backup folder's sets.
#[test]
fn backup_everything_is_recorded_with_its_ledger() {
    let fx = Fx::new(false);
    let core = fx.start();
    let id = fx.retail_id(&core);
    let picked = fx.install.test_dir().join("Picked");
    mkdir(fx.install.guard(), &picked);
    let r = core
        .backup_everything(&id, Some(picked.clone()), &no_progress())
        .unwrap();
    let bid = r.backup_id.clone().unwrap();
    assert!(linkstone_app::backups::read_ledger(&Native::default(), &fx.app_dir(), &bid).is_some());
    let o = core.backups_overview();
    assert!(o.sets.is_empty());
    assert_eq!(o.elsewhere.len(), 1);
    assert_eq!(line_of(&o, &bid).state, BackupSetState::Ok);
    assert_eq!(line_of(&o, &bid).first, Some(true));
    fx.assert_game_untouched();
}

#[test]
fn the_game_opened_part_way_stops_the_backup_and_says_so() {
    let fx = Fx::new(false);
    let core = fx.start_with(|c| c.game_wait = Duration::ZERO);
    let id = fx.retail_id(&core);
    let game = fx.game.clone();
    let files = AtomicUsize::new(0);
    let on = |e: ProgressEvent| {
        if let ProgressEvent::BackupProgress { .. } = e
            && files.fetch_add(1, Ordering::SeqCst) == 0
        {
            game.running.store(true, Ordering::SeqCst);
        }
    };
    let r = core.back_up_now(Some(vec![id.clone()]), &on).unwrap();
    let res = r.versions[0].result.clone().unwrap();
    assert_eq!(res.unfinished, Some(true), "{res:?}");
    assert_eq!(res.game_started, Some(true));
    assert_eq!(res.cancelled, None, "not a person's cancel");
    assert_eq!(
        files.load(Ordering::SeqCst),
        1,
        "it stopped at the next file"
    );
    let o = core.backups_overview();
    let line = line_of(&o, res.backup_id.as_deref().unwrap());
    assert!(
        matches!(line.state, BackupSetState::Unfinished { have: 1, .. }),
        "{line:?}"
    );
    assert_eq!(line.game_started, Some(true));
    // "Back up everything now" stops the same way.
    game.running.store(false, Ordering::SeqCst);
    files.store(0, Ordering::SeqCst);
    let picked = fx.install.test_dir().join("Picked");
    mkdir(fx.install.guard(), &picked);
    let r = core.backup_everything(&id, Some(picked), &on).unwrap();
    assert_eq!(r.game_started, Some(true));
    assert_eq!(r.cancelled, None);
    fx.game.running.store(false, Ordering::SeqCst);
    fx.assert_game_untouched();
}

#[test]
fn overview_states_ok_missing_unfinished_damaged() {
    let fx = Fx::new(false);
    let core = fx.start();
    let id = fx.retail_id(&core);
    let made = |core: &AppCore| {
        let r = core
            .back_up_now(Some(vec![id.clone()]), &no_progress())
            .unwrap();
        r.versions[0].result.clone().unwrap()
    };
    let ok = made(&core);
    let missing = made(&core);
    let damaged = made(&core);
    // Unfinished: the person cancels after the first file.
    let on = |_: ProgressEvent| core.cancel_backup();
    let r = core.back_up_now(Some(vec![id.clone()]), &on).unwrap();
    let unfinished = r.versions[0].result.clone().unwrap();
    assert_eq!(unfinished.cancelled, Some(true));
    // Missing: its folder moved away. Damaged: its manifest changed.
    let mp = PathBuf::from(missing.path.as_deref().unwrap());
    Native::default()
        .move_exclusive(&mp, &fx.install.test_dir().join("moved away"))
        .unwrap();
    let dp = PathBuf::from(damaged.path.as_deref().unwrap()).join(MANIFEST_FILE);
    let mut bytes = std::fs::read(&dp).unwrap();
    bytes.extend_from_slice(b" ");
    std::fs::write(&dp, bytes).unwrap();
    let o = core.backups_overview();
    let state =
        |r: &linkstone_app::wire::BackupResult| line_of(&o, r.backup_id.as_deref().unwrap()).state;
    assert_eq!(state(&ok), BackupSetState::Ok);
    assert_eq!(state(&missing), BackupSetState::Missing);
    assert_eq!(state(&damaged), BackupSetState::Damaged);
    assert!(matches!(
        state(&unfinished),
        BackupSetState::Unfinished { .. }
    ));
    let j = to_json(&o);
    let kinds: Vec<&str> = j["sets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["versions"][0]["state"]["kind"].as_str().unwrap())
        .collect();
    // Newest first.
    assert_eq!(kinds, ["unfinished", "damaged", "missing", "ok"]);
    fx.assert_game_untouched();
}

#[test]
fn settings_are_stored_apart_and_never_touched_by_set_settings() {
    let fx = Fx::new(false);
    let core = fx.start();
    let o = core
        .set_backup_settings(BackupSettingsChange {
            before_change: false,
            scheduled: true,
            how_often: HowOften::TwiceWeekly,
            keep: 10,
        })
        .unwrap();
    assert!(!o.settings.before_change && o.settings.scheduled);
    assert_eq!(o.settings.how_often, HowOften::TwiceWeekly);
    assert_eq!(o.settings.keep, 10);
    // A stale write of the general settings leaves them alone.
    let s = core.get_settings();
    core.set_settings(s);
    let after = core.backups_overview().settings;
    assert_eq!(after, o.settings);
    // Lowering the number kept removes nothing (nothing is ever removed yet).
    let e = core
        .set_backup_settings(BackupSettingsChange {
            before_change: true,
            scheduled: false,
            how_often: HowOften::Daily,
            keep: 4,
        })
        .unwrap_err();
    assert_code(&e, ErrorCode::Unknown, None);
    // Stored: a new start reads them back.
    drop(core);
    let core = fx.start();
    assert_eq!(core.backups_overview().settings, o.settings);
}

// ---------------------------------------------------------------------------------------
// A record that is damaged, too large or missing

#[test]
fn a_damaged_record_is_kept_aside_and_never_loses_settings() {
    let fx = Fx::new(false);
    old_settings_file(&fx, 0);
    std::fs::write(fx.app_dir().join("backups.json"), b"{ not json").unwrap();
    let core = fx.start();
    assert_settings_kept(&core);
    let o = core.backups_overview();
    assert_eq!(to_json(&o)["record"], json!("damaged"));
    assert!(o.sets.is_empty() && o.elsewhere.is_empty());
    let aside: Vec<_> = std::fs::read_dir(fx.app_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("backups.json.") && n.ends_with(".damaged"))
        .collect();
    assert_eq!(aside.len(), 1, "kept beside itself");
    assert_eq!(
        std::fs::read(fx.app_dir().join(&aside[0])).unwrap(),
        b"{ not json"
    );
    // New backups are recorded; the page keeps saying earlier ones are not listed.
    core.back_up_now(None, &no_progress()).unwrap();
    drop(core);
    let core = fx.start();
    let o = core.backups_overview();
    assert_eq!(to_json(&o)["record"], json!("damaged"));
    assert_eq!(o.sets.len(), 1);
    assert_settings_kept(&core);
}

#[test]
fn a_record_too_large_is_kept_aside() {
    let fx = Fx::new(false);
    old_settings_file(&fx, 0);
    let big = vec![b' '; 33 * 1024 * 1024];
    std::fs::write(fx.app_dir().join("backups.json"), &big).unwrap();
    let core = fx.start();
    assert_settings_kept(&core);
    assert_eq!(
        to_json(&core.backups_overview())["record"],
        json!("tooLarge")
    );
    assert!(!fx.app_dir().join("backups.json").exists());
    // R6-7: kept beside itself, byte for byte.
    let aside = set_aside_files(&fx, "backups.json");
    assert_eq!(aside.len(), 1, "{aside:?}");
    assert!(
        std::fs::read(fx.app_dir().join(&aside[0])).unwrap() == big,
        "the kept copy is not the same bytes"
    );
}

/// The files kept aside beside `name` (`<name>.<stamp>.damaged`).
fn set_aside_files(fx: &Fx, name: &str) -> Vec<String> {
    std::fs::read_dir(fx.app_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(&format!("{name}.")) && n.ends_with(".damaged"))
        .collect()
}

#[test]
fn a_missing_record_is_said_and_makes_nothing_look_kept() {
    let fx = Fx::new(false);
    let core = fx.start();
    core.back_up_now(None, &no_progress()).unwrap();
    drop(core);
    Native::default()
        .move_exclusive(
            &fx.app_dir().join("backups.json"),
            &fx.app_dir().join("moved.json"),
        )
        .unwrap();
    let core = fx.start();
    let o = core.backups_overview();
    assert_eq!(to_json(&o)["record"], json!("missing"));
    assert!(o.sets.is_empty() && o.elsewhere.is_empty() && o.last_set.is_none());
    // The backup itself is untouched on disk.
    assert_eq!(std::fs::read_dir(fx.default_folder()).unwrap().count(), 1);
}

/// N3-8: a record file that is a link is never read or written through: the page says
/// it cannot be read, a backup still runs, and the file the link points at is unchanged.
/// Skipped where this PC does not allow a file link (Windows without the privilege).
#[test]
fn a_record_that_is_a_link_is_never_read_or_written() {
    let fx = Fx::new(false);
    std::fs::create_dir_all(fx.app_dir()).unwrap();
    let elsewhere = fx.app_tmp.path().join("elsewhere.json");
    std::fs::write(&elsewhere, b"{\"schema\":1,\"records\":[]}").unwrap();
    let link = fx.app_dir().join("backups.json");
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(&elsewhere, &link).is_ok();
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(&elsewhere, &link).is_ok();
    if !made {
        println!("file links are not allowed here; case not tested");
        return;
    }
    let core = fx.start();
    assert_eq!(
        to_json(&core.backups_overview())["record"],
        json!("unreadable")
    );
    let r = core.back_up_now(None, &no_progress()).unwrap();
    assert!(r.versions[0].error.is_none(), "{r:?}");
    assert_eq!(
        std::fs::read(&elsewhere).unwrap(),
        b"{\"schema\":1,\"records\":[]}"
    );
    // Listed for this session only.
    assert_eq!(core.backups_overview().sets.len(), 1);
}

// ---------------------------------------------------------------------------------------
// One at a time

/// While a backup runs, a second backup of either kind is `busy`.
#[test]
fn a_second_backup_while_one_runs_is_busy() {
    let fx = Fx::new(false);
    let core = fx.start();
    let id = fx.retail_id(&core);
    let picked = fx.install.test_dir().join("Picked");
    mkdir(fx.install.guard(), &picked);
    let errors = Mutex::new(Vec::new());
    let on = |_: ProgressEvent| {
        let mut e = errors.lock().unwrap();
        if e.is_empty() {
            e.push(core.back_up_now(None, &no_progress()).unwrap_err());
            e.push(
                core.backup_everything(&id, Some(picked.clone()), &no_progress())
                    .unwrap_err(),
            );
        }
    };
    let r = core.back_up_now(None, &on).unwrap();
    assert!(r.versions[0].error.is_none());
    let e = errors.lock().unwrap();
    assert_eq!(e.len(), 2);
    for x in e.iter() {
        assert_code(x, ErrorCode::Busy, None);
    }
    assert_eq!(std::fs::read_dir(&picked).unwrap().count(), 0);
}

/// A backup and a change never run at once: a change or an undo started while a backup
/// runs is refused `busy` and changes nothing; a backup started while a change runs is
/// refused `busy`.
#[cfg(feature = "changes")]
#[test]
fn a_backup_and_a_change_never_overlap() {
    use linkstone_app::core::BringBackAnswers;
    use linkstone_app::wire::BuildPlanRequest;
    let fx = Fx::new(false);
    let core = fx.start();
    let id = fx.retail_id(&core);
    let req: BuildPlanRequest = serde_json::from_value(json!({
        "versionId": id, "kind": "link", "include": [acc(2)], "main": acc(1)
    }))
    .unwrap();
    let plan = core.build_plan(req).unwrap();

    // A change while a backup runs.
    let refused = Mutex::new(None);
    let on = |_: ProgressEvent| {
        let mut r = refused.lock().unwrap();
        if r.is_none() {
            *r = Some(core.apply_plan(&plan.plan_id, &|_| {}).unwrap());
        }
    };
    let b = core.back_up_now(None, &on).unwrap();
    assert!(b.versions[0].error.is_none());
    let r = refused.lock().unwrap().take().unwrap();
    assert_eq!(r.done, 0);
    assert_code(r.refused.as_ref().unwrap(), ErrorCode::Busy, None);
    // Nothing changed in the game: the refused change touched nothing.
    fx.assert_game_untouched();

    // A backup while a change runs.
    let during = Mutex::new(None);
    let on = |_: ProgressEvent| {
        let mut d = during.lock().unwrap();
        if d.is_none() {
            *d = Some(core.back_up_now(None, &no_progress()).unwrap_err());
        }
    };
    let applied = core.apply_plan(&plan.plan_id, &on).unwrap();
    assert!(applied.refused.is_none(), "{applied:?}");
    assert_eq!(applied.done, 1);
    assert_code(
        during.lock().unwrap().as_ref().unwrap(),
        ErrorCode::Busy,
        None,
    );

    // An undo while a backup runs.
    let history_id = applied.history_id.clone().unwrap();
    let undo = Mutex::new(None);
    let on = |_: ProgressEvent| {
        let mut u = undo.lock().unwrap();
        if u.is_none() {
            let answers = BringBackAnswers {
                accept_partial: Vec::new(),
                accept_changed_links: Vec::new(),
            };
            *u = Some(core.undo(&history_id, &answers, None, &|_| {}).unwrap());
        }
    };
    core.back_up_now(None, &on).unwrap();
    let u = undo.lock().unwrap().take().unwrap();
    assert_eq!(u.done, 0);
    assert_code(u.refused.as_ref().unwrap(), ErrorCode::Busy, None);
}

// ---------------------------------------------------------------------------------------
// R6-1: no user name in a backup's error details

/// A start whose user folder is `<test>/Users/<user>`, whose Documents folder is
/// `<test>/Users/<user>/Documents`, and whose platform goes through a fault injector
/// (counters reset once the app has started).
fn faulty_start(fx: &Fx, user: &str) -> (AppCore, Arc<linkstone_testkit::FaultyPlatform>, PathBuf) {
    faulty_start_in(fx, user, &["Documents"])
}

/// As [`faulty_start`], with Documents at `<user folder>/<documents...>` (made here).
fn faulty_start_in(
    fx: &Fx,
    user: &str,
    documents: &[&str],
) -> (AppCore, Arc<linkstone_testkit::FaultyPlatform>, PathBuf) {
    let home = fx.install.test_dir().join("Users").join(user);
    mkdir(fx.install.guard(), &fx.install.test_dir().join("Users"));
    mkdir(fx.install.guard(), &home);
    let mut docs = home.clone();
    for name in documents {
        docs = docs.join(name);
        mkdir(fx.install.guard(), &docs);
    }
    let faulty = Arc::new(linkstone_testkit::FaultyPlatform::native());
    let core = fx.start_with(|c| {
        let mut p = faulty.platform();
        p.clock = Arc::new(linkstone_core::platform::SystemClock);
        p.processes = fx.game.clone();
        c.platform = p;
        c.user_profile = Some(home.clone());
        c.documents = Some(docs.clone());
    });
    faulty.reset();
    (core, faulty, home)
}

fn assert_no_user_name(fx: &Fx, user: &str, e: &UiError) {
    let text = to_json(e).to_string();
    assert!(
        !text.contains(user),
        "the user name reached the error: {text}"
    );
    let test_dir = fx
        .install
        .root()
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(
        !text.contains(&test_dir),
        "a full path reached the error: {text}"
    );
}

/// The default folder in Documents (plain, and redirected into OneDrive) that the system
/// refuses to make, as Windows' controlled folder access does: the whole call is refused
/// with `destinationNotUsable`, the detail names no user, nothing is made or recorded.
#[test]
fn the_default_backup_folder_that_cannot_be_made_names_no_user() {
    for documents in [&["Documents"][..], &["OneDrive", "Documents"][..]] {
        let fx = Fx::new(false);
        let user = "Sam Fakename";
        let (core, faulty, home) = faulty_start_in(&fx, user, documents);
        let default = documents
            .iter()
            .fold(home.clone(), |p, n| p.join(n))
            .join("Linkstone backups");
        assert_eq!(
            core.backups_overview().folder.path.as_deref(),
            Some(&*default.to_string_lossy())
        );
        faulty.inject_named(
            linkstone_testkit::ops::CREATE_DIR,
            1,
            linkstone_testkit::Fault::access_denied(),
        );
        let e = core.back_up_now(None, &no_progress()).unwrap_err();
        assert_code(&e, ErrorCode::DestinationNotUsable, None);
        let d = e.detail.clone().unwrap();
        assert!(d.starts_with("missing:"), "{d}");
        assert!(d.contains("could not be made"), "{d}");
        assert!(d.contains("Linkstone backups"), "{d}");
        // Its last two names only: Documents and the folder itself.
        assert!(d.contains("Documents"), "{d}");
        assert_no_user_name(&fx, user, &e);
        assert!(!default.exists());
        assert!(!home.join("Linkstone backups").exists());
        // Nothing recorded; the page still says the first backup will make it.
        let o = core.backups_overview();
        assert!(o.sets.is_empty() && o.elsewhere.is_empty(), "{o:?}");
        assert_eq!(o.folder.will_be_made, Some(true));
        assert!(!fx.app_dir().join("backups.json").exists());
        fx.assert_game_untouched();
    }
}

/// Controlled folder access lets the default folder be made but refuses what goes in
/// it: the backup's own folder (nothing made, nothing recorded, that version's line
/// says so), or a folder inside it part-way (recorded as unfinished, never as kept).
#[test]
fn writes_refused_inside_the_default_folder_are_said_and_never_recorded_as_kept() {
    let fx = Fx::new(false);
    let user = "Sam Fakename";
    let (core, faulty, home) = faulty_start(&fx, user);
    let default = home.join("Documents").join("Linkstone backups");
    // The backup's own folder, inside the default folder just made.
    faulty.inject_named(
        linkstone_testkit::ops::CREATE_DIR,
        2,
        linkstone_testkit::Fault::access_denied(),
    );
    let r = core.back_up_now(None, &no_progress()).unwrap();
    assert_eq!(r.versions.len(), 1, "{r:?}");
    let e = r.versions[0].error.as_ref().expect("the refusal is said");
    assert_no_user_name(&fx, user, e);
    assert!(
        r.versions[0]
            .result
            .as_ref()
            .is_none_or(|x| x.backup_id.is_none()),
        "{r:?}"
    );
    assert!(default.is_dir());
    assert_eq!(std::fs::read_dir(&default).unwrap().count(), 0);
    let o = core.backups_overview();
    assert!(o.sets.is_empty() && o.elsewhere.is_empty(), "{o:?}");

    // A folder inside the backup, part-way.
    faulty.reset();
    faulty.inject_named(
        linkstone_testkit::ops::CREATE_DIR,
        2,
        linkstone_testkit::Fault::access_denied(),
    );
    let r = core.back_up_now(None, &no_progress()).unwrap();
    let line = &r.versions[0];
    let e = line.error.as_ref().expect("the stop is said");
    assert_no_user_name(&fx, user, e);
    let id = line
        .result
        .as_ref()
        .and_then(|x| x.backup_id.clone())
        .expect("a backup whose folder was made is recorded");
    assert_eq!(line.result.as_ref().unwrap().unfinished, Some(true));
    let o = core.backups_overview();
    assert!(
        matches!(line_of(&o, &id).state, BackupSetState::Unfinished { .. }),
        "{o:?}"
    );
    fx.assert_game_untouched();
}

#[test]
fn a_backup_folder_whose_names_are_used_up_names_no_user() {
    let fx = Fx::new(false);
    let user = "Sam Fakename";
    let (core, faulty, home) = faulty_start(&fx, user);
    let desktop = home.join("Desktop");
    mkdir(fx.install.guard(), &desktop);
    let id = fx.retail_id(&core);
    // Every name the backup tries is taken.
    for nth in 1..=1001 {
        faulty.inject_named(
            linkstone_testkit::ops::CREATE_DIR,
            nth,
            linkstone_testkit::Fault::already_exists(),
        );
    }
    let e = core
        .backup_everything(&id, Some(desktop.clone()), &no_progress())
        .unwrap_err();
    let d = e.detail.clone().unwrap();
    assert!(d.contains("could not be made"), "{d}");
    assert!(d.contains("Desktop"), "{d}");
    assert_no_user_name(&fx, user, &e);
    assert_eq!(std::fs::read_dir(&desktop).unwrap().count(), 0);
    fx.assert_game_untouched();
}

// ---------------------------------------------------------------------------------------
// R6-3: closing the app while a backup copies

#[test]
fn a_close_while_a_backup_copies_stops_it_and_it_is_recorded_first() {
    use linkstone_app::close_guard::{Decision, Signal};
    let fx = Fx::new(false);
    let core = fx.start();
    let signals = Arc::new(Mutex::new(Vec::new()));
    let s = signals.clone();
    core.close_guard()
        .set_notify(Box::new(move |x| s.lock().unwrap().push(x)));
    let decision = Mutex::new(None);
    let on = |e: ProgressEvent| {
        if let ProgressEvent::BackupProgress { .. } = e {
            let mut d = decision.lock().unwrap();
            if d.is_none() {
                *d = Some(core.close_guard().request_close());
                // Not a change: never held the way one is, no shutdown reason.
                assert!(!core.close_guard().is_holding());
            }
        }
    };
    let r = core.back_up_now(None, &on).unwrap();
    assert_eq!(*decision.lock().unwrap(), Some(Decision::StopBackup));
    let res = r.versions[0].result.clone().unwrap();
    assert_eq!(res.unfinished, Some(true), "{res:?}");
    assert_eq!(res.cancelled, Some(true));
    assert_eq!(res.files, Some(1), "it stopped at the next file");
    // Recorded, with its ledger, before the close went ahead.
    let rec = fx.read_json("backups.json");
    let records = rec["records"].as_array().unwrap();
    assert_eq!(records.len(), 1, "{rec}");
    assert_eq!(records[0]["complete"], json!(false));
    assert_eq!(records[0]["hasLedger"], json!(true));
    let bid = res.backup_id.clone().unwrap();
    assert!(linkstone_app::backups::read_ledger(&Native::default(), &fx.app_dir(), &bid).is_some());
    // The close goes ahead once it ended, and only then.
    assert_eq!(*signals.lock().unwrap(), [Signal::CloseNow]);
    assert_eq!(core.close_guard().request_close(), Decision::Allow);
    // "Back up everything now" the same way.
    let picked = fx.install.test_dir().join("Picked");
    mkdir(fx.install.guard(), &picked);
    let id = fx.retail_id(&core);
    *decision.lock().unwrap() = None;
    let r = core.backup_everything(&id, Some(picked), &on).unwrap();
    assert_eq!(*decision.lock().unwrap(), Some(Decision::StopBackup));
    assert_eq!(r.unfinished, Some(true));
    assert_eq!(
        fx.read_json("backups.json")["records"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(signals.lock().unwrap().len(), 2);
    fx.assert_game_untouched();
}

// ---------------------------------------------------------------------------------------
// R6-5: "Show in File Explorer" opens only a plain folder

#[test]
fn show_in_folder_refuses_a_file_or_a_link_at_a_backups_path() {
    let fx = Fx::new(false);
    let core = fx.start();
    let id = fx.retail_id(&core);
    let made = |core: &AppCore| {
        let r = core
            .back_up_now(Some(vec![id.clone()]), &no_progress())
            .unwrap();
        r.versions[0].result.clone().unwrap()
    };
    let (a, b) = (made(&core), made(&core));
    let (aid, bid) = (a.backup_id.unwrap(), b.backup_id.unwrap());
    let (ap, bp) = (
        PathBuf::from(a.path.unwrap()),
        PathBuf::from(b.path.unwrap()),
    );
    assert_eq!(core.restore_point_folder(&aid).unwrap(), ap);
    // A file in place of the first, a link in place of the second.
    let n = Native::default();
    n.move_exclusive(&ap, &fx.install.test_dir().join("moved a"))
        .unwrap();
    linkstone_testkit::tree::write(fx.install.guard(), &ap, b"a file, not the backup");
    let real = fx.install.test_dir().join("Link target");
    mkdir(fx.install.guard(), &real);
    n.move_exclusive(&bp, &fx.install.test_dir().join("moved b"))
        .unwrap();
    junction(fx.install.guard(), &bp, &real);
    for id in [&aid, &bid] {
        let e = core.restore_point_folder(id).unwrap_err();
        assert_code(&e, ErrorCode::BackupMissing, None);
    }
    // The backup folder itself, still a plain folder, is opened as before (it is
    // inspected the same way: `backup_root_folder`).
    assert_eq!(core.backup_root_folder().unwrap(), fx.default_folder());
}

// ---------------------------------------------------------------------------------------
// R6-7: the record and the settings file in hard cases

/// A crash after `backups.json` was written with the moved records and before
/// `app-settings.json` lost them: the next start adds no duplicate and keeps the settings.
#[test]
fn a_crash_between_the_two_migration_writes_doubles_nothing() {
    let fx = Fx::new(false);
    old_settings_file(&fx, 5);
    drop(fx.start());
    assert_eq!(
        fx.read_json("backups.json")["records"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    // As if the second write never happened: the old file, records and all, is back.
    old_settings_file(&fx, 5);
    let core = fx.start();
    assert_settings_kept(&core);
    assert_eq!(
        fx.read_json("backups.json")["records"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    assert!(fx.read_json("app-settings.json").get("backups").is_none());
    assert_eq!(core.backups_overview().elsewhere.len(), 5);
}

/// A `backups.json` from a newer Linkstone: not read, never written, nothing lost.
#[test]
fn a_newer_record_file_is_left_alone() {
    let fx = Fx::new(false);
    std::fs::create_dir_all(fx.app_dir()).unwrap();
    let newer = br#"{"schema": 99, "records": [], "somethingNew": true}"#;
    std::fs::write(fx.app_dir().join("backups.json"), newer).unwrap();
    let core = fx.start();
    assert_eq!(
        to_json(&core.backups_overview())["record"],
        json!("unreadable")
    );
    let r = core.back_up_now(None, &no_progress()).unwrap();
    assert!(r.versions[0].error.is_none(), "{r:?}");
    assert_eq!(
        std::fs::read(fx.app_dir().join("backups.json")).unwrap(),
        newer
    );
    assert!(set_aside_files(&fx, "backups.json").is_empty());
}

/// A settings file over its cap for another reason than old records: kept aside (R6-11),
/// defaults used, and the next save writes a fresh file beside the kept one.
#[test]
fn a_settings_file_over_its_cap_without_records_is_kept_aside() {
    let fx = Fx::new(false);
    std::fs::create_dir_all(fx.app_dir()).unwrap();
    let mut big = br#"{"schema": 1, "includeOldAccounts": true, "pad": ""#.to_vec();
    big.extend(std::iter::repeat_n(b'x', 2 * 1024 * 1024));
    big.extend_from_slice(b"\"}");
    std::fs::write(fx.app_dir().join("app-settings.json"), &big).unwrap();
    let core = fx.start();
    assert!(
        !core.get_settings().include_old_accounts,
        "defaults are used"
    );
    let aside = set_aside_files(&fx, "app-settings.json");
    assert_eq!(aside.len(), 1, "{aside:?}");
    assert!(std::fs::read(fx.app_dir().join(&aside[0])).unwrap() == big);
    core.set_settings(core.get_settings());
    assert!(
        std::fs::read(fx.app_dir().join(&aside[0])).unwrap() == big,
        "kept as it was"
    );
    assert!(fx.app_dir().join("app-settings.json").exists());
}

/// R6-11: a damaged settings file is kept aside byte for byte before defaults are saved.
#[test]
fn a_damaged_settings_file_is_kept_aside() {
    let fx = Fx::new(false);
    std::fs::create_dir_all(fx.app_dir()).unwrap();
    std::fs::write(fx.app_dir().join("app-settings.json"), b"{ not json").unwrap();
    let core = fx.start();
    core.set_settings(core.get_settings());
    let aside = set_aside_files(&fx, "app-settings.json");
    assert_eq!(aside.len(), 1, "{aside:?}");
    assert_eq!(
        std::fs::read(fx.app_dir().join(&aside[0])).unwrap(),
        b"{ not json"
    );
    // The fresh file reads normally at the next start; nothing more is set aside.
    drop(core);
    drop(fx.start());
    assert_eq!(set_aside_files(&fx, "app-settings.json").len(), 1);
}

/// R6-11: a `howOften` this build does not know reads as the default; the rest of the
/// file is kept.
#[test]
fn an_unknown_how_often_reads_as_the_default() {
    let fx = Fx::new(false);
    std::fs::create_dir_all(fx.app_dir()).unwrap();
    std::fs::write(
        fx.app_dir().join("app-settings.json"),
        br#"{"schema": 1, "includeOldAccounts": true, "backupSettings": {"beforeChange": false, "scheduled": true, "howOften": "everyFullMoon", "keep": 10}}"#,
    )
    .unwrap();
    let core = fx.start();
    assert!(
        core.get_settings().include_old_accounts,
        "the file was kept"
    );
    let s = core.backups_overview().settings;
    assert_eq!(s.how_often, HowOften::Weekly);
    assert!(!s.before_change && s.scheduled);
    assert_eq!(s.keep, 10);
    assert!(set_aside_files(&fx, "app-settings.json").is_empty());
}

/// A settings file that is a link while holding old records: never read or written
/// through, nothing migrated, the file it points at unchanged. Skipped where this PC does
/// not allow a file link.
#[test]
fn a_settings_file_that_is_a_link_with_old_records_is_left_alone() {
    let fx = Fx::new(false);
    old_settings_file(&fx, 3);
    let target = fx.app_tmp.path().join("elsewhere-settings.json");
    Native::default()
        .move_exclusive(&fx.app_dir().join("app-settings.json"), &target)
        .unwrap();
    let before = std::fs::read(&target).unwrap();
    let link = fx.app_dir().join("app-settings.json");
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(&target, &link).is_ok();
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(&target, &link).is_ok();
    if !made {
        println!("file links are not allowed here; case not tested");
        return;
    }
    let core = fx.start();
    assert!(
        !core.get_settings().include_old_accounts,
        "read through a link"
    );
    assert!(core.app_info().preferences_read_only);
    core.back_up_now(None, &no_progress()).unwrap();
    core.set_settings(core.get_settings());
    assert_eq!(std::fs::read(&target).unwrap(), before);
    assert!(
        !fx.app_dir().join("backups.json").exists(),
        "the record was written"
    );
}

/// The ledger cannot be written: the backup is recorded as having none (it can never be
/// removed) and is reported to the caller as usual.
#[test]
fn a_ledger_that_cannot_be_written_is_recorded_as_missing() {
    let fx = Fx::new(false);
    let core = fx.start();
    std::fs::create_dir_all(fx.app_dir()).unwrap();
    std::fs::write(fx.app_dir().join("backup-ledgers"), b"a file in the way").unwrap();
    let r = core.back_up_now(None, &no_progress()).unwrap();
    let res = r.versions[0].result.clone().unwrap();
    assert!(
        r.versions[0].error.is_none() && res.unfinished.is_none(),
        "{r:?}"
    );
    let rec = fx.read_json("backups.json");
    assert_eq!(rec["records"][0]["hasLedger"], json!(false), "{rec}");
    assert_eq!(rec["records"][0]["complete"], json!(true));
}

/// The record cannot be saved: the backup is still reported to the caller and listed for
/// this session.
#[test]
fn a_record_that_cannot_be_saved_still_reports_the_backup() {
    let fx = Fx::new(false);
    let core = fx.start();
    std::fs::create_dir_all(fx.app_dir().join("backups.json")).unwrap();
    let r = core.back_up_now(None, &no_progress()).unwrap();
    let res = r.versions[0].result.clone().unwrap();
    assert!(r.versions[0].error.is_none(), "{r:?}");
    let bid = res.backup_id.clone().unwrap();
    assert!(PathBuf::from(res.path.unwrap()).is_dir());
    assert_eq!(
        line_of(&core.backups_overview(), &bid).state,
        BackupSetState::Ok
    );
    assert!(fx.app_dir().join("backups.json").is_dir(), "left as it was");
}

/// BK-05: a process list that cannot be read part-way is taken as the game opened (it
/// fails safe), so the backup stops and says the game was opened, though it may not
/// have been.
#[test]
fn a_process_list_that_cannot_be_read_stops_the_backup_as_if_the_game_opened() {
    let fx = Fx::new(false);
    let core = fx.start_with(|c| c.game_wait = Duration::ZERO);
    let id = fx.retail_id(&core);
    let game = fx.game.clone();
    let on = |e: ProgressEvent| {
        if let ProgressEvent::BackupProgress { .. } = e {
            game.unreadable.store(true, Ordering::SeqCst);
        }
    };
    let r = core.back_up_now(Some(vec![id]), &on).unwrap();
    game.unreadable.store(false, Ordering::SeqCst);
    let res = r.versions[0].result.clone().unwrap();
    assert_eq!(res.unfinished, Some(true), "{res:?}");
    assert_eq!(res.game_started, Some(true));
    assert_eq!(res.files, Some(1));
    fx.assert_game_untouched();
}

/// R6-14: a folder with the platform's read-only mark. Windows: the attribute does not
/// stop files being written into a folder, so the folder is taken and a backup made
/// there. macOS and Linux: read-only means not writable, so it is refused `readOnly`.
#[test]
fn a_read_only_folder_is_refused_only_where_it_cannot_be_written() {
    let fx = Fx::new(false);
    let core = fx.start();
    let folder = fx.install.test_dir().join("Documents");
    mkdir(fx.install.guard(), &folder);
    linkstone_testkit::portable::set_read_only(fx.install.guard(), &folder, true);
    let changed = core.change_backup_folder(Some(folder.clone()));
    let made = changed
        .is_ok()
        .then(|| core.back_up_now(None, &no_progress()).unwrap());
    linkstone_testkit::portable::set_read_only(fx.install.guard(), &folder, false);
    if cfg!(windows) {
        let c = changed.unwrap();
        assert!(
            c.changed && c.folder.state == BackupFolderState::Ok,
            "{c:?}"
        );
        let r = made.unwrap();
        assert!(r.versions[0].error.is_none(), "{r:?}");
        assert!(r.versions[0].result.as_ref().unwrap().unfinished.is_none());
    } else {
        assert_code(
            &changed.unwrap_err(),
            ErrorCode::DestinationNotUsable,
            Some("readOnly"),
        );
    }
    fx.assert_game_untouched();
}

// ---------------------------------------------------------------------------------------
// The default folder: in Documents, else the user folder

#[test]
fn the_default_folder_is_in_documents_else_in_the_user_folder() {
    let fx = Fx::new(false);
    let path_of = |core: &AppCore| core.backups_overview().folder.path;
    let shown = |p: PathBuf| Some(p.to_string_lossy().into_owned());

    // Documents found and a plain folder.
    let core = fx.start();
    let o = core.backups_overview().folder;
    assert_eq!(o.path, shown(fx.default_folder()));
    assert!(o.is_default);
    assert_eq!(o.state, BackupFolderState::Ok);
    assert_eq!(o.will_be_made, Some(true));
    drop(core);

    // Not found by the system: the user folder.
    let core = fx.start_with(|c| c.documents = None);
    assert_eq!(path_of(&core), shown(fx.fallback_folder()));
    drop(core);

    // Named but not there, a file, a link: the user folder.
    let gone = fx.home().join("Gone");
    let file = fx.home().join("a file");
    linkstone_testkit::tree::write(fx.install.guard(), &file, b"x");
    let link = fx.home().join("Linked Documents");
    junction(fx.install.guard(), &link, &fx.documents());
    for d in [gone, file, link] {
        let core = fx.start_with(|c| c.documents = Some(d.clone()));
        let o = core.backups_overview().folder;
        assert_eq!(o.path, shown(fx.fallback_folder()), "{d:?}");
        assert!(o.is_default && o.will_be_made == Some(true), "{o:?}");
        drop(core);
    }

    // A backup made with the fallback goes into the user folder, nowhere else.
    let core = fx.start_with(|c| c.documents = None);
    let r = core.back_up_now(None, &no_progress()).unwrap();
    assert!(r.versions.iter().all(|v| v.error.is_none()), "{r:?}");
    assert!(fx.fallback_folder().is_dir());
    assert!(!fx.default_folder().exists());
    drop(core);

    // Neither: no default, and "Back up now" says none was chosen.
    let core = fx.start_with(|c| {
        c.documents = None;
        c.user_profile = None;
    });
    let o = core.backups_overview().folder;
    assert_eq!(o.path, None);
    assert_eq!(o.state, BackupFolderState::NotChosen);
    let e = core.back_up_now(None, &no_progress()).unwrap_err();
    assert_code(&e, ErrorCode::DestinationNotUsable, Some("notChosen"));
    fx.assert_game_untouched();
}

/// A backup made into the old default (the user folder) is still listed, under
/// "elsewhere", once the default is in Documents: each record carries its own place.
#[test]
fn a_backup_in_the_old_default_folder_is_still_listed() {
    let fx = Fx::new(false);
    let core = fx.start_with(|c| c.documents = None);
    let r = core.back_up_now(None, &no_progress()).unwrap();
    let old = r.versions[0].result.as_ref().unwrap().clone();
    let old_id = old.backup_id.clone().unwrap();
    assert!(PathBuf::from(old.path.as_deref().unwrap()).starts_with(fx.fallback_folder()));
    let retail = fx.retail_id(&core);
    drop(core);

    let core = fx.start();
    let o = core.backups_overview();
    assert_eq!(
        o.folder.path.as_deref(),
        Some(&*fx.default_folder().to_string_lossy())
    );
    assert_eq!(o.folder.will_be_made, Some(true));
    assert!(o.sets.is_empty(), "{o:?}");
    assert_eq!(o.elsewhere.len(), 1);
    assert_eq!(line_of(&o, &old_id).state, BackupSetState::Ok);
    assert_eq!(o.last_set.as_ref().unwrap().versions[0].backup_id, old_id);
    // In History, at its own place, and "Show in File Explorer" finds it.
    let h = to_json(&core.history(Some(&retail)).unwrap());
    let entry = &h["entries"].as_array().unwrap()[0];
    assert_eq!(entry["savedTo"], json!(old.path.as_deref().unwrap()));
    assert_eq!(entry["backup"], json!({"kind": "ok"}));
    assert_eq!(
        core.restore_point_folder(&old_id).unwrap(),
        PathBuf::from(old.path.as_deref().unwrap())
    );

    // A new backup goes into Documents; the old one stays listed where it is.
    let r = core.back_up_now(None, &no_progress()).unwrap();
    let new_id = r.versions[0]
        .result
        .as_ref()
        .unwrap()
        .backup_id
        .clone()
        .unwrap();
    let o = core.backups_overview();
    assert_eq!(o.sets.len(), 1);
    assert_eq!(o.elsewhere.len(), 1);
    assert_eq!(line_of(&o, &new_id).state, BackupSetState::Ok);
    assert_eq!(line_of(&o, &old_id).state, BackupSetState::Ok);
    fx.assert_game_untouched();
}

/// Documents redirected into OneDrive: the default folder, not made yet, carries the
/// cloud warning (from where it will be made); a warning never refuses.
#[test]
fn a_default_folder_in_a_cloud_synced_documents_is_warned() {
    let fx = Fx::new(false);
    let onedrive = fx.home().join("OneDrive");
    let documents = onedrive.join("Documents");
    mkdir(fx.install.guard(), &onedrive);
    mkdir(fx.install.guard(), &documents);
    let core = fx.start_with(|c| {
        c.documents = Some(documents.clone());
        c.sync_roots = vec![SyncRoot {
            provider: CloudProvider::OneDrive,
            path: onedrive.clone(),
        }];
    });
    let f = core.backups_overview().folder;
    assert_eq!(
        f.path.as_deref(),
        Some(&*documents.join("Linkstone backups").to_string_lossy())
    );
    assert_eq!(f.will_be_made, Some(true));
    assert_eq!(f.state, BackupFolderState::Ok);
    assert!(
        f.warnings.contains(&BackupFolderWarning::CloudSynced {
            service: Some("OneDrive".into())
        }),
        "{:?}",
        f.warnings
    );
    // Once made, still warned.
    let r = core.back_up_now(None, &no_progress()).unwrap();
    assert!(r.versions.iter().all(|v| v.error.is_none()), "{r:?}");
    let f = core.backups_overview().folder;
    assert!(f.will_be_made.is_none());
    assert!(
        f.warnings
            .iter()
            .any(|w| matches!(w, BackupFolderWarning::CloudSynced { .. })),
        "{:?}",
        f.warnings
    );
    fx.assert_game_untouched();
}
