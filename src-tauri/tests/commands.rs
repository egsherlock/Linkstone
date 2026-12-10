//! Command-level tests: the same handlers the window calls (`AppCore`, and the command
//! functions for the ones not yet available), against fake installs built by
//! `linkstone-testkit` in temp folders. Every result is checked against CONTRACT.md's field
//! lists, and every test ends by checking that nothing in the fake game folder changed.

use std::path::PathBuf;
use std::sync::Arc;

use linkstone_app::core::{AppCore, CoreConfig};
use linkstone_app::wire::{
    BuildPlanRequest, ErrorCode, LinkSet, PickOutcome, PlanKind, Settings, UiError,
};
use linkstone_core::platform::Platform;
use linkstone_scan::checks::{FixedSession, Session};
use linkstone_testkit::{FakeInstall, FakeProcesses, Snapshot, Version};
use serde_json::{Value, json};

// ---------------------------------------------------------------------------------------
// Fixtures

const LOGIN: &str = "123456789";

struct Fixture {
    install: FakeInstall,
    retail: Version,
    /// Linkstone's data folder for this test (a separate temp folder).
    app_dir: tempfile::TempDir,
    processes: Arc<FakeProcesses>,
    before: Snapshot,
}

impl Fixture {
    /// Retail with WoW1 (two characters), WoW2 (one) and WoW3 (none).
    fn retail() -> Fixture {
        Self::build(|v| {
            let one = v.add_account(format!("{LOGIN}#1"));
            one.add_character("Silvermoon", "Thunderhoof");
            one.add_character("Kazzak", "Mistweave");
            let two = v.add_account(format!("{LOGIN}#2"));
            two.add_character("Silvermoon", "Embervale");
            v.add_account(format!("{LOGIN}#3"));
        })
    }

    /// Retail as [`Fixture::retail`], and Classic, which Battle.net's build file lists as
    /// not active: an old install.
    fn with_old_classic() -> Fixture {
        let f = Self::build_with(
            |v| {
                v.add_account(format!("{LOGIN}#1"))
                    .add_character("Silvermoon", "Thunderhoof");
                v.add_account(format!("{LOGIN}#2"));
            },
            true,
        );
        assert!(f.install.root().join("_classic_").is_dir());
        f
    }

    fn build(setup: impl FnOnce(&Version)) -> Fixture {
        Self::build_with(setup, false)
    }

    fn build_with(setup: impl FnOnce(&Version), old_classic: bool) -> Fixture {
        let install = FakeInstall::new();
        if old_classic {
            let c = install.version("_classic_", "wow_classic", "WowClassic.exe");
            c.add_account(format!("{LOGIN}#1"))
                .add_character("Mirage Raceway", "Oakhand");
        }
        // Battle.net's build file names Retail as installed, so it is not an old install.
        std::fs::write(
            install.root().join(".build.info"),
            "Branch!STRING:0|Active!DEC:1|Build Key!HEX:16|CDN Key!HEX:16|Version!STRING:0|Product!STRING:0
             eu|1|0123|4567|12.1.7.71319|wow
",
        )
        .expect("write .build.info");
        let retail = install.version("_retail_", "wow", "Wow.exe");
        setup(&retail);
        let before = Snapshot::take(install.root());
        Fixture {
            install,
            retail,
            app_dir: tempfile::tempdir().expect("temp app folder"),
            processes: Arc::new(FakeProcesses::new()),
            before,
        }
    }

    fn app_dir(&self) -> PathBuf {
        self.app_dir.path().join("io.example.linkstone")
    }

    /// A core over the fake install, as a fresh start of the app would build it.
    fn core(&self) -> AppCore {
        AppCore::new(CoreConfig {
            app_dir: self.app_dir(),
            product_dbs: Vec::new(),
            platform: Platform::native(self.processes.clone()),
            session: Arc::new(FixedSession(Session::normal())),
            sync_roots: Vec::new(),
            user_profile: None,
            documents: None,
            app_version: "0.1.0-test".into(),
            webview_version: Some("131.0.0.0".into()),
            run_from_zip: false,
            game_wait: std::time::Duration::from_millis(5),
        })
    }

    /// A core that already knows the install, as after "Find it myself".
    fn core_with_install(&self) -> AppCore {
        let core = self.core();
        let picked = core.add_picked_folder(self.install.root());
        assert_eq!(picked.result, PickOutcome::Root, "{picked:?}");
        core
    }

    fn retail_id(&self, core: &AppCore) -> String {
        let scan = core.scan(false);
        scan.versions
            .iter()
            .find(|v| v.code == linkstone_scan::VersionCode::Wow)
            .expect("Retail is found")
            .id
            .0
            .clone()
    }

    /// Nothing under the fake game folder changed.
    fn assert_game_untouched(&self) {
        let after = Snapshot::take(self.install.root());
        let diff = self.before.diff(&after);
        assert!(diff.is_empty(), "the game folder changed: {diff:#?}");
    }
}

fn account(n: u32) -> String {
    format!("{LOGIN}#{n}")
}

// ---------------------------------------------------------------------------------------
// Contract shapes (CONTRACT.md "Types")

fn to_json<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("serialises")
}

/// `value` is an object whose keys are all of `required` plus any of `optional`.
fn assert_shape(what: &str, value: &Value, required: &[&str], optional: &[&str]) {
    let obj = value
        .as_object()
        .unwrap_or_else(|| panic!("{what} is not an object: {value}"));
    for k in required {
        assert!(obj.contains_key(*k), "{what} lacks `{k}`: {value}");
    }
    for k in obj.keys() {
        assert!(
            required.contains(&k.as_str()) || optional.contains(&k.as_str()),
            "{what} has `{k}`, which the contract does not: {value}"
        );
    }
}

const VERSION_SUMMARY: &[&str] = &[
    "id",
    "code",
    "expansion",
    "oldInstall",
    "hidden",
    "removed",
    "lastPlayed",
    "playedAccountCount",
    "firstRunState",
    "card",
    "statuses",
    "gameRunning",
    "battleNetBusy",
];

const ACCOUNT_VIEW: &[&str] = &[
    "id",
    "licenceName",
    "licenceIndex",
    "oldStyle",
    "folder",
    "nickname",
    "loginGroup",
    "lastPlayed",
    "characterCount",
    "characterCountSource",
    "topCharacters",
    "realmSummary",
    "oldCharacterCount",
    "leftoverFolderCount",
    "isMain",
    "include",
    "isNew",
    "conditions",
    "reason",
    "ownThings",
    "uses",
    "broken",
    "notes",
    "addonDataSize",
];

const CHARACTER: &[&str] = &["id", "name", "place", "lastPlayed", "listed"];

fn assert_character(c: &Value) {
    assert_shape("Character", c, CHARACTER, &[]);
    let lp = c["lastPlayed"]["kind"].as_str().unwrap();
    assert!(["at", "notOnThisPc", "unknown"].contains(&lp), "{c}");
}

fn assert_summary(v: &Value) {
    assert_shape("VersionSummary", v, VERSION_SUMMARY, &[]);
    assert!(v["card"]["kind"].is_string());
    assert!(v["statuses"].is_array());
}

fn assert_detail(d: &Value) {
    assert_shape(
        "VersionDetail",
        d,
        &[
            "version",
            "main",
            "accounts",
            "card",
            "drive",
            "showFoundLinkedNote",
        ],
        &[],
    );
    assert_summary(&d["version"]);
    assert_eq!(d["card"], d["version"]["card"]);
    for a in d["accounts"].as_array().unwrap() {
        assert_shape("AccountView", a, ACCOUNT_VIEW, &[]);
        for c in a["topCharacters"].as_array().unwrap() {
            assert_character(c);
        }
        assert!(a["topCharacters"].as_array().unwrap().len() <= 3);
    }
}

fn assert_ui_error(e: &UiError, code: ErrorCode) {
    assert_eq!(e.code, code, "{e:?}");
    assert_shape(
        "UiError",
        &to_json(e),
        &["code"],
        &["program", "drive", "neededBytes", "freeBytes", "detail"],
    );
}

// ---------------------------------------------------------------------------------------
// The self-check: the five reads the window needs first, on a fake install

#[test]
fn self_check_scan_detail_characters_blockers_settings() {
    let f = Fixture::retail();
    let core = f.core_with_install();

    let scan = to_json(&core.scan(true));
    assert_shape("ScanResult", &scan, &["versions", "notFound"], &[]);
    assert_eq!(scan["notFound"], json!(false));
    let versions = scan["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 1, "{scan}");
    assert_summary(&versions[0]);
    assert_eq!(versions[0]["code"], json!("wow"));
    assert_eq!(versions[0]["card"]["kind"], json!("notSetUp"));
    assert_eq!(versions[0]["playedAccountCount"], json!(3));
    let id = versions[0]["id"].as_str().unwrap().to_string();

    let detail = to_json(&core.version_detail(&id).unwrap());
    assert_detail(&detail);
    let names: Vec<&str> = detail["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["licenceName"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["WoW1", "WoW2", "WoW3"], "licence order");
    assert_eq!(detail["main"], Value::Null);
    if cfg!(windows) {
        assert!(detail["drive"].as_str().unwrap().ends_with(':'), "{detail}");
    }

    let chars = to_json(&core.list_characters(&id, &account(1)).unwrap());
    let chars = chars.as_array().unwrap();
    assert_eq!(chars.len(), 2);
    chars.iter().for_each(assert_character);

    let blockers = to_json(&core.blockers(&id).unwrap());
    assert_eq!(blockers, json!([]));

    let settings = to_json(&core.get_settings());
    assert_shape(
        "Settings",
        &settings,
        &[
            "link",
            "includeOldAccounts",
            "tellMeAfterUpdate",
            "updateNoticeOffered",
        ],
        &[],
    );
    assert_eq!(
        settings["link"],
        json!({"addonSettings": true, "keybinds": true, "macros": true, "hudLayout": true,
               "camera": false, "nameplates": false, "chatOptions": false,
               "gameplayOptions": false})
    );
    f.assert_game_untouched();
}

// ---------------------------------------------------------------------------------------
// Reading commands

#[test]
fn app_info_and_recovery() {
    let f = Fixture::retail();
    let core = f.core();
    let info = to_json(&core.app_info());
    assert_shape(
        "AppInfo",
        &info,
        &[
            "version",
            "platform",
            "webviewVersion",
            "runFromZip",
            "preferencesReadOnly",
            "lookOnly",
        ],
        &[],
    );
    assert_eq!(info["version"], json!("0.1.0-test"));
    assert_eq!(info["lookOnly"], json!(!linkstone_app::CHANGES));
    assert_eq!(info["preferencesReadOnly"], json!(false));
    let rec = to_json(&core.recover_pending());
    assert_eq!(
        rec,
        json!({"finished": [], "rolledBack": [], "waitingForGame": [], "needsAttention": [], "safeMode": []})
    );
}

#[test]
fn nothing_found_without_an_install() {
    let f = Fixture::retail();
    let core = f.core();
    let scan = to_json(&core.scan(false));
    assert_eq!(scan, json!({"versions": [], "notFound": true}));
    assert_ui_error(
        &core.version_detail("no-such-version").unwrap_err(),
        ErrorCode::Unknown,
    );
    assert_ui_error(
        &core.blockers("no-such-version").unwrap_err(),
        ErrorCode::Unknown,
    );
    assert_ui_error(
        &core.propose_main("no-such-version").unwrap_err(),
        ErrorCode::Unknown,
    );
    assert_ui_error(
        &core.list_characters("no-such-version", "x").unwrap_err(),
        ErrorCode::Unknown,
    );
    assert_ui_error(
        &core.history(Some("no-such-version")).unwrap_err(),
        ErrorCode::Unknown,
    );
    assert!(
        core.copy_report()
            .contains("No World of Warcraft install found.")
    );
}

#[test]
fn unknown_account_is_an_error() {
    let f = Fixture::retail();
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    assert_ui_error(
        &core.list_characters(&id, "999#9").unwrap_err(),
        ErrorCode::Unknown,
    );
    assert_ui_error(
        &core
            .set_account_prefs(&id, "999#9", Some("x".into()), None)
            .unwrap_err(),
        ErrorCode::Unknown,
    );
    assert_ui_error(
        &core.set_main(&id, "999#9", false).unwrap_err(),
        ErrorCode::Unknown,
    );
    f.assert_game_untouched();
}

#[test]
fn propose_main_shape() {
    let f = Fixture::retail();
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    let p = to_json(&core.propose_main(&id).unwrap());
    assert_shape(
        "MainProposal",
        &p,
        &["accountId", "reason"],
        &["linkedTo", "twoMains"],
    );
    assert_eq!(p["accountId"], json!(account(1)), "most characters");
    assert_eq!(p["reason"], json!("mostPlayed"));
}

#[test]
fn blockers_report_the_game_running() {
    let f = Fixture::retail();
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    f.processes.set(vec![FakeProcesses::process(
        f.retail.path().join("Wow.exe"),
    )]);
    assert_eq!(
        to_json(&core.blockers(&id).unwrap()),
        json!([{"kind": "gameRunning"}])
    );
    let scan = to_json(&core.scan(false));
    assert_eq!(scan["versions"][0]["gameRunning"], json!(true));
    f.processes.set(vec![]);
    assert_eq!(to_json(&core.blockers(&id).unwrap()), json!([]));
    f.assert_game_untouched();
}

#[test]
fn already_linked_accounts_skip_first_run_and_show_the_note_once() {
    let f = Fixture::build(|v| {
        let one = v.add_account(format!("{LOGIN}#1"));
        one.add_character("Silvermoon", "Thunderhoof");
        let two = v.shared_account(format!("{LOGIN}#2"), &one);
        two.add_character("Silvermoon", "Embervale");
    });
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    let d = to_json(&core.version_detail(&id).unwrap());
    assert_detail(&d);
    // Linked by another tool, no preferences: the account they follow is the main.
    assert_eq!(d["version"]["firstRunState"], json!("linked"));
    assert_eq!(d["main"], json!(account(1)));
    assert_eq!(d["showFoundLinkedNote"], json!(true));
    let p = to_json(&core.propose_main(&id).unwrap());
    assert_eq!(p["reason"], json!("alreadyLinked"));
    assert_eq!(p["linkedTo"], json!(account(1)));

    core.dismiss_found_linked(&id).unwrap();
    let d = to_json(&core.version_detail(&id).unwrap());
    assert_eq!(d["showFoundLinkedNote"], json!(false));
    // "Got it" saved the main, so it is no longer an inference.
    let saved = std::fs::read_to_string(f.app_dir().join("preferences.json")).unwrap();
    assert!(
        saved.contains(&account(1)) && saved.contains("mainFoundFromLinks"),
        "{saved}"
    );
    // Remembered by a fresh start.
    let again = f.core_with_install();
    let d = to_json(&again.version_detail(&id).unwrap());
    assert_eq!(d["showFoundLinkedNote"], json!(false));
    f.assert_game_untouched();
}

#[test]
fn an_old_script_setup_shows_main_and_linked_rows_and_the_note() {
    // The real setup: eight accounts an old script linked to one, no preferences, no
    // journal, plus one licence that was never part of it.
    let f = Fixture::build(|v| {
        let one = v.add_account(format!("{LOGIN}#1"));
        one.add_character("Silvermoon", "Thunderhoof");
        for n in 2..=9 {
            v.old_tool_shared_account(format!("{LOGIN}#{n}"), &one, "20240101");
        }
        v.add_account(format!("{LOGIN}#10"))
            .add_character("Kazzak", "Embervale");
    });
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    let d = to_json(&core.version_detail(&id).unwrap());
    assert_detail(&d);
    assert_eq!(d["main"], json!(account(1)));
    assert_eq!(d["version"]["firstRunState"], json!("linked"));
    assert_eq!(d["showFoundLinkedNote"], json!(true));
    let accounts = d["accounts"].as_array().unwrap();
    let by_id = |n: u32| {
        accounts
            .iter()
            .find(|a| a["id"] == json!(account(n)))
            .unwrap()
    };
    // Main: the main's row. Linked: no conditions, included. Not linked: wanted, not linked.
    assert_eq!(by_id(1)["isMain"], json!(true));
    for n in 2..=9 {
        let a = by_id(n);
        assert_eq!(a["isMain"], json!(false));
        assert_eq!(a["include"], json!(true));
        assert_eq!(a["conditions"], json!([]), "{a}");
        assert_eq!(a["uses"], json!(["addonSettings"]));
    }
    assert_eq!(by_id(10)["conditions"], json!(["notLinked"]));
    assert_eq!(
        d["version"]["statuses"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| **s == json!("linked"))
            .count(),
        8
    );
    assert_eq!(d["card"], json!({"kind": "notLinked", "count": 1}));
    // The interface's own rule (src/logic/status.ts) needs `main` to show Main and Linked.
    assert!(!d["main"].is_null());

    // Any change saves the main; the note stays until "Got it".
    core.set_account_prefs(&id, &account(10), Some("Bank".into()), None)
        .unwrap();
    let d = to_json(&core.version_detail(&id).unwrap());
    assert_eq!(d["main"], json!(account(1)));
    assert_eq!(d["showFoundLinkedNote"], json!(true));
    core.dismiss_found_linked(&id).unwrap();
    let again = f.core_with_install();
    let d = to_json(&again.version_detail(&id).unwrap());
    assert_eq!(d["showFoundLinkedNote"], json!(false));
    assert_eq!(d["main"], json!(account(1)));
    f.assert_game_untouched();
}

#[test]
fn answered_questions_move_out_of_app_settings() {
    let f = Fixture::build(|v| {
        let one = v.add_account(format!("{LOGIN}#1"));
        one.add_character("Silvermoon", "Thunderhoof");
        v.broken_link_account(format!("{LOGIN}#2"));
    });
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    core.set_main(&id, &account(1), false).unwrap();
    drop(core);
    // An older app-settings.json that still holds the answer.
    std::fs::write(
        f.app_dir().join("app-settings.json"),
        format!(
            r#"{{"schema":1,"dismissedQuestions":{{"{id}":[{{"question":"linkBroke","accountId":"{}"}}]}}}}"#,
            account(2)
        ),
    )
    .unwrap();
    let core = f.core_with_install();
    let d = to_json(&core.version_detail(&id).unwrap());
    assert_ne!(d["card"]["kind"], json!("accountQuestion"), "{d}");
    let app = std::fs::read_to_string(f.app_dir().join("app-settings.json")).unwrap();
    assert!(!app.contains("dismissedQuestions"), "{app}");
    let prefs = std::fs::read_to_string(f.app_dir().join("preferences.json")).unwrap();
    assert!(prefs.contains("linkBroke"), "{prefs}");
    f.assert_game_untouched();
}

#[test]
fn history_is_empty_without_a_journal() {
    let f = Fixture::retail();
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    let h = to_json(&core.history(Some(&id)).unwrap());
    assert_eq!(h, json!({"entries": [], "olderBackups": 0}));
    let all = to_json(&core.history(None).unwrap());
    assert_eq!(all, json!({"entries": [], "olderBackups": 0}));
    assert_ui_error(
        &core
            .restore_point_folder("0190f5a0-0000-7000-8000-000000000000")
            .unwrap_err(),
        ErrorCode::Unknown,
    );
}

#[test]
fn copy_report_has_no_personal_data() {
    let f = Fixture::retail();
    let core = f.core_with_install();
    let report = core.copy_report();
    assert!(report.starts_with("Linkstone report"), "{report}");
    assert!(report.contains(if linkstone_app::CHANGES {
        "Build: full"
    } else {
        "Build: look-only"
    }));
    assert!(report.contains("Backups recorded: 0"));
    assert!(report.contains(if linkstone_app::CHANGES {
        "Cards:"
    } else {
        "Cards (look-only build):"
    }));
    for secret in [LOGIN, "Thunderhoof", "Silvermoon", "Kazzak"] {
        assert!(
            !report.contains(secret),
            "report contains {secret}:\n{report}"
        );
    }
}

#[test]
fn picking_a_folder_that_is_not_wow() {
    let f = Fixture::retail();
    let core = f.core();
    let elsewhere = tempfile::tempdir().unwrap();
    let r = to_json(&core.add_picked_folder(elsewhere.path()));
    assert_shape("PickFolderResult", &r, &["result"], &["path"]);
    assert_eq!(r["result"], json!("notWow"));
    assert!(core.scan(false).not_found);
    // A folder inside the install resolves to its root.
    let r = core.add_picked_folder(&f.retail.path().join("WTF"));
    assert_eq!(r.result, PickOutcome::Root);
    assert_eq!(r.path.as_deref(), f.install.root().to_str());
    assert!(!core.scan(false).not_found);
    f.assert_game_untouched();
}

#[test]
fn folders_for_the_opener() {
    let f = Fixture::retail();
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    assert_eq!(core.version_folder(&id).unwrap(), f.retail.path());
    assert_ui_error(
        &core.version_folder("nope").unwrap_err(),
        ErrorCode::Unknown,
    );
}

// ---------------------------------------------------------------------------------------
// Commands that write Linkstone's own preferences

#[test]
fn settings_round_trip_and_persist() {
    let f = Fixture::retail();
    let core = f.core_with_install();
    let wanted = Settings {
        link: LinkSet {
            chat_options: true,
            ..LinkSet::default()
        },
        include_old_accounts: true,
        tell_me_after_update: true,
        update_notice_offered: false,
    };
    let saved = core.set_settings(wanted);
    // The update notice changes only through set_update_notice (phase 2).
    assert!(!saved.tell_me_after_update);
    assert_eq!(saved.link, wanted.link);
    assert!(saved.include_old_accounts);
    assert!(f.app_dir().join("app-settings.json").is_file());
    assert!(f.app_dir().join("preferences.json").is_file());
    let fresh = f.core();
    assert_eq!(fresh.get_settings(), saved);
    f.assert_game_untouched();
}

#[test]
fn nickname_and_include() {
    let f = Fixture::retail();
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    let row = |core: &AppCore, n: u32| {
        let d = to_json(&core.version_detail(&id).unwrap());
        d["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == json!(account(n)))
            .unwrap()
            .clone()
    };
    core.set_account_prefs(&id, &account(2), Some("  Raid alt ".into()), None)
        .unwrap();
    assert_eq!(row(&core, 2)["nickname"], json!("Raid alt"));
    core.set_account_prefs(&id, &account(2), None, Some(false))
        .unwrap();
    let r = row(&core, 2);
    assert_eq!(
        r["nickname"],
        json!("Raid alt"),
        "absent nickname leaves it"
    );
    assert_eq!(r["include"], json!(false));
    assert_eq!(r["reason"], json!("turnedOff"));
    core.set_account_prefs(&id, &account(2), Some("   ".into()), Some(true))
        .unwrap();
    let r = row(&core, 2);
    assert_eq!(r["nickname"], Value::Null, "blank clears");
    assert_eq!(r["include"], json!(true));
    f.assert_game_untouched();
}

#[test]
fn put_off_first_run() {
    let f = Fixture::retail();
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    core.put_off_first_run(&id).unwrap();
    let scan = to_json(&core.scan(false));
    assert_eq!(scan["versions"][0]["firstRunState"], json!("putOff"));
    assert_ui_error(
        &core.put_off_first_run("nope").unwrap_err(),
        ErrorCode::Unknown,
    );
    f.assert_game_untouched();
}

// ---------------------------------------------------------------------------------------
// Hidden versions (DECISIONS 2026-12-09, late)

fn hidden_flags(core: &AppCore) -> Vec<(String, bool, bool)> {
    core.scan(false)
        .versions
        .iter()
        .map(|v| (v.id.0.clone(), v.old_install, v.hidden))
        .collect()
}

/// An old install is sent, after the others, not hidden; any version can be hidden and
/// shown again; it is stored in the app's own settings file and survives a restart; a
/// stale `set_settings` never changes it; the last version still shown cannot be
/// hidden; an unknown id is refused. Works in the look-only build (this test runs in
/// both), and never touches the game.
#[test]
fn versions_can_be_hidden_and_an_old_install_is_shown() {
    let f = Fixture::with_old_classic();
    let core = f.core_with_install();
    let flags = hidden_flags(&core);
    assert_eq!(flags.len(), 2, "{flags:?}");
    let (retail, old) = (flags[0].0.clone(), flags[1].0.clone());
    assert_eq!(
        flags,
        [(retail.clone(), false, false), (old.clone(), true, false)],
        "the old install is shown, after the others"
    );
    let scan = to_json(&core.scan(false));
    assert!(scan.get("hiddenOldInstalls").is_none(), "{scan}");
    assert_eq!(scan["versions"][1]["hidden"], json!(false));

    // A settings read taken before hiding, written back after it (a stale write).
    let stale = core.get_settings();
    core.set_version_hidden(&old, true).unwrap();
    assert_eq!(
        hidden_flags(&core),
        [(retail.clone(), false, false), (old.clone(), true, true)]
    );
    assert!(core.version_detail(&old).unwrap().version.hidden);
    core.set_settings(stale);
    assert!(
        hidden_flags(&core)[1].2,
        "a stale set_settings changed nothing"
    );

    // Stored in app-settings.json, never in the Settings type.
    let stored: Value =
        serde_json::from_slice(&std::fs::read(f.app_dir().join("app-settings.json")).unwrap())
            .unwrap();
    assert_eq!(stored["hiddenVersions"], json!([old.clone()]), "{stored}");
    assert!(stored.get("showHiddenVersions").is_none(), "{stored}");
    assert!(
        to_json(&core.get_settings())
            .get("hiddenVersions")
            .is_none()
    );

    // A restart keeps it.
    let again = f.core_with_install();
    assert!(hidden_flags(&again)[1].2, "survives a restart");

    // The last version still shown cannot be hidden.
    let e = again.set_version_hidden(&retail, true).unwrap_err();
    assert_ui_error(&e, ErrorCode::Unknown);
    assert!(
        e.detail.as_deref().unwrap().starts_with("lastVersionShown"),
        "{e:?}"
    );
    assert!(!hidden_flags(&again)[0].2);

    // Shown again; then Retail can be hidden instead.
    again.set_version_hidden(&old, false).unwrap();
    again.set_version_hidden(&retail, true).unwrap();
    assert_eq!(
        hidden_flags(&again),
        [(retail.clone(), false, true), (old.clone(), true, false)]
    );
    let e = again.set_version_hidden(&old, true).unwrap_err();
    assert!(e.detail.as_deref().unwrap().starts_with("lastVersionShown"));
    // Showing or hiding twice is harmless.
    again.set_version_hidden(&retail, true).unwrap();
    again.set_version_hidden(&old, false).unwrap();

    // An unknown version is refused as every command refuses one.
    assert_ui_error(
        &again.set_version_hidden("nope", true).unwrap_err(),
        ErrorCode::Unknown,
    );
    assert_ui_error(
        &again.set_version_hidden("nope", false).unwrap_err(),
        ErrorCode::Unknown,
    );
    assert_eq!(
        hidden_flags(&f.core_with_install()),
        [(retail, false, true), (old, true, false)]
    );
    f.assert_game_untouched();
}

/// An `app-settings.json` from before (with `showHiddenVersions`) loads with its other
/// settings kept; the old switch hides nothing and is not written back.
#[test]
fn an_older_settings_file_with_show_hidden_versions_loads() {
    let f = Fixture::with_old_classic();
    std::fs::create_dir_all(f.app_dir()).unwrap();
    std::fs::write(
        f.app_dir().join("app-settings.json"),
        br#"{"schema":1,"link":{"addonSettings":true,"keybinds":false,"macros":true,"hudLayout":true},"showHiddenVersions":true,"includeOldAccounts":true,"foundLinkedDismissed":[]}"#,
    )
    .unwrap();
    let core = f.core_with_install();
    let s = core.get_settings();
    assert!(s.include_old_accounts && !s.link.keybinds, "{s:?}");
    let flags = hidden_flags(&core);
    assert!(flags.iter().all(|(_, _, h)| !h), "{flags:?}");
    // The next save leaves the old switch out.
    core.set_settings(s);
    let stored = std::fs::read_to_string(f.app_dir().join("app-settings.json")).unwrap();
    assert!(!stored.contains("showHiddenVersions"), "{stored}");
    // The same file with the switch off loads the same way.
    std::fs::write(
        f.app_dir().join("app-settings.json"),
        br#"{"schema":1,"showHiddenVersions":false}"#,
    )
    .unwrap();
    let flags = hidden_flags(&f.core_with_install());
    assert_eq!(flags.len(), 2);
    assert!(flags.iter().all(|(_, _, h)| !h), "{flags:?}");
    f.assert_game_untouched();
}

/// The set of hidden ids is capped: ids of versions no longer found are dropped first.
#[test]
fn the_hidden_set_is_capped_keeping_versions_still_found() {
    use linkstone_app::app_prefs::{AppPrefs, MAX_HIDDEN_VERSIONS, set_hidden};
    let found: std::collections::BTreeSet<String> = ["a".to_string(), "b".to_string()].into();
    let mut app = AppPrefs::default();
    for i in 0..MAX_HIDDEN_VERSIONS + 10 {
        set_hidden(&mut app, &format!("gone-{i:03}"), true, &found);
    }
    assert_eq!(app.hidden_versions.len(), MAX_HIDDEN_VERSIONS);
    set_hidden(&mut app, "a", true, &found);
    assert_eq!(app.hidden_versions.len(), MAX_HIDDEN_VERSIONS);
    assert!(
        app.hidden_versions.contains("a"),
        "a version still found is kept"
    );
    set_hidden(&mut app, "a", false, &found);
    assert!(!app.hidden_versions.contains("a"));
}

// ---------------------------------------------------------------------------------------
// Old installs removed from the list

/// (id, oldInstall, hidden, removed) of each version, in the list's order.
fn list_flags(core: &AppCore) -> Vec<(String, bool, bool, bool)> {
    core.scan(false)
        .versions
        .iter()
        .map(|v| (v.id.0.clone(), v.old_install, v.hidden, v.removed))
        .collect()
}

fn assert_refused(e: &UiError, detail: &str) {
    assert_ui_error(e, ErrorCode::Unknown);
    assert!(
        e.detail.as_deref().unwrap_or_default().starts_with(detail),
        "expected {detail}: {e:?}"
    );
}

fn stored_app_settings(f: &Fixture) -> Value {
    serde_json::from_slice(&std::fs::read(f.app_dir().join("app-settings.json")).unwrap()).unwrap()
}

/// Battle.net's build file naming the versions given as installed (Active=1), the rest
/// not listed.
fn write_build_info(f: &Fixture, active: &[&str]) {
    let mut s = String::from(
        "Branch!STRING:0|Active!DEC:1|Build Key!HEX:16|CDN Key!HEX:16|Version!STRING:0|Product!STRING:0\n",
    );
    for p in active {
        s.push_str(&format!("eu|1|0123|4567|12.1.7.71319|{p}\n"));
    }
    std::fs::write(f.install.root().join(".build.info"), s).unwrap();
}

/// "Remove from list": only an old install; it is still sent, marked; stored in the app's
/// own settings file apart from `Settings` and from hiding, and survives a restart; the
/// last version shown cannot be removed nor hidden; putting back always works and leaves
/// `hidden` as stored. Works in the look-only build (this test runs in both) and never
/// touches the game.
#[test]
fn an_old_install_can_be_removed_from_the_list_and_put_back() {
    let f = Fixture::with_old_classic();
    let core = f.core_with_install();
    let flags = list_flags(&core);
    let (retail, old) = (flags[0].0.clone(), flags[1].0.clone());
    assert_eq!(
        flags,
        [
            (retail.clone(), false, false, false),
            (old.clone(), true, false, false)
        ]
    );
    assert_eq!(
        to_json(&core.scan(false))["versions"][1]["removed"],
        json!(false)
    );

    // Only an old install can be removed; an unknown id is refused as for hiding.
    assert_refused(
        &core.set_version_removed(&retail, true).unwrap_err(),
        "notAnOldInstall",
    );
    assert_ui_error(
        &core.set_version_removed("nope", true).unwrap_err(),
        ErrorCode::Unknown,
    );
    // Putting back always works, even for an id not found.
    core.set_version_removed("nope", false).unwrap();

    let stale = core.get_settings();
    core.set_version_removed(&old, true).unwrap();
    assert_eq!(
        list_flags(&core),
        [
            (retail.clone(), false, false, false),
            (old.clone(), true, false, true)
        ],
        "still sent, marked"
    );
    assert!(core.version_detail(&old).unwrap().version.removed);
    core.set_settings(stale);
    assert!(
        list_flags(&core)[1].3,
        "a stale set_settings changed nothing"
    );
    // Twice is harmless.
    core.set_version_removed(&old, true).unwrap();

    // Stored apart from hiding and from `Settings`.
    let stored = stored_app_settings(&f);
    assert_eq!(stored["removedVersions"], json!([old.clone()]), "{stored}");
    assert_eq!(stored["hiddenVersions"], json!([]), "{stored}");
    assert!(
        to_json(&core.get_settings())
            .get("removedVersions")
            .is_none()
    );

    // A restart keeps it; Retail is the last shown, so it can be neither hidden nor
    // removed (it is not an old install either).
    let again = f.core_with_install();
    assert!(list_flags(&again)[1].3, "survives a restart");
    assert_refused(
        &again.set_version_hidden(&retail, true).unwrap_err(),
        "lastVersionShown",
    );

    // Put back; then hidden and removed together; put back leaves it hidden.
    again.set_version_removed(&old, false).unwrap();
    assert!(!list_flags(&again)[1].3);
    again.set_version_hidden(&old, true).unwrap();
    again.set_version_removed(&old, true).unwrap();
    assert_eq!(list_flags(&again)[1], (old.clone(), true, true, true));
    again.set_version_removed(&old, false).unwrap();
    assert_eq!(list_flags(&again)[1], (old.clone(), true, true, false));

    // Retail hidden, the old install hidden too would be refused; removing it as well.
    again.set_version_hidden(&old, false).unwrap();
    again.set_version_hidden(&retail, true).unwrap();
    assert_refused(
        &again.set_version_removed(&old, true).unwrap_err(),
        "lastVersionShown",
    );
    assert_refused(
        &again.set_version_hidden(&old, true).unwrap_err(),
        "lastVersionShown",
    );
    assert_eq!(
        list_flags(&f.core_with_install()),
        [(retail, false, true, false), (old, true, false, false)]
    );
    f.assert_game_untouched();
}

/// A removed old install that Battle.net lists again (reinstalled) is shown, `removed`
/// false, and its stored id is dropped: a later uninstall shows it again.
#[test]
fn a_removed_old_install_listed_again_comes_back() {
    let mut f = Fixture::with_old_classic();
    let core = f.core_with_install();
    let old = list_flags(&core)[1].0.clone();
    core.set_version_removed(&old, true).unwrap();
    assert!(list_flags(&core)[1].3);

    // Reinstalled: Battle.net's build file names Classic again.
    write_build_info(&f, &["wow", "wow_classic"]);
    let scan = core.scan(true);
    let v = scan.versions.iter().find(|v| v.id.0 == old).unwrap();
    assert!(!v.old_install && !v.removed, "{v:?}");
    let stored = stored_app_settings(&f);
    assert_eq!(stored["removedVersions"], json!([]), "dropped: {stored}");
    // Removing it now is refused: it is not an old install.
    assert_refused(
        &core.set_version_removed(&old, true).unwrap_err(),
        "notAnOldInstall",
    );

    // Uninstalled again: an old install once more, shown.
    write_build_info(&f, &["wow"]);
    let scan = core.scan(true);
    let v = scan.versions.iter().find(|v| v.id.0 == old).unwrap();
    assert!(v.old_install && !v.removed, "{v:?}");
    f.before = Snapshot::take(f.install.root());
    f.assert_game_untouched();
}

/// R7-8: a stored removal survives a scan in which the version is not found (its drive
/// unplugged), also across another change to the list made meanwhile, and applies again
/// when it comes back.
#[test]
fn a_removal_survives_the_version_going_missing_and_applies_when_it_is_back() {
    let mut f = Fixture::with_old_classic();
    let core = f.core_with_install();
    let flags = list_flags(&core);
    let (retail, old) = (flags[0].0.clone(), flags[1].0.clone());
    core.set_version_removed(&old, true).unwrap();
    assert!(list_flags(&core)[1].3);

    // The drive is unplugged: the old install is not found.
    let here = f.install.root().join("_classic_");
    let away = f.install.test_dir().join("classic unplugged");
    let fs = Platform::native(f.processes.clone()).fs;
    fs.move_exclusive(&here, &away).unwrap();
    let scan = core.scan(true);
    assert!(scan.versions.iter().all(|v| v.id.0 != old), "{scan:?}");
    // A change to the list meanwhile keeps the id of a version not found.
    core.set_version_hidden(&retail, false).unwrap();
    assert_eq!(
        stored_app_settings(&f)["removedVersions"],
        json!([old.clone()])
    );

    // Plugged in again: removed, as before.
    fs.move_exclusive(&away, &here).unwrap();
    core.scan(true);
    assert_eq!(
        list_flags(&core),
        [
            (retail.clone(), false, false, false),
            (old.clone(), true, false, true)
        ]
    );
    assert!(
        list_flags(&f.core_with_install())[1].3,
        "and after a restart"
    );
    f.before = Snapshot::take(f.install.root());
    f.assert_game_untouched();
}

/// A core whose Battle.net list (`product.db`) is the file given.
fn core_with_product_db(f: &Fixture, db: PathBuf) -> AppCore {
    let core = AppCore::new(CoreConfig {
        app_dir: f.app_dir(),
        product_dbs: vec![db],
        platform: Platform::native(f.processes.clone()),
        session: Arc::new(FixedSession(Session::normal())),
        sync_roots: Vec::new(),
        user_profile: None,
        documents: None,
        app_version: "0.1.0-test".into(),
        webview_version: Some("131.0.0.0".into()),
        run_from_zip: false,
        game_wait: std::time::Duration::from_millis(5),
    });
    let picked = core.add_picked_folder(f.install.root());
    assert_eq!(picked.result, PickOutcome::Root, "{picked:?}");
    core
}

/// R7-8: the stored removal is dropped only when Battle.net's list names the version.
/// A `product.db` that cannot be read, or that lists other versions only, keeps it; one
/// that lists it drops it.
#[test]
fn a_removal_is_kept_unless_battle_net_lists_the_version() {
    use linkstone_scan::product_db::{self, ProductEntry};
    let f = Fixture::with_old_classic();
    let old = list_flags(&f.core_with_install())[1].0.clone();
    let db = f.app_dir.path().join("product.db");
    let entry = |code: &str, folder: &str| ProductEntry {
        product_code: code.into(),
        install_root: f.install.root().to_path_buf(),
        version_folder: folder.into(),
        version: "12.1.7.71319".into(),
        family: "wow".into(),
    };

    // Unreadable.
    std::fs::write(&db, b"\xff\xff\xff not a product list").unwrap();
    let core = core_with_product_db(&f, db.clone());
    core.set_version_removed(&old, true).unwrap();
    assert!(list_flags(&core)[1].3);
    core.scan(true);
    assert!(list_flags(&core)[1].3, "kept with an unreadable list");
    assert_eq!(
        stored_app_settings(&f)["removedVersions"],
        json!([old.clone()])
    );

    // Readable, without the old install.
    std::fs::write(&db, product_db::write(&[entry("wow", "_retail_")])).unwrap();
    let core = core_with_product_db(&f, db.clone());
    core.scan(true);
    assert!(list_flags(&core)[1].3, "kept when the list leaves it out");
    assert_eq!(
        stored_app_settings(&f)["removedVersions"],
        json!([old.clone()])
    );

    // Listed: back for good.
    std::fs::write(
        &db,
        product_db::write(&[entry("wow", "_retail_"), entry("wow_classic", "_classic_")]),
    )
    .unwrap();
    let core = core_with_product_db(&f, db);
    let scan = core.scan(true);
    let v = scan.versions.iter().find(|v| v.id.0 == old).unwrap();
    assert!(!v.old_install && !v.removed, "{v:?}");
    assert_eq!(stored_app_settings(&f)["removedVersions"], json!([]));
    f.assert_game_untouched();
}

/// R7-9: a refused `set_version_*` changes nothing, in memory or on disk, even when the
/// stored sets would be settled (here: both versions stored hidden, so both are shown). A
/// later unrelated save writes them as they were.
#[test]
fn a_refused_change_to_the_list_leaves_the_stored_sets_alone() {
    let f = Fixture::with_old_classic();
    let flags = list_flags(&f.core_with_install());
    let (retail, old) = (flags[0].0.clone(), flags[1].0.clone());
    // Stored sorted, as the app writes its sets.
    let mut both = vec![retail.clone(), old.clone()];
    both.sort();
    let stored = json!({
        "schema": 1, "hiddenVersions": both, "removedVersions": [old.clone()]
    });
    std::fs::write(
        f.app_dir().join("app-settings.json"),
        serde_json::to_vec(&stored).unwrap(),
    )
    .unwrap();
    let core = f.core_with_install();
    // Shown: Retail (the hidden ones first); the old install stays removed.
    assert_eq!(
        list_flags(&core),
        [
            (retail.clone(), false, false, false),
            (old.clone(), true, false, true)
        ]
    );
    assert_refused(
        &core.set_version_hidden(&retail, true).unwrap_err(),
        "lastVersionShown",
    );
    assert_refused(
        &core.set_version_removed(&retail, true).unwrap_err(),
        "notAnOldInstall",
    );
    // An unrelated save writes the sets as they were stored.
    core.set_settings(core.get_settings());
    let now = stored_app_settings(&f);
    assert_eq!(now["hiddenVersions"], stored["hiddenVersions"], "{now}");
    assert_eq!(now["removedVersions"], stored["removedVersions"], "{now}");
    f.assert_game_untouched();
}

/// R7-1: a hidden version with a broken link is sent as not hidden, in the list and on
/// its page, while the stored set keeps it; once the person has dealt with it, it is
/// hidden again. Something that is not broken (another tool's folder) does not show it.
#[test]
fn a_hidden_version_with_a_broken_link_is_shown_until_settled() {
    let f = Fixture::build_with(
        |v| {
            v.add_account(format!("{LOGIN}#1"))
                .add_character("Silvermoon", "Thunderhoof");
            v.broken_link_account(format!("{LOGIN}#2"))
                .add_character("Silvermoon", "Embervale");
        },
        true,
    );
    let core = f.core_with_install();
    let retail = f.retail_id(&core);
    assert_eq!(
        to_json(&core.version_detail(&retail).unwrap())["card"]["question"],
        json!("linkBroke")
    );
    // Hiding it is accepted and stored, but it is still sent as shown.
    core.set_version_hidden(&retail, true).unwrap();
    assert_eq!(
        stored_app_settings(&f)["hiddenVersions"],
        json!([retail.clone()])
    );
    let flags = list_flags(&core);
    assert_eq!(flags[0], (retail.clone(), false, false, false), "{flags:?}");
    assert!(!core.version_detail(&retail).unwrap().version.hidden);
    // It counts as shown: the old install can be hidden beside it.
    let old = flags[1].0.clone();
    core.set_version_hidden(&old, true).unwrap();
    assert!(list_flags(&core)[1].2);
    core.set_version_hidden(&old, false).unwrap();

    // Dealt with ("Not now" on the question): hidden again, as stored.
    core.dismiss_question(&retail).unwrap();
    assert_eq!(list_flags(&core)[0], (retail.clone(), false, true, false));
    f.assert_game_untouched();
}

/// R7-1: a question that asks something but says nothing is broken (another tool links
/// an account to a folder outside the game) leaves a hidden version hidden.
#[test]
fn a_hidden_version_with_an_outside_folder_question_stays_hidden() {
    let f = Fixture::build_with(
        |v| {
            v.add_account(format!("{LOGIN}#1"))
                .add_character("Silvermoon", "Thunderhoof");
            let (two, _store) = v.outside_shared_account(format!("{LOGIN}#2"));
            two.add_character("Silvermoon", "Embervale");
        },
        true,
    );
    let core = f.core_with_install();
    let retail = f.retail_id(&core);
    core.set_main(&retail, &account(1), false).unwrap();
    assert_eq!(
        to_json(&core.version_detail(&retail).unwrap())["card"]["question"],
        json!("outsideFolder")
    );
    core.set_version_hidden(&retail, true).unwrap();
    assert_eq!(list_flags(&core)[0], (retail.clone(), false, true, false));
    assert!(core.version_detail(&retail).unwrap().version.hidden);
    f.assert_game_untouched();
}

/// When every version found would be hidden or removed, the hidden ones are shown first;
/// only when every one is removed are the removed ones shown. A stored file that says so
/// (an older Linkstone, or versions gone since) is read that way, and the next change
/// starts from what the person sees.
#[test]
fn the_list_is_never_empty_with_removed_versions() {
    let f = Fixture::with_old_classic();
    let core = f.core_with_install();
    let flags = list_flags(&core);
    let (retail, old) = (flags[0].0.clone(), flags[1].0.clone());
    drop(core);

    // Both hidden, the old install removed too: the hidden ones are shown, the removal
    // stands.
    std::fs::write(
        f.app_dir().join("app-settings.json"),
        serde_json::to_vec(&json!({
            "schema": 1, "hiddenVersions": [retail, old], "removedVersions": [old]
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        list_flags(&f.core_with_install()),
        [
            (retail.clone(), false, false, false),
            (old.clone(), true, false, true)
        ]
    );

    // Both old installs, both removed: both shown.
    write_build_info(&f, &[]);
    std::fs::write(
        f.app_dir().join("app-settings.json"),
        serde_json::to_vec(&json!({ "schema": 1, "removedVersions": [retail, old] })).unwrap(),
    )
    .unwrap();
    let core = f.core_with_install();
    assert_eq!(
        list_flags(&core),
        [
            (retail.clone(), true, false, false),
            (old.clone(), true, false, false)
        ]
    );
    // Removing one starts from what is seen: the other stays shown.
    core.set_version_removed(&old, true).unwrap();
    assert_eq!(
        list_flags(&core),
        [
            (retail.clone(), true, false, false),
            (old.clone(), true, false, true)
        ]
    );
    assert_refused(
        &core.set_version_removed(&retail, true).unwrap_err(),
        "lastVersionShown",
    );
    assert_eq!(
        stored_app_settings(&f)["removedVersions"],
        json!([old]),
        "the fallback is stored once a change is made"
    );
}

/// An `app-settings.json` from before removing existed loads with nothing removed, and
/// its hidden versions kept.
#[test]
fn an_older_settings_file_without_removed_versions_loads() {
    let f = Fixture::with_old_classic();
    let flags = list_flags(&f.core_with_install());
    let old = flags[1].0.clone();
    std::fs::write(
        f.app_dir().join("app-settings.json"),
        serde_json::to_vec(&json!({
            "schema": 1, "hiddenVersions": [old], "includeOldAccounts": true
        }))
        .unwrap(),
    )
    .unwrap();
    let core = f.core_with_install();
    assert!(core.get_settings().include_old_accounts);
    let flags = list_flags(&core);
    assert_eq!(flags[1], (old, true, true, false), "{flags:?}");
    assert!(!flags[0].3);
    f.assert_game_untouched();
}

/// The set of removed ids is capped as the hidden one is: ids of versions no longer found
/// are dropped first; the hidden set is left alone.
#[test]
fn the_removed_set_is_capped_keeping_versions_still_found() {
    use linkstone_app::app_prefs::{AppPrefs, MAX_REMOVED_VERSIONS, set_removed};
    let found: std::collections::BTreeSet<String> = ["a".to_string(), "b".to_string()].into();
    let mut app = AppPrefs::default();
    app.hidden_versions.insert("a".into());
    for i in 0..MAX_REMOVED_VERSIONS + 10 {
        set_removed(&mut app, &format!("gone-{i:03}"), true, &found);
    }
    assert_eq!(app.removed_versions.len(), MAX_REMOVED_VERSIONS);
    set_removed(&mut app, "a", true, &found);
    assert_eq!(app.removed_versions.len(), MAX_REMOVED_VERSIONS);
    assert!(
        app.removed_versions.contains("a"),
        "a version still found is kept"
    );
    set_removed(&mut app, "a", false, &found);
    assert!(!app.removed_versions.contains("a"));
    assert_eq!(app.hidden_versions.len(), 1, "hiding is left alone");
    // Round trip through the stored form.
    let bytes = serde_json::to_vec(&app).unwrap();
    let back: AppPrefs = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(back, app);
}

#[test]
fn set_main_once() {
    let f = Fixture::retail();
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    core.set_main(&id, &account(1), false).unwrap();
    let d = to_json(&core.version_detail(&id).unwrap());
    assert_detail(&d);
    assert_eq!(d["main"], json!(account(1)));
    assert_eq!(d["version"]["firstRunState"], json!("linked"));
    assert_eq!(d["accounts"][0]["isMain"], json!(true));
    // Nothing is linked yet: the others want linking.
    assert_eq!(d["card"]["kind"], json!("notLinked"), "{d}");
    // The same main again is fine; another one goes through a plan.
    core.set_main(&id, &account(1), false).unwrap();
    assert_ui_error(
        &core.set_main(&id, &account(2), true).unwrap_err(),
        ErrorCode::Unknown,
    );
    let p = to_json(&core.propose_main(&id).unwrap());
    assert_eq!(p["accountId"], json!(account(1)));
    f.assert_game_untouched();
}

#[test]
fn dismissing_an_outside_folder_question_leaves_the_account_out() {
    let mut outside = PathBuf::new();
    let f = Fixture::build(|v| {
        let one = v.add_account(format!("{LOGIN}#1"));
        one.add_character("Silvermoon", "Thunderhoof");
        let (two, store) = v.outside_shared_account(format!("{LOGIN}#2"));
        two.add_character("Silvermoon", "Embervale");
        outside = store;
    });
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    core.set_main(&id, &account(1), false).unwrap();
    let d = to_json(&core.version_detail(&id).unwrap());
    assert_eq!(
        d["card"],
        json!({"kind": "accountQuestion", "question": "outsideFolder", "accountId": account(2)}),
        "{d}"
    );
    core.dismiss_question(&id).unwrap();
    let d = to_json(&core.version_detail(&id).unwrap());
    assert_ne!(d["card"]["kind"], json!("accountQuestion"), "{d}");
    let two = d["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == json!(account(2)))
        .unwrap();
    assert_eq!(two["include"], json!(false));
    // Dismissing when there is no question changes nothing.
    core.dismiss_question(&id).unwrap();
    assert!(outside.is_dir());
    f.assert_game_untouched();
}

#[test]
fn a_broken_link_is_needs_fixing_and_can_be_dismissed() {
    let f = Fixture::build(|v| {
        let one = v.add_account(format!("{LOGIN}#1"));
        one.add_character("Silvermoon", "Thunderhoof");
        let two = v.broken_link_account(format!("{LOGIN}#2"));
        two.add_character("Silvermoon", "Embervale");
    });
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    let d = to_json(&core.version_detail(&id).unwrap());
    assert_detail(&d);
    assert_eq!(d["card"]["kind"], json!("accountQuestion"), "{d}");
    assert_eq!(d["card"]["question"], json!("linkBroke"));
    let two = &d["accounts"][1];
    assert_eq!(two["conditions"], json!(["broken"]));
    assert_eq!(two["reason"], json!("linkBroke"));
    core.dismiss_question(&id).unwrap();
    assert!(
        std::fs::read_to_string(f.app_dir().join("preferences.json"))
            .unwrap()
            .contains("linkBroke")
    );
    // The question stops driving the card; the row keeps a calm reason.
    let d = to_json(&core.version_detail(&id).unwrap());
    assert_ne!(d["card"]["kind"], json!("accountQuestion"), "{d}");
    let two = &d["accounts"][1];
    assert_eq!(two["reason"], json!("linkBroke"));
    assert!(
        !two["conditions"]
            .as_array()
            .unwrap()
            .contains(&json!("broken"))
    );
    // Remembered by a fresh start.
    let again = f.core_with_install();
    let d = to_json(&again.version_detail(&id).unwrap());
    assert_ne!(d["card"]["kind"], json!("accountQuestion"), "{d}");
    f.assert_game_untouched();
}

#[test]
fn preferences_that_cannot_be_saved_are_reported() {
    let f = Fixture::retail();
    // The data folder's place is taken by a file: nothing can be saved there.
    std::fs::create_dir_all(f.app_dir.path()).unwrap();
    std::fs::write(f.app_dir(), b"not a folder").unwrap();
    let core = f.core_with_install();
    assert!(core.app_info().preferences_read_only);
    let id = f.retail_id(&core);
    // The command still answers; the interface shows that preferences are read-only.
    core.put_off_first_run(&id).unwrap();
    assert!(core.app_info().preferences_read_only);
    assert!(
        core.copy_report()
            .contains("Preferences could not be saved")
    );
    f.assert_game_untouched();
}

// ---------------------------------------------------------------------------------------
// The look-only guarantee

#[test]
fn game_folders_are_read_only_through_the_core() {
    let f = Fixture::retail();
    let core = f.core_with_install();
    let fs = core.platform().fs.clone();
    let target = f.retail.path().join("WTF").join("linkstone-test.txt");
    assert!(fs.write_new_file(&target, b"x").is_err());
    assert!(fs.create_dir(&f.retail.path().join("Linkstone")).is_err());
    assert!(
        fs.append_sync(
            &f.retail.path().join("Linkstone").join("journal.jsonl"),
            b"x"
        )
        .is_err()
    );
    let main = f.retail.path().join("WTF").join("Account").join(account(1));
    assert!(
        fs.move_exclusive(&main.join("SavedVariables"), &main.join("moved"))
            .is_err()
    );
    let links = core.platform().links.clone();
    assert!(
        links
            .create_dir_link(&main.join("new-link"), &main.join("SavedVariables"))
            .is_err()
    );
    assert!(!target.exists());
    f.assert_game_untouched();
}

/// Every command a phase 1 window can call, in one session, then the game folder check.
#[test]
fn a_whole_session_changes_nothing_in_the_game_folder() {
    let f = Fixture::retail();
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    let _ = core.app_info();
    let _ = core.recover_pending();
    let _ = core.scan(true);
    let _ = core.version_detail(&id).unwrap();
    let _ = core.propose_main(&id).unwrap();
    let _ = core.list_characters(&id, &account(1)).unwrap();
    let _ = core.blockers(&id).unwrap();
    let _ = core.history(None).unwrap();
    let _ = core.copy_report();
    let _ = core.set_settings(Settings::default());
    core.set_account_prefs(&id, &account(3), Some("Bank".into()), Some(false))
        .unwrap();
    core.put_off_first_run(&id).unwrap();
    core.set_main(&id, &account(1), true).unwrap();
    core.dismiss_question(&id).unwrap();
    core.dismiss_found_linked(&id).unwrap();
    let _ = core.scan(true);
    f.assert_game_untouched();
}

// ---------------------------------------------------------------------------------------
// Commands that change game files: not available in the look-only build

fn block_on<T>(f: impl std::future::Future<Output = T>) -> T {
    tauri::async_runtime::block_on(f)
}

/// The look-only build: every command that would change game files says so, and the core
/// holds no writable platform for them.
#[cfg(not(feature = "changes"))]
#[test]
fn write_commands_answer_not_available_yet() {
    use linkstone_app::commands as c;
    let f = Fixture::retail();
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    let req = BuildPlanRequest {
        version_id: id.clone(),
        kind: PlanKind::Link,
        include: vec![account(2)],
        link: LinkSet::default(),
        main: Some(account(1)),
        new_main: None,
        winner: None,
        replace_read_only: None,
        take_over: None,
        copy_reset_main: None,
        replace_shared: None,
    };
    let quiet = |_: linkstone_app::wire::ProgressEvent| {};
    let errors = [
        core.build_plan(req).unwrap_err(),
        core.apply_plan("p", &quiet).unwrap_err(),
        core.cancel_waiting("p").unwrap_err(),
        core.preview_undo("h", None, &Default::default())
            .unwrap_err(),
        core.undo("h", &Default::default(), None, &quiet)
            .unwrap_err(),
        block_on(c::set_update_notice(true)).unwrap_err(),
    ];
    for e in &errors {
        assert_ui_error(e, ErrorCode::NotAvailableYet);
    }
    assert_eq!(
        to_json(&errors[0]),
        json!({"code": "notAvailableYet", "detail": "build_plan is not available in this look-only build"})
    );
    // Recovery reports nothing to do and touches nothing.
    assert_eq!(
        to_json(&core.recover_pending()),
        json!({"finished": [], "rolledBack": [], "waitingForGame": [], "needsAttention": [], "safeMode": []})
    );
    f.assert_game_untouched();
}

/// Not in this phase in either build.
#[test]
fn update_notice_is_not_available_yet() {
    use linkstone_app::commands as c;
    let e = block_on(c::set_update_notice(true)).unwrap_err();
    assert_ui_error(&e, ErrorCode::NotAvailableYet);
}

#[test]
fn build_plan_request_reads_the_interface_shape() {
    let req: BuildPlanRequest = serde_json::from_value(json!({
        "versionId": "v", "kind": "changeMain", "include": [], "link": LinkSet::default(),
        "newMain": "a", "winner": "newMainsOwn", "takeOver": ["b"]
    }))
    .unwrap();
    assert_eq!(req.kind, PlanKind::ChangeMain);
    assert_eq!(req.new_main.as_deref(), Some("a"));
    assert_eq!(req.take_over, Some(vec!["b".to_string()]));
    assert_eq!(req.main, None);
}

/// "Back up everything now" works in the look-only build too: it writes only inside the
/// chosen folder, and the game folder is untouched.
#[test]
fn backup_works_in_every_build_and_touches_no_game_file() {
    let f = Fixture::retail();
    let core = f.core_with_install();
    let id = f.retail_id(&core);
    let dest = tempfile::tempdir().unwrap();
    let r = core
        .backup_everything(&id, Some(dest.path().to_path_buf()), &|_| {})
        .unwrap();
    let path = PathBuf::from(r.path.expect("a backup folder"));
    assert!(path.starts_with(dest.path()) && path.is_dir());
    assert!(r.files.unwrap() > 0);
    let h = to_json(&core.history(Some(&id)).unwrap());
    assert_eq!(h["entries"][0]["kind"], json!("backup"), "{h}");
    f.assert_game_untouched();
}

// ---------------------------------------------------------------------------------------
// N3-8: Linkstone's own files are never read or written through a link

/// A file symbolic link at `link` to `target`; false where this PC does not allow one
/// (Windows without Developer Mode or the privilege), so the case is skipped there.
fn file_link(target: &std::path::Path, link: &std::path::Path) -> bool {
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_file(target, link).is_ok()
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link).is_ok()
    }
}

fn core_at(f: &Fixture, app_dir: PathBuf) -> AppCore {
    AppCore::new(CoreConfig {
        app_dir,
        product_dbs: Vec::new(),
        platform: Platform::native(f.processes.clone()),
        session: Arc::new(FixedSession(Session::normal())),
        sync_roots: Vec::new(),
        user_profile: None,
        documents: None,
        app_version: "t".into(),
        webview_version: None,
        run_from_zip: false,
        game_wait: std::time::Duration::from_millis(5),
    })
}

#[test]
fn preferences_that_are_a_link_are_not_read_or_written() {
    for name in ["preferences.json", "app-settings.json"] {
        let f = Fixture::retail();
        let dir = f.app_dir();
        std::fs::create_dir_all(&dir).unwrap();
        // Somewhere else, a file the link points at; it must never change.
        let elsewhere = f.app_dir.path().join("elsewhere.json");
        let content = br#"{"schema":1,"link":{"keybinds":false}}"#;
        std::fs::write(&elsewhere, content).unwrap();
        if !file_link(&elsewhere, &dir.join(name)) {
            eprintln!("file symbolic links are not allowed here; {name} case not run");
            continue;
        }
        let core = core_at(&f, dir.clone());
        assert!(core.app_info().preferences_read_only, "{name}");
        // Defaults, not what the link points at.
        assert!(core.get_settings().link.keybinds, "{name}");
        let _ = core.add_picked_folder(f.install.root());
        let mut s = core.get_settings();
        s.link.camera = true;
        core.set_settings(s);
        let id = f.retail_id(&core);
        core.put_off_first_run(&id).unwrap();
        assert_eq!(std::fs::read(&elsewhere).unwrap(), content, "{name}");
        assert!(
            std::fs::symlink_metadata(dir.join(name))
                .unwrap()
                .file_type()
                .is_symlink(),
            "the link is left as it is"
        );
        assert!(
            core.copy_report()
                .contains("Preferences could not be saved")
        );
        f.assert_game_untouched();
    }
}

#[test]
fn a_preferences_folder_that_is_a_link_is_refused() {
    let f = Fixture::retail();
    let real = f.install.test_dir().join("real preferences");
    linkstone_testkit::tree::mkdir(f.install.guard(), &real);
    let linked = f.install.test_dir().join("linked preferences");
    linkstone_testkit::tree::junction(f.install.guard(), &linked, &real);
    let core = core_at(&f, linked.clone());
    assert!(core.app_info().preferences_read_only);
    let mut s = core.get_settings();
    s.include_old_accounts = true;
    core.set_settings(s);
    assert_eq!(
        std::fs::read_dir(&real).unwrap().count(),
        0,
        "nothing was written through the link"
    );
}

/// No request field's absence, empty list, false or zero answers "yes" to anything the
/// engine asks (fourth review L4-3): every request type, built from an empty object plus
/// its required ids, gives the engine its safe default answers.
#[test]
fn an_empty_request_answers_nothing() {
    use linkstone_app::core::{
        BringBackAnswers, bring_back_answers, replace_shared_taken, request_answers,
    };
    use linkstone_core::model::AccountId;
    use linkstone_engine::{Answers, Question};

    let asked = [
        Question::OthersUseAnotherMain {
            account: AccountId("1#2".into()),
            count: 1,
        },
        Question::AcceptPartial { have: 3, total: 5 },
        Question::LinkRecordDamaged {
            account: AccountId("1#2".into()),
        },
        Question::OldLinkLeadsIntoGame {
            account: AccountId("1#3".into()),
        },
    ];
    for kind in [
        "link",
        "repair",
        "update",
        "changeMain",
        "unlinkAll",
        "unlink",
    ] {
        let mut j = json!({"versionId": "v", "kind": kind});
        if kind == "changeMain" {
            j["newMain"] = json!("1#3");
        }
        let req: BuildPlanRequest = serde_json::from_value(j).unwrap();
        assert_eq!(
            request_answers(&req, Vec::new()),
            Answers::default(),
            "{kind}"
        );
        assert!(!replace_shared_taken(req.replace_shared.as_deref(), &asked));
        // Empty lists are no answers either.
        let empties: BuildPlanRequest = serde_json::from_value(json!({
            "versionId": "v", "kind": kind, "newMain": "1#3", "include": [],
            "replaceReadOnly": [], "takeOver": [], "copyResetMain": []
        }))
        .unwrap();
        assert_eq!(request_answers(&empties, Vec::new()), Answers::default());
    }
    // A bring back with no answers, or empty ones.
    let none = BringBackAnswers::default();
    assert_eq!(bring_back_answers(&none, &asked), Answers::default());
    // Answers for something not asked now are not taken.
    let other = BringBackAnswers {
        accept_partial: vec![linkstone_app::wire::PartialCounts { have: 4, total: 5 }],
        accept_changed_links: vec!["1#2".into()],
    };
    assert_eq!(bring_back_answers(&other, &asked), Answers::default());
    assert!(!replace_shared_taken(Some("1#3"), &asked));
    // Answers that match are.
    let all = BringBackAnswers {
        accept_partial: vec![linkstone_app::wire::PartialCounts { have: 3, total: 5 }],
        accept_changed_links: vec!["1#2".into(), "1#3".into()],
    };
    let taken = bring_back_answers(&all, &asked);
    assert!(taken.accept_partial && taken.accept_changed_links);
    assert!(replace_shared_taken(Some("1#2"), &asked));
}

/// `acceptPartial` arrives as the one count shown or as a list of them.
#[test]
fn accept_partial_takes_one_count_or_a_list() {
    use linkstone_app::commands::OneOrMany;
    use linkstone_app::wire::PartialCounts;
    let one: OneOrMany<PartialCounts> =
        serde_json::from_value(json!({"have": 3, "total": 5})).unwrap();
    let many: OneOrMany<PartialCounts> =
        serde_json::from_value(json!([{"have": 3, "total": 5}, {"have": 1, "total": 5}])).unwrap();
    assert_eq!(one.into_vec(), [PartialCounts { have: 3, total: 5 }]);
    assert_eq!(many.into_vec().len(), 2);
}
