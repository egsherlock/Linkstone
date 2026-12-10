//! Finding installs, versions, accounts and characters. Read-only.
//!
//! Sources, in order (RESEARCH "Finding installs"): every `product.db` the caller lists,
//! then hand-picked or remembered folders (which may be a root, a version folder or a
//! `WTF` folder). A root is confirmed by `.build.info`; each version folder by
//! `.flavor.info` and its executable.

mod accounts;
mod characters;
mod install;
pub mod wine;

use std::ffi::OsString;
use std::path::PathBuf;

use jiff::Timestamp;
use linkstone_core::model::{AccountId, VersionId};
use linkstone_core::platform::Platform;

use crate::codes::{Expansion, ForeverServers, Playstyle, VersionCode};

pub(crate) use install::exe_name_matches as install_exe_name_matches;
pub use install::{PickedFolder, resolve_picked_folder};

/// Where to look. Tests build this from temp folders; only the example program and the
/// app use [`default_product_db_paths`].
#[derive(Clone, Debug, Default)]
pub struct Locations {
    /// Every `product.db` to read. Missing files are skipped quietly.
    pub product_dbs: Vec<PathBuf>,
    /// Folders the user picked or that were remembered from an earlier run.
    pub extra_roots: Vec<PathBuf>,
    /// The preferences folder ([`crate::settings`]). Scanning never reads or writes it.
    pub preferences_dir: Option<PathBuf>,
}

/// The real machine's `product.db` locations: `%ProgramData%` and `X:\ProgramData` on
/// every drive letter (Windows), `/Users/Shared` (macOS), and on Linux the one inside each
/// Wine prefix found in the usual places ([`wine::candidate_places`], from the home
/// folder and `$WINEPREFIX`), listed whether or not the file is there: [`scan`] knows a
/// prefix by that path's shape, and also looks in its usual install folders. Never used
/// by tests.
pub fn default_product_db_paths() -> Vec<PathBuf> {
    // Only Windows, macOS and Linux add to this list.
    #[cfg_attr(
        not(any(windows, target_os = "macos", target_os = "linux")),
        allow(unused_mut)
    )]
    let mut out: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "linux")]
    {
        let platform = Platform::native(std::sync::Arc::new(
            linkstone_core::platform::processes::NativeProcesses,
        ));
        let home = std::env::home_dir();
        let wineprefix = std::env::var_os("WINEPREFIX");
        let places = wine::candidate_places(home.as_deref(), wineprefix.as_deref());
        for prefix in wine::find_prefixes(&platform, &places) {
            out.push(wine::product_db_path(&platform, &prefix));
        }
    }
    #[cfg(windows)]
    {
        let tail = ["Battle.net", "Agent", "product.db"];
        if let Some(pd) = std::env::var_os("ProgramData") {
            let mut p = PathBuf::from(pd);
            p.extend(tail);
            out.push(p);
        }
        for letter in b'C'..=b'Z' {
            let mut p = PathBuf::from(format!("{}:\\ProgramData", letter as char));
            p.extend(tail);
            if !out
                .iter()
                .any(|o| o.as_os_str().eq_ignore_ascii_case(p.as_os_str()))
            {
                out.push(p);
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        out.push(PathBuf::from("/Users/Shared/Battle.net/Agent/product.db"));
    }
    out
}

#[derive(Clone, Debug)]
pub struct ScanOptions {
    /// "Now", from the caller's clock, for last-played and future-date decisions.
    pub now: Timestamp,
    /// The Forever folder map saved from earlier runs (`Preferences::forever_servers`).
    pub forever_servers: ForeverServers,
}

impl ScanOptions {
    pub fn new(now: Timestamp) -> ScanOptions {
        ScanOptions {
            now,
            forever_servers: ForeverServers::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Scan {
    pub roots: Vec<InstallRoot>,
    pub problems: Vec<ScanProblem>,
    /// The saved Forever folder map with this scan's findings added; the caller saves it.
    pub forever_servers: ForeverServers,
}

impl Scan {
    pub fn versions(&self) -> impl Iterator<Item = &Version> {
        self.roots.iter().flat_map(|r| r.versions.iter())
    }

    pub fn version(&self, id: &str) -> Option<&Version> {
        self.versions().find(|v| v.id.0 == id)
    }

    /// Nothing installed was found anywhere.
    pub fn not_found(&self) -> bool {
        self.versions().next().is_none()
    }

    /// How many versions are old installs (shown, greyed, unless the person hides them).
    pub fn old_installs(&self) -> usize {
        self.versions().filter(|v| v.old_install).count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScanProblem {
    ProductDbUnreadable {
        path: PathBuf,
    },
    ProductDbDamaged {
        path: PathBuf,
    },
    /// `product.db` names a root that is not on disk.
    ListedRootMissing {
        root: PathBuf,
    },
    /// A picked or remembered folder is not inside a WoW install.
    NotWow {
        path: PathBuf,
    },
    /// Linux: a Wine prefix's `product.db` names a root whose path, read without regard to
    /// case as the game reads it, matches two folders that differ only in case. Never
    /// guessed; `root` is the path as Battle.net wrote it.
    ListedRootAmbiguous {
        root: PathBuf,
    },
}

#[derive(Clone, Debug)]
pub struct InstallRoot {
    pub path: PathBuf,
    pub in_product_db: bool,
    pub picked: bool,
    /// `.build.info` was present and readable.
    pub has_build_info: bool,
    /// Linux: the Wine prefix this root was found through (its `product.db` or its usual
    /// install folders). `None` for a root found any other way.
    pub wine_prefix: Option<PathBuf>,
    pub versions: Vec<Version>,
}

/// What stands between the version folder and the account folders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTree {
    /// No `WTF`: never launched. Create nothing.
    NeverLaunched,
    /// `WTF` exists but has no `Account` folder yet.
    NoAccounts,
    Present,
    /// A component is a link or reparse point: not walked, and the version is refused for
    /// changes (FAILURE-MODES EX-10).
    Linked(LinkedPart),
    /// Linux only: `WTF` or `WTF/Account` is spelled otherwise (`wtf`), or has a twin that
    /// differs only in case. The game, through Wine, reads names without case, so the two
    /// would be one to it: not walked, and the version is refused for changes like a
    /// rearranged settings tree (EX-10; DECISIONS 2026-12-10 night 6).
    NamesDifferOnlyInCase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkedPart {
    VersionFolder,
    Wtf,
    Account,
}

#[derive(Clone, Debug)]
pub struct Version {
    /// Stable per install: a hash of the root path and the version folder name.
    pub id: VersionId,
    pub code: VersionCode,
    pub folder_name: OsString,
    pub path: PathBuf,
    pub build_version: Option<String>,
    /// Classic only (DIRECTION ruling 12).
    pub expansion: Option<Expansion>,
    pub in_product_db: bool,
    pub build_info_active: bool,
    /// `.flavor.info` names this version's code.
    pub flavor_matches: bool,
    pub exe_found: bool,
    /// The game executables found (Windows exe files, macOS bundle executables), for the
    /// game-running check by file identity (LK-01).
    pub exe_paths: Vec<PathBuf>,
    /// Installed and managed by Battle.net (listed in `product.db` or `Active=1`).
    pub live: bool,
    /// Present but no longer managed: shown greyed after the others (DECISIONS
    /// 2026-12-09, late); hidden only if the person hides it.
    pub old_install: bool,
    pub settings: SettingsTree,
    /// Licence names from every `SET accountList` in the `Config*.wtf` files, in order.
    pub licence_list: Vec<String>,
    /// Each `SET accountList` separately (they settle which login an old-style account
    /// belongs to).
    pub licence_lists: Vec<Vec<String>>,
    /// Accepted from a picked folder without `.build.info` (macOS): build unknown.
    pub found_by_folder_only: bool,
    pub accounts: Vec<Account>,
    /// Folders under `WTF/Account` that are not accounts (FAILURE-MODES MA-04), except the
    /// client's own `SavedVariables`.
    pub ignored_folders: Vec<OsString>,
}

impl Version {
    pub fn account(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id.0 == id)
    }

    /// `<version>/WTF/Account`.
    pub fn accounts_dir(&self) -> PathBuf {
        self.path.join("WTF").join("Account")
    }

    /// Newest dated last-played of any account.
    pub fn last_played(&self) -> Option<Timestamp> {
        self.accounts
            .iter()
            .filter_map(|a| a.last_played.time())
            .max()
    }

    /// Accounts with a character folder or a game-written account file (FLOW section 9).
    pub fn played_account_count(&self) -> usize {
        self.accounts.iter().filter(|a| a.has_game_files).count()
    }
}

/// Which Battle.net login an account belongs to. The number is never shown (AP-06). An
/// old-style account merged into a numbered login carries that number.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LoginKey {
    Number(String),
    /// An old login-name folder not tied to a numbered login: its own group (MA-02).
    Legacy(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsFolder {
    Absent,
    Real,
    Link,
    File,
}

/// A coarse measure of an account's addon settings: the `.lua` files directly inside its
/// `SavedVariables` folder. Not measured through a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddonData {
    pub folder: SettingsFolder,
    pub files: u32,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    /// 3 or more characters within 5 seconds (CHARACTERS 2.3 rule 3).
    BulkReset,
    /// A time after "now" (CHARACTERS 2.3 rule 4).
    FutureDate,
    /// The character folder is a link and was not read.
    Link,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayTime {
    Played(Timestamp),
    /// No logout-group file: never played on this PC.
    NotPlayedHere,
    Unknown(UnknownReason),
}

impl PlayTime {
    pub fn time(self) -> Option<Timestamp> {
        match self {
            PlayTime::Played(t) => Some(t),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Realm(String),
    Playstyle(Playstyle),
}

#[derive(Clone, Debug)]
pub struct Character {
    /// `<realm folder>/<character folder>`, for display and lookups only.
    pub id: String,
    pub realm_folder: OsString,
    pub folder_name: OsString,
    pub path: PathBuf,
    /// Display form: Forever's `First-Surname` becomes "First Surname".
    pub name: String,
    pub place: Option<Place>,
    pub last_played: PlayTime,
    /// In the newest `AddOns.txt` cluster: probably still on the game's list (a hint).
    pub in_newest_addons_cluster: bool,
    /// The game's class ID (1 Warrior to 13 Evoker), from the last `SET EJLootClass` in
    /// the character's `config-cache.wtf`, when it is a class of this game version
    /// (CHARACTERS 8). `None` when unknown; never guessed.
    pub class_id: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountSource {
    /// Lines in `character-list-order.txt`.
    GameList,
    /// Character folders on this PC.
    Folders,
}

#[derive(Clone, Debug)]
pub struct Account {
    /// The folder name. Account names are ASCII by construction (`N#n` or capitals).
    pub id: AccountId,
    pub folder_name: OsString,
    pub path: PathBuf,
    pub login: LoginKey,
    /// The old-style name for an old-style account, merged or not.
    pub legacy_name: Option<String>,
    /// "WoW2", or the old login name.
    pub licence_name: String,
    pub licence_index: u32,
    /// The account folder itself is a link: never walked, always left alone (EX-09).
    pub folder_is_link: bool,
    /// Every character folder, newest first (FLOW 4.3).
    pub characters: Vec<Character>,
    /// Lines in `character-list-order.txt`, when the file is present and readable.
    pub listed_count: Option<u32>,
    pub bulk_reset_suspected: bool,
    pub last_played: PlayTime,
    pub addon_data: AddonData,
    /// `SavedVariables_backup_*`, `SavedVariables.old` and similar (EX-02). Never touched.
    pub older_settings_backups: u32,
    /// Links or reparse points met inside the account and not followed.
    pub skipped_links: u32,
    /// Has a character folder or the game-written `cache.md5`.
    pub has_game_files: bool,
}

const YEAR_SECONDS: i64 = 365 * 24 * 60 * 60;

impl Account {
    /// The count to show, and where it came from (CHARACTERS 4).
    pub fn character_count(&self) -> (u32, CountSource) {
        match self.listed_count {
            Some(n) => (n, CountSource::GameList),
            None => (self.characters.len() as u32, CountSource::Folders),
        }
    }

    /// Folders beyond the game's list: "Older characters on this PC (n)".
    pub fn older_folder_count(&self) -> u32 {
        match self.listed_count {
            Some(n) => (self.characters.len() as u32).saturating_sub(n),
            None => 0,
        }
    }

    /// Up to three, dated first newest first; padded with undated ones only when none is
    /// dated (FLOW 4.3, 4.7).
    pub fn top_characters(&self) -> Vec<&Character> {
        let dated: Vec<&Character> = self
            .characters
            .iter()
            .filter(|c| c.last_played.time().is_some())
            .take(3)
            .collect();
        if !dated.is_empty() {
            return dated;
        }
        self.characters.iter().take(3).collect()
    }

    /// Characters last played over a year before `now`.
    pub fn old_character_count(&self, now: Timestamp) -> u32 {
        self.characters
            .iter()
            .filter_map(|c| c.last_played.time())
            .filter(|t| now.as_second() - t.as_second() > YEAR_SECONDS)
            .count() as u32
    }

    /// Characters played within the year before `now`.
    pub fn recent_character_count(&self, now: Timestamp) -> u32 {
        self.characters
            .iter()
            .filter_map(|c| c.last_played.time())
            .filter(|t| now.as_second() - t.as_second() <= YEAR_SECONDS)
            .count() as u32
    }

    /// How many characters fall in each last-played bucket (CHARACTERS 2.2).
    pub fn play_buckets(&self, now: Timestamp) -> PlayBuckets {
        let mut b = PlayBuckets::default();
        for c in &self.characters {
            match c.last_played {
                PlayTime::Played(t) => {
                    let age = now.as_second() - t.as_second();
                    if age <= 30 * 24 * 60 * 60 {
                        b.last_30_days += 1;
                    } else if age <= YEAR_SECONDS {
                        b.last_year += 1;
                    } else {
                        b.older += 1;
                    }
                }
                PlayTime::NotPlayedHere => b.not_played_here += 1,
                PlayTime::Unknown(_) => b.unknown += 1,
            }
        }
        b
    }

    pub fn not_played_for_a_year(&self, now: Timestamp) -> bool {
        self.last_played
            .time()
            .is_some_and(|t| now.as_second() - t.as_second() > YEAR_SECONDS)
    }

    /// One place for every character, several, or none known (FLOW 4.4).
    pub fn realm_summary(&self) -> RealmSummary {
        let mut first: Option<&Place> = None;
        let mut any_missing = false;
        for c in &self.characters {
            match (&c.place, first) {
                (None, _) => any_missing = true,
                (Some(p), None) => first = Some(p),
                (Some(p), Some(f)) if p != f => return RealmSummary::Many,
                _ => {}
            }
        }
        match (first, any_missing) {
            (None, _) => RealmSummary::None,
            (Some(p), false) => RealmSummary::Single(p.clone()),
            (Some(_), true) => RealmSummary::Many,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayBuckets {
    pub last_30_days: u32,
    pub last_year: u32,
    pub older: u32,
    pub not_played_here: u32,
    pub unknown: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RealmSummary {
    Single(Place),
    Many,
    None,
}

/// Reads every location and returns what is installed. Never writes anything.
pub fn scan(platform: &Platform, locations: &Locations, options: &ScanOptions) -> Scan {
    let d = crate::disk::Disk::new(platform);
    // macOS: the usual place, always looked at when it is there.
    #[cfg(target_os = "macos")]
    let with_default;
    #[cfg(target_os = "macos")]
    let locations = {
        let usual = PathBuf::from("/Applications/World of Warcraft");
        if d.kind(&usual) == Some(crate::disk::Kind::Dir) && !locations.extra_roots.contains(&usual)
        {
            let mut l = locations.clone();
            l.extra_roots.push(usual);
            with_default = l;
            &with_default
        } else {
            locations
        }
    };
    let mut scan = install::find_roots(platform, locations);
    scan.forever_servers = options.forever_servers.clone();
    for root in &mut scan.roots {
        for version in &mut root.versions {
            if version.settings == SettingsTree::Present {
                let key = version.code.code().to_string();
                let stored = scan.forever_servers.remove(&key).unwrap_or_default();
                let updated = accounts::read_accounts(d, version, options.now, &stored);
                if !updated.is_empty() {
                    scan.forever_servers.insert(key, updated);
                }
            }
        }
    }
    scan
}
