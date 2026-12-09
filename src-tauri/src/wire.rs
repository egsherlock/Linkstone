//! The app's own wire types: everything that crosses the boundary and is not a detection
//! view (those are in `linkstone_scan::view`). Shapes and names are `src/api/CONTRACT.md`'s;
//! the TypeScript in `src/bindings/` is generated from these (see `bindings`).
//!
//! The plan, progress, history and undo types are declared here in phase 1 so the command
//! signatures are final; the engine fills them in phase 2.

use linkstone_scan::status::LinkThing;
use linkstone_scan::view::{AccountIdTs, StatusReasonView, TimeTs, VersionIdTs};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use linkstone_scan::view::BlockerView as Blocker;

/// `HistoryId`: opaque; the operation's id in the journal.
#[derive(TS)]
#[ts(rename = "HistoryId")]
pub struct HistoryIdTs(pub String);

/// `PlanId`: valid until applied or the app closes.
#[derive(TS)]
#[ts(rename = "PlanId")]
pub struct PlanIdTs(pub String);

// ---------------------------------------------------------------------------------------
// Errors

/// The contract's `ErrorCode`, plus `notAvailableYet`: the look-only build cannot do this
/// yet (phase 1 of the app, before the engine is wired in).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    FileInUse,
    AccessDenied,
    ProgramFilesNoPermission,
    RansomwareProtection,
    NotEnoughSpace,
    GameRunning,
    OtherWindow,
    Busy,
    Unknown,
    NotAvailableYet,
    /// `apply_plan`: something on disk changed since the plan was reviewed. Nothing was
    /// changed; build the plan again and show it.
    PlanChanged,
}

/// A rejected command. `detail` is for "Copy report" only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UiError {
    pub code: ErrorCode,
    /// fileInUse: the program holding the file, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub program: Option<String>,
    /// notEnoughSpace: the drive and the sizes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub drive: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub needed_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub free_bytes: Option<u64>,
    /// Technical detail, shown only inside "Copy report".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub detail: Option<String>,
}

impl UiError {
    pub fn new(code: ErrorCode, detail: impl Into<String>) -> Self {
        UiError {
            code,
            program: None,
            drive: None,
            needed_bytes: None,
            free_bytes: None,
            detail: Some(detail.into()),
        }
    }
    pub fn unknown(detail: impl Into<String>) -> Self {
        Self::new(ErrorCode::Unknown, detail)
    }
    /// The look-only build refuses every command that would change game files.
    pub fn not_available_yet(command: &str) -> Self {
        Self::new(
            ErrorCode::NotAvailableYet,
            format!("{command} is not available in this look-only build"),
        )
    }
}

impl std::fmt::Display for UiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.code)?;
        if let Some(d) = &self.detail {
            write!(f, ": {d}")?;
        }
        Ok(())
    }
}

impl std::error::Error for UiError {}

// ---------------------------------------------------------------------------------------
// App, settings, recovery, folder picking

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PlatformName {
    Windows,
    Macos,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    #[ts(inline)]
    pub platform: PlatformName,
    pub webview_version: Option<String>,
    /// Started from inside a zip file: the app only says to unzip it first.
    pub run_from_zip: bool,
    /// Preferences could not be saved; everything else works.
    pub preferences_read_only: bool,
    /// The look-only build: nothing that changes game files is available. Always sent;
    /// optional in the TypeScript only until the mock backend sends it too.
    #[ts(optional)]
    pub look_only: Option<bool>,
}

/// One boolean per `LinkThing`. Defaults: the first four on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LinkSet {
    pub addon_settings: bool,
    pub keybinds: bool,
    pub macros: bool,
    pub hud_layout: bool,
    pub game_settings: bool,
    pub chat_windows: bool,
}

impl Default for LinkSet {
    fn default() -> Self {
        LinkSet {
            addon_settings: true,
            keybinds: true,
            macros: true,
            hud_layout: true,
            game_settings: false,
            chat_windows: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub link: LinkSet,
    pub show_hidden_versions: bool,
    pub include_old_accounts: bool,
    pub tell_me_after_update: bool,
    /// The once-only offer on the finished screen has been shown.
    pub update_notice_offered: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryItem {
    #[ts(as = "VersionIdTs")]
    pub version_id: String,
    #[ts(as = "AccountIdTs")]
    pub account_id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryReport {
    pub finished: Vec<RecoveryItem>,
    pub rolled_back: Vec<RecoveryItem>,
    /// Versions whose game was open, so tidying up waits for it to close.
    #[ts(as = "Vec<VersionIdTs>")]
    pub waiting_for_game: Vec<String>,
    pub needs_attention: Vec<String>,
    #[ts(as = "Vec<VersionIdTs>")]
    pub safe_mode: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PickOutcome {
    Root,
    NotWow,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PickFolderResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    #[ts(inline)]
    pub result: PickOutcome,
}

/// `open_system_settings` pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SystemPage {
    RansomwareProtection,
}

// ---------------------------------------------------------------------------------------
// History and undo

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HistoryKind {
    Link,
    Repair,
    Update,
    ChangeMain,
    UnlinkAll,
    Backup,
    BringBack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BackupState {
    Ok,
    Missing,
    Partial {
        #[ts(type = "number")]
        have: u64,
        #[ts(type = "number")]
        total: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    #[ts(as = "HistoryIdTs")]
    pub id: String,
    #[ts(as = "VersionIdTs")]
    pub version_id: String,
    #[ts(as = "TimeTs")]
    pub when: String,
    pub kind: HistoryKind,
    /// Accounts changed, in licence order.
    #[ts(as = "Vec<AccountIdTs>")]
    pub account_ids: Vec<String>,
    pub things: Vec<LinkThing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<AccountIdTs>")]
    pub new_main: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<HistoryIdTs>")]
    pub undid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<HistoryIdTs>")]
    pub undone_by: Option<String>,
    pub undoable: bool,
    pub backup: BackupState,
    #[ts(type = "number")]
    pub restore_point_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub saved_to: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryResult {
    pub entries: Vec<HistoryEntry>,
    /// Backups another tool made; listed, never touched.
    pub older_backups: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AccountNow {
    LinkedToMain,
    OwnSettings,
    NotLinked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AccountNowEntry {
    #[ts(as = "AccountIdTs")]
    pub account_id: String,
    pub now: AccountNow,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UndoPreview {
    #[ts(as = "Vec<AccountIdTs>")]
    pub comes_back: Vec<String>,
    pub per_account_now: Vec<AccountNowEntry>,
    pub also_undoes_newer: bool,
}

// ---------------------------------------------------------------------------------------
// Plans

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PlanKind {
    Link,
    Repair,
    Update,
    ChangeMain,
    UnlinkAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Winner {
    Current,
    NewMainsOwn,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BuildPlanRequest {
    #[ts(as = "VersionIdTs")]
    pub version_id: String,
    pub kind: PlanKind,
    /// link: the accounts the user has switched on.
    #[ts(as = "Vec<AccountIdTs>")]
    pub include: Vec<String>,
    pub link: LinkSet,
    /// link: the main the user picked on "Which account is your main?".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<AccountIdTs>")]
    pub main: Option<String>,
    /// changeMain: the account that becomes the main.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<AccountIdTs>")]
    pub new_main: Option<String>,
    /// changeMain: whose addon settings every account uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, inline)]
    pub winner: Option<Winner>,
    /// Read-only files the user chose to leave as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<Vec<AccountIdTs>>")]
    pub skip_read_only: Option<Vec<String>>,
    /// "Let Linkstone manage this": accounts whose other tool's link Linkstone replaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<Vec<AccountIdTs>>")]
    pub take_over: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PlanNote {
    DifferentLogin,
    UnexpectedFile,
    ChangedMoreRecently { thing: LinkThing },
    ReadOnly { thing: LinkThing },
    TakesOverOtherTool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AccountPlan {
    #[ts(as = "AccountIdTs")]
    pub account_id: String,
    pub include: bool,
    /// Addon settings already the main's (another tool or an earlier link).
    pub already_linked: bool,
    /// What this account will lose; empty means "Nothing to replace".
    pub loses: Vec<LinkThing>,
    pub notes: Vec<PlanNote>,
    /// Why it starts left out, for the "Not linking" group.
    pub left_out_reason: Option<StatusReasonView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PlanQuestion {
    WhichSettingsWin {
        #[ts(as = "AccountIdTs")]
        new_main: String,
    },
    ReplaceReadOnly {
        #[ts(as = "AccountIdTs")]
        account_id: String,
        thing: LinkThing,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    #[ts(as = "PlanIdTs")]
    pub plan_id: String,
    #[ts(as = "VersionIdTs")]
    pub version_id: String,
    pub kind: PlanKind,
    pub accounts: Vec<AccountPlan>,
    /// Accounts in the linking list (include = true), for the summary sentence.
    pub link_count: u32,
    pub questions: Vec<PlanQuestion>,
    pub blockers: Vec<Blocker>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<AccountIdTs>")]
    pub new_main: Option<String>,
}

// ---------------------------------------------------------------------------------------
// Progress and results

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AccountStep {
    Waiting,
    BackingUp,
    Linking,
    BringingBack,
    Checking,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ProgressEvent {
    Started {
        total_accounts: u32,
    },
    AccountStep {
        #[ts(as = "AccountIdTs")]
        account_id: String,
        step: AccountStep,
    },
    AccountDone {
        #[ts(as = "AccountIdTs")]
        account_id: String,
    },
    AccountFailed {
        #[ts(as = "AccountIdTs")]
        account_id: String,
        error: UiError,
        rolled_back: bool,
    },
    BlockedByGame {
        #[ts(as = "VersionIdTs")]
        version_id: String,
    },
    BlockedByBattleNet {
        #[ts(as = "VersionIdTs")]
        version_id: String,
    },
    Unblocked {
        #[ts(as = "VersionIdTs")]
        version_id: String,
    },
    Finished {
        done: u32,
        failed: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FinishNote {
    MainHasNoMacros,
    MainFileEmpty {
        thing: LinkThing,
    },
    CharacterKeybinds {
        count: u32,
    },
    KeybindsBroughtBack {
        #[ts(as = "AccountIdTs")]
        account_id: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FailedAccount {
    #[ts(as = "AccountIdTs")]
    pub account_id: String,
    pub error: UiError,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    #[ts(as = "Option<HistoryIdTs>")]
    pub history_id: Option<String>,
    pub done: u32,
    pub failed: Vec<FailedAccount>,
    /// The whole run was refused before any account changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub refused: Option<UiError>,
    /// The user pressed Cancel while it waited for the game; nothing changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cancelled: Option<bool>,
    pub notes: Vec<FinishNote>,
    /// The next version first run should offer ("Next: Forever"), or null.
    #[ts(as = "Option<VersionIdTs>")]
    pub next_version: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    #[ts(type = "number")]
    pub bytes: u64,
}
