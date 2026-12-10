//! Link states, statuses, cards, checks and watch on the test kit's fake installs.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use linkstone_core::classify::Kind;
use linkstone_core::journal::{self, Journal, Phase, Record};
use linkstone_core::model::{AccountId, EncodedPath, OpId};
use linkstone_core::platform::{
    CloudProvider, Native, Platform, PlatformError, VolumeInfo, VolumeProbe,
};
use linkstone_core::restore::sha256_hex;
use linkstone_scan::checks::{
    self, Blocker, CheckOptions, Checks, FixedSession, RunningBecause, Session, SyncRoot,
};
use linkstone_scan::codes::VersionCode;
use linkstone_scan::detect::{Locations, Scan, ScanOptions, Version};
use linkstone_scan::links::LinkState;
use linkstone_scan::propose::{IncludeReason, ProposalReason};
use linkstone_scan::settings::{AccountPrefs, Preferences};
use linkstone_scan::status::{
    self, AccountQuestion, Card, CardAction, LinkThing, LookOnlyReason, Note, Reason, Status,
    StatusInput, VersionStatus,
};
use linkstone_scan::watch::Thing;
use linkstone_testkit::{Account as FakeAccount, FakeClock, FakeInstall, FakeProcesses};
use serde_json::json;

const MAIN: &str = "100#1";

fn id(s: &str) -> AccountId {
    AccountId(s.into())
}

fn platform() -> Platform {
    with_processes(Arc::new(FakeProcesses::new()))
}

fn with_processes(p: Arc<FakeProcesses>) -> Platform {
    let mut platform = Platform::native(p);
    platform.clock = Arc::new(FakeClock::default());
    platform
}

fn retail() -> (FakeInstall, linkstone_testkit::Version) {
    let install = FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    (install, v)
}

fn scan_of(platform: &Platform, install: &FakeInstall) -> Scan {
    linkstone_scan::scan(
        platform,
        &Locations {
            product_dbs: vec![],
            extra_roots: vec![install.root().to_path_buf()],
            preferences_dir: None,
        },
        &ScanOptions::new(Timestamp::now()),
    )
}

fn good_session() -> FixedSession {
    FixedSession(Session::normal())
}

fn checks_with(
    platform: &Platform,
    v: &Version,
    session: &FixedSession,
    roots: &[SyncRoot],
) -> Checks {
    checks::blockers(
        platform,
        v,
        &CheckOptions {
            sync_roots: roots,
            session,
            need_bytes: None,
        },
    )
}

fn evaluate_with(
    platform: &Platform,
    v: &Version,
    prefs: &Preferences,
    checks: &Checks,
) -> VersionStatus {
    status::evaluate(
        platform,
        v,
        &StatusInput {
            prefs,
            checks,
            now: Timestamp::now(),
        },
    )
}

/// Scan the install, check and evaluate its only version with `main` saved as the main.
fn eval(platform: &Platform, install: &FakeInstall, main: Option<&str>) -> (Scan, VersionStatus) {
    eval_prefs(platform, install, main, |_| {})
}

fn eval_prefs(
    platform: &Platform,
    install: &FakeInstall,
    main: Option<&str>,
    edit: impl FnOnce(&mut Preferences),
) -> (Scan, VersionStatus) {
    let scan = scan_of(platform, install);
    let v = scan.versions().next().expect("one version").clone();
    let mut prefs = Preferences::default();
    if let Some(m) = main {
        prefs.version_mut(&v.id).main = Some(m.into());
    }
    edit(&mut prefs);
    let c = checks_with(platform, &v, &good_session(), &[]);
    let st = evaluate_with(platform, &v, &prefs, &c);
    (scan, st)
}

fn row<'a>(st: &'a VersionStatus, account: &str) -> &'a status::Row {
    st.row(&id(account))
        .unwrap_or_else(|| panic!("no row for {account}"))
}

fn kind(st: &VersionStatus, account: &str) -> Option<Kind> {
    st.links
        .iter()
        .find(|l| l.account.0 == account)
        .and_then(|l| l.kind)
}

/// Open the version's journal (creating `Linkstone`), as the engine would.
fn journal(platform: &Platform, version: &Path) -> Journal {
    let dir = version.join("Linkstone");
    if !dir.exists() {
        std::fs::create_dir(&dir).unwrap();
    }
    Journal::open(platform.fs.clone(), platform.clock.clone(), &dir)
        .unwrap()
        .0
}

/// A committed share that left `units` linked to `main`.
fn linked_op(j: &Journal, main: &str, units: &[&str]) {
    let op = OpId::new();
    j.done(
        op,
        None,
        journal::steps::BEGIN,
        json!({"kind": "share", "main": main}),
    )
    .unwrap();
    for u in units {
        j.done(op, Some(EncodedPath::new(u)), "S5", json!({}))
            .unwrap();
    }
    j.done(op, None, journal::steps::COMMIT, json!({})).unwrap();
}

// ---------------------------------------------------------------- K-classes through status

#[test]
fn every_k_class_with_a_main() {
    let (install, v) = retail();
    let main = v.add_account(MAIN);
    v.add_account_without_settings("100#2"); // K0
    v.add_account("100#3"); // K1
    v.empty_settings_account("100#4"); // K2
    v.shared_account("100#5", &main); // K3
    v.outside_shared_account("100#6"); // K5
    v.broken_link_account("100#7"); // K6
    v.stray_file_account("100#8"); // K7
    v.account_folder_link("100#9", &main); // EX-09
    let (_, st) = eval(&platform(), &install, Some(MAIN));

    let expect = [
        (MAIN, Some(Kind::RealWithContent), Status::Main, None),
        ("100#2", Some(Kind::Absent), Status::NotLinked, None),
        (
            "100#3",
            Some(Kind::RealWithContent),
            Status::NotLinked,
            None,
        ),
        ("100#4", Some(Kind::RealEmpty), Status::NotLinked, None),
        ("100#5", Some(Kind::SharedWithMain), Status::Linked, None),
        (
            "100#6",
            Some(Kind::SharedOutside),
            Status::NotLinked,
            Some(Reason::OutsideFolder),
        ),
        (
            "100#7",
            Some(Kind::Broken),
            Status::NeedsFixing,
            Some(Reason::LinkBroke),
        ),
        ("100#8", Some(Kind::File), Status::NotLinked, None),
        (
            "100#9",
            None,
            Status::NotLinked,
            Some(Reason::SetUpByAnotherTool),
        ),
    ];
    for (account, k, s, reason) in expect {
        assert_eq!(kind(&st, account), k, "{account}");
        assert_eq!(row(&st, account).status, s, "{account}");
        assert_eq!(row(&st, account).reason, reason, "{account}");
    }
    assert_eq!(row(&st, "100#5").uses, vec![LinkThing::AddonSettings]);
    assert_eq!(row(&st, "100#7").broken, vec![LinkThing::AddonSettings]);
    // The broken one is the worst row, and the card says so.
    assert_eq!(
        st.card,
        Card::AccountQuestion {
            question: AccountQuestion::LinkBroke,
            account_id: id("100#7"),
            drive: None,
        }
    );
    assert_eq!(st.actions, vec![CardAction::Repair]);
}

#[test]
fn links_another_tool_made_name_the_main() {
    let (install, v) = retail();
    let main = v.add_account(MAIN);
    v.shared_account("100#2", &main);
    v.old_tool_shared_account("100#3", &main, "20240101");
    v.add_account("200#1"); // another login, its own settings
    let (scan, st) = eval(&platform(), &install, None);
    let p = st.proposal.clone().unwrap();
    assert_eq!(p.account_id, id(MAIN));
    assert_eq!(p.reason, ProposalReason::AlreadyShared);
    // Every link ends at one account: that is the main, evaluated as a set-up version.
    assert_eq!(st.main, Some(id(MAIN)));
    assert_eq!(st.main_source, Some(status::MainSource::InferredFromLinks));
    assert!(st.found_linked);
    assert_eq!(st.first_run_state, status::FirstRunState::Linked);
    assert_eq!(kind(&st, "100#2"), Some(Kind::SharedWithMain));
    assert_eq!(row(&st, MAIN).status, Status::Main);
    assert_eq!(row(&st, "100#2").status, Status::Linked);
    assert_eq!(row(&st, "100#3").status, Status::Linked);
    assert_eq!(row(&st, "200#1").status, Status::NotLinked);
    assert_eq!(row(&st, "200#1").reason, Some(Reason::DifferentLogin));
    assert!(
        matches!(st.card, Card::Linked { count: 3, .. }),
        "{:?}",
        st.card
    );
    // The leftover backup beside the old link is counted, never a realm.
    let v = scan.versions().next().unwrap();
    assert_eq!(v.account("100#3").unwrap().older_settings_backups, 1);
}

/// The real setup: one account and eight others an old script linked to it, no
/// preferences, no journal.
fn old_script_setup(v: &linkstone_testkit::Version) -> FakeAccount {
    let main = v.add_account(MAIN);
    for n in 2..=9 {
        v.old_tool_shared_account(format!("100#{n}"), &main, "20240101");
    }
    main
}

#[test]
fn an_old_script_setup_is_set_up_not_first_run() {
    let (install, v) = retail();
    old_script_setup(&v);
    let p = platform();
    // Before a main is chosen the links read K4 (to another account's folder).
    let scan = scan_of(&p, &install);
    let ver = scan.versions().next().unwrap();
    let pass1 = linkstone_scan::links::classify_accounts(&p, ver, None);
    assert_eq!(
        pass1
            .iter()
            .filter(|l| l.kind == Some(Kind::SharedWithAccount))
            .count(),
        8
    );
    let (_, st) = eval(&p, &install, None);
    assert_eq!(st.main_source, Some(status::MainSource::InferredFromLinks));
    assert_eq!(st.first_run_state, status::FirstRunState::Linked);
    assert!(st.found_linked);
    assert_eq!(
        st.rows.iter().filter(|r| r.status == Status::Main).count(),
        1
    );
    assert_eq!(
        st.rows
            .iter()
            .filter(|r| r.status == Status::Linked)
            .count(),
        8
    );
    assert!(
        st.rows.iter().all(|r| r.conditions.is_empty()),
        "{:?}",
        st.rows
    );
    assert!(
        matches!(st.card, Card::Linked { count: 9, .. }),
        "{:?}",
        st.card
    );
    assert_eq!(st.actions, vec![CardAction::CheckAgain]);
    // No journal, so no copy baseline: nothing can need an update.
    assert!(st.watch.as_ref().unwrap().main_changed.is_empty());
}

#[test]
fn an_old_script_setup_with_one_account_left_out() {
    let (install, v) = retail();
    old_script_setup(&v);
    v.add_account("100#10"); // played, never part of the old setup
    let (_, st) = eval(&platform(), &install, None);
    assert_eq!(st.main_source, Some(status::MainSource::InferredFromLinks));
    assert_eq!(row(&st, "100#10").status, Status::NotLinked);
    assert!(
        row(&st, "100#10")
            .conditions
            .contains(&status::Condition::NotLinked)
    );
    assert!(!row(&st, "100#10").is_new);
    assert_eq!(st.card, Card::NotLinked { count: 1 });
}

#[test]
fn a_chain_ending_at_one_account_names_it_the_main() {
    let (install, v) = retail();
    let main = v.add_account(MAIN);
    let middle = v.shared_account("100#3", &main);
    v.shared_account("100#2", &middle);
    let (_, st) = eval(&platform(), &install, None);
    assert_eq!(st.main, Some(id(MAIN)));
    assert_eq!(st.main_source, Some(status::MainSource::InferredFromLinks));
    assert_eq!(row(&st, "100#3").status, Status::Linked);
    assert_eq!(row(&st, "100#2").reason, Some(Reason::LinkedThroughAnother));
    assert!(matches!(st.card, Card::SmallFix { count: 1, .. }));
}

#[test]
fn links_to_two_accounts_are_two_mains_not_an_inference() {
    let (install, v) = retail();
    let a = v.add_account(MAIN);
    let b = v.add_account("100#2");
    v.shared_account("100#3", &a);
    v.shared_account("100#4", &b);
    let (_, st) = eval(&platform(), &install, None);
    assert_eq!(st.main, None);
    assert!(!st.found_linked);
    assert!(matches!(
        st.card,
        Card::LookOnly {
            reason: LookOnlyReason::TwoMains,
            ..
        }
    ));
}

#[test]
fn a_stray_link_outside_the_game_names_no_main() {
    let (install, v) = retail();
    v.add_account(MAIN);
    v.add_account("100#2");
    v.outside_shared_account("100#3");
    let (_, st) = eval(&platform(), &install, None);
    assert_eq!(st.main, None);
    assert_eq!(st.main_source, None);
    assert!(!st.found_linked);
    assert_eq!(st.card, Card::NotSetUp);
    assert!(st.rows.iter().all(|r| r.status != Status::Linked));
}

#[test]
fn a_saved_inferred_main_keeps_its_note() {
    let (install, v) = retail();
    old_script_setup(&v);
    let (_, st) = eval_prefs(&platform(), &install, Some(MAIN), |prefs| {
        for vp in prefs.versions.values_mut() {
            vp.main_found_from_links = true;
        }
    });
    assert_eq!(st.main_source, Some(status::MainSource::Preferences));
    assert!(st.found_linked);
    // A main picked by hand has no note.
    let (_, st) = eval(&platform(), &install, Some(MAIN));
    assert!(!st.found_linked);
}

#[test]
fn a_dismissed_question_stops_driving_the_card() {
    let (install, v) = retail();
    let main = v.add_account(MAIN);
    v.shared_account("100#2", &main);
    v.broken_link_account("100#3");
    let (_, st) = eval(&platform(), &install, Some(MAIN));
    assert!(matches!(
        st.card,
        Card::AccountQuestion {
            question: AccountQuestion::LinkBroke,
            ..
        }
    ));
    let (_, st) = eval_prefs(&platform(), &install, Some(MAIN), |prefs| {
        for vp in prefs.versions.values_mut() {
            vp.dismiss(&id("100#3"), AccountQuestion::LinkBroke);
        }
    });
    let r = row(&st, "100#3");
    assert!(r.dismissed);
    assert_eq!(r.status, Status::NotLinked);
    assert_eq!(r.reason, Some(Reason::LinkBroke));
    assert!(!r.conditions.contains(&status::Condition::Broken));
    assert!(
        matches!(st.card, Card::Linked { count: 2, .. }),
        "{:?}",
        st.card
    );
    // Dismissing a different kind of question changes nothing.
    let (_, st) = eval_prefs(&platform(), &install, Some(MAIN), |prefs| {
        for vp in prefs.versions.values_mut() {
            vp.dismiss(&id("100#3"), AccountQuestion::OutsideFolder);
        }
    });
    assert_eq!(row(&st, "100#3").status, Status::NeedsFixing);
}

/// Windows and macOS: the folder's case setting decides (EX-25). Linux asks no such
/// setting (every folder there is case-sensitive): names that differ only in case decide
/// instead, tested in `wine_prefix.rs`; here the setting is shown to change nothing.
#[test]
fn case_sensitive_or_unknown_account_folders_are_left_alone() {
    for answer in [Some(true), None] {
        let (install, v) = retail();
        let main = v.add_account(MAIN);
        v.shared_account("100#2", &main);
        let mut p = platform();
        p.volumes = Arc::new(FakeVolumes {
            unsupported: false,
            cloud: None,
            case_sensitive: answer,
        });
        if cfg!(target_os = "linux") {
            let (_, st) = eval(&p, &install, Some(MAIN));
            let r = row(&st, "100#2");
            assert_ne!(
                r.reason,
                Some(Reason::UnsupportedFolderSetting),
                "{answer:?}"
            );
            assert_eq!(r.status, Status::Linked, "{answer:?}");
            continue;
        }
        // Without a main: nobody can be the main, and each account says why.
        let (_, st) = eval(&p, &install, None);
        assert_eq!(st.main, None, "{answer:?}");
        for r in &st.rows {
            assert_eq!(
                r.reason,
                Some(Reason::UnsupportedFolderSetting),
                "{answer:?}"
            );
            assert!(!r.include);
        }
        // With a saved main: the main cannot be used.
        let (_, st) = eval(&p, &install, Some(MAIN));
        assert!(matches!(
            st.card,
            Card::LookOnly {
                reason: LookOnlyReason::MainUnusable,
                ..
            }
        ));
    }
}

#[test]
fn already_linked_accounts_are_included_whatever_their_login() {
    let (install, v) = retail();
    let main = v.add_account(MAIN);
    v.shared_account("200#1", &main); // another login, already linked
    v.add_account("300#1"); // another login, not linked
    let (_, st) = eval(&platform(), &install, Some(MAIN));
    assert_eq!(row(&st, "200#1").status, Status::Linked);
    assert!(row(&st, "200#1").include);
    assert!(!row(&st, "300#1").include);
    assert_eq!(row(&st, "300#1").reason, Some(Reason::DifferentLogin));
    let scan = scan_of(&platform(), &install);
    let v = scan.versions().next().unwrap();
    let links = linkstone_scan::links::classify_accounts(&platform(), v, Some(&id(MAIN)));
    let inputs = linkstone_scan::links::link_inputs(&links, Some(&id(MAIN)));
    let inc = linkstone_scan::propose::default_include(v, &inputs, &id(MAIN), Timestamp::now());
    assert!(inc[&id("200#1")].include);
    assert_eq!(
        inc[&id("300#1")].reason,
        Some(IncludeReason::DifferentLogin)
    );
}

#[test]
fn others_follow_a_different_account_warns_on_a_pick() {
    let (install, v) = retail();
    let main = v.add_account(MAIN);
    v.shared_account("100#2", &main);
    v.add_account("100#3");
    let scan = scan_of(&platform(), &install);
    let v = scan.versions().next().unwrap();
    let links = linkstone_scan::links::classify_accounts(&platform(), v, None);
    let inputs = linkstone_scan::links::link_inputs(&links, None);
    assert_eq!(
        linkstone_scan::propose::check_main(v, &inputs, &id("100#3")),
        Some((
            linkstone_scan::propose::MainWarning::OthersShareAnother,
            Some(id(MAIN))
        ))
    );
}

#[cfg(windows)]
#[test]
fn k8_volume_root_junction_is_managed_by_another_program() {
    let (install, v) = retail();
    v.add_account(MAIN);
    let root = linkstone_testkit::raw::nt_target(Path::new("C:\\"));
    v.raw_junction_account("100#2", &root, &[]);
    let (_, st) = eval(&platform(), &install, Some(MAIN));
    assert_eq!(kind(&st, "100#2"), Some(Kind::OtherReparse));
    assert_eq!(row(&st, "100#2").status, Status::NotLinked);
    assert_eq!(
        row(&st, "100#2").reason,
        Some(Reason::ManagedByAnotherProgram)
    );
}

#[test]
fn loops_and_links_to_files_are_broken() {
    let (install, v) = retail();
    v.add_account(MAIN);
    v.self_link_account("100#2");
    v.link_to_file_account("100#3");
    v.loop_accounts("100#4", "100#5");
    let (_, st) = eval(&platform(), &install, Some(MAIN));
    for a in ["100#2", "100#3", "100#4", "100#5"] {
        assert_eq!(kind(&st, a), Some(Kind::Broken), "{a}");
        assert_eq!(row(&st, a).status, Status::NeedsFixing, "{a}");
    }
}

#[test]
fn chain_through_another_account_is_a_small_fix() {
    let (install, v) = retail();
    let main = v.add_account(MAIN);
    let middle = v.shared_account("100#3", &main);
    v.shared_account("100#2", &middle);
    let (_, st) = eval(&platform(), &install, Some(MAIN));
    assert_eq!(kind(&st, "100#2"), Some(Kind::SharedWithAccount));
    assert_eq!(
        row(&st, "100#2").link,
        LinkState::LinkedThroughAnother(id("100#3"))
    );
    assert_eq!(row(&st, "100#2").reason, Some(Reason::LinkedThroughAnother));
    assert_eq!(
        st.card,
        Card::SmallFix {
            count: 1,
            account_ids: vec![id("100#2")]
        }
    );
}

#[test]
fn an_unplugged_drive_is_its_own_question() {
    let (install, v) = retail();
    v.add_account(MAIN);
    if !cfg!(windows) {
        return;
    }
    // A link to a drive letter that does not exist on this PC.
    let letter = ('D'..='Z')
        .rev()
        .find(|l| !Path::new(&format!("{l}:\\")).exists())
        .expect("a free drive letter");
    #[cfg(windows)]
    {
        let target = linkstone_testkit::raw::nt_target(Path::new(&format!(
            "{letter}:\\Games\\SavedVariables"
        )));
        v.raw_junction_account("100#2", &target, &[]);
    }
    let (_, st) = eval(&platform(), &install, Some(MAIN));
    assert_eq!(row(&st, "100#2").reason, Some(Reason::DriveNotConnected));
    assert_eq!(
        st.card,
        Card::AccountQuestion {
            question: AccountQuestion::UnpluggedDrive,
            account_id: id("100#2"),
            drive: Some(format!("{letter}:")),
        }
    );
}

// ---------------------------------------------------------------- the journal

#[test]
fn a_game_update_removed_links_linkstone_made() {
    let p = platform();
    let (install, v) = retail();
    let main = v.add_account(MAIN);
    v.empty_settings_account("100#2"); // the link became an empty folder (EX-06)
    v.add_account_without_settings("100#3"); // the link is gone (K0)
    v.add_account("100#4"); // played while unlinked (EX-07)
    let copy = v.add_account_without_settings("100#5"); // a copy of the main's (EX-17)
    std::fs::create_dir(copy.settings()).unwrap();
    for f in linkstone_testkit::ADDON_FILES {
        let bytes = std::fs::read(main.settings().join(f)).unwrap();
        std::fs::write(copy.settings().join(f), bytes).unwrap();
    }
    v.shared_account("100#6", &main);
    drop_journal(&p, &v, MAIN, &["100#2", "100#3", "100#4", "100#5", "100#6"]);
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert_eq!(row(&st, "100#2").reason, Some(Reason::GameUpdateUnlinked));
    assert_eq!(row(&st, "100#3").reason, Some(Reason::GameUpdateUnlinked));
    assert_eq!(row(&st, "100#4").reason, Some(Reason::PlayedWhileUnlinked));
    assert!(row(&st, "100#4").notes.contains(&Note::OwnAddonSettings));
    assert_eq!(row(&st, "100#5").reason, Some(Reason::OldCopy));
    assert_eq!(row(&st, "100#6").status, Status::Linked);
    assert_eq!(
        st.card,
        Card::PatchUnlinked {
            count: 2,
            account_ids: vec![id("100#2"), id("100#3")]
        }
    );
}

fn drop_journal(p: &Platform, v: &linkstone_testkit::Version, main: &str, units: &[&str]) {
    let j = journal(p, v.path());
    linked_op(&j, main, units);
}

#[test]
fn a_new_licence_since_the_last_link() {
    let p = platform();
    let (install, v) = retail();
    let main = v.add_account(MAIN);
    v.shared_account("100#2", &main);
    v.add_account_without_settings("100#3");
    drop_journal(&p, &v, MAIN, &["100#2"]);
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert!(row(&st, "100#3").is_new);
    assert_eq!(row(&st, "100#3").status, Status::NewNotLinked);
    assert_eq!(
        st.card,
        Card::NewAccount {
            account_id: id("100#3")
        }
    );

    // "Not now": no longer new, not linked, and the card is calm again.
    let (_, st) = eval_prefs(&p, &install, Some(MAIN), |prefs| {
        let vid = prefs.versions.keys().next().unwrap().clone();
        prefs.versions.get_mut(&vid).unwrap().accounts.insert(
            "100#3".into(),
            AccountPrefs {
                nickname: None,
                include: Some(false),
            },
        );
    });
    assert!(!row(&st, "100#3").is_new);
    assert_eq!(row(&st, "100#3").status, Status::NotLinked);
    assert_eq!(row(&st, "100#3").reason, Some(Reason::TurnedOff));
    assert!(matches!(st.card, Card::Linked { count: 2, .. }));
}

#[test]
fn the_main_comes_from_the_journal_when_preferences_are_lost() {
    let p = platform();
    let (install, v) = retail();
    let main = v.add_account(MAIN);
    v.shared_account("100#2", &main);
    drop_journal(&p, &v, MAIN, &["100#2"]);
    let (_, st) = eval(&p, &install, None);
    assert_eq!(st.main, Some(id(MAIN)));
    assert_eq!(st.main_source, Some(status::MainSource::History));
    assert_eq!(row(&st, MAIN).status, Status::Main);
}

#[test]
fn settings_reset_with_the_old_folder_beside() {
    let p = platform();
    let (install, v) = retail();
    v.add_account(MAIN);
    v.add_account_without_settings("100#2");
    drop_journal(&p, &v, MAIN, &["100#2"]);
    std::fs::create_dir(v.path().join("WTF_old")).unwrap();
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert_eq!(st.card, Card::SettingsReset);
    assert_eq!(row(&st, MAIN).status, Status::Main);
    assert_eq!(row(&st, "100#2").status, Status::NotLinked);
}

// ---------------------------------------------------------------- look only

fn assert_look_only(st: &VersionStatus, reason: LookOnlyReason) {
    match &st.card {
        Card::LookOnly { reason: r, .. } => assert_eq!(*r, reason),
        other => panic!("expected look-only {reason:?}, got {other:?}"),
    }
    for r in &st.rows {
        if r.is_main {
            assert_eq!(r.status, Status::Main);
        } else {
            assert_eq!(r.status, Status::NotChecked, "{:?}", r.account);
        }
    }
}

fn linked_pair() -> (FakeInstall, linkstone_testkit::Version, FakeAccount) {
    let (install, v) = retail();
    let main = v.add_account(MAIN);
    v.shared_account("100#2", &main);
    v.add_account("100#3");
    (install, v, main)
}

#[test]
fn look_only_two_mains() {
    let (install, v, _) = linked_pair();
    let other = v.account("100#3");
    v.shared_account("100#4", &other);
    let (_, st) = eval(&platform(), &install, Some(MAIN));
    assert_look_only(&st, LookOnlyReason::TwoMains);
    assert_eq!(st.actions, vec![CardAction::PickMain]);
    // Without a saved main, the same split is two mains too.
    let (_, st) = eval(&platform(), &install, None);
    assert_look_only(&st, LookOnlyReason::TwoMains);
}

#[test]
fn look_only_main_problems() {
    // The main's settings live outside the game (EX-08).
    let (install, v) = retail();
    v.outside_shared_account(MAIN);
    v.add_account("100#2");
    let (_, st) = eval(&platform(), &install, Some(MAIN));
    assert_look_only(&st, LookOnlyReason::MainKeptOutside);

    // The main's settings link is broken.
    let (install, v) = retail();
    v.broken_link_account(MAIN);
    v.add_account("100#2");
    let (_, st) = eval(&platform(), &install, Some(MAIN));
    assert_look_only(&st, LookOnlyReason::MainFolderMissing);
    assert_eq!(st.card.severity(), 3);

    // The main's folder is gone while others still point at where it was.
    let (install, v) = retail();
    v.add_account_without_settings(MAIN);
    v.broken_link_account("100#2");
    let (_, st) = eval(&platform(), &install, Some(MAIN));
    assert_look_only(&st, LookOnlyReason::MainFolderMissing);

    // The main's whole account folder is a link (EX-09).
    let (install, v) = retail();
    let real = v.add_account("100#2");
    v.account_folder_link(MAIN, &real);
    let (_, st) = eval(&platform(), &install, Some(MAIN));
    assert_look_only(&st, LookOnlyReason::MainUnusable);

    // The main shares another account's settings.
    let (install, v) = retail();
    let real = v.add_account("100#2");
    v.shared_account(MAIN, &real);
    let (_, st) = eval(&platform(), &install, Some(MAIN));
    assert_look_only(&st, LookOnlyReason::MainLinkedToAccount);
}

#[test]
fn look_only_history_damaged_newer_and_unfinished() {
    let p = platform();
    // Damaged middle line (CR-03).
    let (install, v, _) = linked_pair();
    drop_journal(&p, &v, MAIN, &["100#2"]);
    let path = v.path().join("Linkstone").join("journal.jsonl");
    let mut text = std::fs::read_to_string(&path).unwrap();
    let first_end = text.find('\n').unwrap() + 1;
    text.insert_str(first_end, "{garbage}\n");
    std::fs::write(&path, text).unwrap();
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert_look_only(&st, LookOnlyReason::HistoryDamaged);
    assert_eq!(st.actions, vec![CardAction::CopyReport]);

    // A record from a newer Linkstone (CR-07).
    let (install, v, _) = linked_pair();
    drop_journal(&p, &v, MAIN, &["100#2"]);
    let path = v.path().join("Linkstone").join("journal.jsonl");
    let newer = Record {
        v: 99,
        seq: 100,
        op: OpId::new(),
        unit: None,
        step: "future".into(),
        phase: Phase::Done,
        ts: "2026-12-09T12:00:00Z".into(),
        data: json!({}),
    };
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str(&journal::encode_line(&newer).unwrap());
    text.push('\n');
    std::fs::write(&path, text).unwrap();
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert_look_only(&st, LookOnlyReason::NewerHistory);

    // An interrupted change waiting for recovery.
    let (install, v, _) = linked_pair();
    {
        let j = journal(&p, v.path());
        let op = OpId::new();
        j.done(
            op,
            None,
            journal::steps::BEGIN,
            json!({"kind": "share", "main": MAIN}),
        )
        .unwrap();
        j.intent(op, Some(EncodedPath::new("100#3")), "S2", json!({}))
            .unwrap();
    }
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert_look_only(&st, LookOnlyReason::WaitingToTidy);
}

#[test]
fn look_only_other_window_and_other_user() {
    let p = platform();
    let (install, v, _) = linked_pair();
    drop_journal(&p, &v, MAIN, &["100#2"]);
    let held = journal(&p, v.path());
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert_look_only(&st, LookOnlyReason::OtherWindow);
    drop(held);
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert!(!st.look_only(), "{:?}", st.card);

    let scan = scan_of(&p, &install);
    let ver = scan.versions().next().unwrap();
    let other_user = FixedSession(Session {
        same_user_as_shell: Some(false),
        elevated: Some(true),
        ..Session::normal()
    });
    let c = checks_with(&p, ver, &other_user, &[]);
    assert!(c.blockers.contains(&Blocker::OtherWindowsUser));
    let mut prefs = Preferences::default();
    prefs.version_mut(&ver.id).main = Some(MAIN.into());
    let st = evaluate_with(&p, ver, &prefs, &c);
    assert_look_only(&st, LookOnlyReason::OtherWindowsUser);
}

#[test]
fn look_only_moved_folders() {
    let p = platform();
    // Restore points replaced by a link (EX-21).
    let (install, v, _) = linked_pair();
    std::fs::create_dir(v.path().join("Linkstone")).unwrap();
    let elsewhere = install.elsewhere().join("restore points");
    std::fs::create_dir(&elsewhere).unwrap();
    linkstone_testkit::tree::junction(
        install.guard(),
        &v.path().join("Linkstone").join("restore-points"),
        &elsewhere,
    );
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert_look_only(&st, LookOnlyReason::RestorePointsMoved);

    // `WTF\Account` replaced by a link (EX-10), on a second version folder.
    let (install, _v) = retail();
    let outside = install.elsewhere().join("Account");
    std::fs::create_dir(&outside).unwrap();
    let wtf2 = install.root().join("_ptr_");
    std::fs::create_dir(&wtf2).unwrap();
    std::fs::write(wtf2.join(".flavor.info"), "Product Flavor!STRING:0\nwowt\n").unwrap();
    std::fs::write(wtf2.join("WowT.exe"), b"").unwrap();
    std::fs::create_dir(wtf2.join("WTF")).unwrap();
    linkstone_testkit::tree::junction(install.guard(), &wtf2.join("WTF").join("Account"), &outside);
    let scan = scan_of(&p, &install);
    let ptr = scan
        .versions()
        .find(|x| x.code == VersionCode::Wowt)
        .unwrap();
    let c = checks_with(&p, ptr, &good_session(), &[]);
    assert!(c.moved_by_another_tool);
    assert!(c.blockers.contains(&Blocker::MovedByAnotherTool));
    let st = evaluate_with(&p, ptr, &Preferences::default(), &c);
    assert_look_only(&st, LookOnlyReason::MovedByAnotherTool);
}

/// The real volume facts, with chosen answers for link support and cloud placeholders.
struct FakeVolumes {
    unsupported: bool,
    cloud: Option<CloudProvider>,
    /// `Some(answer)` for every account folder, `None` for "cannot tell".
    case_sensitive: Option<bool>,
}

impl VolumeProbe for FakeVolumes {
    fn volume(&self, path: &Path) -> Result<VolumeInfo, PlatformError> {
        let mut v = Native::default().volume(path)?;
        if self.unsupported {
            v.fs_name = "exFAT".into();
            v.supports_links = false;
        }
        Ok(v)
    }
    fn free_space(&self, path: &Path) -> Result<u64, PlatformError> {
        Native::default().free_space(path)
    }
    fn cloud_sync(&self, _path: &Path) -> Option<CloudProvider> {
        self.cloud
    }
    fn case_sensitive_dir(&self, path: &Path) -> Result<bool, PlatformError> {
        match self.case_sensitive {
            Some(answer) => Ok(answer),
            None => Err(PlatformError::new(
                "case_sensitive_dir",
                Some(path),
                linkstone_core::platform::PlatformErrorKind::Unsupported,
                None,
            )),
        }
    }
}

#[test]
fn look_only_drives_and_cloud_folders() {
    let (install, _v, _) = linked_pair();
    let mut p = platform();
    p.volumes = Arc::new(FakeVolumes {
        unsupported: true,
        cloud: None,
        case_sensitive: Some(false),
    });
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert_look_only(&st, LookOnlyReason::UnsupportedDrive);

    p.volumes = Arc::new(FakeVolumes {
        unsupported: false,
        cloud: Some(CloudProvider::Dropbox),
        case_sensitive: Some(false),
    });
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert_look_only(&st, LookOnlyReason::CloudFolder);
    assert!(matches!(&st.card, Card::LookOnly { cloud_service: Some(s), .. } if s == "Dropbox"));

    // A known sync root above the game folder, with no placeholder attributes.
    let p = platform();
    let scan = scan_of(&p, &install);
    let ver = scan.versions().next().unwrap();
    let roots = [SyncRoot {
        provider: CloudProvider::OneDrive,
        path: install.test_dir().path().to_path_buf(),
    }];
    let c = checks_with(&p, ver, &good_session(), &roots);
    assert_eq!(
        c.blockers,
        vec![Blocker::CloudFolder {
            service: Some("OneDrive".into())
        }]
    );
}

#[test]
fn not_enough_space_is_a_blocker() {
    let (install, _v, _) = linked_pair();
    let p = platform();
    let scan = scan_of(&p, &install);
    let ver = scan.versions().next().unwrap();
    let session = good_session();
    let c = checks::blockers(
        &p,
        ver,
        &CheckOptions {
            sync_roots: &[],
            session: &session,
            need_bytes: Some(u64::MAX),
        },
    );
    assert!(matches!(
        c.blockers.as_slice(),
        [Blocker::NotEnoughSpace {
            needed_bytes: u64::MAX,
            ..
        }]
    ));
    let json = serde_json::to_value(&c.blockers[0]).unwrap();
    assert_eq!(json["kind"], "notEnoughSpace");
    assert!(json.get("neededBytes").is_some());
}

// ---------------------------------------------------------------- game running

#[test]
fn game_running_by_file_identity_not_by_name() {
    let install = FakeInstall::new();
    install.version("_retail_", "wow", "Wow.exe");
    install.version("_forever_", "wowf", "Wow.exe");
    let procs = Arc::new(FakeProcesses::new());
    let p = with_processes(procs.clone());
    let scan = scan_of(&p, &install);
    let retail = scan
        .versions()
        .find(|v| v.code == VersionCode::Wow)
        .unwrap();
    let forever = scan
        .versions()
        .find(|v| v.code == VersionCode::Wowf)
        .unwrap();
    assert!(!checks::game_running(&p, retail).running);

    // Retail's exe is running: Forever, with the same exe name, is not.
    procs.set(vec![FakeProcesses::process(
        install.root().join("_retail_").join("Wow.exe"),
    )]);
    let g = checks::game_running(&p, retail);
    assert_eq!(
        (g.running, g.because),
        (true, Some(RunningBecause::SameFile))
    );
    assert!(!checks::game_running(&p, forever).running);

    // Reached through a link to the game folder: still the same file (I-1).
    let link = install.elsewhere().join("WoW link");
    linkstone_testkit::tree::junction(install.guard(), &link, install.root());
    procs.set(vec![FakeProcesses::process(
        link.join("_forever_").join("Wow.exe"),
    )]);
    assert!(checks::game_running(&p, forever).running);
    assert!(!checks::game_running(&p, retail).running);

    // A game-named process whose path cannot be read counts for both (LK-03).
    procs.set(vec![FakeProcesses::unreadable("WOW.EXE")]);
    assert_eq!(
        checks::game_running(&p, retail).because,
        Some(RunningBecause::UnreadablePath)
    );
    assert!(checks::game_running(&p, forever).running);
    procs.set(vec![FakeProcesses::unreadable("notepad.exe")]);
    assert!(!checks::game_running(&p, retail).running);

    // The process list itself fails: fail safe.
    procs.then_fail();
    assert_eq!(
        checks::game_running(&p, retail).because,
        Some(RunningBecause::ProbeFailed)
    );
    // Running is a blocker, never a look-only state.
    procs.set(vec![FakeProcesses::process(
        install.root().join("_retail_").join("Wow.exe"),
    )]);
    let c = checks_with(&p, retail, &good_session(), &[]);
    assert_eq!(c.blockers, vec![Blocker::GameRunning]);
}

#[test]
fn any_image_inside_the_versions_app_bundle_is_the_game() {
    // MAC.md 7: an image anywhere inside `<version>/World of Warcraft.app`, judged by the
    // bundle's identity. Runs on every OS through real folders.
    let install = FakeInstall::new();
    install.version("_retail_", "wow", "Wow.exe");
    install.version("_classic_", "wow_classic", "WowClassic.exe");
    let g = install.guard();
    let bundle = install
        .root()
        .join("_retail_")
        .join("World of Warcraft.app");
    for d in [
        bundle.clone(),
        bundle.join("Contents"),
        bundle.join("Contents").join("MacOS"),
        bundle.join("Contents").join("Frameworks"),
    ] {
        linkstone_testkit::tree::mkdir(g, &d);
    }
    let inner = bundle
        .join("Contents")
        .join("MacOS")
        .join("World of Warcraft");
    let helper = bundle
        .join("Contents")
        .join("Frameworks")
        .join("Crash Reporter");
    linkstone_testkit::tree::write(g, &inner, b"");
    linkstone_testkit::tree::write(g, &helper, b"");
    let procs = Arc::new(FakeProcesses::new());
    let p = with_processes(procs.clone());
    let scan = scan_of(&p, &install);
    let retail = scan
        .versions()
        .find(|v| v.code == VersionCode::Wow)
        .unwrap();
    let classic = scan
        .versions()
        .find(|v| v.code == VersionCode::WowClassic)
        .unwrap();
    assert!(retail.exe_paths.contains(&inner));

    procs.set(vec![FakeProcesses::process(helper.clone())]);
    let g = checks::game_running(&p, retail);
    assert_eq!(
        (g.running, g.because),
        (true, Some(RunningBecause::SameFile))
    );
    assert!(!checks::game_running(&p, classic).running);

    // Reached through a link to the game folder: still inside the same bundle (I-1).
    let link = install.elsewhere().join("WoW link");
    linkstone_testkit::tree::junction(install.guard(), &link, install.root());
    procs.set(vec![FakeProcesses::process(
        link.join("_retail_")
            .join("World of Warcraft.app")
            .join("Contents")
            .join("Frameworks")
            .join("Crash Reporter"),
    )]);
    assert!(checks::game_running(&p, retail).running);

    // A file beside the bundle, or in a folder that only looks like one, is not.
    let beside = install.root().join("_retail_").join("Other.app");
    linkstone_testkit::tree::mkdir(install.guard(), &beside);
    linkstone_testkit::tree::write(install.guard(), &beside.join("x"), b"");
    procs.set(vec![FakeProcesses::process(beside.join("x"))]);
    assert!(!checks::game_running(&p, retail).running);
}

#[test]
fn a_wine_game_blocks_like_any_running_game() {
    let (install, _v) = retail();
    let procs = Arc::new(FakeProcesses::new());
    let p = with_processes(procs.clone());
    let scan = scan_of(&p, &install);
    let v = scan.versions().next().unwrap();
    procs.set(vec![FakeProcesses::wine_program(
        r"C:\Program Files (x86)\World of Warcraft\_retail_\Wow.exe",
    )]);
    let c = checks_with(&p, v, &good_session(), &[]);
    assert_eq!(c.blockers, vec![Blocker::GameRunning]);
    assert_eq!(c.game.because, Some(RunningBecause::ProgramName));
}

// ---------------------------------------------------------------- watch

fn copy_op(j: &Journal, unit: &str, file: &str, source: &str, before: Option<&str>, written: &str) {
    let op = OpId::new();
    j.done(
        op,
        None,
        journal::steps::BEGIN,
        json!({"kind": "update", "main": MAIN}),
    )
    .unwrap();
    let u = || Some(EncodedPath::new(unit));
    j.done(
        op,
        u(),
        "C0",
        json!({"thing": "keybinds", "file": file, "sourceSha256": source, "targetSha256": before}),
    )
    .unwrap();
    j.done(
        op,
        u(),
        "C3",
        json!({"thing": "keybinds", "file": file, "sha256": written}),
    )
    .unwrap();
    j.done(op, None, journal::steps::COMMIT, json!({})).unwrap();
}

#[test]
fn watch_detects_a_changed_main_file_by_hash_only() {
    let p = platform();
    let (install, v) = retail();
    let main = v.add_account(MAIN);
    let alt = v.shared_account("100#2", &main);
    let file = "bindings-cache.wtf";
    let main_bytes = std::fs::read(main.path().join(file)).unwrap();
    let h = sha256_hex(&main_bytes);
    std::fs::write(alt.path().join(file), &main_bytes).unwrap();
    {
        let j = journal(&p, v.path());
        linked_op(&j, MAIN, &["100#2"]);
        copy_op(&j, "100#2", file, &h, None, &h);
    }
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert_eq!(row(&st, "100#2").status, Status::Linked);
    assert!(row(&st, "100#2").uses.contains(&LinkThing::Keybinds));

    // The game rewrites the file with the same bytes at logout: not a change (CP-14).
    std::fs::write(main.path().join(file), &main_bytes).unwrap();
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert_eq!(row(&st, "100#2").status, Status::Linked);
    assert!(matches!(st.card, Card::Linked { .. }));

    // Different bytes: "Your main's keybinds changed" + Update.
    std::fs::write(main.path().join(file), b"bind X CHANGED\n").unwrap();
    let (_, st) = eval(&p, &install, Some(MAIN));
    assert_eq!(row(&st, "100#2").status, Status::NeedsUpdate);
    assert_eq!(row(&st, "100#2").needs_update, vec![LinkThing::Keybinds]);
    assert_eq!(
        st.card,
        Card::MainChanged {
            things: vec![LinkThing::Keybinds],
            count: 1
        }
    );
    assert_eq!(st.actions, vec![CardAction::Update]);
    assert_eq!(
        st.watch.as_ref().unwrap().main_changed,
        vec![Thing::Keybinds]
    );
}

#[test]
fn watch_counts_copies_changed_back() {
    let p = platform();
    let (install, v) = retail();
    let main = v.add_account(MAIN);
    let alt = v.shared_account("100#2", &main);
    let file = "bindings-cache.wtf";
    let main_bytes = std::fs::read(main.path().join(file)).unwrap();
    let h = sha256_hex(&main_bytes);
    let server = sha256_hex(b"server's copy");
    {
        let j = journal(&p, v.path());
        linked_op(&j, MAIN, &["100#2"]);
        copy_op(&j, "100#2", file, &h, Some("old"), &h);
        // Next update found the server's copy back, with the main unchanged.
        copy_op(&j, "100#2", file, &h, Some(&server), &h);
    }
    // And it changed back again since.
    std::fs::write(alt.path().join(file), b"server's copy").unwrap();
    let (_, st) = eval(&p, &install, Some(MAIN));
    let w = st.watch.as_ref().unwrap().account(&id("100#2")).unwrap();
    assert_eq!(w.changed_back.get(&Thing::Keybinds), Some(&2));
    assert_eq!(w.keeps_changing_back(), vec![Thing::Keybinds]);
    assert!(
        row(&st, "100#2")
            .notes
            .contains(&Note::CopiesKeepChangingBack)
    );
    // The main did not change, so nothing needs updating.
    assert_eq!(row(&st, "100#2").status, Status::Linked);
}

// ---------------------------------------------------------------- duplicate roots

#[test]
fn duplicate_roots_are_merged_by_identity() {
    let (install, v) = retail();
    v.add_account(MAIN);
    let p = platform();
    let link = install.elsewhere().join("Same WoW");
    linkstone_testkit::tree::junction(install.guard(), &link, install.root());
    let mut other_case = install.root().to_string_lossy().into_owned();
    if cfg!(windows) {
        other_case = other_case.to_uppercase();
    }
    let scan = linkstone_scan::scan(
        &p,
        &Locations {
            product_dbs: vec![],
            extra_roots: vec![
                install.root().to_path_buf(),
                link.clone(),
                PathBuf::from(other_case),
            ],
            preferences_dir: None,
        },
        &ScanOptions::new(Timestamp::now()),
    );
    assert_eq!(scan.roots.len(), 1);
    assert_eq!(scan.versions().count(), 1);
}

// ---------------------------------------------------------------- invariants

mod invariants {
    use super::*;
    use proptest::prelude::*;

    #[derive(Clone, Copy, Debug)]
    enum Fixture {
        Own,
        NoSettings,
        Empty,
        SharedWithMain,
        Outside,
        Broken,
        Stray,
        FolderLink,
        OtherLogin,
        SharedWithSecond,
    }

    #[derive(Clone, Copy, Debug)]
    enum Env {
        Normal,
        OtherUser,
        Damaged,
        History,
    }

    fn fixture() -> impl Strategy<Value = Fixture> {
        prop_oneof![
            Just(Fixture::Own),
            Just(Fixture::NoSettings),
            Just(Fixture::Empty),
            Just(Fixture::SharedWithMain),
            Just(Fixture::Outside),
            Just(Fixture::Broken),
            Just(Fixture::Stray),
            Just(Fixture::FolderLink),
            Just(Fixture::OtherLogin),
            Just(Fixture::SharedWithSecond),
        ]
    }

    fn env() -> impl Strategy<Value = Env> {
        prop_oneof![
            Just(Env::Normal),
            Just(Env::OtherUser),
            Just(Env::Damaged),
            Just(Env::History)
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 40, ..ProptestConfig::default() })]

        #[test]
        fn statuses_never_contradict_the_card(
            fixtures in proptest::collection::vec(fixture(), 0..6),
            main_set in any::<bool>(),
            environment in env(),
        ) {
            let p = platform();
            let (install, v) = retail();
            let main = v.add_account(MAIN);
            let second = v.add_account("100#2");
            for (i, f) in fixtures.iter().enumerate() {
                let name = format!("100#{}", i + 3);
                match f {
                    Fixture::Own => { v.add_account(&name); }
                    Fixture::NoSettings => { v.add_account_without_settings(&name); }
                    Fixture::Empty => { v.empty_settings_account(&name); }
                    Fixture::SharedWithMain => { v.shared_account(&name, &main); }
                    Fixture::Outside => { v.outside_shared_account(&name); }
                    Fixture::Broken => { v.broken_link_account(&name); }
                    Fixture::Stray => { v.stray_file_account(&name); }
                    Fixture::FolderLink => { v.account_folder_link(&name, &main); }
                    Fixture::OtherLogin => { v.add_account(format!("900#{}", i + 3)); }
                    Fixture::SharedWithSecond => { v.shared_account(&name, &second); }
                }
            }
            match environment {
                Env::History => drop_journal(&p, &v, MAIN, &["100#2", "100#3"]),
                Env::Damaged => {
                    drop_journal(&p, &v, MAIN, &["100#2"]);
                    let path = v.path().join("Linkstone").join("journal.jsonl");
                    let mut text = std::fs::read_to_string(&path).unwrap();
                    text.insert_str(0, "{bad}\n");
                    std::fs::write(&path, text).unwrap();
                }
                _ => {}
            }
            let scan = scan_of(&p, &install);
            let ver = scan.versions().next().unwrap();
            let session = match environment {
                Env::OtherUser => FixedSession(Session { same_user_as_shell: Some(false), elevated: Some(true), ..Session::normal() }),
                _ => good_session(),
            };
            let c = checks_with(&p, ver, &session, &[]);
            let mut prefs = Preferences::default();
            if main_set {
                prefs.version_mut(&ver.id).main = Some(MAIN.into());
            }
            let st = evaluate_with(&p, ver, &prefs, &c);

            // The card is never rosier than the worst row.
            let worst = st.rows.iter().map(|r| r.status.severity()).max().unwrap_or(0);
            prop_assert!(st.card.severity() >= worst, "card {:?} rows {:?}", st.card, st.rows);
            // Exactly one main row when a main is set; none otherwise.
            let mains = st.rows.iter().filter(|r| r.status == Status::Main).count();
            if st.main.is_some() {
                prop_assert_eq!(mains, 1);
                prop_assert!(row(&st, &st.main.clone().unwrap().0).is_main);
            } else {
                prop_assert_eq!(mains, 0);
            }
            // Look only: every non-main row is not checked.
            if st.look_only() {
                prop_assert!(st.rows.iter().all(|r| r.is_main || r.status == Status::NotChecked));
            }
            // Not set up: no row is linked unless another tool linked it.
            if st.main.is_none() {
                for r in &st.rows {
                    if r.status == Status::Linked {
                        prop_assert!(matches!(
                            r.link,
                            LinkState::LinkedToAccount(_) | LinkState::LinkedThroughAnother(_)
                        ), "{:?}", r);
                    }
                }
            }
            // Every row has an account that exists, once.
            prop_assert_eq!(st.rows.len(), ver.accounts.len());
        }
    }
}
