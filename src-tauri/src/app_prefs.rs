//! The app's own preferences that the detection crate's `preferences.json` has no field
//! for: the link switches, "Show hidden versions", "Include old accounts", answered
//! account questions and the dismissed "already linked" note. One small JSON file beside
//! `preferences.json` in the app data folder, written atomically through [`ScopedFs`]
//! (a fresh temp file, then the one deliberate replace). A missing or damaged file means
//! defaults; it never stops the app.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use linkstone_core::platform::{Fs, PlatformError, PlatformErrorKind};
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
    /// Per version id: the account questions answered "Not now" or "Leave it".
    pub dismissed_questions: BTreeMap<String, Vec<DismissedQuestion>>,
    /// Version ids whose "already linked" note got "Got it".
    pub found_linked_dismissed: BTreeSet<String>,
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
        }
    }
}

/// Reads `<dir>/app-settings.json`. Never fails: the worst case is defaults.
pub fn load(fs: &dyn Fs, dir: &Path) -> AppPrefs {
    match fs.read_file(&dir.join(FILE_NAME)) {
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
