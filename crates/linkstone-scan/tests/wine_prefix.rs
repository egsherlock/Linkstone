//! Linux: finding installs inside Wine prefixes, and names that differ only in case
//! (DECISIONS 2026-12-10 night 6), on the test kit's fake prefixes. Linux only: the
//! translation and the case rule are used there alone, and the fake prefix needs symbolic
//! links. Run for real in WSL and in CI.
#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use linkstone_core::model::{AccountId, VersionId};
use linkstone_core::platform::Platform;
use linkstone_engine::{
    AccountInput, Blocker as EngineBlocker, Change, ExecOptions, NotRunning, Note as PlanNote,
    NullSink, Request, RequestKind, VersionInput, exec, plan,
};
use linkstone_scan::checks::{self, Blocker, CheckOptions, FixedSession, Session};
use linkstone_scan::codes::VersionCode;
use linkstone_scan::detect::wine::{self, Place};
use linkstone_scan::detect::{
    Locations, PickedFolder, Scan, ScanOptions, ScanProblem, SettingsTree, Version,
    resolve_picked_folder,
};
use linkstone_scan::product_db::{self, ProductEntry};
use linkstone_scan::settings::Preferences;
use linkstone_scan::status::{self, Reason, Status, StatusInput, VersionStatus};
use linkstone_testkit::tree::{mkdir, write};
use linkstone_testkit::{FakeClock, FakeProcesses, TestDir, WinePrefix};

const MAIN: &str = "100#1";

fn platform() -> Platform {
    let mut p = Platform::native(Arc::new(FakeProcesses::new()));
    p.clock = Arc::new(FakeClock::default());
    p
}

fn real(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap()
}

fn entry(root: &str) -> ProductEntry {
    ProductEntry {
        product_code: "wow".into(),
        install_root: PathBuf::from(root),
        version_folder: "_retail_".into(),
        version: "12.1.7.71319".into(),
        family: "wow".into(),
    }
}

fn scan(p: &Platform, product_dbs: Vec<PathBuf>, extra_roots: Vec<PathBuf>) -> Scan {
    linkstone_scan::scan(
        p,
        &Locations {
            product_dbs,
            extra_roots,
            preferences_dir: None,
        },
        &ScanOptions::new(Timestamp::now()),
    )
}

/// A prefix with Retail installed and `product.db` listing `listed`.
fn listed(wine: &WinePrefix, listed: &str) -> Scan {
    wine.install().version("_retail_", "wow", "Wow.exe");
    let db = wine.write_product_db(&product_db::write(&[entry(listed)]));
    scan(&platform(), vec![db], vec![])
}

fn only_root(scan: &Scan) -> &linkstone_scan::detect::InstallRoot {
    assert_eq!(scan.roots.len(), 1, "{:?} {:?}", scan.roots, scan.problems);
    &scan.roots[0]
}

// ---------------------------------------------------------------- product.db

#[test]
fn found_through_product_db_with_forward_slashes() {
    let wine = WinePrefix::new();
    let s = listed(&wine, wine.install_windows_path());
    let r = only_root(&s);
    assert_eq!(r.path, real(wine.install_root()));
    assert!(r.in_product_db);
    assert_eq!(
        r.wine_prefix.as_deref(),
        Some(real(wine.prefix()).as_path())
    );
    assert_eq!(r.versions.len(), 1);
    assert!(r.versions[0].live);
    assert!(s.problems.is_empty(), "{:?}", s.problems);
}

#[test]
fn found_through_product_db_with_backslashes() {
    let wine = WinePrefix::new();
    let path = wine.install_windows_path().replace('/', "\\");
    assert!(path.starts_with(r"C:\"));
    let s = listed(&wine, &path);
    assert_eq!(only_root(&s).path, real(wine.install_root()));
}

#[test]
fn odd_letter_case_in_program_files_and_the_game_folder() {
    let wine = WinePrefix::builder()
        .program_files_name("program files (X86)")
        .game_folder_name("world of WARCRAFT")
        .build();
    // Battle.net writes the usual spelling; the folders on disk differ in case.
    let s = listed(&wine, r"C:\Program Files (x86)\World of Warcraft");
    let r = only_root(&s);
    assert_eq!(r.path, real(wine.install_root()));
    assert!(r.path.ends_with("program files (X86)/world of WARCRAFT"));
    assert_eq!(r.versions.len(), 1);
}

#[test]
fn an_install_on_a_second_drive_letter() {
    let wine = WinePrefix::builder()
        .second_drive('d')
        .install_on_second_drive()
        .build();
    assert!(wine.install_windows_path().starts_with("D:/"));
    let s = listed(&wine, wine.install_windows_path());
    let r = only_root(&s);
    // Outside the prefix, through `dosdevices/d:`: fine.
    assert_eq!(r.path, real(wine.install_root()));
    assert!(!r.path.starts_with(real(wine.prefix())));
    // Lower-case drive letter in the list too.
    let s = scan(
        &platform(),
        vec![wine.write_product_db(&product_db::write(&[entry(
            &wine.install_windows_path().replacen('D', "d", 1),
        )]))],
        vec![],
    );
    assert_eq!(only_root(&s).path, real(wine.install_root()));
}

#[test]
fn a_prefix_without_a_z_drive() {
    let wine = WinePrefix::builder().without_z_drive().build();
    let s = listed(&wine, wine.install_windows_path());
    assert_eq!(only_root(&s).path, real(wine.install_root()));
}

#[test]
fn a_z_drive_path_to_the_game() {
    // `z:` leads to `/`, so `Z:` plus the folder's own absolute path reaches it.
    let wine = WinePrefix::new();
    let z = format!("Z:{}", real(wine.install_root()).display());
    let s = listed(&wine, &z);
    assert_eq!(only_root(&s).path, real(wine.install_root()));
}

#[test]
fn two_folders_that_differ_only_in_case_make_the_path_unusable() {
    let wine = WinePrefix::new();
    let twin = wine
        .install_root()
        .parent()
        .unwrap()
        .join("world of warcraft");
    mkdir(wine.guard(), &twin);
    let s = listed(&wine, wine.install_windows_path());
    assert!(
        s.problems.contains(&ScanProblem::ListedRootAmbiguous {
            root: PathBuf::from(wine.install_windows_path())
        }),
        "{:?}",
        s.problems
    );
    // Not guessed from the list, and not taken from the usual folders either (the usual
    // folder is just as ambiguous).
    assert!(s.roots.is_empty(), "{:?}", s.roots);
}

#[test]
fn a_listed_path_that_is_gone() {
    let wine = WinePrefix::new();
    let s = listed(&wine, r"C:\Program Files (x86)\Gone\World of Warcraft");
    assert!(
        s.problems.contains(&ScanProblem::ListedRootMissing {
            root: PathBuf::from(r"C:\Program Files (x86)\Gone\World of Warcraft")
        }),
        "{:?}",
        s.problems
    );
    // The game in the usual folder is still found.
    let r = only_root(&s);
    assert_eq!(r.path, real(wine.install_root()));
    assert!(!r.in_product_db);
    // A drive letter the prefix does not have, and text that is not a Windows path.
    for bad in [r"Q:\Games\World of Warcraft", "World of Warcraft"] {
        let db = wine.write_product_db(&product_db::write(&[entry(bad)]));
        let s = scan(&platform(), vec![db], vec![]);
        assert!(
            s.problems
                .iter()
                .any(|p| matches!(p, ScanProblem::ListedRootMissing { .. })),
            "{bad}: {:?}",
            s.problems
        );
    }
}

#[test]
fn found_in_the_usual_folder_without_a_product_db() {
    let wine = WinePrefix::builder()
        .program_files_name("Program Files")
        .build();
    wine.install().version("_retail_", "wow", "Wow.exe");
    let p = platform();
    let db = wine::product_db_path(&p, wine.prefix());
    assert!(!db.exists());
    assert_eq!(
        wine::prefix_of_product_db(&db).as_deref(),
        Some(wine.prefix())
    );
    let s = scan(&p, vec![db], vec![]);
    let r = only_root(&s);
    assert_eq!(r.path, real(wine.install_root()));
    assert!(!r.in_product_db && !r.picked);
    assert!(r.wine_prefix.is_some());
    assert!(s.problems.is_empty(), "{:?}", s.problems);
}

#[test]
fn a_picked_prefix_drive_c_or_program_files() {
    let wine = WinePrefix::new();
    wine.install().version("_retail_", "wow", "Wow.exe");
    let p = platform();
    let want = PickedFolder::Root(real(wine.install_root()));
    for picked in [
        wine.prefix().to_path_buf(),
        wine.drive_c(),
        wine.drive_c().join("Program Files (x86)"),
    ] {
        assert_eq!(resolve_picked_folder(&p, &picked), want, "{picked:?}");
    }
    // The game folder itself still resolves by walking up.
    assert_eq!(
        resolve_picked_folder(&p, &wine.install_root().join("_retail_").join("WTF")),
        PickedFolder::Root(wine.install_root().to_path_buf())
    );
    // Some other folder in the prefix is not WoW, and nothing is searched below it.
    assert_eq!(
        resolve_picked_folder(&p, &wine.drive_c().join("windows")),
        PickedFolder::NotWow
    );
    // Through a scan, a picked prefix gives the root.
    let s = scan(&p, vec![], vec![wine.prefix().to_path_buf()]);
    assert_eq!(only_root(&s).path, real(wine.install_root()));
}

// ---------------------------------------------------------------- the usual places

#[test]
fn prefixes_in_the_usual_places_within_the_caps() {
    let dir = TestDir::new();
    let g = dir.guard();
    let home = dir.join("home");
    mkdir(g, &home);
    let prefix = |p: &Path| {
        let mut cur = home.clone();
        for c in p.strip_prefix(&home).unwrap().components() {
            cur.push(c);
            if !cur.exists() {
                mkdir(g, &cur);
            }
        }
        mkdir(g, &cur.join("drive_c"));
    };
    prefix(&home.join(".wine"));
    prefix(&home.join(".local/share/Steam/steamapps/compatdata/123/pfx"));
    prefix(&home.join(".local/share/bottles/bottles/WoW"));
    prefix(&home.join("Games/battlenet/prefix"));
    // Hundreds of folders under Games: the first ones are looked at, the rest are past
    // the per-folder cap.
    let games = home.join("Games");
    for i in 0..300 {
        let d = games.join(format!("g{i:03}"));
        mkdir(g, &d);
        write(g, &d.join("readme.txt"), b"x");
    }
    prefix(&games.join("g000"));
    prefix(&games.join("g299"));
    // Something that is not a prefix.
    mkdir(g, &home.join(".local/share/wineprefixes"));
    write(g, &home.join(".local/share/wineprefixes/note.txt"), b"x");
    let wp = dir.join("Elsewhere prefix");
    mkdir(g, &wp);
    mkdir(g, &wp.join("drive_c"));

    let places = wine::candidate_places(Some(&home), Some(wp.as_os_str()));
    assert_eq!(places[0], Place::Prefix(wp.clone()));
    let found = wine::find_prefixes(&platform(), &places);
    let want = |p: &Path| real(p);
    for p in [
        wp.clone(),
        home.join(".wine"),
        home.join(".local/share/Steam/steamapps/compatdata/123/pfx"),
        home.join(".local/share/bottles/bottles/WoW"),
        home.join("Games/battlenet/prefix"),
        games.join("g000"),
    ] {
        assert!(found.contains(&want(&p)), "{p:?} not in {found:?}");
    }
    // `battlenet` sorts before the `g...` folders; `g299` is the 302nd entry of Games.
    assert!(!found.contains(&want(&games.join("g299"))), "{found:?}");
    assert!(found.len() <= wine::MAX_PREFIXES);
    // Each once, though `~/.steam/steam` style links would lead to the same folder.
    let mut sorted = found.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), found.len());
    // A home with nothing in it finds nothing and does not fail.
    let empty = dir.join("empty home");
    mkdir(g, &empty);
    assert!(
        wine::find_prefixes(&platform(), &wine::candidate_places(Some(&empty), None)).is_empty()
    );
}

/// L5-7: a `~/Games` so full that it alone would use up the whole search does not starve
/// the places after it: each place has its own budget.
#[test]
fn a_huge_games_folder_does_not_hide_a_bottles_prefix() {
    let dir = TestDir::new();
    let g = dir.guard();
    let home = dir.join("home");
    let games = home.join("Games");
    mkdir(g, &home);
    mkdir(g, &games);
    // 1500 entries; the first 256 by name (the ones looked at) each hold 16 folders, so
    // `~/Games` alone asks for about 256 x 18 looks, more than its budget.
    for i in 0..1500 {
        let d = games.join(format!("g{i:04}"));
        mkdir(g, &d);
        if i < 256 {
            for j in 0..16 {
                mkdir(g, &d.join(format!("s{j:02}")));
            }
        }
    }
    let wanted = 256 * 18;
    assert!(wanted > wine::MAX_LOOKS_PER_PLACE);
    let bottles = home.join(".local/share/bottles/bottles/WoW");
    for p in [
        home.join(".local"),
        home.join(".local/share"),
        home.join(".local/share/bottles"),
        home.join(".local/share/bottles/bottles"),
        bottles.clone(),
        bottles.join("drive_c"),
    ] {
        mkdir(g, &p);
    }
    let steam = home.join(".local/share/Steam/steamapps/compatdata/123/pfx");
    let mut cur = home.clone();
    for c in steam.strip_prefix(&home).unwrap().components() {
        cur.push(c);
        if !cur.exists() {
            mkdir(g, &cur);
        }
    }
    mkdir(g, &steam.join("drive_c"));

    let found = wine::find_prefixes(&platform(), &wine::candidate_places(Some(&home), None));
    assert!(found.contains(&real(&bottles)), "{found:?}");
    assert!(found.contains(&real(&steam)), "{found:?}");
}

// ---------------------------------------------------------------- all the way

fn session() -> FixedSession {
    FixedSession(Session::normal())
}

fn evaluate(p: &Platform, v: &Version) -> VersionStatus {
    let mut prefs = Preferences::default();
    prefs.version_mut(&v.id).main = Some(MAIN.into());
    let s = session();
    let c = checks::blockers(
        p,
        v,
        &CheckOptions {
            sync_roots: &[],
            session: &s,
            need_bytes: None,
        },
    );
    assert!(c.blockers.is_empty(), "{:?}", c.blockers);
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
        id: VersionId(v.id.0.clone()),
        folder: v.path.clone(),
        name: "Retail".into(),
        product: Some("wow".into()),
        accounts: v
            .accounts
            .iter()
            .map(|a| AccountInput {
                id: a.id.clone(),
                folder: a.folder_name.clone(),
                label: a.licence_name.clone(),
            })
            .collect(),
        main: Some(AccountId(MAIN.into())),
    }
}

fn run(p: &Platform, v: &Version, req: Request) -> linkstone_engine::ExecReport {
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
    .unwrap()
}

#[test]
fn a_version_found_in_a_prefix_links_and_comes_back() {
    let wine = WinePrefix::builder()
        .program_files_name("Program files (x86)")
        .build();
    let fake = wine.install().version("_retail_", "wow", "Wow.exe");
    let main = fake.add_account(MAIN);
    fake.add_account("100#2");
    fake.add_account("100#3");
    let db = wine.write_product_db(&product_db::write(&[entry(
        r"C:\Program Files (x86)\World of Warcraft",
    )]));
    let p = platform();
    let s = scan(&p, vec![db], vec![]);
    let v = s.versions().next().expect("found").clone();
    assert_eq!(v.code, VersionCode::Wow);
    assert_eq!(v.settings, SettingsTree::Present);
    assert_eq!(v.accounts.len(), 3);

    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3"] {
        let r = st.row(&AccountId(a.into())).unwrap();
        assert_eq!(r.status, Status::NotLinked, "{a}");
        assert!(r.include, "{a}");
    }

    let r = run(&p, &v, Request::new(RequestKind::Link));
    assert_eq!(r.done.len(), 2, "{r:?}");
    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3"] {
        assert_eq!(
            st.row(&AccountId(a.into())).unwrap().status,
            Status::Linked,
            "{a}"
        );
    }
    let n = linkstone_core::platform::Native::default();
    use linkstone_core::platform::Identity;
    assert_eq!(
        n.identity(&fake.accounts_dir().join("100#2").join("SavedVariables"))
            .ok(),
        n.identity(&main.settings()).ok()
    );

    let back = run(&p, &v, Request::new(RequestKind::BringBack { from: r.op }));
    assert_eq!(back.done.len(), 2, "{back:?}");
    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3"] {
        assert_eq!(
            st.row(&AccountId(a.into())).unwrap().status,
            Status::NotLinked,
            "{a}"
        );
    }
}

// ---------------------------------------------------------------- names in other cases

fn retail_with_accounts() -> (linkstone_testkit::FakeInstall, linkstone_testkit::Version) {
    let install = linkstone_testkit::FakeInstall::new();
    let v = install.version("_retail_", "wow", "Wow.exe");
    v.add_account(MAIN);
    v.add_account("100#2");
    v.add_account("100#3");
    (install, v)
}

fn scan_install(p: &Platform, install: &linkstone_testkit::FakeInstall) -> Version {
    scan(p, vec![], vec![install.root().to_path_buf()])
        .versions()
        .next()
        .expect("one version")
        .clone()
}

fn assert_left_alone(p: &Platform, v: &Version, account: &str) {
    let st = evaluate(p, v);
    let r = st.row(&AccountId(account.into())).unwrap();
    assert_eq!(
        r.reason,
        Some(Reason::UnsupportedFolderSetting),
        "{account}"
    );
    assert!(!r.include, "{account}");
    let pl = plan(p, &input(v), &Request::new(RequestKind::Link), &NotRunning).unwrap();
    let ap = pl.accounts.iter().find(|a| a.account.0 == account).unwrap();
    assert!(matches!(ap.change, Change::NotIncluded { .. }), "{ap:?}");
    assert!(ap.notes.contains(&PlanNote::CaseSensitiveFolder), "{ap:?}");
}

#[test]
fn a_settings_folder_twin_is_refused() {
    let (install, fake) = retail_with_accounts();
    mkdir(
        install.guard(),
        &fake.accounts_dir().join("100#2").join("savedvariables"),
    );
    let p = platform();
    let v = scan_install(&p, &install);
    assert_left_alone(&p, &v, "100#2");
    // The other account is linked as usual.
    let pl = plan(
        &p,
        &input(&v),
        &Request::new(RequestKind::Link),
        &NotRunning,
    )
    .unwrap();
    let a3 = pl.accounts.iter().find(|a| a.account.0 == "100#3").unwrap();
    assert!(matches!(a3.change, Change::Link), "{a3:?}");
}

#[test]
fn a_settings_folder_spelled_otherwise_is_refused() {
    let (install, fake) = retail_with_accounts();
    let acc = fake.add_account_without_settings("100#4");
    mkdir(install.guard(), &acc.path().join("savedVariables"));
    let p = platform();
    assert_left_alone(&p, &scan_install(&p, &install), "100#4");
}

#[test]
fn twins_inside_the_settings_folder_or_among_copied_files_are_refused() {
    let (install, fake) = retail_with_accounts();
    let a2 = fake.account("100#2");
    a2.write_setting("weakauras.lua", b"-- twin\n");
    let a3 = fake.account("100#3");
    a3.write("Bindings-Cache.wtf", b"bind W MOVEFORWARD\n");
    let p = platform();
    let v = scan_install(&p, &install);
    assert_left_alone(&p, &v, "100#2");
    assert_left_alone(&p, &v, "100#3");
}

#[test]
fn an_account_folder_twin_is_refused() {
    let install = linkstone_testkit::FakeInstall::new();
    let fake = install.version("_retail_", "wow", "Wow.exe");
    fake.add_account(MAIN);
    fake.add_account("WOWACCOUNT");
    fake.add_account("wowaccount");
    fake.add_account("100#2");
    let p = platform();
    let v = scan_install(&p, &install);
    let pl = plan(
        &p,
        &input(&v),
        &Request::new(RequestKind::Link),
        &NotRunning,
    )
    .unwrap();
    for name in ["WOWACCOUNT", "wowaccount"] {
        if let Some(ap) = pl.accounts.iter().find(|a| a.account.0 == name) {
            assert!(matches!(ap.change, Change::NotIncluded { .. }), "{ap:?}");
        }
    }
    let st = evaluate(&p, &v);
    for r in st
        .rows
        .iter()
        .filter(|r| r.account.0.eq_ignore_ascii_case("wowaccount"))
    {
        assert_eq!(r.reason, Some(Reason::UnsupportedFolderSetting));
    }
    // At least one of the pair is an account detection lists.
    assert!(
        v.accounts
            .iter()
            .any(|a| a.folder_name.eq_ignore_ascii_case(OsStr::new("wowaccount")))
    );
    // `100#2` is unaffected.
    let a = pl.accounts.iter().find(|a| a.account.0 == "100#2").unwrap();
    assert!(matches!(a.change, Change::Link), "{a:?}");
}

/// A version folder made by hand, with the settings folder named `wtf_name` and the
/// accounts folder `account_name`, each holding one account per name.
fn by_hand(wtf_name: &str, account_name: &str, twin_wtf: bool) -> (TestDir, Version) {
    let dir = TestDir::new();
    let g = dir.guard();
    let root = dir.join("World of Warcraft");
    mkdir(g, &root);
    write(
        g,
        &root.join(".build.info"),
        b"Branch!STRING:0|Active!DEC:1|Version!STRING:0|Product!STRING:0\neu|1|12.1.7.1|wow\n",
    );
    let v = root.join("_retail_");
    mkdir(g, &v);
    write(
        g,
        &v.join(".flavor.info"),
        b"Product Flavor!STRING:0\nwow\n",
    );
    write(g, &v.join("Wow.exe"), b"");
    let wtf = v.join(wtf_name);
    mkdir(g, &wtf);
    mkdir(g, &wtf.join(account_name));
    for a in [MAIN, "100#2"] {
        let acc = wtf.join(account_name).join(a);
        mkdir(g, &acc);
        write(g, &acc.join("config-cache.wtf"), b"SET x 1\n");
        mkdir(g, &acc.join("SavedVariables"));
    }
    if twin_wtf {
        mkdir(g, &v.join("WTF"));
    }
    let p = platform();
    let version = scan(&p, vec![], vec![root.clone()])
        .versions()
        .next()
        .expect("found")
        .clone();
    (dir, version)
}

#[test]
fn a_settings_tree_in_another_case_is_refused_and_nothing_is_created() {
    let p = platform();
    for (wtf, account, twin) in [
        ("wtf", "Account", false),
        ("WTF", "account", false),
        ("wtf", "Account", true),
    ] {
        let (dir, v) = by_hand(wtf, account, twin);
        let what = format!("{wtf}/{account} twin {twin}");
        assert_eq!(v.settings, SettingsTree::NamesDifferOnlyInCase, "{what}");
        assert!(v.accounts.is_empty(), "{what}");
        let c = checks::blockers(
            &p,
            &v,
            &CheckOptions {
                sync_roots: &[],
                session: &session(),
                need_bytes: None,
            },
        );
        assert!(c.blockers.contains(&Blocker::MovedByAnotherTool), "{what}");
        // The engine refuses too, given the accounts as they are on disk.
        let before = linkstone_testkit::Snapshot::take(dir.path());
        let mut i = input(&v);
        i.accounts = [MAIN, "100#2"]
            .iter()
            .map(|a| AccountInput {
                id: AccountId((*a).into()),
                folder: (*a).into(),
                label: (*a).into(),
            })
            .collect();
        let pl = plan(&p, &i, &Request::new(RequestKind::Link), &NotRunning).unwrap();
        assert!(
            pl.blockers.contains(&EngineBlocker::MovedByAnotherTool),
            "{what}"
        );
        assert_eq!(
            linkstone_testkit::Snapshot::take(dir.path()),
            before,
            "{what}"
        );
    }
}

/// The scan's and the engine's refusal of a version, with nothing changed on disk.
fn assert_version_refused(p: &Platform, v: &Version, around: &Path, what: &str) {
    assert_eq!(v.settings, SettingsTree::NamesDifferOnlyInCase, "{what}");
    let c = checks::blockers(
        p,
        v,
        &CheckOptions {
            sync_roots: &[],
            session: &session(),
            need_bytes: None,
        },
    );
    assert!(c.blockers.contains(&Blocker::MovedByAnotherTool), "{what}");
    let before = linkstone_testkit::Snapshot::take(around);
    let mut i = input(v);
    i.accounts = [MAIN, "100#2", "100#3"]
        .iter()
        .map(|a| AccountInput {
            id: AccountId((*a).into()),
            folder: (*a).into(),
            label: (*a).into(),
        })
        .collect();
    let pl = plan(p, &i, &Request::new(RequestKind::Link), &NotRunning).unwrap();
    assert!(
        pl.blockers.contains(&EngineBlocker::MovedByAnotherTool),
        "{what}: {:?}",
        pl.blockers
    );
    assert_eq!(linkstone_testkit::Snapshot::take(around), before, "{what}");
}

/// L5-4: `_retail_` beside `_Retail_`: never guessed which one Wine uses.
#[test]
fn a_version_folder_twin_is_refused() {
    let (install, _fake) = retail_with_accounts();
    mkdir(install.guard(), &install.root().join("_Retail_"));
    let p = platform();
    let s = scan(&p, vec![], vec![install.root().to_path_buf()]);
    // Whichever of the two the scan keeps, it is refused, and no other is offered.
    assert_eq!(s.versions().count(), 1, "{:?}", s.roots);
    let v = s.versions().next().unwrap().clone();
    assert!(v.folder_name.eq_ignore_ascii_case("_retail_"));
    assert_version_refused(&p, &v, install.root(), "_retail_ and _Retail_");
}

/// L5-4: two spellings of the install folder, or of `Program Files (x86)` above a root
/// picked by hand in a prefix.
#[test]
fn a_root_or_program_files_twin_is_refused() {
    // The install folder itself, outside any prefix.
    let (install, _fake) = retail_with_accounts();
    let root = install.root();
    let twin = root
        .parent()
        .unwrap()
        .join(root.file_name().unwrap().to_ascii_lowercase());
    assert_ne!(twin, root);
    mkdir(install.guard(), &twin);
    let p = platform();
    let v = scan_install(&p, &install);
    assert_version_refused(&p, &v, root, "install folder twin");

    // `Program Files (x86)` and `program files (x86)` inside a prefix, the root picked by
    // hand (the product.db path is refused on its own, as ambiguous).
    let wine = WinePrefix::new();
    let fake = wine.install().version("_retail_", "wow", "Wow.exe");
    for a in [MAIN, "100#2", "100#3"] {
        fake.add_account(a);
    }
    mkdir(wine.guard(), &wine.drive_c().join("program files (x86)"));
    let s = scan(&p, vec![], vec![wine.install_root().to_path_buf()]);
    let v = s.versions().next().expect("found").clone();
    assert_version_refused(&p, &v, wine.install_root(), "Program Files twin");

    // A twin above `drive_c` does not matter: Wine does not look those names up.
    let wine = WinePrefix::new();
    let fake = wine.install().version("_retail_", "wow", "Wow.exe");
    fake.add_account(MAIN);
    let prefix = wine.prefix();
    let above = prefix.parent().unwrap().join(
        prefix
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_ascii_uppercase(),
    );
    if above != prefix {
        mkdir(wine.guard(), &above);
        let s = scan(&p, vec![], vec![wine.install_root().to_path_buf()]);
        let v = s.versions().next().expect("found");
        assert_eq!(v.settings, SettingsTree::Present);
    }
}

/// L5-6 (EX-26): a twin made by another tool between the plan and the run is caught
/// right before that account's change; the account is left exactly as it was and the
/// others go ahead.
#[test]
fn a_twin_made_between_the_plan_and_the_run_is_caught() {
    use linkstone_engine::{AccountStep, ProgressEvent, ProgressSink};

    /// Plays another tool: when the first account is done, makes `twin_of(other)`.
    struct TwinMaker<'a> {
        install: &'a linkstone_testkit::FakeInstall,
        made: std::sync::Mutex<Option<String>>,
        twin: Box<dyn Fn(&str) -> PathBuf + Send + Sync + 'a>,
    }
    impl ProgressSink for TwinMaker<'_> {
        fn event(&self, event: ProgressEvent) {
            if let ProgressEvent::Account {
                account,
                step: AccountStep::Done,
            } = event
            {
                let mut made = self.made.lock().unwrap();
                if made.is_none() {
                    let other = if account.0 == "100#2" {
                        "100#3"
                    } else {
                        "100#2"
                    };
                    mkdir(self.install.guard(), &(self.twin)(other));
                    *made = Some(other.to_string());
                }
            }
        }
    }
    let fast = ExecOptions {
        retry_delays: vec![],
    };
    let p = platform();

    // A settings folder twin in the second account, made while the first is changed.
    let (install, fake) = retail_with_accounts();
    let v = scan_install(&p, &install);
    let i = input(&v);
    let pl = plan(&p, &i, &Request::new(RequestKind::Link), &NotRunning).unwrap();
    assert!(pl.can_apply(), "{:?}", pl.blockers);
    let accounts = fake.accounts_dir();
    let sink = TwinMaker {
        install: &install,
        made: Default::default(),
        twin: Box::new(|a: &str| accounts.join(a).join("savedvariables")),
    };
    let r = exec(&p, &i, &pl, &NotRunning, &sink, &fast).unwrap();
    let other = sink.made.lock().unwrap().clone().expect("a twin was made");
    assert_eq!(r.done.len(), 1, "{r:?}");
    assert!(
        r.failed
            .iter()
            .any(|f| f.account.0 == other && f.rolled_back),
        "{r:?}"
    );
    // Only the twin was added to that account: nothing of Linkstone's.
    let n = linkstone_core::platform::Native::default();
    use linkstone_core::platform::{LinkOps, Node};
    assert!(matches!(
        n.inspect(&accounts.join(&other).join("SavedVariables")),
        Ok(Node::Directory { .. })
    ));

    // A version folder twin made while the first account is changed: the second is not.
    let (install, fake) = retail_with_accounts();
    let v = scan_install(&p, &install);
    let i = input(&v);
    let pl = plan(&p, &i, &Request::new(RequestKind::Link), &NotRunning).unwrap();
    assert!(pl.can_apply(), "{:?}", pl.blockers);
    let root = install.root().to_path_buf();
    let sink = TwinMaker {
        install: &install,
        made: Default::default(),
        twin: Box::new(move |_| root.join("_RETAIL_")),
    };
    let r = exec(&p, &i, &pl, &NotRunning, &sink, &fast).unwrap();
    let other = sink.made.lock().unwrap().clone().expect("a twin was made");
    assert_eq!(r.done.len(), 1, "{r:?}");
    assert!(
        r.failed
            .iter()
            .any(|f| f.account.0 == other && f.rolled_back),
        "{r:?}"
    );
    assert!(matches!(
        n.inspect(&fake.accounts_dir().join(&other).join("SavedVariables")),
        Ok(Node::Directory { .. })
    ));
}

#[test]
fn the_usual_spellings_are_untouched_by_the_case_rule() {
    // Folder names in any case that Linkstone does not use, and different names alike.
    let (install, fake) = retail_with_accounts();
    fake.account("100#2").add_character("Silvermoon", "Nameone");
    fake.account("100#2")
        .write_setting("weakauras.lua.bak", b"x");
    let p = platform();
    let v = scan_install(&p, &install);
    assert_eq!(v.settings, SettingsTree::Present);
    let st = evaluate(&p, &v);
    for a in ["100#2", "100#3"] {
        assert_ne!(
            st.row(&AccountId(a.into())).unwrap().reason,
            Some(Reason::UnsupportedFolderSetting),
            "{a}"
        );
    }
    let r = run(&p, &v, Request::new(RequestKind::Link));
    assert_eq!(r.done.len(), 2, "{r:?}");
}
