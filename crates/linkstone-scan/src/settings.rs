//! Preferences: one JSON file in the folder the caller gives (the app's data folder).
//! Written atomically beside itself through the core's `Fs` (a fresh temp file, then the
//! one deliberate replace). A missing, older, newer or damaged file never stops the app:
//! whatever cannot be read falls back to defaults (FAILURE-MODES AP-02).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use linkstone_core::model::{AccountId, EncodedPath, VersionId};
use linkstone_core::platform::{Fs, PlatformError, PlatformErrorKind};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::codes::ForeverServers;
use crate::status::AccountQuestion;

pub const FILE_NAME: &str = "preferences.json";
pub const SCHEMA: u32 = 1;
const MAX_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountPrefs {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nickname: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VersionPrefs {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main: Option<String>,
    /// "Do this later" was chosen on first run (FLOW 6.4).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub first_run_put_off: bool,
    /// `main` was found from links another tool made, not picked (the one-time "found your
    /// accounts already linked" note belongs to it).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub main_found_from_links: bool,
    pub accounts: BTreeMap<String, AccountPrefs>,
    /// Account questions answered "Not now" or "Leave it" (`status::evaluate` honours them).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dismissed_questions: Vec<DismissedQuestion>,
}

/// One answered account question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DismissedQuestion {
    pub account: String,
    pub question: AccountQuestion,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownInstall {
    /// Lossless (A-08): UTF-16 units on Windows, bytes elsewhere, plus a display copy.
    pub path: EncodedPath,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    pub schema: u32,
    /// Keyed by version id.
    pub versions: BTreeMap<String, VersionPrefs>,
    /// "Tell me after a game update" (off by default; DECISIONS 2026-12-09 item 7).
    pub update_notice: bool,
    pub update_notice_offered: bool,
    pub known_installs: Vec<KnownInstall>,
    /// Forever folder numbers learned on this PC, by product code (CHARACTERS 3.3).
    pub forever_servers: ForeverServers,
    /// Fields written by a newer Linkstone, kept as they were.
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            schema: SCHEMA,
            versions: BTreeMap::new(),
            update_notice: false,
            update_notice_offered: false,
            known_installs: Vec::new(),
            forever_servers: ForeverServers::new(),
            unknown: Map::new(),
        }
    }
}

/// How the file was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadState {
    Missing,
    Ok,
    /// Written by an older Linkstone; missing fields took their defaults.
    Older,
    /// Written by a newer Linkstone; unknown fields are kept on save.
    Newer,
    /// Partly or wholly unreadable; what could not be read took its defaults.
    Damaged,
    /// The file exists but could not be opened.
    Unreadable,
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// Maps to "Linkstone can't save its preferences on this PC" (AP-02).
    #[error("preferences could not be saved: {0}")]
    NotWritable(#[from] PlatformError),
    #[error("preferences could not be encoded: {0}")]
    Encoding(String),
}

impl Preferences {
    pub fn version(&self, id: &VersionId) -> Option<&VersionPrefs> {
        self.versions.get(&id.0)
    }

    pub fn version_mut(&mut self, id: &VersionId) -> &mut VersionPrefs {
        self.versions.entry(id.0.clone()).or_default()
    }

    pub fn add_known_install(&mut self, path: &Path) {
        let stored = EncodedPath::from(path);
        if !self.known_installs.iter().any(|k| k.path == stored) {
            self.known_installs.push(KnownInstall { path: stored });
        }
    }

    pub fn known_install_paths(&self) -> Vec<PathBuf> {
        self.known_installs
            .iter()
            .map(|k| k.path.to_path_buf())
            .collect()
    }
}

impl VersionPrefs {
    pub fn account(&self, id: &AccountId) -> Option<&AccountPrefs> {
        self.accounts.get(&id.0)
    }

    pub fn is_dismissed(&self, account: &AccountId, question: AccountQuestion) -> bool {
        self.dismissed_questions
            .iter()
            .any(|d| d.account == account.0 && d.question == question)
    }

    /// Record a dismissal once.
    pub fn dismiss(&mut self, account: &AccountId, question: AccountQuestion) {
        if !self.is_dismissed(account, question) {
            self.dismissed_questions.push(DismissedQuestion {
                account: account.0.clone(),
                question,
            });
        }
    }

    pub fn account_mut(&mut self, id: &AccountId) -> &mut AccountPrefs {
        self.accounts.entry(id.0.clone()).or_default()
    }
}

enum Read {
    Missing,
    Unreadable,
    TooLarge,
    Bytes(Vec<u8>),
}

fn read(fs: &dyn Fs, path: &Path) -> Read {
    match fs.file_info(path) {
        Err(e) if e.is_not_found() => return Read::Missing,
        Err(_) => return Read::Unreadable,
        Ok(i) if i.is_dir || i.is_link => return Read::Unreadable,
        Ok(i) if i.len > MAX_BYTES => return Read::TooLarge,
        Ok(_) => {}
    }
    // Never through a link at the name (N3-8), even one that appears after the check.
    match fs.read_own_file(path) {
        Ok(b) if b.len() as u64 > MAX_BYTES => Read::TooLarge,
        Ok(b) => Read::Bytes(b),
        Err(_) => Read::Unreadable,
    }
}

/// Reads `<dir>/preferences.json`. Never fails: the worst case is defaults.
pub fn load(fs: &dyn Fs, dir: &Path) -> (Preferences, LoadState) {
    match read(fs, &dir.join(FILE_NAME)) {
        Read::Missing => (Preferences::default(), LoadState::Missing),
        Read::Unreadable => (Preferences::default(), LoadState::Unreadable),
        Read::TooLarge => (Preferences::default(), LoadState::Damaged),
        Read::Bytes(b) => from_bytes(&b),
    }
}

/// Field by field, so one bad field does not lose the rest.
pub fn from_bytes(bytes: &[u8]) -> (Preferences, LoadState) {
    let Ok(Value::Object(mut map)) = serde_json::from_slice::<Value>(bytes) else {
        return (Preferences::default(), LoadState::Damaged);
    };
    let mut prefs = Preferences::default();
    let mut damaged = false;

    fn take<T: serde::de::DeserializeOwned>(
        map: &mut Map<String, Value>,
        key: &str,
        damaged: &mut bool,
    ) -> Option<T> {
        let v = map.remove(key)?;
        match serde_json::from_value(v) {
            Ok(t) => Some(t),
            Err(_) => {
                *damaged = true;
                None
            }
        }
    }

    let schema: Option<u32> = take(&mut map, "schema", &mut damaged);
    if let Some(v) = take(&mut map, "updateNotice", &mut damaged) {
        prefs.update_notice = v;
    }
    if let Some(v) = take(&mut map, "updateNoticeOffered", &mut damaged) {
        prefs.update_notice_offered = v;
    }
    if let Some(Value::Object(versions)) = map.remove("versions") {
        for (id, v) in versions {
            match serde_json::from_value::<VersionPrefs>(v) {
                Ok(vp) => {
                    prefs.versions.insert(id, vp);
                }
                Err(_) => damaged = true,
            }
        }
    }
    if let Some(v) = take(&mut map, "foreverServers", &mut damaged) {
        prefs.forever_servers = v;
    }
    if let Some(Value::Array(items)) = map.remove("knownInstalls") {
        for item in items {
            match serde_json::from_value::<KnownInstall>(item) {
                Ok(k) => prefs.known_installs.push(k),
                Err(_) => damaged = true,
            }
        }
    }
    let state = match schema {
        _ if damaged => LoadState::Damaged,
        Some(s) if s > SCHEMA => LoadState::Newer,
        Some(s) if s == SCHEMA => LoadState::Ok,
        _ => LoadState::Older,
    };
    if state == LoadState::Newer {
        prefs.schema = schema.unwrap_or(SCHEMA);
        prefs.unknown = map;
    }
    (prefs, state)
}

/// Writes `<dir>/preferences.json` atomically: a new temp file in the same folder,
/// written and flushed, then the one deliberate replace over the old file. Creates `dir`
/// (and missing parents) if needed. Nothing else is written, except a damaged old file
/// kept aside first.
pub fn save(fs: &dyn Fs, dir: &Path, prefs: &Preferences) -> Result<(), SettingsError> {
    save_at(fs, dir, prefs, jiff::Timestamp::now())
}

/// As [`save`], with the time used to name a damaged file kept aside.
pub fn save_at(
    fs: &dyn Fs,
    dir: &Path,
    prefs: &Preferences,
    now: jiff::Timestamp,
) -> Result<(), SettingsError> {
    create_dirs(fs, dir)?;
    check_own_place(fs, dir, FILE_NAME)?;
    keep_damaged_aside(fs, dir, now)?;
    let bytes =
        serde_json::to_vec_pretty(prefs).map_err(|e| SettingsError::Encoding(e.to_string()))?;
    let temp = dir.join(format!(
        ".{FILE_NAME}.{}.tmp",
        now.as_nanosecond().rem_euclid(1_000_000_000_000)
    ));
    let id = fs.write_new_file(&temp, &bytes)?;
    if let Err(e) = fs.replace_file(&temp, &dir.join(FILE_NAME)) {
        let _ = fs.remove_own_file(&temp, id);
        return Err(e.into());
    }
    Ok(())
}

/// Linkstone's own files are never written through a link (N3-8): the folder must be a
/// plain folder, and the file's name must be absent or a plain file. The temp file is
/// created exclusively (a link already at its name makes that fail), and the final step
/// renames it over the name itself, never writing through what is there.
pub fn check_own_place(fs: &dyn Fs, dir: &Path, name: &str) -> Result<(), PlatformError> {
    let refuse = |path: &Path| {
        PlatformError::new(
            "check_own_place",
            Some(path),
            PlatformErrorKind::ComponentIsLink {
                at: path.to_path_buf(),
            },
            None,
        )
    };
    match fs.file_info(dir) {
        Ok(i) if i.is_dir && !i.is_link => {}
        Ok(_) => return Err(refuse(dir)),
        Err(e) => return Err(e),
    }
    let file = dir.join(name);
    match fs.file_info(&file) {
        Ok(i) if i.is_link || i.is_dir => Err(refuse(&file)),
        Ok(_) => Ok(()),
        Err(e) if e.is_not_found() => Ok(()),
        Err(e) => Err(e),
    }
}

/// Whether `<dir>/<name>` (or `dir` itself) is a link: such preferences are treated as
/// unreadable and never written (N3-8).
pub fn own_place_is_link(fs: &dyn Fs, dir: &Path, name: &str) -> bool {
    fs.file_info(dir).is_ok_and(|i| i.is_link)
        || fs.file_info(&dir.join(name)).is_ok_and(|i| i.is_link)
}

/// Create `dir` and any missing parents, one folder at a time.
fn create_dirs(fs: &dyn Fs, dir: &Path) -> Result<(), PlatformError> {
    match fs.file_info(dir) {
        Ok(i) if i.is_dir => return Ok(()),
        Ok(_) => {
            return Err(PlatformError::new(
                "create_dir",
                Some(dir),
                PlatformErrorKind::NotADirectory,
                None,
            ));
        }
        Err(e) if !e.is_not_found() => return Err(e),
        Err(_) => {}
    }
    if let Some(parent) = dir.parent() {
        create_dirs(fs, parent)?;
    }
    match fs.create_dir(dir) {
        Ok(_) => Ok(()),
        Err(e) if e.kind == PlatformErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

/// A damaged preferences file is kept beside itself as
/// `preferences.json.<yyyymmdd-hhmmss>.damaged` before it is replaced. Written as a new file
/// (`write_new_file` never replaces); the atomic save then replaces the original.
fn keep_damaged_aside(fs: &dyn Fs, dir: &Path, now: jiff::Timestamp) -> Result<(), PlatformError> {
    let bytes = match read(fs, &dir.join(FILE_NAME)) {
        Read::Bytes(b) if from_bytes(&b).1 == LoadState::Damaged => b,
        Read::TooLarge => match fs.read_own_file(&dir.join(FILE_NAME)) {
            Ok(b) => b,
            Err(_) => return Ok(()),
        },
        _ => return Ok(()),
    };
    let digits: String = now
        .to_string()
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    let stamp = format!("{}-{}", &digits[..8], &digits[8..14]);
    for n in 0..100u32 {
        let name = if n == 0 {
            format!("{FILE_NAME}.{stamp}.damaged")
        } else {
            format!("{FILE_NAME}.{stamp}-{n}.damaged")
        };
        match fs.write_new_file(&dir.join(name), &bytes) {
            Ok(_) => return Ok(()),
            Err(e) if e.kind == PlatformErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(PlatformError::new(
        "keep_damaged_aside",
        Some(dir),
        PlatformErrorKind::AlreadyExists,
        None,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use linkstone_core::platform::Native;
    use linkstone_testkit::TestDir;

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = TestDir::new();
        let (p, s) = load(&Native::default(), dir.path());
        assert_eq!(s, LoadState::Missing);
        assert_eq!(p, Preferences::default());
    }

    #[test]
    fn round_trip_with_odd_path_and_new_folders() {
        let dir = TestDir::new();
        let fs = Native::default();
        let prefs_dir = dir.join("App Data #1").join("Linkstone é");
        let mut p = Preferences {
            update_notice: true,
            ..Default::default()
        };
        let v = p.version_mut(&VersionId("abc".into()));
        v.main = Some("123#1".into());
        v.first_run_put_off = true;
        *v.account_mut(&AccountId("123#2".into())) = AccountPrefs {
            nickname: Some("Raid alt".into()),
            include: Some(false),
        };
        p.add_known_install(Path::new("D:/Games #2/World of Warcraft é"));
        save(&fs, &prefs_dir, &p).unwrap();
        let (back, state) = load(&fs, &prefs_dir);
        assert_eq!(state, LoadState::Ok);
        assert_eq!(back, p);
        assert_eq!(
            back.known_install_paths(),
            vec![PathBuf::from("D:/Games #2/World of Warcraft é")]
        );
        // Saving again replaces it; only the preferences file is left.
        save(&fs, &prefs_dir, &back).unwrap();
        assert_eq!(names(&prefs_dir), vec![FILE_NAME.to_string()]);
    }

    #[test]
    fn damaged_and_partial_files() {
        let (p, s) = from_bytes(b"\x00\x01 not json");
        assert_eq!(s, LoadState::Damaged);
        assert_eq!(p, Preferences::default());

        let (p, s) = from_bytes(
            br#"{"schema":1,"updateNotice":"yes","versions":{"a":{"main":"1#1"},"b":7}}"#,
        );
        assert_eq!(s, LoadState::Damaged);
        assert!(!p.update_notice);
        assert_eq!(
            p.version(&VersionId("a".into())).unwrap().main.as_deref(),
            Some("1#1")
        );
        assert!(p.version(&VersionId("b".into())).is_none());
    }

    #[test]
    fn older_and_newer_files() {
        let (p, s) = from_bytes(br#"{"versions":{"a":{"main":"1#1"}}}"#);
        assert_eq!(s, LoadState::Older);
        assert_eq!(
            p.version(&VersionId("a".into())).unwrap().main.as_deref(),
            Some("1#1")
        );

        let (p, s) = from_bytes(br#"{"schema":9,"updateNotice":true,"futureThing":[1,2]}"#);
        assert_eq!(s, LoadState::Newer);
        assert!(p.update_notice);
        let out = serde_json::to_value(&p).unwrap();
        assert_eq!(out["futureThing"], serde_json::json!([1, 2]));
        assert_eq!(out["schema"], 9);
    }

    #[test]
    fn damaged_file_is_kept_aside_before_saving() {
        let dir = TestDir::new();
        let fs = Native::default();
        std::fs::write(dir.join(FILE_NAME), b"{ broken").unwrap();
        let now: jiff::Timestamp = "2026-12-09T12:34:56Z".parse().unwrap();
        save_at(&fs, dir.path(), &Preferences::default(), now).unwrap();
        save_at(&fs, dir.path(), &Preferences::default(), now).unwrap();
        let aside = dir.join("preferences.json.20261209-123456.damaged");
        assert_eq!(std::fs::read(&aside).unwrap(), b"{ broken");
        assert_eq!(load(&fs, dir.path()).1, LoadState::Ok);
        assert_eq!(
            names(dir.path()),
            vec![
                FILE_NAME.to_string(),
                "preferences.json.20261209-123456.damaged".to_string()
            ]
        );
    }

    #[test]
    fn forever_servers_round_trip() {
        use crate::codes::{LearnedPlaystyle, Playstyle};
        let dir = TestDir::new();
        let fs = Native::default();
        let mut p = Preferences::default();
        let map = p.forever_servers.entry("wowf".into()).or_default();
        map.insert("93".into(), LearnedPlaystyle::Known(Playstyle::Pvp));
        map.insert("91".into(), LearnedPlaystyle::Conflict);
        save(&fs, dir.path(), &p).unwrap();
        assert_eq!(load(&fs, dir.path()), (p, LoadState::Ok));
    }

    #[test]
    fn unwritable_folder_is_an_error_not_a_panic() {
        let dir = TestDir::new();
        let blocker = dir.join("prefs");
        std::fs::write(&blocker, b"x").unwrap();
        assert!(save(&Native::default(), &blocker, &Preferences::default()).is_err());
    }
}
