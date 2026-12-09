//! What the engine is given. Detection (`linkstone-scan`) fills these; the engine never
//! looks for installs or accounts itself.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use linkstone_core::model::{AccountId, OpId, ShareSet, VersionId};
use serde::{Deserialize, Serialize};

pub use crate::settings::SettingsGroup;

/// One game version folder, such as `<root>\_retail_`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionInput {
    pub id: VersionId,
    /// The version folder, absolute, built from names as enumerated (I-10).
    pub folder: PathBuf,
    /// How players name it, e.g. "Retail". Used in restore point notes.
    pub name: String,
    /// Battle.net product code, e.g. `wow` (UN-09).
    pub product: Option<String>,
    /// The accounts under `WTF\Account`, by folder name exactly as enumerated.
    pub accounts: Vec<AccountInput>,
    /// The main account, if one has been chosen.
    pub main: Option<AccountId>,
}

/// One account folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountInput {
    pub id: AccountId,
    /// The folder name under `WTF\Account`, exactly as enumerated (FS-09, FS-10).
    pub folder: OsString,
    /// The display name the interface uses ("WoW2", or a nickname).
    pub label: String,
}

impl VersionInput {
    pub fn account(&self, id: &AccountId) -> Option<&AccountInput> {
        self.accounts.iter().find(|a| &a.id == id)
    }

    pub fn main_account(&self) -> Option<&AccountInput> {
        self.main.as_ref().and_then(|m| self.account(m))
    }

    pub(crate) fn account_by_folder(&self, folder: &OsStr) -> Option<&AccountInput> {
        self.accounts.iter().find(|a| a.folder == folder)
    }
}

/// `WTF\Account\<folder>`, relative to the version folder.
pub(crate) fn account_rel(folder: &OsStr) -> PathBuf {
    Path::new("WTF").join("Account").join(folder)
}

/// `WTF\Account\<folder>\SavedVariables`, relative to the version folder.
pub(crate) fn settings_rel(folder: &OsStr) -> PathBuf {
    account_rel(folder).join(SETTINGS)
}

pub(crate) const SETTINGS: &str = "SavedVariables";

/// A request the planner turns into a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub kind: RequestKind,
    /// Accounts the request is about. For `Link`, `Fix`, `Update`, `UnlinkAll` and
    /// `TakeOver` an empty list means every account except the main.
    pub accounts: Vec<AccountId>,
    /// What to bring over from the main (link and update). Its `game_settings` and
    /// `chat_windows` are deprecated and do nothing (`docs/COPY-OPTIONS.md` section 6):
    /// chosen settings are copied through `settings` instead.
    pub share: ShareSet,
    pub answers: Answers,
    /// Which groups of settings to copy from the main's `config-cache.wtf` (all off by
    /// default). Here rather than on the core's `ShareSet` until that gains them.
    #[serde(default)]
    pub settings: SettingGroups,
}

/// The four settings switches (`docs/COPY-OPTIONS.md` section 6). Default: all off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingGroups {
    pub camera: bool,
    pub nameplates: bool,
    pub chat_options: bool,
    pub gameplay_options: bool,
}

impl SettingGroups {
    /// The chosen groups, in a fixed order.
    pub fn chosen(&self) -> Vec<SettingsGroup> {
        let mut out = Vec::new();
        if self.camera {
            out.push(SettingsGroup::Camera);
        }
        if self.nameplates {
            out.push(SettingsGroup::Nameplates);
        }
        if self.chat_options {
            out.push(SettingsGroup::ChatOptions);
        }
        if self.gameplay_options {
            out.push(SettingsGroup::GameplayOptions);
        }
        out
    }
}

impl Request {
    pub fn new(kind: RequestKind) -> Self {
        Self {
            kind,
            accounts: Vec::new(),
            share: ShareSet::default(),
            answers: Answers::default(),
            settings: SettingGroups::default(),
        }
    }

    pub fn with_settings(mut self, settings: SettingGroups) -> Self {
        self.settings = settings;
        self
    }

    pub fn with_accounts(mut self, accounts: impl IntoIterator<Item = AccountId>) -> Self {
        self.accounts = accounts.into_iter().collect();
        self
    }

    pub fn with_share(mut self, share: ShareSet) -> Self {
        self.share = share;
        self
    }

    pub fn with_answers(mut self, answers: Answers) -> Self {
        self.answers = answers;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RequestKind {
    /// First time and adding accounts.
    Link,
    /// Repair links a game update removed or broke (EX-05, EX-06, EX-07, EX-11, EX-12).
    Fix,
    /// Re-copy the main's changed keybinds, macros, layout (CP-14, MC-06).
    Update,
    /// Make another account the main (MC-01 to MC-05).
    ChangeMain { new_main: AccountId },
    /// Every account gets its own real folder back: a copy of what it uses now (UN-04).
    UnlinkAll,
    /// Accounts whose folder is a link to somewhere other than the main: record the old
    /// target, remove that link safely, link to the main (ruling 11, EX-16).
    TakeOver,
    /// "Bring back" what a past operation replaced, for the chosen accounts (section 3 UN).
    BringBack { from: OpId },
}

/// Answers to the plan's questions. Anything unanswered takes the safe default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answers {
    /// Accounts linked somewhere outside whose link may be replaced (EX-16). Default: leave.
    pub take_over: Vec<AccountId>,
    /// Read-only files that may be replaced (CP-08). Default: skip.
    pub replace_read_only: Vec<(AccountId, CopyFile)>,
    /// Which settings win when the new main has its own (MC-02). No default.
    pub winner: Option<Winner>,
    /// Bring back what is left of a partly missing restore point (EX-20). Default: no.
    pub accept_partial: bool,
    /// Second review N-2: make the chosen main the shared settings even though existing
    /// links already lead to another account (whose folder is kept in a backup). Default:
    /// no.
    #[serde(default)]
    pub replace_shared: bool,
    /// N-1, N-3: bring back even though the record of links taken out is missing or
    /// differs (the history's own record is used), or an old link now leads into the game
    /// folder. Default: no.
    #[serde(default)]
    pub accept_changed_links: bool,
    /// IMPROVEMENTS 1.3: copy these whole-file things although the main's
    /// file looks reset (`Question::MainLooksReset`). Default: such a thing is left out
    /// of the run and everything else proceeds.
    #[serde(default)]
    pub copy_reset_main: Vec<CopyFile>,
    /// The same for settings groups whose every name vanished from the main's file
    /// (`Question::SettingsLookReset`).
    #[serde(default)]
    pub copy_reset_settings: Vec<SettingsGroup>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Winner {
    /// "The ones your accounts use now".
    Current,
    /// "WoW3's own".
    NewMainsOwn,
}

/// The account-level files Linkstone copies (RESEARCH "The settings folder"). Never
/// `cache.md5`, never character folders (CP-06, CP-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CopyFile {
    Keybinds,
    Macros,
    HudLayout,
    GameSettings,
    ChatWindows,
    ChatFrontend,
}

impl CopyFile {
    pub const ALL: [CopyFile; 6] = [
        CopyFile::Keybinds,
        CopyFile::Macros,
        CopyFile::HudLayout,
        CopyFile::GameSettings,
        CopyFile::ChatWindows,
        CopyFile::ChatFrontend,
    ];

    pub fn file_name(self) -> &'static str {
        match self {
            CopyFile::Keybinds => "bindings-cache.wtf",
            CopyFile::Macros => "macros-cache.txt",
            CopyFile::HudLayout => "edit-mode-cache-account.txt",
            CopyFile::GameSettings => "config-cache.wtf",
            CopyFile::ChatWindows => "chat-cache.txt",
            CopyFile::ChatFrontend => "chat-frontend-cache.txt",
        }
    }

    pub fn wanted(self, share: &ShareSet) -> bool {
        match self {
            CopyFile::Keybinds => share.keybinds,
            CopyFile::Macros => share.macros,
            CopyFile::HudLayout => share.hud_layout,
            // Deprecated: no longer copied as whole files (`docs/COPY-OPTIONS.md` section
            // 6). Game settings travel as chosen groups (`Request::settings`); chat windows
            // are per character and not copied.
            CopyFile::GameSettings | CopyFile::ChatWindows | CopyFile::ChatFrontend => {
                let _ = (share.game_settings, share.chat_windows);
                false
            }
        }
    }

    pub fn loss(self) -> Loss {
        match self {
            CopyFile::Keybinds => Loss::Keybinds,
            CopyFile::Macros => Loss::Macros,
            CopyFile::HudLayout => Loss::HudLayout,
            CopyFile::GameSettings => Loss::GameSettings,
            CopyFile::ChatWindows | CopyFile::ChatFrontend => Loss::ChatWindows,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CopyFile::Keybinds => "keybinds",
            CopyFile::Macros => "macros",
            CopyFile::HudLayout => "HUD layout",
            CopyFile::GameSettings => "game settings",
            CopyFile::ChatWindows | CopyFile::ChatFrontend => "chat windows",
        }
    }
}

/// What an account will lose (replaced, and kept in a backup), for the review screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Loss {
    AddonSettings,
    Keybinds,
    Macros,
    HudLayout,
    GameSettings,
    ChatWindows,
}
