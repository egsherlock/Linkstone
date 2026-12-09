mod common;

use std::ffi::OsString;
use std::fs;

use common::*;
use linkstone_scan::codes::{Expansion, ForeverServers, LearnedPlaystyle, Playstyle, VersionCode};
use linkstone_scan::detect::{
    CountSource, LinkedPart, LoginKey, PickedFolder, Place, PlayBuckets, PlayTime, RealmSummary,
    ScanProblem, SettingsFolder, SettingsTree, UnknownReason, Version, resolve_picked_folder,
};
use rstest::rstest;

/// A Retail root with one version, scanned through a picked folder.
fn retail() -> (Fake, Root, Ver) {
    let fake = Fake::new();
    let root = fake.root("World of Warcraft", &[("wow", true, "12.1.7.71319")]);
    let v = root.version(VersionCode::Wow);
    (fake, root, v)
}

fn scan_root(fake: &Fake, root: &Root) -> linkstone_scan::Scan {
    fake.scan(vec![], vec![root.path.clone()])
}

fn names(v: &Version, account: &str) -> Vec<String> {
    v.account(account)
        .unwrap()
        .characters
        .iter()
        .map(|c| c.name.clone())
        .collect()
}

// ---------------------------------------------------------------- installs and versions

#[rstest]
fn every_product_code_and_folder(
    #[values(
        VersionCode::Wow,
        VersionCode::Wowt,
        VersionCode::Wowxptr,
        VersionCode::WowBeta,
        VersionCode::Wowdev,
        VersionCode::WowClassic,
        VersionCode::WowClassicPtr,
        VersionCode::WowClassicEra,
        VersionCode::WowClassicEraPtr,
        VersionCode::WowAnniversary,
        VersionCode::Wowf,
        VersionCode::WowClassicBeta,
        VersionCode::WowClassicTitan
    )]
    code: VersionCode,
) {
    let fake = Fake::new();
    let root = fake.root("World of Warcraft", &[(code.code(), true, "1.2.3.4")]);
    root.version(code);
    let db = fake.product_db(&[entry(code, &root.path, "9.9.9.9")]);
    let scan = fake.scan(vec![db], vec![]);
    let v = only_version(&scan);
    assert_eq!(v.code, code);
    assert_eq!(v.folder_name, OsString::from(code.folder()));
    assert!(v.live && !v.old_install && v.in_product_db && v.flavor_matches && v.exe_found);
    assert_eq!(v.build_version.as_deref(), Some("9.9.9.9"));
    assert_eq!(v.settings, SettingsTree::Present);
}

#[test]
fn all_versions_in_one_root_in_rail_order() {
    let fake = Fake::new();
    let rows: Vec<(&str, bool, &str)> = VersionCode::ALL
        .iter()
        .map(|c| (c.code(), true, "1.0.0.1"))
        .collect();
    let root = fake.root("World of Warcraft", &rows);
    for code in VersionCode::ALL.iter().rev() {
        root.version(*code);
    }
    let entries: Vec<_> = VersionCode::ALL
        .iter()
        .map(|c| entry(*c, &root.path, ""))
        .collect();
    let db = fake.product_db(&entries);
    let scan = fake.scan(vec![db], vec![]);
    let codes: Vec<VersionCode> = scan.versions().map(|v| v.code).collect();
    assert_eq!(codes, VersionCode::ALL.to_vec());
    // product.db had no build versions, so `.build.info`'s are used.
    assert!(
        scan.versions()
            .all(|v| v.build_version.as_deref() == Some("1.0.0.1"))
    );
    // Every id is distinct.
    let mut ids: Vec<&str> = scan.versions().map(|v| v.id.0.as_str()).collect();
    ids.dedup();
    assert_eq!(ids.len(), 13);
}

#[test]
fn root_found_only_through_build_info_from_a_picked_wtf_folder() {
    let fake = Fake::new();
    let root = fake.root(
        "Games #2/World of Warcraft",
        &[("wow", true, "12.1.7.71319")],
    );
    let v = root.version(VersionCode::Wow);
    let scan = fake.scan(vec![], vec![v.wtf()]);
    assert_eq!(scan.roots.len(), 1);
    assert!(scan.roots[0].picked && !scan.roots[0].in_product_db);
    let v = only_version(&scan);
    assert!(v.live && v.build_info_active && !v.in_product_db);
    assert_eq!(v.build_version.as_deref(), Some("12.1.7.71319"));
}

#[test]
fn picked_folder_resolution() {
    let (fake, root, v) = retail();
    for p in [
        root.path.clone(),
        v.path.clone(),
        v.wtf(),
        v.wtf().join("Account"),
    ] {
        assert_eq!(
            resolve_picked_folder(&fake.platform, &p),
            PickedFolder::Root(root.path.clone())
        );
    }
    assert_eq!(
        resolve_picked_folder(&fake.platform, fake.path()),
        PickedFolder::NotWow
    );
    let scan = fake.scan(vec![], vec![fake.path().to_path_buf()]);
    assert!(scan.not_found());
    assert!(matches!(scan.problems[0], ScanProblem::NotWow { .. }));
}

#[test]
fn old_install_is_found_but_marked() {
    let fake = Fake::new();
    let root = fake.root("Old WoW", &[("wow", false, "10.2.0.1")]);
    root.version(VersionCode::Wow);
    let scan = scan_root(&fake, &root);
    let v = only_version(&scan);
    assert!(v.old_install && !v.live);
    assert_eq!(scan.hidden_old_installs(), 1);
}

#[test]
fn product_db_and_picked_folder_are_one_root() {
    let (fake, root, _) = retail();
    let db = fake.product_db(&[entry(VersionCode::Wow, &root.path, "1")]);
    let scan = fake.scan(vec![db], vec![root.path.join("_retail_")]);
    assert_eq!(scan.roots.len(), 1);
    assert!(scan.roots[0].picked && scan.roots[0].in_product_db);
}

#[test]
fn damaged_product_db_degrades() {
    let (fake, root, _) = retail();
    let db = fake.path().join("product.db");
    fs::write(&db, [0x0a, 0xff, 0xff, 0xff, 0xff, 0x0f, 0x01, 0x02]).unwrap();
    let missing = fake.path().join("nowhere").join("product.db");
    let scan = fake.scan(vec![db, missing], vec![root.path.clone()]);
    assert_eq!(scan.problems.len(), 1);
    assert!(matches!(
        scan.problems[0],
        ScanProblem::ProductDbDamaged { .. }
    ));
    assert_eq!(scan.versions().count(), 1);
}

#[test]
fn listed_root_that_is_gone() {
    let fake = Fake::new();
    let gone = fake.path().join("Uninstalled");
    let db = fake.product_db(&[entry(VersionCode::Wow, &gone, "1")]);
    let scan = fake.scan(vec![db], vec![]);
    assert!(scan.not_found());
    assert!(matches!(
        scan.problems[0],
        ScanProblem::ListedRootMissing { .. }
    ));
}

#[test]
fn version_folder_without_flavor_or_listing_is_skipped() {
    let fake = Fake::new();
    let root = fake.root("World of Warcraft", &[]);
    fs::create_dir_all(root.path.join("_retail_").join("WTF")).unwrap();
    fs::create_dir_all(root.path.join("_dark_realm_")).unwrap();
    let scan = scan_root(&fake, &root);
    assert!(scan.not_found());
}

#[test]
fn classic_named_by_expansion() {
    let fake = Fake::new();
    let root = fake.root("World of Warcraft", &[]);
    root.version(VersionCode::WowClassic);
    root.version(VersionCode::WowClassicEra);
    let db = fake.product_db(&[
        entry(VersionCode::WowClassic, &root.path, "5.5.2.61234"),
        entry(VersionCode::WowClassicEra, &root.path, "1.15.8.1"),
    ]);
    let scan = fake.scan(vec![db], vec![]);
    let v: Vec<_> = scan.versions().collect();
    assert_eq!(v[0].expansion, Some(Expansion::MistsOfPandaria));
    assert_eq!(v[1].expansion, None);
}

#[test]
fn mac_bundle_and_arm64_exe_count_as_installed() {
    let fake = Fake::new();
    let root = fake.root("World of Warcraft", &[]);
    root.version_with(VersionCode::Wow, Some("World of Warcraft.app"), true);
    root.version_with(
        VersionCode::WowClassicEra,
        Some("wowclassic-ARM64.exe"),
        true,
    );
    root.version_with(VersionCode::WowAnniversary, None, true);
    let scan = scan_root(&fake, &root);
    // Anniversary has no exe and no listing: not a version.
    let found: Vec<_> = scan.versions().map(|v| (v.code, v.exe_found)).collect();
    assert_eq!(
        found,
        vec![(VersionCode::Wow, true), (VersionCode::WowClassicEra, true)]
    );
}

#[test]
fn never_launched_and_linked_settings_folders() {
    let fake = Fake::new();
    let root = fake.root("World of Warcraft", &[]);
    root.version_with(VersionCode::Wow, Some("Wow.exe"), false);
    let ptr = root.version_with(VersionCode::Wowt, Some("WowT.exe"), false);
    let elsewhere = fake.path().join("Elsewhere WTF");
    fs::create_dir_all(elsewhere.join("Account").join("1#1")).unwrap();
    dir_link(&fake, &elsewhere, &ptr.wtf());
    let scan = scan_root(&fake, &root);
    let v: Vec<_> = scan.versions().collect();
    assert_eq!(v[0].settings, SettingsTree::NeverLaunched);
    assert_eq!(v[1].settings, SettingsTree::Linked(LinkedPart::Wtf));
    assert!(v[1].accounts.is_empty());
}

#[test]
fn linked_account_folder_is_never_walked() {
    let (fake, root, v) = retail();
    let main = v.account("123456789#1");
    main.character("Argent Dawn", "Thunderhoof")
        .played(ago(1, 0));
    dir_link(
        &fake,
        &main.path,
        &v.wtf().join("Account").join("123456789#2"),
    );
    let scan = scan_root(&fake, &root);
    let v = only_version(&scan);
    let linked = v.account("123456789#2").unwrap();
    assert!(linked.folder_is_link);
    assert!(linked.characters.is_empty());
    assert_eq!(linked.addon_data.folder, SettingsFolder::Absent);
    assert_eq!(v.account("123456789#1").unwrap().characters.len(), 1);
}

#[test]
fn linked_settings_and_character_folders_are_recorded_not_followed() {
    let (fake, root, v) = retail();
    let main = v.account("1#1");
    main.addons(5);
    let other = v.account("1#2");
    dir_link(
        &fake,
        &main.path.join("SavedVariables"),
        &other.path.join("SavedVariables"),
    );
    let c = main.character("Argent Dawn", "Thunderhoof");
    c.played(ago(1, 0));
    fs::create_dir_all(other.path.join("Argent Dawn")).unwrap();
    dir_link(
        &fake,
        &c.path,
        &other.path.join("Argent Dawn").join("Thunderhoof"),
    );
    let scan = scan_root(&fake, &root);
    let v = only_version(&scan);
    let o = v.account("1#2").unwrap();
    assert_eq!(o.addon_data.folder, SettingsFolder::Link);
    assert_eq!(o.addon_data.files, 0);
    assert_eq!(
        o.characters[0].last_played,
        PlayTime::Unknown(UnknownReason::Link)
    );
    assert_eq!(o.skipped_links, 1);
    assert_eq!(v.account("1#1").unwrap().addon_data.files, 5);
}

// ---------------------------------------------------------------- accounts

#[test]
fn accounts_by_name_and_content() {
    let (fake, root, v) = retail();
    v.account("123456789#1");
    v.account("123456789#2");
    v.account("LEGACYNAME");
    v.account("123456789#2 - Copy");
    v.account("123456789#2.old");
    v.account("Backup");
    fs::create_dir_all(v.wtf().join("Account").join("EMPTYCAPS")).unwrap();
    fs::create_dir_all(v.wtf().join("Account").join("SavedVariables")).unwrap();
    fs::write(
        v.wtf()
            .join("Account")
            .join("SavedVariables")
            .join("Blizzard_X.lua"),
        b"",
    )
    .unwrap();
    let scan = scan_root(&fake, &root);
    let v = only_version(&scan);
    let ids: Vec<&str> = v.accounts.iter().map(|a| a.id.0.as_str()).collect();
    assert_eq!(ids, vec!["123456789#1", "LEGACYNAME", "123456789#2"]);
    let mut ignored: Vec<String> = v
        .ignored_folders
        .iter()
        .map(|n| n.to_string_lossy().into_owned())
        .collect();
    ignored.sort();
    assert_eq!(
        ignored,
        vec![
            "123456789#2 - Copy",
            "123456789#2.old",
            "Backup",
            "EMPTYCAPS"
        ]
    );
}

#[test]
fn licence_names_from_every_config_file() {
    let (fake, root, v) = retail();
    v.account("LEGACY");
    v.account("555#2");
    v.account("555#3");
    v.account("555#9");
    // The list sits only in an extra config file, as on the owner's install.
    v.account_list("Config-WoW2.wtf", "!LEGACY|WoW2|wow3");
    let scan = scan_root(&fake, &root);
    let v = only_version(&scan);
    let names: Vec<(&str, u32)> = v
        .accounts
        .iter()
        .map(|a| (a.licence_name.as_str(), a.licence_index))
        .collect();
    assert_eq!(
        names,
        vec![("LEGACY", 1), ("WoW2", 2), ("wow3", 3), ("WoW9", 9)]
    );
    assert_eq!(v.licence_list, vec!["LEGACY", "WoW2", "wow3"]);
    // The list ties the old-style account to login 555, which has no `#1` folder.
    assert_eq!(v.accounts[0].login, LoginKey::Number("555".into()));
    assert_eq!(v.accounts[0].legacy_name.as_deref(), Some("LEGACY"));
    assert_eq!(v.accounts[1].login, LoginKey::Number("555".into()));
}

#[test]
fn two_battle_net_numbers() {
    let (fake, root, v) = retail();
    v.account("111#1");
    v.account("111#2");
    v.account("222#1");
    let scan = scan_root(&fake, &root);
    let v = only_version(&scan);
    let logins: Vec<(&str, &LoginKey, &str)> = v
        .accounts
        .iter()
        .map(|a| (a.id.0.as_str(), &a.login, a.licence_name.as_str()))
        .collect();
    assert_eq!(logins[0].2, "WoW1");
    assert_eq!(logins[1].2, "WoW1");
    assert_ne!(logins[0].1, logins[1].1);
}

#[test]
fn damaged_config_and_list_files_degrade() {
    let (fake, root, v) = retail();
    let a = v.account("1#2");
    a.character("Silvermoon", "Fennwick").played(ago(2, 0));
    fs::write(
        v.wtf().join("Config.wtf"),
        [0u8, 159, 146, 150, 0xff, b'\n'],
    )
    .unwrap();
    fs::write(a.path.join("character-list-order.txt"), [0xffu8, 0, 1, 2]).unwrap();
    let scan = scan_root(&fake, &root);
    let v = only_version(&scan);
    let acc = v.account("1#2").unwrap();
    assert_eq!(acc.licence_name, "WoW2");
    assert_eq!(acc.listed_count, None);
    assert_eq!(acc.character_count(), (1, CountSource::Folders));
}

#[test]
fn never_played_licence() {
    let (fake, root, v) = retail();
    v.account("1#4");
    let with_cache = v.account("1#5");
    touch(&with_cache.path.join("cache.md5"), ago(3, 0));
    let scan = scan_root(&fake, &root);
    let v = only_version(&scan);
    let a = v.account("1#4").unwrap();
    assert!(a.characters.is_empty() && !a.has_game_files);
    assert_eq!(a.last_played, PlayTime::NotPlayedHere);
    assert_eq!(a.character_count(), (0, CountSource::Folders));
    let b = v.account("1#5").unwrap();
    assert!(b.has_game_files);
    assert_eq!(b.last_played, PlayTime::Played(ago(3, 0)));
    assert_eq!(v.played_account_count(), 1);
}

#[test]
fn older_settings_backups_are_counted_not_treated_as_realms() {
    let (fake, root, v) = retail();
    let a = v.account("1#1");
    a.addons(2);
    write(
        &a.path.join("SavedVariables_backup_20240101").join("X.lua"),
        b"",
        ago(500, 0),
    );
    write(
        &a.path.join("SavedVariables.old").join("X.lua"),
        b"",
        ago(500, 0),
    );
    let scan = scan_root(&fake, &root);
    let a = only_version(&scan).account("1#1").unwrap().clone();
    assert_eq!(a.older_settings_backups, 2);
    assert!(a.characters.is_empty());
    assert_eq!(a.addon_data.files, 2);
    assert_eq!(a.addon_data.folder, SettingsFolder::Real);
}

// ---------------------------------------------------------------- characters

#[test]
fn three_characters_on_one_realm() {
    let (fake, root, v) = retail();
    let a = v.account("1#3");
    a.character("Silvermoon", "Brisketh").played(ago(20, 0));
    a.character("Silvermoon", "Fennwick").played(ago(13, 0));
    a.character("Silvermoon", "Lunarae").played(ago(15, 0));
    a.list(&[0, 0, 0]);
    let scan = scan_root(&fake, &root);
    let v = only_version(&scan);
    let acc = v.account("1#3").unwrap();
    assert_eq!(names(v, "1#3"), vec!["Fennwick", "Lunarae", "Brisketh"]);
    assert_eq!(
        acc.realm_summary(),
        RealmSummary::Single(Place::Realm("Silvermoon".into()))
    );
    assert_eq!(acc.character_count(), (3, CountSource::GameList));
    assert_eq!(acc.last_played, PlayTime::Played(ago(13, 0)));
    assert_eq!(acc.top_characters().len(), 3);
}

#[test]
fn sixty_four_folders_over_thirty_eight_realms() {
    let (fake, root, v) = retail();
    let a = v.account("123456789#1");
    let realms: Vec<String> = (0..38).map(|i| format!("Realm {i:02}")).collect();
    for i in 0..64 {
        let c = a.character(&realms[i % 38], &format!("Char{i:02}"));
        // The whole roster's AddOns.txt written in one go at character select.
        c.addons_txt(ago(0, 3600 + (i as i64 % 4)));
        match i {
            0 => {
                c.played(ago(1, 0));
            }
            1 => {
                c.played(ago(6, 0));
            }
            2..=5 => {
                c.played(ago(40 + i as i64 * 20, 0));
            }
            _ => {}
        }
    }
    a.list(&[0; 64]);
    let scan = scan_root(&fake, &root);
    let acc = only_version(&scan).account("123456789#1").unwrap();
    assert_eq!(
        acc.play_buckets(now()),
        PlayBuckets {
            last_30_days: 2,
            last_year: 4,
            older: 0,
            not_played_here: 58,
            unknown: 0
        }
    );
    // AddOns.txt clusters never count as a bulk reset.
    assert!(!acc.bulk_reset_suspected);
    assert_eq!(acc.character_count(), (64, CountSource::GameList));
    assert_eq!(acc.older_folder_count(), 0);
    assert_eq!(acc.realm_summary(), RealmSummary::Many);
    let top: Vec<&str> = acc
        .top_characters()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(top, vec!["Char00", "Char01", "Char02"]);
    // Never-played characters sort last, by name.
    assert_eq!(acc.characters[6].name, "Char06");
    assert_eq!(acc.characters[6].last_played, PlayTime::NotPlayedHere);
}

#[test]
fn one_hundred_forty_folders_and_a_list_of_twenty_nine() {
    let (fake, root, v) = retail();
    let a = v.account("123456789#2");
    for i in 0..140 {
        let c = a.character(&format!("Realm {}", i % 30), &format!("Alt{i:03}"));
        if i < 29 {
            c.addons_txt(ago(10, i as i64 % 3));
            c.played(ago(20 + i as i64, 0));
        } else {
            c.addons_txt(ago(300, 0));
            c.played(ago(500 + i as i64, 0));
        }
    }
    a.list(&[0; 29]);
    let scan = scan_root(&fake, &root);
    let acc = only_version(&scan).account("123456789#2").unwrap();
    assert_eq!(acc.character_count(), (29, CountSource::GameList));
    assert_eq!(acc.characters.len(), 140);
    assert_eq!(acc.older_folder_count(), 111);
    assert_eq!(
        acc.characters
            .iter()
            .filter(|c| c.in_newest_addons_cluster)
            .count(),
        29
    );
    assert_eq!(acc.old_character_count(now()), 111);
    let listed = linkstone_scan::view::character_list(acc)
        .iter()
        .filter(|c| c.listed)
        .count();
    assert_eq!(listed, 29);
}

#[test]
fn bulk_reset_is_unknown_not_played() {
    let (fake, root, v) = retail();
    let a = v.account("1#1");
    for (i, name) in ["Ostara", "Ravelin", "Duskmantle", "Vexmoor"]
        .iter()
        .enumerate()
    {
        a.character("Draenor", name).played(ago(2, i as i64));
    }
    a.character("Draenor", "Pellawyn").played(ago(9, 0));
    // Two characters 10 s apart elsewhere are not a cluster.
    let b = v.account("1#2");
    b.character("Kazzak", "Grimtusk").played(ago(4, 0));
    b.character("Kazzak", "Embervale").played(ago(4, 10));
    b.character("Kazzak", "Mistweave").played(ago(4, 20));
    let scan = scan_root(&fake, &root);
    let v = only_version(&scan);
    let acc = v.account("1#1").unwrap();
    assert!(acc.bulk_reset_suspected);
    assert_eq!(acc.last_played, PlayTime::Played(ago(9, 0)));
    assert_eq!(acc.characters[0].name, "Pellawyn");
    assert_eq!(
        acc.characters
            .iter()
            .filter(|c| c.last_played == PlayTime::Unknown(UnknownReason::BulkReset))
            .count(),
        4
    );
    assert!(!v.account("1#2").unwrap().bulk_reset_suspected);
}

#[test]
fn all_characters_reset_leaves_the_account_unknown() {
    let (fake, root, v) = retail();
    let a = v.account("1#1");
    for name in ["A", "B", "C"] {
        a.character("Draenor", name).played(ago(2, 0));
    }
    let scan = scan_root(&fake, &root);
    let acc = only_version(&scan).account("1#1").unwrap();
    assert_eq!(acc.last_played, PlayTime::Unknown(UnknownReason::BulkReset));
    // No dated characters: the top list falls back to the undated ones.
    assert_eq!(acc.top_characters().len(), 3);
}

#[test]
fn future_times_are_unknown() {
    let (fake, root, v) = retail();
    let a = v.account("1#1");
    a.character("Draenor", "Ahead").played(ago(-3, 0));
    a.character("Draenor", "Behind").played(ago(3, 0));
    let scan = scan_root(&fake, &root);
    let acc = only_version(&scan).account("1#1").unwrap();
    assert_eq!(acc.last_played, PlayTime::Played(ago(3, 0)));
    assert_eq!(
        acc.characters[1].last_played,
        PlayTime::Unknown(UnknownReason::FutureDate)
    );
}

#[test]
fn only_logout_group_files_count() {
    let (fake, root, v) = retail();
    let a = v.account("1#1");
    a.character("Draenor", "Edited")
        .file("layout-local.txt", ago(100, 0))
        .file("macros-cache.txt", ago(1, 0))
        .file("bindings-cache.wtf", ago(1, 0))
        .file("layout-local.txt.old", ago(1, 0))
        .file("AddOns.txt", ago(1, 0));
    write(
        &a.character("Draenor", "SvOnly")
            .path
            .join("SavedVariables")
            .join("Thing.lua"),
        b"",
        ago(7, 0),
    );
    let scan = scan_root(&fake, &root);
    let acc = only_version(&scan).account("1#1").unwrap();
    let get = |n: &str| {
        acc.characters
            .iter()
            .find(|c| c.name == n)
            .unwrap()
            .last_played
    };
    assert_eq!(get("Edited"), PlayTime::Played(ago(100, 0)));
    assert_eq!(get("SvOnly"), PlayTime::Played(ago(7, 0)));
}

#[test]
fn top_characters_are_not_padded_with_unplayed_ones() {
    let (fake, root, v) = retail();
    let a = v.account("1#1");
    a.character("Kazzak", "Played").played(ago(5, 0));
    for n in ["Zed", "Amy", "Bob"] {
        a.character("Kazzak", n).addons_txt(ago(5, 0));
    }
    let scan = scan_root(&fake, &root);
    let acc = only_version(&scan).account("1#1").unwrap();
    let top: Vec<&str> = acc
        .top_characters()
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(top, vec!["Played"]);
    let all: Vec<&str> = acc.characters.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(all, vec!["Played", "Amy", "Bob", "Zed"]);
}

#[test]
fn odd_names_are_kept_exactly() {
    let fake = Fake::new();
    let root = fake.root("Jeux #1/World of Warcraft", &[("wow", true, "1")]);
    let v = root.version(VersionCode::Wow);
    let a = v.account("1#1");
    let realms = [
        "Aggra (Português)",
        "Zul'jin",
        "Area 52",
        "Гордунни",
        "Les Clairvoyants",
    ];
    let chars = ["Ærøn", "Кира", "Thrall", "Søren", "Éowyn"];
    for (i, (r, c)) in realms.iter().zip(chars).enumerate() {
        a.character(r, c).played(ago(i as i64 + 1, 0));
    }
    let scan = scan_root(&fake, &root);
    let acc = only_version(&scan).account("1#1").unwrap();
    for (i, c) in acc.characters.iter().enumerate() {
        assert_eq!(c.name, chars[i]);
        assert_eq!(c.place, Some(Place::Realm(realms[i].into())));
        assert_eq!(c.folder_name, OsString::from(chars[i]));
        assert!(c.path.is_dir(), "path opens as enumerated");
    }
}

// ---------------------------------------------------------------- Forever

fn forever() -> (Fake, Root, Ver) {
    let fake = Fake::new();
    let root = fake.root("World of Warcraft", &[("wowf", true, "1.60.1.71309")]);
    let v = root.version(VersionCode::Wowf);
    (fake, root, v)
}

#[test]
fn forever_one_numeric_folder_and_one_ruleset() {
    let (fake, root, v) = forever();
    let a = v.account("1#1");
    a.character("93", "Ashwin-Thorne").played(ago(3, 0));
    a.character("93", "Mara-Vell").played(ago(4, 0));
    a.list(&[136, 136]);
    let scan = scan_root(&fake, &root);
    let v = only_version(&scan);
    let acc = v.account("1#1").unwrap();
    assert_eq!(names(v, "1#1"), vec!["Ashwin Thorne", "Mara Vell"]);
    assert_eq!(
        acc.realm_summary(),
        RealmSummary::Single(Place::Playstyle(Playstyle::Pvp))
    );
    assert_eq!(
        acc.characters[0].folder_name,
        OsString::from("Ashwin-Thorne")
    );
}

#[rstest]
#[case::two_folders(&["93", "94"], &[136, 137])]
#[case::two_rulesets(&["93"], &[136, 138])]
#[case::unknown_ruleset(&["93"], &[999])]
#[case::no_list(&["93"], &[])]
fn forever_ambiguous_gives_no_playstyle(#[case] folders: &[&str], #[case] rulesets: &[u32]) {
    let (fake, root, v) = forever();
    let a = v.account("1#1");
    for (i, f) in folders.iter().enumerate() {
        a.character(f, &format!("Name-Number{i}"))
            .played(ago(i as i64 + 1, 0));
    }
    if !rulesets.is_empty() {
        a.list(rulesets);
    }
    let scan = scan_root(&fake, &root);
    let acc = only_version(&scan).account("1#1").unwrap();
    assert!(acc.characters.iter().all(|c| c.place.is_none()));
    assert_eq!(acc.realm_summary(), RealmSummary::None);
}

#[test]
fn forever_named_second_folder_never_shows_its_name() {
    let (fake, root, v) = forever();
    let a = v.account("1#1");
    a.character("93", "Ashwin-Thorne").played(ago(3, 0));
    a.character("Classic Beta PvE 2", "Ashwin")
        .addons_txt(ago(30, 0));
    a.list(&[137, 156]);
    let scan = scan_root(&fake, &root);
    let acc = only_version(&scan).account("1#1").unwrap();
    assert_eq!(
        acc.characters[0].place,
        Some(Place::Playstyle(Playstyle::Pve))
    );
    assert_eq!(acc.characters[1].place, None);
    assert_eq!(acc.realm_summary(), RealmSummary::Many);
}

#[test]
fn forever_folder_number_learned_from_an_unambiguous_account() {
    let (fake, root, v) = forever();
    let a = v.account("1#1");
    a.character("93", "Ashwin-Thorne").played(ago(3, 0));
    a.list(&[136]);
    let b = v.account("1#2");
    b.character("93", "Mara-Vell").played(ago(3, 0));
    b.character("94", "Cor-Dell").played(ago(4, 0));
    b.list(&[136, 137]);
    let scan = scan_root(&fake, &root);
    let b = only_version(&scan).account("1#2").unwrap();
    assert_eq!(
        b.characters[0].place,
        Some(Place::Playstyle(Playstyle::Pvp))
    );
    assert_eq!(b.characters[1].place, None);
}

fn forever_map(entries: &[(&str, LearnedPlaystyle)]) -> ForeverServers {
    let mut m = ForeverServers::new();
    let inner = m.entry("wowf".into()).or_default();
    for (k, v) in entries {
        inner.insert((*k).into(), *v);
    }
    m
}

#[test]
fn forever_learned_map_is_returned_for_saving() {
    let (fake, root, v) = forever();
    let a = v.account("1#1");
    a.character("93", "Ashwin-Thorne").played(ago(3, 0));
    a.list(&[136]);
    let scan = scan_root(&fake, &root);
    assert_eq!(
        scan.forever_servers,
        forever_map(&[("93", LearnedPlaystyle::Known(Playstyle::Pvp))])
    );
}

#[test]
fn forever_saved_map_settles_an_ambiguous_account() {
    let (fake, root, v) = forever();
    let a = v.account("1#1");
    a.character("93", "Mara-Vell").played(ago(3, 0));
    a.character("94", "Cor-Dell").played(ago(4, 0));
    a.list(&[136, 137]);
    let saved = forever_map(&[("93", LearnedPlaystyle::Known(Playstyle::Pvp))]);
    let scan = fake.scan_with(vec![], vec![root.path.clone()], saved.clone());
    let acc = only_version(&scan).account("1#1").unwrap();
    assert_eq!(
        acc.characters[0].place,
        Some(Place::Playstyle(Playstyle::Pvp))
    );
    assert_eq!(acc.characters[1].place, None);
    assert_eq!(scan.forever_servers, saved);
}

#[test]
fn forever_conflict_with_saved_map_drops_both() {
    let (fake, root, v) = forever();
    let a = v.account("1#1");
    a.character("93", "Ashwin-Thorne").played(ago(3, 0));
    a.list(&[136]);
    let saved = forever_map(&[
        ("93", LearnedPlaystyle::Known(Playstyle::Pve)),
        ("91", LearnedPlaystyle::Known(Playstyle::Rp)),
    ]);
    let scan = fake.scan_with(vec![], vec![root.path.clone()], saved);
    let acc = only_version(&scan).account("1#1").unwrap();
    assert_eq!(acc.characters[0].place, None);
    assert_eq!(
        scan.forever_servers,
        forever_map(&[
            ("93", LearnedPlaystyle::Conflict),
            ("91", LearnedPlaystyle::Known(Playstyle::Rp)),
        ])
    );
    // A conflict is never resolved by a later agreeing finding.
    let again = fake.scan_with(
        vec![],
        vec![root.path.clone()],
        scan.forever_servers.clone(),
    );
    assert_eq!(
        only_version(&again).account("1#1").unwrap().characters[0].place,
        None
    );
}

#[test]
fn mac_picked_folder_without_build_info() {
    let fake = Fake::new();
    let root = fake.path().join("World of Warcraft");
    let retail = root.join("_retail_");
    fs::create_dir_all(retail.join("World of Warcraft.app")).unwrap();
    write(
        &retail.join("WTF/Account/1#1/config-cache.wtf"),
        b"",
        ago(1, 0),
    );
    // A version folder with no WTF next to it is not enough on its own.
    fs::create_dir_all(fake.path().join("Other/_classic_")).unwrap();
    assert_eq!(
        resolve_picked_folder(&fake.platform, &retail.join("WTF")),
        PickedFolder::Root(root.clone())
    );
    assert_eq!(
        resolve_picked_folder(&fake.platform, &fake.path().join("Other")),
        PickedFolder::NotWow
    );
    let scan = fake.scan(vec![], vec![root.clone()]);
    let v = only_version(&scan);
    assert!(v.found_by_folder_only && !v.old_install && !v.live);
    assert_eq!(v.build_version, None);
    assert_eq!(v.accounts.len(), 1);
}

// ---------------------------------------------------------------- class (CHARACTERS 8)

fn config(class: &str) -> Vec<u8> {
    format!("SET lastCharacterIndex \"0\"\nSET EJLootClass \"{class}\"\nSET EJLootSpec \"0\"\n")
        .into_bytes()
}

fn classes_of(v: &Version, account: &str) -> Vec<(String, Option<u8>)> {
    let mut out: Vec<(String, Option<u8>)> = v
        .account(account)
        .unwrap()
        .characters
        .iter()
        .map(|c| (c.name.clone(), c.class_id))
        .collect();
    out.sort();
    out
}

/// One version with one character per value, scanned.
fn class_scan(code: VersionCode, build: &str, values: &[&str]) -> Vec<(String, Option<u8>)> {
    let fake = Fake::new();
    let root = fake.root("World of Warcraft", &[(code.code(), true, build)]);
    let v = root.version(code);
    let a = v.account("1#1");
    for (i, value) in values.iter().enumerate() {
        a.character("Realm", &format!("C{i:02}"))
            .config_cache(&config(value), ago(1 + i as i64, 0));
    }
    let scan = scan_root(&fake, &root);
    classes_of(only_version(&scan), "1#1")
}

#[test]
fn class_valid_values_per_version_family() {
    let all: Vec<String> = (1..=13).map(|i| i.to_string()).collect();
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    let got = |code, build| -> Vec<Option<u8>> {
        class_scan(code, build, &all)
            .into_iter()
            .map(|(_, c)| c)
            .collect()
    };
    let some = |ids: &[u8]| -> Vec<Option<u8>> {
        (1..=13u8).map(|i| ids.contains(&i).then_some(i)).collect()
    };
    let retail: Vec<u8> = (1..=13).collect();
    let original = [1, 2, 3, 4, 5, 7, 8, 9, 11];
    assert_eq!(got(VersionCode::Wow, "12.1.7.71319"), some(&retail));
    assert_eq!(got(VersionCode::Wowt, "12.2.0.71500"), some(&retail));
    assert_eq!(got(VersionCode::Wowf, "1.60.1.71309"), some(&original));
    assert_eq!(
        got(VersionCode::WowClassicEra, "1.15.9.71313"),
        some(&original)
    );
    assert_eq!(
        got(VersionCode::WowAnniversary, "2.5.6.71321"),
        some(&original)
    );
    assert_eq!(
        got(VersionCode::WowClassicTitan, "3.80.2.71312"),
        some(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 11])
    );
    assert_eq!(
        got(VersionCode::WowClassic, "5.5.4.71317"),
        some(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11])
    );
}

#[test]
fn class_invalid_values_give_none() {
    let bad = [
        "-1",
        "0",
        "14",
        "15",
        "16",
        "999",
        "",
        "warrior",
        "3.5",
        "99999999999999999999",
    ];
    for (name, class) in class_scan(VersionCode::Wow, "12.1.7.71319", &bad) {
        assert_eq!(class, None, "{name}");
    }
    // 12 (Demon Hunter) does not exist on Classic Era.
    let era = class_scan(
        VersionCode::WowClassicEra,
        "1.15.9.71313",
        &["12", "6", "10", "13"],
    );
    assert!(era.iter().all(|(_, c)| c.is_none()), "{era:?}");
}

#[test]
fn class_last_line_wins_and_line_endings_and_spacing() {
    let (fake, root, v) = retail();
    let a = v.account("1#1");
    a.character("Realm", "Twice")
        .config_cache(b"SET EJLootClass \"9\"\nSET EJLootClass \"3\"\n", ago(1, 0));
    a.character("Realm", "Crlf").config_cache(
        b"SET a \"1\"\r\nSET EJLootClass \"8\"\r\nSET b \"2\"\r\n",
        ago(2, 0),
    );
    a.character("Realm", "Lf")
        .config_cache(b"SET EJLootClass \"11\"", ago(3, 0));
    a.character("Realm", "Spaced")
        .config_cache(b"  set   ejlootclass   \" 2 \"  \n", ago(4, 0));
    a.character("Realm", "Missing")
        .config_cache(b"SET EJLootSpec \"62\"\n", ago(5, 0));
    a.character("Realm", "NoConfig").played(ago(6, 0));
    a.character("Realm", "Binary")
        .config_cache(&[0xff, 0x00, 0xfe, b'S', b'E', b'T'], ago(7, 0));
    let scan = scan_root(&fake, &root);
    let v = only_version(&scan);
    let got = classes_of(v, "1#1");
    let expect = [
        ("Binary", None),
        ("Crlf", Some(8)),
        ("Lf", Some(11)),
        ("Missing", None),
        ("NoConfig", None),
        ("Spaced", Some(2)),
        ("Twice", Some(3)),
    ];
    let expect: Vec<(String, Option<u8>)> =
        expect.iter().map(|(n, c)| (n.to_string(), *c)).collect();
    assert_eq!(got, expect);
}

#[test]
fn class_no_config_file_gives_none() {
    let (fake, root, v) = retail();
    // `played` writes an empty config-cache.wtf; a folder with only AddOns.txt has none.
    v.account("1#1")
        .character("Realm", "Unplayed")
        .addons_txt(ago(1, 0));
    let scan = scan_root(&fake, &root);
    assert_eq!(
        classes_of(only_version(&scan), "1#1"),
        vec![("Unplayed".to_string(), None)]
    );
}

#[test]
fn class_is_not_read_through_links() {
    let (fake, root, v) = retail();
    let a = v.account("1#1");
    a.character("Realm", "Real")
        .config_cache(&config("4"), ago(1, 0));
    // A character folder that is a link to a folder with a valid class.
    let elsewhere = fake.path().join("Elsewhere character");
    fs::create_dir_all(&elsewhere).unwrap();
    write(&elsewhere.join("config-cache.wtf"), &config("5"), ago(1, 0));
    dir_link(&fake, &elsewhere, &a.path.join("Realm").join("Linked"));
    // A config file that is a link (a file symbolic link, where this PC allows one).
    let target = fake.path().join("other-config.wtf");
    write(&target, &config("8"), ago(1, 0));
    let c = a.character("Realm", "FileLink");
    touch(&c.path.join("layout-local.txt"), ago(2, 0));
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(&target, c.path.join("config-cache.wtf")).is_ok();
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(&target, c.path.join("config-cache.wtf")).is_ok();
    let scan = scan_root(&fake, &root);
    let got = classes_of(only_version(&scan), "1#1");
    let class = |n: &str| got.iter().find(|(x, _)| x == n).map(|(_, c)| *c);
    assert_eq!(class("Real"), Some(Some(4)));
    assert_eq!(class("Linked"), Some(None), "{got:?}");
    if made {
        assert_eq!(class("FileLink"), Some(None), "{got:?}");
    } else {
        eprintln!("file symbolic links are not allowed here; that case was not run");
    }
}
