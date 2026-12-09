//! The app's own preferences that the detection crate's `preferences.json` has no field
//! for: the link switches, "Show hidden versions", "Include old accounts" and the
//! dismissed "already linked" note. Answered account questions moved to
//! `preferences.json`; older files that still hold some are read once and moved. One small JSON file beside
//! `preferences.json` in the app data folder, written atomically through [`ScopedFs`]
//! (a fresh temp file, then the one deliberate replace). A missing or damaged file means
//! defaults; it never stops the app.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use linkstone_core::model::{AccountId, VersionId};
use linkstone_core::platform::{Fs, PlatformError, PlatformErrorKind};
use linkstone_scan::settings::Preferences;
use linkstone_scan::status::AccountQuestion;
use serde::{Deserialize, Serialize};

use crate::wire::LinkSet;

pub const FILE_NAME: &str = "app-settings.json";
const SCHEMA: u32 = 1;
const MAX_BYTES: usize = 1024 * 1024;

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
    pub show_hidden_versions: bool,
    pub include_old_accounts: bool,
    /// Older files only: answered questions, moved into `preferences.json` at start
    /// ([`take_dismissed_questions`]) and never written again.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub dismissed_questions: BTreeMap<String, Vec<DismissedQuestion>>,
    /// Version ids whose "already linked" note got "Got it".
    pub found_linked_dismissed: BTreeSet<String>,
    /// Every "Back up everything now" made, finished or not, oldest first. Never removed.
    pub backups: Vec<BackupRecord>,
}

/// One "Back up everything now", as History lists it.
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
            show_hidden_versions: false,
            include_old_accounts: false,
            dismissed_questions: BTreeMap::new(),
            found_linked_dismissed: BTreeSet::new(),
            backups: Vec::new(),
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
    create_dirs(fs, dir)?;
    linkstone_scan::settings::check_own_place(fs, dir, FILE_NAME)?;
    let bytes = serde_json::to_vec_pretty(prefs).map_err(|_| {
        PlatformError::new("encode", Some(dir), PlatformErrorKind::InvalidName, None)
    })?;
    let stamp = jiff::Timestamp::now()
        .as_nanosecond()
        .rem_euclid(1_000_000_000_000);
    let temp = dir.join(format!(".{FILE_NAME}.{stamp}.tmp"));
    let id = fs.write_new_file(&temp, &bytes)?;
    if let Err(e) = fs.replace_file(&temp, &dir.join(FILE_NAME)) {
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
