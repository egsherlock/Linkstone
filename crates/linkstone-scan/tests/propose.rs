mod common;

use common::*;
use linkstone_core::model::AccountId;
use linkstone_scan::codes::VersionCode;
use linkstone_scan::detect::{LoginKey, Version};
use linkstone_scan::propose::{
    self, AddonDataSize, ExistingSharing, Include, IncludeReason, LinkInput, LinkStates,
    LoginGroup, MainWarning, ProposalReason,
};

fn scanned(build: impl FnOnce(&Ver)) -> (Fake, linkstone_scan::Scan) {
    let fake = Fake::new();
    let root = fake.root("World of Warcraft", &[("wow", true, "12.1.7.71319")]);
    let v = root.version(VersionCode::Wow);
    build(&v);
    let scan = fake.scan(vec![], vec![root.path.clone()]);
    (fake, scan)
}

fn version(scan: &linkstone_scan::Scan) -> &Version {
    only_version(scan)
}

fn id(s: &str) -> AccountId {
    AccountId(s.into())
}

fn links(pairs: &[(&str, LinkInput)]) -> LinkStates {
    pairs.iter().map(|(k, v)| (id(k), v.clone())).collect()
}

fn shares(to: &str) -> LinkInput {
    LinkInput::SharesWith(id(to))
}

/// WoW1: 2 recent characters; WoW2: 5 old ones; WoW3: 1 recent; WoW4: never played.
fn four_accounts(v: &Ver) {
    let a = v.account("100#1");
    a.addons(40);
    a.character("Argent Dawn", "Thunderhoof").played(ago(1, 0));
    a.character("Kazzak", "Mistweave").played(ago(20, 0));
    let b = v.account("100#2");
    b.addons(30);
    for i in 0..5 {
        b.character("Draenor", &format!("Old{i}"))
            .played(ago(500 + i, 0));
    }
    let c = v.account("100#3");
    c.addons(35);
    c.character("Silvermoon", "Fennwick").played(ago(0, 60));
    v.account("100#4").addons(2);
}

#[test]
fn most_played_is_proposed() {
    let (_f, scan) = scanned(four_accounts);
    let p = propose::propose_main(version(&scan), &LinkStates::new(), now()).unwrap();
    assert_eq!(p.account_id.0, "100#1");
    assert_eq!(p.reason, ProposalReason::MostPlayed);
    assert_eq!(p.warning, None);
    assert_eq!(p.existing, ExistingSharing::None);
}

#[test]
fn the_account_others_share_is_proposed() {
    let (_f, scan) = scanned(four_accounts);
    let v = version(&scan);
    let l = links(&[("100#1", shares("100#3")), ("100#2", shares("100#3"))]);
    let p = propose::propose_main(v, &l, now()).unwrap();
    assert_eq!(p.account_id.0, "100#3");
    assert_eq!(p.reason, ProposalReason::AlreadyShared);
    assert_eq!(
        propose::check_main(v, &l, &id("100#1")),
        Some((MainWarning::OthersShareAnother, Some(id("100#3"))))
    );
}

#[test]
fn chains_resolve_and_loops_do_not() {
    let (_f, scan) = scanned(four_accounts);
    let v = version(&scan);
    let chain = links(&[("100#1", shares("100#2")), ("100#2", shares("100#3"))]);
    assert_eq!(
        propose::existing_sharing(v, &chain),
        ExistingSharing::One(id("100#3"))
    );
    let looped = links(&[("100#1", shares("100#2")), ("100#2", shares("100#1"))]);
    assert_eq!(propose::existing_sharing(v, &looped), ExistingSharing::None);
}

#[test]
fn two_mains_prefer_the_more_recently_played() {
    let (_f, scan) = scanned(four_accounts);
    let v = version(&scan);
    let l = links(&[("100#2", shares("100#1")), ("100#4", shares("100#3"))]);
    let p = propose::propose_main(v, &l, now()).unwrap();
    assert!(matches!(p.existing, ExistingSharing::Split(_)));
    assert_eq!(p.account_id.0, "100#3");
}

#[test]
fn warnings_for_a_weak_pick() {
    let (_f, scan) = scanned(four_accounts);
    let v = version(&scan);
    let none = LinkStates::new();
    assert_eq!(
        propose::check_main(v, &none, &id("100#4")),
        Some((MainWarning::NoCharacters, Some(id("100#1"))))
    );
    assert_eq!(propose::check_main(v, &none, &id("100#2")), None);
    assert_eq!(
        propose::addon_data_size(v, v.account("100#4").unwrap()),
        AddonDataSize::Little
    );
}

#[test]
fn little_addon_data_with_characters() {
    let (_f, scan) = scanned(|v| {
        let a = v.account("1#1");
        a.addons(40);
        a.character("Kazzak", "Main").played(ago(1, 0));
        let b = v.account("1#2");
        b.addons(3);
        b.character("Kazzak", "Alt").played(ago(2, 0));
        v.account("1#3");
    });
    let v = version(&scan);
    assert_eq!(
        propose::check_main(v, &LinkStates::new(), &id("1#2")),
        Some((MainWarning::LittleAddonData, Some(id("1#1"))))
    );
    assert_eq!(
        propose::addon_data_size(v, v.account("1#3").unwrap()),
        AddonDataSize::None
    );
}

#[test]
fn accounts_that_cannot_be_main_are_never_proposed() {
    let (_f, scan) = scanned(four_accounts);
    let v = version(&scan);
    let l = links(&[
        ("100#1", LinkInput::SharesOutside),
        ("100#3", LinkInput::Broken),
    ]);
    let p = propose::propose_main(v, &l, now()).unwrap();
    // 100#2 has five characters but all over a year old; 100#4 none: recent play wins.
    assert_eq!(p.account_id.0, "100#2");
}

#[test]
fn login_groups_follow_the_main() {
    let (_f, scan) = scanned(|v| {
        v.account("111#1");
        v.account("111#2");
        v.account("222#1");
        v.account("33#1");
        v.account("OLDLOGIN");
    });
    let v = version(&scan);
    let g = propose::login_groups(v, Some(&id("111#2")));
    assert_eq!(g[&id("111#1")], LoginGroup::Yours);
    assert_eq!(g[&id("33#1")], LoginGroup::Other(1));
    assert_eq!(g[&id("222#1")], LoginGroup::Other(2));
    assert_eq!(g[&id("OLDLOGIN")], LoginGroup::Legacy);
    let g = propose::login_groups(v, Some(&id("OLDLOGIN")));
    assert_eq!(g[&id("OLDLOGIN")], LoginGroup::Yours);
    assert_eq!(g[&id("111#1")], LoginGroup::Other(2));
}

#[test]
fn defaults_never_undo_existing_sharing() {
    let (_f, scan) = scanned(|v| {
        v.account("111#1")
            .character("Kazzak", "Main")
            .played(ago(1, 0));
        v.account("111#2")
            .character("Kazzak", "Dusty")
            .played(ago(800, 0));
        v.account("111#3")
            .character("Kazzak", "Dusty2")
            .played(ago(800, 0));
        v.account("222#1")
            .character("Kazzak", "Family")
            .played(ago(2, 0));
        v.account("222#2")
            .character("Kazzak", "Shared")
            .played(ago(900, 0));
        v.account("111#4");
        v.account("OLDLOGIN");
        v.account("111#5");
        v.account("111#6");
    });
    let v = version(&scan);
    let l = links(&[
        ("222#2", shares("111#1")),
        ("111#3", shares("111#1")),
        ("111#5", LinkInput::SharesOutside),
        ("111#6", LinkInput::Unusable),
    ]);
    let inc = propose::default_include(v, &l, &id("111#1"), now());
    let yes = Include {
        include: true,
        reason: None,
    };
    let no = |r| Include {
        include: false,
        reason: Some(r),
    };
    assert_eq!(inc[&id("111#1")], yes);
    assert_eq!(inc[&id("111#2")], no(IncludeReason::NotPlayedForAYear));
    assert_eq!(
        inc[&id("111#3")],
        yes,
        "old but already shared with the main"
    );
    assert_eq!(inc[&id("222#1")], no(IncludeReason::DifferentLogin));
    assert_eq!(
        inc[&id("222#2")],
        yes,
        "other login and old, but already shared"
    );
    assert_eq!(inc[&id("111#4")], yes, "a never-played licence is included");
    assert_eq!(inc[&id("OLDLOGIN")], no(IncludeReason::DifferentLogin));
    assert_eq!(inc[&id("111#5")], no(IncludeReason::SetUpByAnotherTool));
    assert_eq!(
        inc[&id("111#6")],
        no(IncludeReason::ManagedByAnotherProgram)
    );

    assert_eq!(
        propose::apply_preference(inc[&id("222#1")], Some(true), false),
        yes
    );
    assert_eq!(
        propose::apply_preference(inc[&id("111#4")], Some(false), false),
        no(IncludeReason::TurnedOff)
    );
    assert_eq!(propose::apply_preference(yes, Some(false), true), yes);
}

#[test]
fn linked_account_folder_starts_not_included() {
    let fake = Fake::new();
    let root = fake.root("World of Warcraft", &[("wow", true, "1")]);
    let v = root.version(VersionCode::Wow);
    let main = v.account("1#1");
    main.character("Kazzak", "Main").played(ago(1, 0));
    dir_link(&fake, &main.path, &v.wtf().join("Account").join("1#2"));
    let scan = fake.scan(vec![], vec![root.path.clone()]);
    let v = only_version(&scan);
    let inc = propose::default_include(v, &LinkStates::new(), &id("1#1"), now());
    assert_eq!(
        inc[&id("1#2")].reason,
        Some(IncludeReason::SetUpByAnotherTool)
    );
    let p = propose::propose_main(v, &LinkStates::new(), now()).unwrap();
    assert_eq!(p.account_id.0, "1#1");
}

#[test]
fn nothing_to_propose_without_accounts() {
    let (_f, scan) = scanned(|_| {});
    assert!(propose::propose_main(version(&scan), &LinkStates::new(), now()).is_none());
}

// ---------------------------------------------------------------- old-style accounts

fn login_of(v: &Version, id: &str) -> LoginKey {
    v.account(id).unwrap().login.clone()
}

#[test]
fn owners_setup_old_style_main_with_numbered_licences() {
    let (_f, scan) = scanned(|v| {
        v.account("OLDNAME")
            .character("Kazzak", "Main")
            .played(ago(1, 0));
        for n in 2..=7 {
            v.account(&format!("5550#{n}"));
        }
        v.account("7770#1");
        v.account("SECONDOLD");
        v.account_list("Config.wtf", "WoW1");
        v.account_list("Config-WoW2.wtf", "!OLDNAME|WoW2|WoW3|WoW4|WoW5|WoW6|WoW7");
    });
    let v = version(&scan);
    let old = v.account("OLDNAME").unwrap();
    assert_eq!(old.login, LoginKey::Number("5550".into()));
    assert_eq!(old.licence_index, 1);
    assert_eq!(old.licence_name, "OLDNAME");
    assert_eq!(old.legacy_name.as_deref(), Some("OLDNAME"));
    assert_eq!(
        login_of(v, "SECONDOLD"),
        LoginKey::Legacy("SECONDOLD".into())
    );

    let p = propose::propose_main(v, &LinkStates::new(), now()).unwrap();
    assert_eq!(p.account_id.0, "OLDNAME");
    let g = propose::login_groups(v, Some(&id("OLDNAME")));
    let yours = g.values().filter(|x| **x == LoginGroup::Yours).count();
    assert_eq!(yours, 7);
    assert_eq!(g[&id("7770#1")], LoginGroup::Other(1));
    assert_eq!(g[&id("SECONDOLD")], LoginGroup::Legacy);
    // Licence order inside the login: the old-style account comes first.
    assert_eq!(v.accounts[0].id.0, "OLDNAME");
}

#[test]
fn two_old_style_accounts_and_a_list_that_settles_it() {
    let (_f, scan) = scanned(|v| {
        v.account("5550#2");
        v.account("5550#3");
        v.account("OLDA");
        v.account("OLDB");
        v.account_list("Config.wtf", "!OLDA|WoW2|WoW3");
    });
    let v = version(&scan);
    assert_eq!(login_of(v, "OLDA"), LoginKey::Number("5550".into()));
    assert_eq!(login_of(v, "OLDB"), LoginKey::Legacy("OLDB".into()));
}

#[test]
fn two_old_style_accounts_without_a_list_are_not_merged() {
    let (_f, scan) = scanned(|v| {
        v.account("5550#2");
        v.account("OLDA");
        v.account("OLDB");
    });
    let v = version(&scan);
    assert_eq!(login_of(v, "OLDA"), LoginKey::Legacy("OLDA".into()));
    assert_eq!(login_of(v, "OLDB"), LoginKey::Legacy("OLDB".into()));
}

#[test]
fn one_old_style_account_and_one_login_without_wow1_merge() {
    let (_f, scan) = scanned(|v| {
        v.account("5550#2");
        v.account("7770#1");
        v.account("OLDA");
    });
    let v = version(&scan);
    assert_eq!(login_of(v, "OLDA"), LoginKey::Number("5550".into()));
    assert_eq!(v.account("OLDA").unwrap().licence_index, 1);
}

#[test]
fn a_login_with_its_own_wow1_keeps_old_style_apart() {
    let (_f, scan) = scanned(|v| {
        v.account("5550#1");
        v.account("5550#2");
        v.account("OLDA");
        v.account_list("Config.wtf", "!WoW1|WoW2");
    });
    let v = version(&scan);
    assert_eq!(login_of(v, "OLDA"), LoginKey::Legacy("OLDA".into()));
    let g = propose::login_groups(v, Some(&id("5550#1")));
    assert_eq!(g[&id("OLDA")], LoginGroup::Legacy);
}
