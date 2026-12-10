//! The app's own wire types: everything that crosses the boundary and is not a detection
//! view (those are in `linkstone_scan::view`). Shapes and names are `src/api/CONTRACT.md`'s;
//! the TypeScript in `src/bindings/` is generated from these (see `bindings`).
//!
//! The plan, progress, history and undo types are filled from `linkstone-engine` (see
//! `engine_map`); in the look-only build the commands that would return them answer
//! `notAvailableYet`.

pub use linkstone_scan::view::LinkThing;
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

/// The contract's `ErrorCode`, plus `notAvailableYet`: the look-only build (no `changes`
/// feature) does not do this, or the command is not offered at all (`set_update_notice`).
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
    /// No longer sent by any command: `backup_everything` works in every build. Kept so
    /// interface code that still names it type-checks.
    NotBuiltYet,
    /// Bring back of something done before a later change of main: refused. "Change the
    /// main back first."
    MainChangedSince,
    /// `apply_plan`: something on disk changed since the plan was reviewed, or the id is
    /// not (or no longer) a plan the interface was shown. Nothing was changed; show
    /// `plan` (a new id) when present, else build the plan again.
    PlanChanged,
    /// `backup_everything`: the chosen folder is the game folder or inside it.
    DestinationInsideGame,
    /// `backup_everything`: the chosen folder cannot take a backup (missing, not a plain
    /// folder, read-only, unreadable); `detail` says which.
    DestinationNotUsable,
    /// `backup_everything`: the version has no settings folder to back up, or it is a
    /// link Linkstone does not follow; `detail` says which.
    NothingToBackUp,
    /// `apply_plan` / `undo`: the plan still has a question that must be answered first
    /// (`unanswered` names their kinds). Nothing was changed; build the plan (or the
    /// bring back) again with the answers.
    QuestionsUnanswered,
    /// The main cannot be used for this: none is chosen, its folder is missing or broken,
    /// or its settings folder is itself a link. `detail` says which.
    MainNotUsable,
    /// changeMain: the account chosen as the new main needs fixing first.
    NewMainNeedsFixing,
    /// undo: nothing of this entry's restore point is left to bring back.
    BackupMissing,
    /// undo: this entry cannot be brought back from here.
    NotUndoable,
    /// The version is look-only until its interrupted run or damaged history is sorted
    /// out (the card says how); `detail` names the reason.
    LookOnly,
}

/// The kind of a `PlanQuestion`, as `UiError.unanswered` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum QuestionKind {
    WhichSettingsWin,
    ReplaceReadOnly,
    MainLooksReset,
    OthersUseAnotherMain,
    ChangedLinks,
    BackupPartial,
}

/// A rejected command. `detail` is for "Copy report" only. (The optional parts are boxed
/// to keep it small: it is every command's error type.)
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UiError {
    pub code: ErrorCode,
    /// fileInUse: the program holding the file, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<String>")]
    pub program: Option<Box<str>>,
    /// notEnoughSpace: the drive and the sizes.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<String>")]
    pub drive: Option<Box<str>>,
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
    /// questionsUnanswered: the kinds still to answer, each once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<Vec<QuestionKind>>")]
    pub unanswered: Option<Box<Vec<QuestionKind>>>,
    /// questionsUnanswered from `undo`: every question the bring back asks now, as
    /// `preview_undo` would list them, so the interface can ask again at once.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<Vec<PlanQuestion>>")]
    pub questions: Option<Box<Vec<PlanQuestion>>>,
    /// planChanged from `apply_plan`: the plan built again from the same request on
    /// today's disk, under a new id, to review before it can be applied. Absent when the
    /// id was never issued (or the rebuild failed): build the plan again.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<Plan>")]
    pub plan: Option<Box<Plan>>,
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
            unanswered: None,
            questions: None,
            plan: None,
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
    /// The game runs there only through Wine; Linkstone runs natively.
    Linux,
}

impl PlatformName {
    /// The system this build was made for. Every other system (none is built) is reported
    /// as Windows, the one whose wording is the default.
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            PlatformName::Macos
        } else if cfg!(target_os = "linux") {
            PlatformName::Linux
        } else {
            PlatformName::Windows
        }
    }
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
    /// The look-only build: nothing that changes game files is available.
    pub look_only: bool,
}

/// One boolean per `LinkThing`. Defaults: the first four on, the four settings groups
/// off. Saved switches from before (`gameSettings`, `chatWindows`) are dropped on load;
/// missing ones take their default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct LinkSet {
    pub addon_settings: bool,
    pub keybinds: bool,
    pub macros: bool,
    pub hud_layout: bool,
    pub camera: bool,
    pub nameplates: bool,
    pub chat_options: bool,
    pub gameplay_options: bool,
}

impl Default for LinkSet {
    fn default() -> Self {
        LinkSet {
            addon_settings: true,
            keybinds: true,
            macros: true,
            hud_layout: true,
            camera: false,
            nameplates: false,
            chat_options: false,
            gameplay_options: false,
        }
    }
}

impl LinkSet {
    /// The settings groups switched on, in a fixed order.
    pub fn groups(&self) -> Vec<linkstone_engine::SettingsGroup> {
        use linkstone_engine::SettingsGroup as G;
        [
            (self.camera, G::Camera),
            (self.nameplates, G::Nameplates),
            (self.chat_options, G::ChatOptions),
            (self.gameplay_options, G::GameplayOptions),
        ]
        .into_iter()
        .filter_map(|(on, g)| on.then_some(g))
        .collect()
    }
}

/// Written whole by `set_settings`. Which versions are hidden is not in here: it changes
/// only through `set_version_hidden`, so a stale write of these can never hide or show
/// one. (`showHiddenVersions` is gone; an older interface that still sends it is ignored.)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub link: LinkSet,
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
    /// Places recovery could not match: what, where, and a step a person can take.
    /// Omitted when empty.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attention: Option<Vec<Attention>>,
}

/// What a state that matched nothing is (the engine's `AttentionKind`). `other`: a kind
/// a newer engine adds, by its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AttentionKind {
    /// An account's addon settings are in both of two places, or in neither.
    SettingsInTwoPlaces,
    /// A copied file (keybinds, macros...) is in both of two places, or in neither.
    CopiedFile {
        file: String,
    },
    /// Something Linkstone did not make is at one of its own temporary names.
    UnexpectedTempItem,
    /// The account's old link was already removed; its target is in the backup's note.
    OldLinkGone,
    /// A link or folder is not what Linkstone recorded there.
    Changed,
    Other {
        name: String,
    },
}

/// One place that needs a person to look. Nothing in these states was deleted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Attention {
    /// For `reveal_attention` ("Show in File Explorer"): stable while the app runs.
    pub id: String,
    pub kind: AttentionKind,
    /// The account concerned, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<AccountIdTs>")]
    pub account_id: Option<String>,
    /// Relative to the version folder.
    pub path: String,
    /// The other place (a backup), relative to the version folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub other: Option<String>,
    pub nothing_lost: bool,
    /// A plain step to put things right by hand.
    pub help: String,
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
    /// Windows Security, ransomware protection. Windows only.
    RansomwareProtection,
    /// System Settings, Privacy & Security, Files and Folders. macOS only.
    FilesAndFolders,
}

/// Windows Security at its ransomware protection page (a fixed address).
pub const RANSOMWARE_PROTECTION_URL: &str = "windowsdefender://ransomwareprotection";

/// System Settings at Privacy & Security, Files and Folders (a fixed address). Not
/// verified on a real Mac: `docs/MAC.md` 4 records the `x-apple.systempreferences:` scheme
/// with its exact anchors UNVERIFIED per macOS release; this is the commonly given one. On
/// a release that does not know the anchor, System Settings opens at its first page.
pub const FILES_AND_FOLDERS_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders";

impl SystemPage {
    /// The address that opens `self` on `platform`, or why it cannot be opened there.
    /// Each page exists on one system only; any other pairing is refused.
    pub fn url_on(self, platform: PlatformName) -> Result<&'static str, &'static str> {
        match (self, platform) {
            (SystemPage::RansomwareProtection, PlatformName::Windows) => {
                Ok(RANSOMWARE_PROTECTION_URL)
            }
            (SystemPage::RansomwareProtection, _) => Err("Windows Security exists only on Windows"),
            (SystemPage::FilesAndFolders, PlatformName::Macos) => Ok(FILES_AND_FOLDERS_URL),
            (SystemPage::FilesAndFolders, _) => {
                Err("the Files and Folders settings exist only on macOS")
            }
        }
    }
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
    /// Accounts this entry adopted (a link another tool made): bring back cannot undo an
    /// adoption. Omitted when none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<Vec<AccountIdTs>>")]
    pub adopted: Option<Vec<String>>,
    /// Files of this backup a later bring back moved back into place ("moved back on
    /// ..."); not missing. Omitted when none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub moved_back: Option<Vec<MovedBack>>,
    /// Why this entry cannot be brought back, when it cannot (also absent in the look-only
    /// build, where nothing can be).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub not_undoable: Option<NotUndoable>,
    /// `mainChangedSince`: the main when this entry was made ("Change the main back to
    /// WoW1 first").
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<AccountIdTs>")]
    pub main_then: Option<String>,
    /// `backup` entries: why the backup was made.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<BackupReason>,
    /// `backup` entries: that version's first complete backup. Omitted otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub first: Option<bool>,
}

/// Why a History entry cannot be brought back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum NotUndoable {
    NotFinished,
    NothingToBringBack,
    MainChangedSince,
    BackupMissing,
}

/// Bytes the restore points of one version hold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VersionBytes {
    #[ts(as = "VersionIdTs")]
    pub version_id: String,
    #[ts(type = "number")]
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MovedBack {
    /// The bring back that took them.
    #[ts(as = "HistoryIdTs")]
    pub by: String,
    #[ts(as = "TimeTs")]
    pub when: String,
    #[ts(type = "number")]
    pub files: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryResult {
    pub entries: Vec<HistoryEntry>,
    /// Backups another tool made; listed, never touched.
    pub older_backups: u32,
    /// Bytes held by every restore point on disk, including those hidden from the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub stored_bytes: Option<u64>,
    /// The same, per version (versions with none are left out).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stored_by_version: Option<Vec<VersionBytes>>,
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
    /// What must or may be answered before this bring back runs, given the answers the
    /// preview was asked with (`backupPartial`, `changedLinks` are blocking: `undo` with
    /// them unanswered is refused with `questionsUnanswered`).
    pub questions: Vec<PlanQuestion>,
    /// Accounts of the entry that will not come back, with why (`backupHoldsLinks`,
    /// `backupDamaged`, `backupMissing`...). Omitted when none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub not_brought_back: Option<Vec<NotBroughtBack>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NotBroughtBack {
    #[ts(as = "AccountIdTs")]
    pub account_id: String,
    pub notes: Vec<PlanNote>,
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
    /// Unlink only the accounts in `include` (not the main; at least one).
    Unlink,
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
    /// link: the accounts the user has switched on. (Absent: none.)
    #[serde(default)]
    #[ts(as = "Vec<AccountIdTs>")]
    pub include: Vec<String>,
    /// The Link switches. (Absent: their defaults.)
    #[serde(default)]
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
    /// Answers to `replaceReadOnly`: the read-only files the user agreed to replace.
    /// Every read-only file not listed is left as it is, and its question stays in the
    /// plan, so absent and empty both mean "leave them all".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub replace_read_only: Option<Vec<ReadOnlyFile>>,
    /// "Let Linkstone manage this": accounts whose other tool's link Linkstone replaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<Vec<AccountIdTs>>")]
    pub take_over: Option<Vec<String>>,
    /// Things whose main looks wiped that the user chose to copy anyway (answers to
    /// `mainLooksReset`). Unanswered, such a thing is left out and the rest proceeds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub copy_reset_main: Option<Vec<LinkThing>>,
    /// Answer to `othersUseAnotherMain` (link, repair): the account the question named
    /// (whose settings the existing links lead to). The chosen main's become the shared
    /// ones and that account's folder is kept in a restore point. Taken only while the
    /// question names exactly this account; otherwise the question stays and `apply_plan`
    /// refuses with `questionsUnanswered`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<AccountIdTs>")]
    pub replace_shared: Option<String>,
}

/// One read-only file: the account and the thing (keybinds, macros, HUD layout).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReadOnlyFile {
    #[ts(as = "AccountIdTs")]
    pub account_id: String,
    pub thing: LinkThing,
}

/// The answer to `backupPartial`: the counts the user was shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PartialCounts {
    #[ts(type = "number")]
    pub have: u64,
    #[ts(type = "number")]
    pub total: u64,
}

// `rename_all_fields`: every field is camelCase (`accountId`, `osError`, `onMain`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PlanNote {
    DifferentLogin,
    /// A file where the addon settings folder belongs (EX-14).
    UnexpectedFile,
    /// The account's copy is newer than the main's (CP-03). `mainCount`, `ownCount`: how
    /// many keybinds or macros the main's file and the account's own file hold; absent
    /// for the HUD layout, or when a file could not be measured (one that counts none
    /// but is not empty is not measured). Never sent for an account keybinds or macros
    /// file that is empty in fact (no bytes, or only blank lines).
    ChangedMoreRecently {
        thing: LinkThing,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional, type = "number")]
        main_count: Option<u64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional, type = "number")]
        own_count: Option<u64>,
    },
    /// A read-only file, left as it is until the user says to replace it (CP-08).
    ReadOnly {
        thing: LinkThing,
    },
    TakesOverOtherTool,
    /// Already uses the main's addon settings.
    AlreadyLinked,
    /// The main has no such file (CP-01); `macros`: the main has no macros.
    MainFileMissing {
        thing: LinkThing,
    },
    /// The main's file is empty (CP-02).
    MainFileEmpty {
        thing: LinkThing,
    },
    /// Played while not linked: it saved its own settings (EX-07).
    SavedWhileUnlinked,
    /// An empty settings folder where a link was (EX-06).
    EmptyFolder,
    /// Its own folder is an exact copy of the main's (EX-17).
    CopyOfMain,
    /// Backups another tool left beside the settings (EX-02).
    OlderBackups {
        count: u32,
    },
    /// Uses another account's settings (EX-04), through a chain of links (EX-11).
    SharedWithAccount {
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional, as = "Option<AccountIdTs>")]
        account_id: Option<String>,
        chain: bool,
    },
    /// Uses a folder outside the game (EX-16).
    SharedOutside,
    /// A broken link (EX-05, EX-12); `osError` for the report.
    Broken {
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        os_error: Option<i32>,
    },
    /// Characters with their own keybinds or macros, never touched (CP-07).
    CharactersKeepOwn {
        count: u32,
    },
    /// Links inside a folder that are not copied (UN-04).
    LinksInsideSkipped {
        #[ts(type = "number")]
        count: u64,
    },
    /// A link inside the account's own settings.
    LinksInside,
    /// Something other than a file where a copied file belongs.
    TargetNotAFile {
        thing: LinkThing,
    },
    NotLinked,
    /// The whole account folder is a link (EX-09).
    AccountFolderIsLink,
    /// Bring back: the backup is missing (EX-19).
    BackupMissing,
    /// Bring back: part of the backup is missing (EX-20).
    BackupPartial {
        #[ts(type = "number")]
        have: u64,
        #[ts(type = "number")]
        total: u64,
    },
    /// Bring back: the old link pointed at a folder that no longer exists.
    LinkTargetGone,
    IsMain,
    /// A change of main copies nothing (MC-06).
    NothingCopied,
    /// Its own folder is the one `count` other accounts use now; it goes into the backup
    /// and they will use the main's.
    UsedByOthers {
        count: u32,
    },
    /// The folder treats names case-sensitively; left alone.
    CaseSensitiveFolder,
    /// Linked before by another tool and reset by a game update; fixing links it again.
    ResetByGameUpdate,
    /// Links inside the settings folder go into the backup as links and come back.
    LinksInsideKept {
        count: u32,
    },
    /// A link that comes back points at something that is no longer a folder (`target`,
    /// as recorded); it comes back as recorded.
    LinkTargetNotAFolder {
        target: String,
    },
    /// An old link inside the settings folder had no destination text, so it could not be
    /// put back; its name is left free.
    LinkNotRecreated,
    /// The settings file (`config-cache.wtf`) on the main (`onMain`) or on this account
    /// is too large, not a plain file, or (this account's only) read-only: chosen
    /// settings are not copied for it.
    SettingsFileRefused {
        on_main: bool,
        /// `tooLarge`, `notAPlainFile`, `composedCheckFailed` (the merged file failed its
        /// check; the account's file is left exactly as it was) or `readOnly` (the
        /// account's file is read-only or Locked, as players set it on purpose; it is left
        /// as it is and never unlocked).
        reason: String,
    },
    /// Bring back: this account's restore point holds a link it should not; it is not
    /// brought back (nothing is changed for it).
    BackupHoldsLinks {
        #[ts(as = "AccountIdTs")]
        account_id: String,
    },
    /// Bring back: this account's restore point is damaged or was written by a newer
    /// Linkstone; it is not brought back.
    BackupDamaged {
        #[ts(as = "AccountIdTs")]
        account_id: String,
    },
    /// Two accounts given are the same folder on disk; this one is left alone.
    SameFolderAsAnother,
    /// The reset guard held `thing` back for this account: it keeps its own until the
    /// matching `mainLooksReset` question is answered in `copyResetMain`.
    HeldBack {
        thing: LinkThing,
        reason: HeldBackReason,
    },
    /// A note a newer engine adds, by its name.
    Other {
        name: String,
    },
}

/// Why the reset guard held a thing back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HeldBackReason {
    /// The main's lost most of what the accounts hold from the last copy.
    MainLooksReset,
    /// First copy: the main holds far less than this account's own.
    MainHasFarLess,
}

/// Why a bring back asks `changedLinks`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ChangedLinksReason {
    /// The record of links taken out of the account's backup is missing, damaged or
    /// differs from the history (answered: the history's own record is used).
    RecordDamaged,
    /// An old link that would come back now leads into the game folder.
    LeadsIntoGame,
}

/// What copying one chosen settings group does to an account's file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SettingChange {
    pub group: LinkThing,
    pub changed: u32,
    pub added: u32,
    pub removed: u32,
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
    /// Per chosen settings group: how many named settings change, are added, are removed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub setting_changes: Option<Vec<SettingChange>>,
    /// Things left out for this account because the main has far less of them (the
    /// first-copy guard: "Keybinds not copied: your main has far fewer"). Omitted when none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub main_has_far_less: Option<Vec<LinkThing>>,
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
    /// The main's `thing` looks wiped (`now` against `before` on the accounts): it is
    /// left out of this plan unless the request answers it in `copyResetMain`. Every such
    /// question in a plan names a thing that is left out right now.
    MainLooksReset {
        thing: LinkThing,
        #[ts(type = "number")]
        before: u64,
        #[ts(type = "number")]
        now: u64,
        /// The first-copy guard: the account the main has far less than.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional, as = "Option<AccountIdTs>")]
        compared_with: Option<String>,
    },
    /// Blocking. With no history naming a main, existing links lead to `accountId`'s
    /// addon settings (`count` accounts use them), not the chosen main's. Answered by
    /// `replaceShared: accountId`: the chosen main's become the shared ones and
    /// `accountId`'s folder is kept in a restore point. Raised by link and repair plans.
    OthersUseAnotherMain {
        #[ts(as = "AccountIdTs")]
        account_id: String,
        count: u32,
    },
    /// Blocking. Bring back: the links taken out of `accountId`'s backup cannot be put
    /// back exactly as recorded (`reason`). Answered by naming `accountId` in
    /// `acceptChangedLinks` on `preview_undo` / `undo` (every account asked about must be
    /// named). Each account and reason at most once.
    ChangedLinks {
        #[ts(as = "AccountIdTs")]
        account_id: String,
        reason: ChangedLinksReason,
    },
    /// Blocking. Bring back: only `have` of the restore point's `total` items are left.
    /// Answered by listing `{ have, total }` in `acceptPartial` on `undo` (what is there
    /// comes back); every such question asked must be listed.
    BackupPartial {
        #[ts(type = "number")]
        have: u64,
        #[ts(type = "number")]
        total: u64,
    },
}

impl PlanQuestion {
    pub fn kind(&self) -> QuestionKind {
        match self {
            PlanQuestion::WhichSettingsWin { .. } => QuestionKind::WhichSettingsWin,
            PlanQuestion::ReplaceReadOnly { .. } => QuestionKind::ReplaceReadOnly,
            PlanQuestion::MainLooksReset { .. } => QuestionKind::MainLooksReset,
            PlanQuestion::OthersUseAnotherMain { .. } => QuestionKind::OthersUseAnotherMain,
            PlanQuestion::ChangedLinks { .. } => QuestionKind::ChangedLinks,
            PlanQuestion::BackupPartial { .. } => QuestionKind::BackupPartial,
        }
    }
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
    /// "Back up everything now" and `back_up_now`, after each file. `versionId`: the
    /// version being backed up (counts are that version's).
    BackupProgress {
        #[ts(type = "number")]
        files_done: u64,
        #[ts(type = "number")]
        files_total: u64,
        #[ts(type = "number")]
        bytes_done: u64,
        #[ts(type = "number")]
        bytes_total: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional, as = "Option<VersionIdTs>")]
        version_id: Option<String>,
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
    /// An old link inside this account's settings folder had no destination text, so it
    /// could not be put back; its name is left free.
    LinkNotRecreated {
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
    /// States the run met that matched nothing; the version is look-only until a person
    /// has looked. Omitted when empty.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attention: Option<Vec<Attention>>,
    /// The main's addon settings folder changed during the run: the account being changed
    /// was put back and the run stopped. Omitted when false.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub main_folder_changed: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    /// The backup folder (its "(unfinished)" name when not complete). Absent when the
    /// folder picker was cancelled.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    #[ts(type = "number")]
    pub bytes: u64,
    /// Files copied and verified.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub files: Option<u64>,
    /// Files that could not be copied (changed while copying, unreadable, a name the
    /// destination cannot hold). Omitted when none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub files_not_copied: Option<u64>,
    /// Links met and recorded in the backup's note (never followed). Omitted when none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub links_recorded: Option<u64>,
    /// Stopped before the end (cancelled or an error): the folder keeps its
    /// "(unfinished)" name and is listed in History. Omitted when complete.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unfinished: Option<bool>,
    /// Cancelled between files. Omitted otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cancelled: Option<bool>,
    /// Stopped between files because this version's game was opened (not a person's
    /// cancel; `cancelled` is then absent). Omitted otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub game_started: Option<bool>,
    /// The backup's id (its History id) when a folder was made.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<HistoryIdTs>")]
    pub backup_id: Option<String>,
}

// ---------------------------------------------------------------------------------------
// Full backups (the Backups page)

/// Why a backup was made. Only `byHand` is made today.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BackupReason {
    ByHand,
    BeforeChange,
    Scheduled,
}

impl From<linkstone_backup::Reason> for BackupReason {
    fn from(r: linkstone_backup::Reason) -> Self {
        match r {
            linkstone_backup::Reason::ByHand => BackupReason::ByHand,
            linkstone_backup::Reason::BeforeChange => BackupReason::BeforeChange,
            linkstone_backup::Reason::Scheduled => BackupReason::Scheduled,
        }
    }
}

/// How often scheduled backups run. Stored only: there is no schedule yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HowOften {
    Daily,
    TwiceWeekly,
    #[default]
    Weekly,
}

/// The full backups' settings. Kept apart from `Settings`: `set_settings` never touches
/// them. Only `folder` is acted on today; the rest are stored and returned.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackupSettings {
    /// Back up a version before every change (stored only: not built yet).
    pub before_change: bool,
    /// Backups on a schedule (stored only: not built yet).
    pub scheduled: bool,
    pub how_often: HowOften,
    /// How many of the newest are kept besides the first (stored only: nothing is removed).
    #[ts(type = "3 | 5 | 10")]
    pub keep: u8,
    /// The folder chosen; absent: the default ("Linkstone backups" in Documents).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub folder: Option<String>,
    /// Running in the background (stored only: never registered in this build).
    pub background: bool,
}

/// `set_backup_settings`: the four values it stores.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackupSettingsChange {
    pub before_change: bool,
    pub scheduled: bool,
    pub how_often: HowOften,
    #[ts(type = "3 | 5 | 10")]
    pub keep: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BackupFolderState {
    /// Usable (or the default, made when the first backup needs it: `willBeMade`).
    Ok,
    /// The folder chosen is not there (an unplugged drive, renamed, removed).
    Missing,
    /// It is there but cannot take backups: `refused` says why.
    NotUsable,
    /// No folder chosen, and no Documents or user folder to put the default in.
    NotChosen,
}

/// Reasons to think twice about a backup folder; none of them refuses it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum BackupFolderWarning {
    /// Inside a folder a cloud service syncs: every backup would be uploaded.
    CloudSynced {
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        service: Option<String>,
    },
    /// On a removable drive.
    Removable,
    /// On a network drive or share.
    Network,
    /// On the same drive as a game: a failing drive takes both.
    SameDriveAsGame,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackupFolderView {
    /// The folder, for display. Absent with `notChosen`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    pub state: BackupFolderState,
    /// The default folder (none was chosen).
    pub is_default: bool,
    /// The default folder is not there yet; the first backup makes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub will_be_made: Option<bool>,
    /// `notUsable`: why, as `destinationNotUsable` / `destinationInsideGame` details say it
    /// (`insideGame`, `insideAppData`, `isLink`, `notAPlainFolder`, `readOnly`,
    /// `unreadable`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub refused: Option<String>,
    /// Bytes of the backups recorded in this folder that are still there.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub bytes_used: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub free_bytes: Option<u64>,
    pub warnings: Vec<BackupFolderWarning>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BackupSetState {
    Ok,
    /// The backup's folder is not there.
    Missing,
    /// It stopped before the end: `have` of `total` files.
    Unfinished {
        #[ts(type = "number")]
        have: u64,
        #[ts(type = "number")]
        total: u64,
    },
    /// Its manifest is missing, or differs from the one written.
    Damaged,
}

/// One version's backup in a set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackupSetVersion {
    /// For `open_restore_point` ("Show in File Explorer").
    #[ts(as = "HistoryIdTs")]
    pub backup_id: String,
    #[ts(as = "VersionIdTs")]
    pub version_id: String,
    /// How players named the version then ("Retail"); absent for older records.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
    #[ts(as = "TimeTs")]
    pub when: String,
    #[ts(type = "number")]
    pub bytes: u64,
    #[ts(type = "number")]
    pub files: u64,
    pub state: BackupSetState,
    pub reason: BackupReason,
    /// That version's first complete backup. Omitted otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub first: Option<bool>,
    /// Stopped because the game was opened. Omitted otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub game_started: Option<bool>,
}

/// Versions backed up together by one press.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackupSet {
    pub set_id: String,
    /// The first version's time.
    #[ts(as = "TimeTs")]
    pub when: String,
    pub reason: BackupReason,
    pub versions: Vec<BackupSetVersion>,
}

/// What the record of backups could be read as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BackupRecordState {
    Ok,
    /// The record file is gone though backups had been recorded: earlier backups are not
    /// listed (they are still on disk).
    Missing,
    /// It was damaged: kept aside, a new one begun; earlier backups are not listed.
    Damaged,
    /// It was too large: kept aside, a new one begun; earlier backups are not listed.
    TooLarge,
    /// It cannot be read: backups made now are listed until Linkstone closes.
    Unreadable,
}

impl From<crate::backups::RecordState> for BackupRecordState {
    fn from(s: crate::backups::RecordState) -> Self {
        use crate::backups::RecordState as R;
        match s {
            R::Ok => BackupRecordState::Ok,
            R::Missing => BackupRecordState::Missing,
            R::Damaged => BackupRecordState::Damaged,
            R::TooLarge => BackupRecordState::TooLarge,
            R::Unreadable => BackupRecordState::Unreadable,
        }
    }
}

/// Running in the background: always off and not registered in this build.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundState {
    pub on: bool,
    pub registered: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackupsOverview {
    pub settings: BackupSettings,
    pub folder: BackupFolderView,
    pub record: BackupRecordState,
    /// The newest set, wherever it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_set: Option<BackupSet>,
    /// Sets in the current backup folder, newest first.
    pub sets: Vec<BackupSet>,
    /// Sets in other folders (a folder used before, "Back up everything now"), newest
    /// first. Never moved or removed.
    pub elsewhere: Vec<BackupSet>,
    pub background: BackgroundState,
    /// When the next scheduled backup is due. Absent: there is no schedule yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<TimeTs>")]
    pub next_due: Option<String>,
    /// Absent: there is no schedule yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub overdue: Option<bool>,
    /// A backup is running now. Absent in this build.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub running: Option<bool>,
}

/// One version of `back_up_now`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackUpNowVersion {
    #[ts(as = "VersionIdTs")]
    pub version_id: String,
    /// What was made, when a backup ran (absent when it was refused or not started).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub result: Option<BackupResult>,
    /// Why it was refused, or what stopped it (with the existing codes).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<UiError>,
    /// Not started: the person cancelled during an earlier version. Omitted otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub not_started: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackUpNowResult {
    pub set_id: String,
    pub versions: Vec<BackUpNowVersion>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BackupFolderChange {
    /// False when the picker was cancelled: nothing changed.
    pub changed: bool,
    pub folder: BackupFolderView,
}
