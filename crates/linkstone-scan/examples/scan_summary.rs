//! Scans this machine's real default locations (read-only) and prints an anonymised
//! summary: no character, realm or account folder names, no Battle.net numbers, no paths.
//! Run only with the owner's go-ahead: `cargo run -p linkstone-scan --example scan_summary`.
//!
//! Reads `product.db`, the game folders it names, each version's journal (without the
//! lock), the running process list and this user's cloud folder settings. Writes nothing.

use std::collections::BTreeMap;
use std::sync::Arc;

use jiff::Timestamp;
use linkstone_core::platform::Platform;
use linkstone_scan::checks::{self, CheckOptions, SystemProcesses, SystemSession};
use linkstone_scan::detect::{
    CountSource, PlayTime, RealmSummary, ScanProblem, SettingsTree, Version,
    default_product_db_paths,
};
use linkstone_scan::propose::{self, LoginGroup};
use linkstone_scan::settings::Preferences;
use linkstone_scan::status::{self, Card, StatusInput};
use linkstone_scan::{Locations, ScanOptions, scan};

fn label(v: &Version, id: &str) -> String {
    match v.account(id) {
        Some(a) if a.legacy_name.is_some() => {
            format!("old-style account (licence index {})", a.licence_index)
        }
        Some(a) => a.licence_name.clone(),
        None => "?".into(),
    }
}

fn counts<K: Ord + std::fmt::Debug>(items: impl Iterator<Item = K>) -> String {
    let mut m: BTreeMap<K, u32> = BTreeMap::new();
    for k in items {
        *m.entry(k).or_default() += 1;
    }
    m.iter()
        .map(|(k, n)| format!("{k:?} {n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn main() {
    let now = Timestamp::now();
    let platform = Platform::native(Arc::new(SystemProcesses));
    let locations = Locations {
        product_dbs: default_product_db_paths(),
        extra_roots: Vec::new(),
        preferences_dir: None,
    };
    let result = scan(&platform, &locations, &ScanOptions::new(now));
    // Preferences are not read here: statuses are as on a first open.
    let prefs = Preferences::default();
    let sync_roots = checks::known_sync_roots();

    println!("Linkstone scan summary (read-only, anonymised)");
    println!(
        "Install roots: {}; problems: {}; known cloud folders: {}",
        result.roots.len(),
        result.problems.len(),
        sync_roots.len()
    );
    for p in &result.problems {
        let kind = match p {
            ScanProblem::ProductDbUnreadable { .. } => "a product list could not be read",
            ScanProblem::ProductDbDamaged { .. } => "a product list is damaged",
            ScanProblem::ListedRootMissing { .. } => "a listed install is missing",
            ScanProblem::NotWow { .. } => "a chosen folder is not WoW",
            ScanProblem::ListedRootAmbiguous { .. } => {
                "a listed install's folder names differ only in case"
            }
        };
        println!("  problem: {kind}");
    }
    if result.not_found() {
        println!("No World of Warcraft install found.");
        return;
    }

    for (ri, root) in result.roots.iter().enumerate() {
        println!(
            "\nRoot {}: in product.db {}, build file {}",
            ri + 1,
            root.in_product_db,
            root.has_build_info
        );
        for v in &root.versions {
            println!(
                "\n  {} ({}) build {} expansion {:?} live {} old install {} settings {:?}",
                v.code.code(),
                v.folder_name.to_string_lossy(),
                v.build_version.as_deref().unwrap_or("unknown"),
                v.expansion,
                v.live,
                v.old_install,
                match v.settings {
                    SettingsTree::Present => "present".to_string(),
                    other => format!("{other:?}"),
                }
            );
            println!(
                "    accounts {}; played accounts {}; folders that are not accounts {}; licence names listed {}; executables found {}",
                v.accounts.len(),
                v.played_account_count(),
                v.ignored_folders.len(),
                v.licence_list.len(),
                v.exe_paths.len()
            );

            let session = SystemSession;
            let found = checks::blockers(
                &platform,
                v,
                &CheckOptions {
                    sync_roots: &sync_roots,
                    session: &session,
                    need_bytes: None,
                },
            );
            let blockers: Vec<String> = found
                .blockers
                .iter()
                .map(|b| {
                    serde_json::to_value(b)
                        .ok()
                        .and_then(|j| j.get("kind").and_then(|k| k.as_str()).map(str::to_string))
                        .unwrap_or_default()
                })
                .collect();
            println!(
                "    blockers: [{}]; game running {} ({:?}); Battle.net {:?}; drive unsupported {}; cloud {:?}; same user as desktop {:?}; elevated {:?}; free space known {}",
                blockers.join(", "),
                found.game.running,
                found.game.because,
                found.battle_net,
                found.drive.unsupported,
                found.drive.cloud,
                found.session.same_user_as_shell,
                found.session.elevated,
                found.free_bytes.is_some()
            );

            let st = status::evaluate(
                &platform,
                v,
                &StatusInput {
                    prefs: &prefs,
                    checks: &found,
                    now,
                },
            );
            let card = match &st.card {
                Card::LookOnly { reason, .. } => format!("lookOnly ({reason:?})"),
                Card::AccountQuestion { question, .. } => format!("accountQuestion ({question:?})"),
                other => other.kind_name().to_string(),
            };
            println!(
                "    card: {card}; actions {:?}; first run {:?}; main source {:?}; found from links {}; history {:?}, unfinished operations {}",
                st.actions,
                st.first_run_state,
                st.main_source,
                st.found_linked,
                st.history.health,
                st.history.unfinished.len()
            );
            println!("    statuses: {}", counts(st.rows.iter().map(|r| r.status)));
            // Class (CHARACTERS 8): counts only, no names.
            let chars: Vec<_> = v.accounts.iter().flat_map(|a| &a.characters).collect();
            let with_class = chars.iter().filter(|c| c.class_id.is_some()).count();
            let played_without = chars
                .iter()
                .filter(|c| c.class_id.is_none() && matches!(c.last_played, PlayTime::Played(_)))
                .count();
            println!(
                "    classes: {with_class} of {} characters have a class; {played_without} played characters have none",
                chars.len()
            );
            println!(
                "    characters per class number: {}",
                counts(chars.iter().filter_map(|c| c.class_id))
            );
            println!(
                "    K-classes: {}",
                counts(
                    st.links
                        .iter()
                        .map(|l| l.kind.map_or("account folder is a link", |k| k.label()))
                )
            );

            let effective = st
                .main
                .clone()
                .or_else(|| st.proposal.as_ref().map(|p| p.account_id.clone()));
            let groups = propose::login_groups(v, effective.as_ref());
            let mut yours = 0;
            let mut legacy = 0;
            let mut others: BTreeMap<u32, u32> = BTreeMap::new();
            for g in groups.values() {
                match g {
                    LoginGroup::Yours => yours += 1,
                    LoginGroup::Other(n) => *others.entry(*n).or_default() += 1,
                    LoginGroup::Legacy => legacy += 1,
                }
            }
            let mut line = format!("    login groups: yours {yours}");
            for (n, c) in &others {
                line.push_str(&format!(", other login {n}: {c}"));
            }
            if legacy > 0 {
                line.push_str(&format!(", old-style login: {legacy}"));
            }
            let merged = v
                .accounts
                .iter()
                .filter(|a| {
                    a.legacy_name.is_some()
                        && matches!(a.login, linkstone_scan::detect::LoginKey::Number(_))
                })
                .count();
            println!("{line}; old-style accounts merged into a numbered login: {merged}");

            for a in &v.accounts {
                let (count, source) = a.character_count();
                let b = a.play_buckets(now);
                let group = match groups.get(&a.id) {
                    Some(LoginGroup::Yours) => "yours".to_string(),
                    Some(LoginGroup::Other(n)) => format!("other login {n}"),
                    Some(LoginGroup::Legacy) => "old-style login".to_string(),
                    None => "?".to_string(),
                };
                let summary = match a.realm_summary() {
                    RealmSummary::Single(_) => "single",
                    RealmSummary::Many => "many",
                    RealmSummary::None => "none",
                };
                let last = match a.last_played {
                    PlayTime::Played(t) => {
                        format!("{} days ago", (now.as_second() - t.as_second()) / 86_400)
                    }
                    PlayTime::NotPlayedHere => "not played here".into(),
                    PlayTime::Unknown(r) => format!("unknown ({r:?})"),
                };
                let row = st.row(&a.id);
                let k = st
                    .links
                    .iter()
                    .find(|l| l.account == a.id)
                    .map_or("-", |l| {
                        l.kind.map_or("account folder is a link", |k| k.label())
                    });
                println!(
                    "    - {} [{}]: {} {:?}, reason {:?}, include {}, new {}; addon folder {}; characters {} ({}), folders {}, older folders {}; last played {}; \
                     30d {} / year {} / older {} / not here {} / unknown {}; bulk reset {}; realm summary {}; addon files {}",
                    label(v, &a.id.0),
                    group,
                    if row.is_some_and(|r| r.is_main) {
                        "MAIN"
                    } else {
                        "status"
                    },
                    row.map(|r| r.status),
                    row.and_then(|r| r.reason),
                    row.is_some_and(|r| r.include),
                    row.is_some_and(|r| r.is_new),
                    k,
                    count,
                    match source {
                        CountSource::GameList => "game list",
                        CountSource::Folders => "folders",
                    },
                    a.characters.len(),
                    a.older_folder_count(),
                    last,
                    b.last_30_days,
                    b.last_year,
                    b.older,
                    b.not_played_here,
                    b.unknown,
                    a.bulk_reset_suspected,
                    summary,
                    a.addon_data.files,
                );
            }
            match &st.proposal {
                Some(p) => println!(
                    "    proposal: {} ({:?}); warning {:?}; alternative {}",
                    label(v, &p.account_id.0),
                    p.reason,
                    p.warning,
                    p.alternative
                        .as_ref()
                        .map(|a| label(v, &a.0))
                        .unwrap_or("-".into())
                ),
                None => println!("    proposal: none"),
            }
        }
    }
}
