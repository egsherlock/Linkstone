mod common;

use std::path::PathBuf;

use common::*;
use linkstone_core::model::{AccountId, VersionId};
use linkstone_scan::checks::{self, CheckOptions, FixedSession, Session};
use linkstone_scan::codes::VersionCode;
use linkstone_scan::report::{ReportContext, copy_report};
use linkstone_scan::settings::{AccountPrefs, Preferences};
use linkstone_scan::status::{self, StatusInput};
use linkstone_scan::view::{self, ViewContext};

const NUMBER: &str = "987654321";

/// Retail with three accounts (FLOW 4.9 A, B and E) and Forever with one (D).
fn tree() -> (Fake, Root) {
    let fake = Fake::new();
    let root = fake.root(
        "World of Warcraft",
        &[
            ("wow", true, "12.1.7.71319"),
            ("wowf", true, "1.60.1.71309"),
        ],
    );
    let v = root.version(VersionCode::Wow);
    v.account_list("Config.wtf", "!WoW1|WoW3|WoW4");

    let one = v.account(&format!("{NUMBER}#1"));
    one.addons(40);
    let realms = ["Argent Dawn", "Silvermoon", "Kazzak", "Draenor"];
    let names = [
        "Thunderhoof",
        "Mistweave",
        "Embervale",
        "Grimtusk",
        "Vexmoor",
    ];
    for (i, n) in names.iter().enumerate() {
        one.character(realms[i % 4], n)
            .played(ago(1 + i as i64 * 200, 0));
    }
    one.character("Draenor", "Unplayed").addons_txt(ago(3, 0));

    let three = v.account(&format!("{NUMBER}#3"));
    // WoW3 already shares WoW1's addon settings, set up by another tool (K4, then K3).
    dir_link(
        &fake,
        &one.path.join("SavedVariables"),
        &three.path.join("SavedVariables"),
    );
    three.character("Silvermoon", "Fennwick").played(ago(13, 0));
    three.character("Silvermoon", "Lunarae").played(ago(14, 0));
    three.character("Silvermoon", "Brisketh").played(ago(15, 0));
    three.list(&[0, 0, 0]);

    v.account(&format!("{NUMBER}#4"));
    v.account("OLDLOGIN")
        .character("Kazzak", "Ancient")
        .played(ago(900, 0));

    let f = root.version(VersionCode::Wowf);
    let fa = f.account(&format!("{NUMBER}#1"));
    fa.character("93", "Ashwin-Thorne").played(ago(3, 0));
    fa.character("93", "Mara-Vell").played(ago(5, 0));
    fa.list(&[136, 136]);
    (fake, root)
}

#[test]
fn version_views_snapshot() {
    let (fake, root) = tree();
    let scan = fake.scan(vec![], vec![root.path.clone()]);
    let retail_id = scan.versions().next().unwrap().id.clone();
    let mut prefs = Preferences::default();
    *prefs
        .version_mut(&retail_id)
        .account_mut(&AccountId(format!("{NUMBER}#3"))) = AccountPrefs {
        nickname: Some("Raid alt".into()),
        include: None,
    };
    let session = FixedSession(Session::normal());
    let evaluate = |v: &linkstone_scan::detect::Version| {
        let found = checks::blockers(
            &fake.platform,
            v,
            &CheckOptions {
                sync_roots: &[],
                session: &session,
                need_bytes: None,
            },
        );
        let st = status::evaluate(
            &fake.platform,
            v,
            &StatusInput {
                prefs: &prefs,
                checks: &found,
                now: now(),
            },
        );
        (st, Some(found))
    };
    let hidden = std::collections::BTreeSet::new();
    let ctx = ViewContext {
        now: now(),
        prefs: &prefs,
        hidden_versions: &hidden,
        removed_versions: &hidden,
    };
    let mut result = view::scan_result(&scan, &evaluate, &ctx);
    for v in &mut result.versions {
        v.id = VersionId("<version id>".into());
    }
    insta::assert_json_snapshot!(result);

    let details: Vec<view::VersionDetail> = scan
        .versions()
        .map(|v| {
            let (st, found) = evaluate(v);
            let mut d = view::version_detail(v, &st, found.as_ref(), &ctx, false);
            d.version.id = VersionId("<version id>".into());
            // The temp folder's drive letter differs between machines and systems.
            d.drive = "<drive>".into();
            d
        })
        .collect();
    insta::assert_json_snapshot!("version_details", details);

    let proposals: Vec<_> = scan
        .versions()
        .map(|v| view::main_proposal(v, &evaluate(v).0))
        .collect();
    insta::assert_json_snapshot!("main_proposals", proposals);

    let acc = scan
        .versions()
        .next()
        .unwrap()
        .account(&format!("{NUMBER}#1"))
        .unwrap();
    insta::assert_json_snapshot!("character_list", view::character_list(acc));
}

/// DECISIONS 2026-12-09, late: an old install is sent, after the others, not hidden; a
/// hidden version is still sent, marked.
#[test]
fn every_version_is_sent_and_an_old_install_is_not_hidden() {
    let fake = Fake::new();
    let live = fake.root("World of Warcraft", &[("wow", true, "12.1.7.71319")]);
    live.version(VersionCode::Wow);
    let old = fake.root("Old WoW", &[("wow", false, "10.2.0.1")]);
    old.version(VersionCode::Wow);
    let scan = fake.scan(vec![], vec![live.path.clone(), old.path.clone()]);
    assert_eq!(scan.versions().count(), 2);
    let prefs = Preferences::default();
    let session = FixedSession(Session::normal());
    let evaluate = |v: &linkstone_scan::detect::Version| {
        let found = checks::blockers(
            &fake.platform,
            v,
            &CheckOptions {
                sync_roots: &[],
                session: &session,
                need_bytes: None,
            },
        );
        let st = status::evaluate(
            &fake.platform,
            v,
            &StatusInput {
                prefs: &prefs,
                checks: &found,
                now: now(),
            },
        );
        (st, Some(found))
    };
    let mut hidden = std::collections::BTreeSet::new();
    let none = std::collections::BTreeSet::new();
    let result = |hidden: &std::collections::BTreeSet<String>| {
        view::scan_result(
            &scan,
            &evaluate,
            &ViewContext {
                now: now(),
                prefs: &prefs,
                hidden_versions: hidden,
                removed_versions: &none,
            },
        )
    };
    let shown = result(&hidden);
    let flags: Vec<(bool, bool)> = shown
        .versions
        .iter()
        .map(|v| (v.old_install, v.hidden))
        .collect();
    assert_eq!(flags, [(false, false), (true, false)]);
    let json = serde_json::to_value(&shown).unwrap();
    assert!(json.get("hiddenOldInstalls").is_none(), "{json}");
    assert_eq!(json["versions"][1]["hidden"], serde_json::json!(false));

    // Hiding marks the version; it is still sent, in the same place.
    let live_id = shown.versions[0].id.0.clone();
    hidden.insert(live_id.clone());
    let marked = result(&hidden);
    assert_eq!(marked.versions.len(), 2);
    assert_eq!(marked.versions[0].id.0, live_id);
    assert!(marked.versions[0].hidden && !marked.versions[1].hidden);
    let v = scan.version(&live_id).unwrap();
    let (st, found) = evaluate(v);
    let ctx = ViewContext {
        now: now(),
        prefs: &prefs,
        hidden_versions: &hidden,
        removed_versions: &none,
    };
    assert!(
        view::version_detail(v, &st, found.as_ref(), &ctx, false)
            .version
            .hidden
    );
}

/// A removed version is still sent, marked `removed`, but only while it is an old
/// install: an id stored for a version Battle.net lists is not marked.
#[test]
fn removed_marks_only_an_old_install() {
    let fake = Fake::new();
    let live = fake.root("World of Warcraft", &[("wow", true, "12.1.7.71319")]);
    live.version(VersionCode::Wow);
    let old = fake.root("Old WoW", &[("wow", false, "10.2.0.1")]);
    old.version(VersionCode::Wow);
    let scan = fake.scan(vec![], vec![live.path.clone(), old.path.clone()]);
    let prefs = Preferences::default();
    let evaluate = |v: &linkstone_scan::detect::Version| {
        let found = checks::blockers(
            &fake.platform,
            v,
            &CheckOptions {
                sync_roots: &[],
                session: &FixedSession(Session::normal()),
                need_bytes: None,
            },
        );
        let st = status::evaluate(
            &fake.platform,
            v,
            &StatusInput {
                prefs: &prefs,
                checks: &found,
                now: now(),
            },
        );
        (st, Some(found))
    };
    let none = std::collections::BTreeSet::new();
    // Both ids stored as removed.
    let removed: std::collections::BTreeSet<String> =
        scan.versions().map(|v| v.id.0.clone()).collect();
    let ctx = ViewContext {
        now: now(),
        prefs: &prefs,
        hidden_versions: &none,
        removed_versions: &removed,
    };
    let result = view::scan_result(&scan, &evaluate, &ctx);
    let flags: Vec<(bool, bool, bool)> = result
        .versions
        .iter()
        .map(|v| (v.old_install, v.hidden, v.removed))
        .collect();
    assert_eq!(flags, [(false, false, false), (true, false, true)]);
    let json = serde_json::to_value(&result).unwrap();
    assert_eq!(json["versions"][0]["removed"], serde_json::json!(false));
    assert_eq!(json["versions"][1]["removed"], serde_json::json!(true));
    let old_v = scan.version(&result.versions[1].id.0).unwrap();
    let (st, found) = evaluate(old_v);
    assert!(
        view::version_detail(old_v, &st, found.as_ref(), &ctx, false)
            .version
            .removed
    );
}

#[test]
fn report_has_no_personal_data() {
    let (fake, root) = tree();
    let scan = fake.scan(vec![], vec![root.path.clone()]);
    let report = copy_report(
        &scan,
        &ReportContext {
            now: now(),
            app_version: "0.1.0".into(),
            user_profile: Some(fake.path().to_path_buf()),
        },
    );
    for secret in [
        NUMBER,
        "OLDLOGIN",
        "Thunderhoof",
        "Ashwin",
        "Argent Dawn",
        "Silvermoon",
        "linkstone scan",
    ] {
        assert!(
            !report.contains(secret),
            "report contains {secret}:\n{report}"
        );
    }
    for expected in [
        "WoW1 (Battle.net login 1)",
        "WoW3 (Battle.net login 1)",
        "older login 1 (old-style account)",
        "Characters: 3 (from the game's list), 3 folders on this PC",
        "_retail_",
        "wowf (_forever_)",
    ] {
        assert!(report.contains(expected), "missing {expected}:\n{report}");
    }
    let home = if cfg!(windows) { "%USERPROFILE%" } else { "~" };
    assert!(report.contains(&format!("Install 1: {home}")), "{report}");
}

#[test]
fn report_with_nothing_found() {
    let fake = Fake::new();
    let scan = fake.scan(
        vec![fake.path().join("product.db")],
        vec![PathBuf::from("")],
    );
    let report = copy_report(
        &scan,
        &ReportContext {
            now: now(),
            app_version: "0.1.0".into(),
            user_profile: None,
        },
    );
    assert!(report.contains("No World of Warcraft install found."));
}
