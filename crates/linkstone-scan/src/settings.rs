//! Preferences: one JSON file in the folder the caller gives (the app's data folder).
//! Written atomically beside itself. A missing, older, newer or damaged file never stops
//! the app: whatever cannot be read falls back to defaults (FAILURE-MODES AP-02).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::codes::ForeverServers;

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
    pub accounts: BTreeMap<String, AccountPrefs>,
}

/// A path kept losslessly: UTF-16 code units on Windows, bytes elsewhere (FAILURE-MODES
/// A-08). `display` is for people only and is never used to open anything.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredPath {
    pub display: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub utf16: Option<Vec<u16>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<Vec<u8>>,
}

impl StoredPath {
    pub fn new(path: &Path) -> StoredPath {
        let display = path.to_string_lossy().into_owned();
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            StoredPath {
                display,
                utf16: Some(path.as_os_str().encode_wide().collect()),
                bytes: None,
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            StoredPath {
                display,
                utf16: None,
                bytes: Some(path.as_os_str().as_bytes().to_vec()),
            }
        }
    }

    /// The exact path, or `None` if it was stored on another kind of system.
    pub fn to_path(&self) -> Option<PathBuf> {
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStringExt;
            self.utf16
                .as_ref()
                .map(|w| PathBuf::from(OsString::from_wide(w)))
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            self.bytes
                .as_ref()
                .map(|b| PathBuf::from(OsString::from_vec(b.clone())))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownInstall {
    pub path: StoredPath,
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
    NotWritable(#[from] std::io::Error),
}

impl Preferences {
    pub fn version(&self, id: &str) -> Option<&VersionPrefs> {
        self.versions.get(id)
    }

    pub fn version_mut(&mut self, id: &str) -> &mut VersionPrefs {
        self.versions.entry(id.to_string()).or_default()
    }

    pub fn add_known_install(&mut self, path: &Path) {
        let stored = StoredPath::new(path);
        if !self.known_installs.iter().any(|k| k.path == stored) {
            self.known_installs.push(KnownInstall { path: stored });
        }
    }

    pub fn known_install_paths(&self) -> Vec<PathBuf> {
        self.known_installs
            .iter()
            .filter_map(|k| k.path.to_path())
            .collect()
    }
}

/// Reads `<dir>/preferences.json`. Never fails: the worst case is defaults.
pub fn load(dir: &Path) -> (Preferences, LoadState) {
    use std::io::Read;
    let path = dir.join(FILE_NAME);
    let file = match std::fs::File::open(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return (Preferences::default(), LoadState::Missing);
        }
        Err(_) => return (Preferences::default(), LoadState::Unreadable),
    };
    let mut bytes = Vec::new();
    if file.take(MAX_BYTES + 1).read_to_end(&mut bytes).is_err() {
        return (Preferences::default(), LoadState::Unreadable);
    }
    if bytes.len() as u64 > MAX_BYTES {
        return (Preferences::default(), LoadState::Damaged);
    }
    from_bytes(&bytes)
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

/// Writes `<dir>/preferences.json` atomically: a temp file in the same folder, flushed,
/// then renamed over the old one. Creates `dir` if needed. Nothing else is written.
pub fn save(dir: &Path, prefs: &Preferences) -> Result<(), SettingsError> {
    save_at(dir, prefs, jiff::Timestamp::now())
}

/// As [`save`], with the time used to name a damaged file kept aside.
pub fn save_at(dir: &Path, prefs: &Preferences, now: jiff::Timestamp) -> Result<(), SettingsError> {
    std::fs::create_dir_all(dir)?;
    keep_damaged_aside(dir, now)?;
    let bytes = serde_json::to_vec_pretty(prefs).map_err(std::io::Error::other)?;
    let mut temp = tempfile::Builder::new()
        .prefix(".preferences-")
        .suffix(".tmp")
        .tempfile_in(dir)?;
    temp.write_all(&bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(dir.join(FILE_NAME)).map_err(|e| e.error)?;
    Ok(())
}

/// A damaged preferences file is kept beside itself as
/// `preferences.json.<yyyymmdd-hhmmss>.damaged` before it is replaced. Written as a new file
/// (never replacing one) rather than renamed: `std::fs::rename` replaces an existing file and
/// is banned in this workspace (clippy.toml); the atomic save then replaces the original.
fn keep_damaged_aside(dir: &Path, now: jiff::Timestamp) -> std::io::Result<()> {
    use std::io::Read;
    let path = dir.join(FILE_NAME);
    let Ok(file) = std::fs::File::open(&path) else {
        return Ok(());
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    let damaged = bytes.len() as u64 > MAX_BYTES || from_bytes(&bytes).1 == LoadState::Damaged;
    if !damaged {
        return Ok(());
    }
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
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dir.join(name))
        {
            Ok(mut f) => {
                f.write_all(&bytes)?;
                return f.sync_all();
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("too many damaged preference copies"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let (p, s) = load(dir.path());
        assert_eq!(s, LoadState::Missing);
        assert_eq!(p, Preferences::default());
    }

    #[test]
    fn round_trip_with_odd_path() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Preferences {
            update_notice: true,
            ..Default::default()
        };
        let v = p.version_mut("abc");
        v.main = Some("123#1".into());
        v.first_run_put_off = true;
        v.accounts.insert(
            "123#2".into(),
            AccountPrefs {
                nickname: Some("Raid alt".into()),
                include: Some(false),
            },
        );
        p.add_known_install(Path::new("D:/Games #2/World of Warcraft é"));
        save(dir.path(), &p).unwrap();
        let (back, state) = load(dir.path());
        assert_eq!(state, LoadState::Ok);
        assert_eq!(back, p);
        assert_eq!(
            back.known_install_paths(),
            vec![PathBuf::from("D:/Games #2/World of Warcraft é")]
        );
        // Only the preferences file is left in the folder.
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![OsString::from(FILE_NAME)]);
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
        assert_eq!(p.version("a").unwrap().main.as_deref(), Some("1#1"));
        assert!(p.version("b").is_none());
    }

    #[test]
    fn older_and_newer_files() {
        let (p, s) = from_bytes(br#"{"versions":{"a":{"main":"1#1"}}}"#);
        assert_eq!(s, LoadState::Older);
        assert_eq!(p.version("a").unwrap().main.as_deref(), Some("1#1"));

        let (p, s) = from_bytes(br#"{"schema":9,"updateNotice":true,"futureThing":[1,2]}"#);
        assert_eq!(s, LoadState::Newer);
        assert!(p.update_notice);
        let out = serde_json::to_value(&p).unwrap();
        assert_eq!(out["futureThing"], serde_json::json!([1, 2]));
        assert_eq!(out["schema"], 9);
    }

    #[test]
    fn damaged_file_is_kept_aside_before_saving() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        std::fs::write(&path, b"{ broken").unwrap();
        let now: jiff::Timestamp = "2026-12-09T12:34:56Z".parse().unwrap();
        save_at(dir.path(), &Preferences::default(), now).unwrap();
        save_at(dir.path(), &Preferences::default(), now).unwrap();
        let aside = dir.path().join("preferences.json.20261209-123456.damaged");
        assert_eq!(std::fs::read(&aside).unwrap(), b"{ broken");
        assert_eq!(load(dir.path()).1, LoadState::Ok);
        // A healthy file is not copied again.
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn forever_servers_round_trip() {
        use crate::codes::{LearnedPlaystyle, Playstyle};
        let dir = tempfile::tempdir().unwrap();
        let mut p = Preferences::default();
        let map = p.forever_servers.entry("wowf".into()).or_default();
        map.insert("93".into(), LearnedPlaystyle::Known(Playstyle::Pvp));
        map.insert("91".into(), LearnedPlaystyle::Conflict);
        save(dir.path(), &p).unwrap();
        assert_eq!(load(dir.path()), (p, LoadState::Ok));
    }

    #[test]
    fn unwritable_folder_is_an_error_not_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        // A file where the folder should be.
        let blocker = dir.path().join("prefs");
        std::fs::write(&blocker, b"x").unwrap();
        assert!(save(&blocker, &Preferences::default()).is_err());
    }
}
