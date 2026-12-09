//! Scans this machine's real default locations (read-only) and prints an anonymised
//! summary: no character, realm or account folder names, no Battle.net numbers, no paths.
//! Run only with the owner's go-ahead: `cargo run -p linkstone-scan --example scan_summary`.

use jiff::Timestamp;
use linkstone_scan::detect::{
    CountSource, PlayTime, RealmSummary, SettingsTree, default_product_db_paths,
};
use linkstone_scan::propose::{self, LinkStates, LoginGroup};
use linkstone_scan::{Locations, ScanOptions, scan};

fn main() {
    let now = Timestamp::now();
    let locations = Locations {
        product_dbs: default_product_db_paths(),
        extra_roots: Vec::new(),
        preferences_dir: None,
    };
    let result = scan(&locations, &ScanOptions::new(now));

    println!("Linkstone scan summary (read-only, anonymised)");
    println!(
        "Install roots: {}; problems: {}",
        result.roots.len(),
        result.problems.len()
    );
    for p in &result.problems {
        let kind = match p {
            linkstone_scan::detect::ScanProblem::ProductDbUnreadable { .. } => {
                "a product list could not be read"
            }
            linkstone_scan::detect::ScanProblem::ProductDbDamaged { .. } => {
                "a product list is damaged"
            }
            linkstone_scan::detect::ScanProblem::ListedRootMissing { .. } => {
                "a listed install is missing"
            }
            linkstone_scan::detect::ScanProblem::NotWow { .. } => "a chosen folder is not WoW",
        };
        println!("  problem: {kind}");
    }
    if result.not_found() {
        println!("No World of Warcraft install found.");
        return;
    }

    // Sharing states come from the core in phase B; here every account counts as its own.
    let links = LinkStates::new();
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
                "    accounts {}; played accounts {}; folders that are not accounts {}; licence names listed {}",
                v.accounts.len(),
                v.played_account_count(),
                v.ignored_folders.len(),
                v.licence_list.len()
            );
            let proposal = propose::propose_main(v, &links, now);
            let main = proposal.as_ref().map(|p| p.account_id.as_str());
            let groups = propose::login_groups(v, main);
            let mut yours = 0;
            let mut legacy = 0;
            let mut others: std::collections::BTreeMap<u32, u32> = Default::default();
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
                .filter(|a| a.legacy_name.is_some() && a.licence_index == 1)
                .filter(|a| matches!(a.login, linkstone_scan::detect::LoginKey::Number(_)))
                .count();
            println!("{line}; old-style accounts merged into a numbered login: {merged}");
            let includes = main
                .map(|m| propose::default_include(v, &links, m, now))
                .unwrap_or_default();
            let label = |id: &str| -> String {
                match v.account(id) {
                    Some(a) if a.legacy_name.is_some() => {
                        format!("old-style account (licence index {})", a.licence_index)
                    }
                    Some(a) => a.licence_name.clone(),
                    None => "?".into(),
                }
            };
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
                let inc = includes.get(&a.id);
                println!(
                    "    - {} [{}]: characters {} ({}), folders {}, older folders {}; last played {}; \
                     30d {} / year {} / older {} / not here {} / unknown {}; bulk reset {}; realm summary {}; \
                     addon files {} ({:?}); folder is link {}; older backups {}; default include {}{}",
                    label(&a.id),
                    group,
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
                    a.addon_data.folder,
                    a.folder_is_link,
                    a.older_settings_backups,
                    inc.map(|i| i.include).unwrap_or(true),
                    inc.and_then(|i| i.reason)
                        .map(|r| format!(" ({r:?})"))
                        .unwrap_or_default()
                );
            }
            match &proposal {
                Some(p) => println!(
                    "    proposal: {} ({:?}); warning {:?}; alternative {}",
                    label(&p.account_id),
                    p.reason,
                    p.warning,
                    p.alternative.as_deref().map(label).unwrap_or("-".into())
                ),
                None => println!("    proposal: none"),
            }
        }
    }
}
