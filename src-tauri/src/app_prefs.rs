//! The app's own preferences that the detection crate's `preferences.json` has no field
//! for: the link switches, the hidden versions, "Include old accounts", the
//! dismissed "already linked" note and the full backups' settings. Answered account questions moved to
//! `preferences.json`; older files that still hold some are read once and moved. One small JSON file beside
//! `preferences.json` in the app data folder, written atomically through [`ScopedFs`]
//! (a fresh temp file, then the one deliberate replace). A missing or damaged file means
//! defaults; it never stops the app.
//!
//! The record of backups used to be kept here (`backups`) and is now in its own file
//! (`crate::backups`). Older files that still hold records are read once, even over the
//! size cap (years of records could pass it), and the records moved out; the settings in
//! such a file are kept.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use linkstone_core::model::{AccountId, VersionId};
use linkstone_core::platform::{Fs, PlatformError, PlatformErrorKind};
use linkstone_scan::settings::Preferences;
use linkstone_scan::status::AccountQuestion;
use serde::{Deserialize, Serialize};

use crate::wire::{HowOften, LinkSet};

pub const FILE_NAME: &str = "app-settings.json";
const SCHEMA: u32 = 1;
const MAX_BYTES: usize = 1024 * 1024;
/// An older file over [`MAX_BYTES`] is still read when that is because of the backup
/// records it holds, up to this size, so they can be moved out and nothing is lost.
const MIGRATE_MAX_BYTES: usize = 64 * 1024 * 1024;
/// At most this many hidden version ids are kept. Past it, ids of versions no longer
/// found are dropped first; a version still found is never shown again on its own.
pub const MAX_HIDDEN_VERSIONS: usize = 64;

/// Hides or shows `id`. When the set is over [`MAX_HIDDEN_VERSIONS`], ids not in `found`
/// (versions no longer found) are dropped, in id order, until it fits or none is left.
pub fn set_hidden(app: &mut AppPrefs, id: &str, hidden: bool, found: &BTreeSet<String>) {
    if hidden {
        app.hidden_versions.insert(id.to_string());
    } else {
        app.hidden_versions.remove(id);
    }
    let stale: Vec<String> = app
        .hidden_versions
        .iter()
        .filter(|h| !found.contains(*h))
        .cloned()
        .collect();
    for s in stale {
        if app.hidden_versions.len() <= MAX_HIDDEN_VERSIONS {
            break;
        }
        app.hidden_versions.remove(&s);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DismissedQuestion {
    pub question: AccountQuestionKey,
    pub account_id: String,
}

/// `AccountQuestion` as stored (the scan crate's type only serialises).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccountQuestionKey {
    LinkBroke,
    PlayedWhileUnlinked,
    UnpluggedDrive,
    OutsideFolder,
}

impl From<AccountQuestionKey> for AccountQuestion {
    fn from(q: AccountQuestionKey) -> Self {
        match q {
            AccountQuestionKey::LinkBroke => AccountQuestion::LinkBroke,
            AccountQuestionKey::PlayedWhileUnlinked => AccountQuestion::PlayedWhileUnlinked,
            AccountQuestionKey::UnpluggedDrive => AccountQuestion::UnpluggedDrive,
            AccountQuestionKey::OutsideFolder => AccountQuestion::OutsideFolder,
        }
    }
}

impl From<AccountQuestion> for AccountQuestionKey {
    fn from(q: AccountQuestion) -> Self {
        match q {
            AccountQuestion::LinkBroke => AccountQuestionKey::LinkBroke,
            AccountQuestion::PlayedWhileUnlinked => AccountQuestionKey::PlayedWhileUnlinked,
            AccountQuestion::UnpluggedDrive => AccountQuestionKey::UnpluggedDrive,
            AccountQuestion::OutsideFolder => AccountQuestionKey::OutsideFolder,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppPrefs {
    pub schema: u32,
    pub link: LinkSet,
    // An older file's `showHiddenVersions` is read and dropped (unknown fields are
    // ignored): old installs are shown by default now (DECISIONS 2026-12-09, late).
    pub include_old_accounts: bool,
    /// The versions the person hid, by id (`set_version_hidden`). Kept out of the
    /// `Settings` that `set_settings` writes whole, so a stale write of those can never
    /// hide or show a version. Ids of versions no longer found are kept (they may come
    /// back), up to [`MAX_HIDDEN_VERSIONS`] in all.
    pub hidden_versions: BTreeSet<String>,
    /// Older files only: answered questions, moved into `preferences.json` at start
    /// ([`take_dismissed_questions`]) and never written again.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub dismissed_questions: BTreeMap<String, Vec<DismissedQuestion>>,
    /// Version ids whose "already linked" note got "Got it".
    pub found_linked_dismissed: BTreeSet<String>,
    /// Older files only: the record of backups, moved into `backups.json` at start
    /// (`crate::backups`) and never written here again.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub backups: Vec<BackupRecord>,
    /// The full backups' settings. Kept out of the `Settings` that `set_settings` writes
    /// whole, so a stale write of those can never change these.
    pub backup_settings: StoredBackupSettings,
}

/// The full backups' settings as stored. Only `folder` is acted on today; the others are
/// stored and returned for the Backups page and nothing reads them yet (no backup before
/// a change, no schedule, no removal, no background start).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StoredBackupSettings {
    pub before_change: bool,
    pub scheduled: bool,
    pub how_often: HowOften,
    /// 3, 5 or 10; anything else reads as 5.
    pub keep: u8,
    /// The folder the person chose; `None`: "Linkstone backups" in their user folder.
    pub folder: Option<linkstone_core::model::EncodedPath>,
    pub background: bool,
}

impl Default for StoredBackupSettings {
    fn default() -> Self {
        StoredBackupSettings {
            before_change: true,
            scheduled: false,
            how_often: HowOften::Weekly,
            keep: 5,
            folder: None,
            background: false,
        }
    }
}

impl StoredBackupSettings {
    /// The number kept, as one of the three allowed.
    pub fn keep(&self) -> u8 {
        if matches!(self.keep, 3 | 5 | 10) {
            self.keep
        } else {
            5
        }
    }
}

/// One "Back up everything now" as older versions recorded it in this file. Read only to
/// be moved into `backups.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRecord {
    /// The History id (`backup-<uuid>`).
    pub id: String,
    pub version_id: String,
    /// The backup folder (its "(unfinished)" name when not complete), lossless.
    pub folder: linkstone_core::model::EncodedPath,
    /// UTC, RFC 3339.
    pub when: String,
    pub files: u64,
    pub files_total: u64,
    pub bytes: u64,
    pub complete: bool,
}

impl Default for AppPrefs {
    fn default() -> Self {
        AppPrefs {
            schema: SCHEMA,
            link: LinkSet::default(),
            include_old_accounts: false,
            hidden_versions: BTreeSet::new(),
            dismissed_questions: BTreeMap::new(),
            found_linked_dismissed: BTreeSet::new(),
            backups: Vec::new(),
            backup_settings: StoredBackupSettings::default(),
        }
    }
}

/// Moves answered questions from an older `app-settings.json` into the preferences.
/// Returns whether anything moved (both files then need saving).
pub fn take_dismissed_questions(app: &mut AppPrefs, prefs: &mut Preferences) -> bool {
    if app.dismissed_questions.is_empty() {
        return false;
    }
    for (version, list) in std::mem::take(&mut app.dismissed_questions) {
        let vp = prefs.version_mut(&VersionId(version));
        for d in list {
            vp.dismiss(&AccountId(d.account_id), d.question.into());
        }
    }
    true
}

/// Reads `<dir>/app-settings.json`. Never fails: the worst case is defaults.
pub fn load(fs: &dyn Fs, dir: &Path) -> AppPrefs {
    // Never through a link at the name (N3-8): a link reads as unreadable (defaults).
    match fs.read_own_file(&dir.join(FILE_NAME)) {
        Ok(bytes) if bytes.len() <= MAX_BYTES => match serde_json::from_slice(&bytes) {
            Ok(p) => p,
            Err(e) => {
                log::warn!("{FILE_NAME} could not be read, using defaults: {e}");
                AppPrefs::default()
            }
        },
        // Over the cap: an older file grown by its backup records is read once so they
        // can be moved out (`crate::backups`); anything else over it means defaults.
        Ok(bytes) if bytes.len() <= MIGRATE_MAX_BYTES => {
            match serde_json::from_slice::<AppPrefs>(&bytes) {
                Ok(p) if !p.backups.is_empty() => {
                    log::info!(
                        "{FILE_NAME} is over its size because of {} backup records; they move out",
                        p.backups.len()
                    );
                    p
                }
                _ => {
                    log::warn!("{FILE_NAME} is too large, using defaults");
                    AppPrefs::default()
                }
            }
        }
        Ok(_) => {
            log::warn!("{FILE_NAME} is too large, using defaults");
            AppPrefs::default()
        }
        Err(e) if e.is_not_found() => AppPrefs::default(),
        Err(e) => {
            log::warn!("{FILE_NAME} could not be opened, using defaults: {e}");
            AppPrefs::default()
        }
    }
}

/// Writes `<dir>/app-settings.json` atomically. `fs` must be the app's [`ScopedFs`].
///
/// [`ScopedFs`]: crate::guard::ScopedFs
pub fn save(fs: &dyn Fs, dir: &Path, prefs: &AppPrefs) -> Result<(), PlatformError> {
    let bytes = serde_json::to_vec_pretty(prefs).map_err(|_| {
        PlatformError::new("encode", Some(dir), PlatformErrorKind::InvalidName, None)
    })?;
    write_atomic(fs, dir, FILE_NAME, &bytes)
}

/// Writes `<dir>/<name>` atomically: a fresh temp file beside it, then the one deliberate
/// replace. Never through a link at the folder or the name (N3-8). `fs` must be the app's
/// [`ScopedFs`](crate::guard::ScopedFs).
pub fn write_atomic(
    fs: &dyn Fs,
    dir: &Path,
    name: &str,
    bytes: &[u8],
) -> Result<(), PlatformError> {
    create_dirs(fs, dir)?;
    linkstone_scan::settings::check_own_place(fs, dir, name)?;
    let stamp = jiff::Timestamp::now()
        .as_nanosecond()
        .rem_euclid(1_000_000_000_000);
    let temp = dir.join(format!(".{name}.{stamp}.tmp"));
    let id = fs.write_new_file(&temp, bytes)?;
    if let Err(e) = fs.replace_file(&temp, &dir.join(name)) {
        let _ = fs.remove_own_file(&temp, id);
        return Err(e);
    }
    Ok(())
}

/// Create `dir` and any missing parents, one folder at a time.
pub fn create_dirs(fs: &dyn Fs, dir: &Path) -> Result<(), PlatformError> {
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
