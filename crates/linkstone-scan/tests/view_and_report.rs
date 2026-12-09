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
    let session = FixedSession(Session {
        elevated: Some(false),
        same_user_as_shell: Some(true),
    });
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
    let ctx = ViewContext {
        now: now(),
        prefs: &prefs,
        show_hidden_versions: false,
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
