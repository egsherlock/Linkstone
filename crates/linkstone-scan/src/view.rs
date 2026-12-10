//! What the interface reads: the exact shapes of `src/api/CONTRACT.md` (`ScanResult`,
//! `VersionSummary`, `VersionDetail`, `AccountView`, `Character`, `MainProposal`,
//! `Blocker`...). Separate from the internal types so those can keep lossless paths and
//! richer states. Every type here derives `ts_rs::TS`; the app crate writes them to
//! `src/bindings/` and a test there fails when the committed bindings are stale.
//!
//! Where the internal evaluation knows more than the contract can carry, this module maps
//! it onto the nearest contract value and says so beside the mapping. Times are RFC 3339 in
//! UTC; the interface does the wording.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use jiff::Timestamp;
use serde::Serialize;
use ts_rs::TS;

use linkstone_core::model::{AccountId, VersionId};
use linkstone_engine::settings::SettingsGroup;

use crate::checks::{Blocker, Checks};
use crate::codes::{Expansion, Playstyle, VersionCode};
use crate::detect::{
    Account, Character, CountSource, Place, PlayTime, RealmSummary, Scan, Version,
};
use crate::propose::{self, AddonDataSize, ExistingSharing, LoginGroup, Proposal, ProposalReason};
use crate::settings::Preferences;
pub use crate::status::FirstRunState;
use crate::status::{
    AccountQuestion, Card, Condition, LinkThing as StatusThing, LookOnlyReason, Note, Reason,
    Status, VersionStatus,
};

// ---------------------------------------------------------------------------------------
// Names the contract gives to plain strings. TypeScript only: the Rust side keeps the
// core's own id types, and fields point at these with `#[ts(as = ...)]`.

/// `VersionId`: opaque, stable for the life of the install.
#[derive(TS)]
#[ts(rename = "VersionId")]
pub struct VersionIdTs(pub String);

/// `AccountId`: opaque, stable for the life of the install.
#[derive(TS)]
#[ts(rename = "AccountId")]
pub struct AccountIdTs(pub String);

/// `CharacterId`: folder-based, stable.
#[derive(TS)]
#[ts(rename = "CharacterId")]
pub struct CharacterIdTs(pub String);

/// `Time`: an ISO 8601 time with offset.
#[derive(TS)]
#[ts(rename = "Time")]
pub struct TimeTs(pub String);

// ---------------------------------------------------------------------------------------
// Characters

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(rename = "Place")]
pub enum PlaceView {
    Realm { name: String },
    Playstyle { value: Playstyle },
}

/// The three outcomes of CHARACTERS 2.3.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(rename = "LastPlayed")]
pub enum LastPlayedView {
    At {
        #[ts(as = "TimeTs")]
        when: String,
    },
    NotOnThisPc,
    /// Times reset in bulk, in the future, or not readable.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "Character")]
pub struct CharacterView {
    #[ts(as = "CharacterIdTs")]
    pub id: String,
    pub name: String,
    pub place: Option<PlaceView>,
    pub last_played: LastPlayedView,
    /// Probably still on the game's own list: in the newest `AddOns.txt` cluster, or
    /// always true when the count comes from folders only.
    pub listed: bool,
    /// The game's class ID (1 Warrior to 13 Evoker) when the character's own settings
    /// name one valid for this version (CHARACTERS 8); absent when unknown. The
    /// interface owns names and colours.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub class_id: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(rename = "RealmSummary")]
pub enum RealmSummaryView {
    Single { place: PlaceView },
    Many,
    None,
}

// ---------------------------------------------------------------------------------------
// What can be linked or copied

/// The contract's `LinkThing` (`docs/COPY-OPTIONS.md` section 6): addon settings are
/// linked; keybinds, macros and the HUD layout are copied as whole files; camera,
/// nameplates, chat options and gameplay options are copied as chosen settings. The
/// retired whole-file "game settings" and "chat windows" copies have no place here.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, serde::Deserialize, TS,
)]
#[serde(rename_all = "camelCase")]
pub enum LinkThing {
    AddonSettings,
    Keybinds,
    Macros,
    HudLayout,
    Camera,
    Nameplates,
    ChatOptions,
    GameplayOptions,
}

impl LinkThing {
    pub fn group(g: SettingsGroup) -> LinkThing {
        match g {
            SettingsGroup::Camera => LinkThing::Camera,
            SettingsGroup::Nameplates => LinkThing::Nameplates,
            SettingsGroup::ChatOptions => LinkThing::ChatOptions,
            SettingsGroup::GameplayOptions => LinkThing::GameplayOptions,
            #[allow(unreachable_patterns)]
            _ => LinkThing::GameplayOptions,
        }
    }

    /// The settings group this is, if it is one.
    pub fn as_group(self) -> Option<SettingsGroup> {
        Some(match self {
            LinkThing::Camera => SettingsGroup::Camera,
            LinkThing::Nameplates => SettingsGroup::Nameplates,
            LinkThing::ChatOptions => SettingsGroup::ChatOptions,
            LinkThing::GameplayOptions => SettingsGroup::GameplayOptions,
            _ => return None,
        })
    }

    /// From the journal's and detection's keys (`keybinds`, `camera`...). The retired
    /// `gameSettings` and `chatWindows` keys give none.
    pub fn from_key(key: &str) -> Option<LinkThing> {
        Some(match key {
            "addonSettings" => LinkThing::AddonSettings,
            "keybinds" => LinkThing::Keybinds,
            "macros" => LinkThing::Macros,
            "hudLayout" => LinkThing::HudLayout,
            other => LinkThing::group(SettingsGroup::from_key(other)?),
        })
    }
}

/// Detection's things in the contract's terms. Its catch-all "game settings" stands for
/// the settings groups (`groups`, from the watch); "chat windows" is retired.
fn things(list: &[StatusThing], groups: &[SettingsGroup]) -> Vec<LinkThing> {
    let mut out = Vec::new();
    for t in list {
        match t {
            StatusThing::AddonSettings => out.push(LinkThing::AddonSettings),
            StatusThing::Keybinds => out.push(LinkThing::Keybinds),
            StatusThing::Macros => out.push(LinkThing::Macros),
            StatusThing::HudLayout => out.push(LinkThing::HudLayout),
            StatusThing::GameSettings => out.extend(groups.iter().map(|g| LinkThing::group(*g))),
            #[allow(unreachable_patterns)]
            _ => {}
        }
    }
    out.sort();
    out.dedup();
    out
}

// ---------------------------------------------------------------------------------------
// Accounts

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(rename = "LoginGroup")]
pub enum LoginGroupView {
    Yours,
    Other { n: u32 },
    Legacy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CountSourceView {
    GameList,
    Folders,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AddonDataSizeView {
    None,
    Little,
    Normal,
}

/// The contract's `StatusReason`. The evaluation's extra `couldNotRead` (K9) has no
/// contract value: such a row is sent with no reason and the `notLinked` condition, so it
/// reads "Not linked" and never claims more than is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "StatusReason")]
pub enum StatusReasonView {
    TurnedOff,
    DifferentLogin,
    NotPlayedForAYear,
    SetUpByAnotherTool,
    ManagedByAnotherProgram,
    UnsupportedFolderSetting,
    OutsideFolder,
    LinkBroke,
    GameUpdateUnlinked,
    PlayedWhileUnlinked,
    OldCopy,
    LinkedThroughAnother,
    DriveNotConnected,
}

impl StatusReasonView {
    pub fn from_reason(r: Reason) -> Option<StatusReasonView> {
        use StatusReasonView as V;
        Some(match r {
            Reason::TurnedOff => V::TurnedOff,
            Reason::DifferentLogin => V::DifferentLogin,
            Reason::NotPlayedForAYear => V::NotPlayedForAYear,
            Reason::SetUpByAnotherTool => V::SetUpByAnotherTool,
            Reason::ManagedByAnotherProgram => V::ManagedByAnotherProgram,
            Reason::UnsupportedFolderSetting => V::UnsupportedFolderSetting,
            Reason::OutsideFolder => V::OutsideFolder,
            Reason::LinkBroke => V::LinkBroke,
            Reason::GameUpdateUnlinked => V::GameUpdateUnlinked,
            Reason::PlayedWhileUnlinked => V::PlayedWhileUnlinked,
            Reason::OldCopy => V::OldCopy,
            Reason::LinkedThroughAnother => V::LinkedThroughAnother,
            Reason::DriveNotConnected => V::DriveNotConnected,
            Reason::CouldNotRead => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "AccountView")]
pub struct AccountView {
    #[ts(as = "AccountIdTs")]
    pub id: AccountId,
    /// The name the game shows at login: "WoW2", or an old-style account's own name in
    /// capitals.
    pub licence_name: String,
    pub licence_index: u32,
    /// The folder is a name, not `<number>#<n>`.
    pub old_style: bool,
    /// Details panel only.
    pub folder: String,
    pub nickname: Option<String>,
    pub login_group: LoginGroupView,
    pub last_played: LastPlayedView,
    pub character_count: u32,
    #[ts(inline)]
    pub character_count_source: CountSourceView,
    /// Up to three (CONTRACT `topCharacters`).
    pub top_characters: Vec<CharacterView>,
    pub realm_summary: RealmSummaryView,
    /// Listed characters played over a year ago, for the folded group's count.
    pub old_character_count: u32,
    /// Folders beyond the game's list: "Older characters on this PC (n)".
    pub leftover_folder_count: u32,
    /// The main: saved, named by the journal, or found from links another tool made.
    pub is_main: bool,
    /// Against the saved main, or the proposal before one is saved.
    pub include: bool,
    /// A licence that appeared since the last link.
    pub is_new: bool,
    /// From the same evaluation as the version's card.
    pub conditions: Vec<Condition>,
    pub reason: Option<StatusReasonView>,
    pub own_things: Vec<LinkThing>,
    pub uses: Vec<LinkThing>,
    pub broken: Vec<LinkThing>,
    pub notes: Vec<Note>,
    #[ts(inline)]
    pub addon_data_size: AddonDataSizeView,
    /// What this account had before it was first linked, when bringing that back for this
    /// account alone would be accepted now. Filled by the app from the engine.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before_linking: Option<BeforeLinking>,
    /// Not linked, and the install's own history says the latest change to this account
    /// was an unlink: whoever is signed in, keep it out of "New, not linked yet" and
    /// "link the rest" nudges. Present only when true. Filled by the app.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unlinked_by_choice: Option<bool>,
}

/// The History entry whose backup holds an account's own settings from before it was
/// first linked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BeforeLinking {
    /// The History entry's id (a `HistoryId`).
    pub history_id: String,
    #[ts(as = "TimeTs")]
    pub when: String,
}

// ---------------------------------------------------------------------------------------
// Versions, cards, blockers

/// The contract's `LookOnlyReason`. The evaluation's two extra reasons map onto the
/// nearest contract one: `mainLinkedToAccount` (the main uses another account's addon
/// settings, EX-08) becomes `twoMains` with both accounts, and `mainUnusable` (the main's
/// folder is a link, a file, another program's or unreadable) becomes `mainFolderMissing`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "LookOnlyReason")]
pub enum LookOnlyReasonView {
    SafeMode,
    OtherWindowsUser,
    MovedByAnotherTool,
    RestorePointsMoved,
    OtherWindow,
    HistoryDamaged,
    NewerHistory,
    ProgramFilesNoPermission,
    MainKeptOutside,
    MainFolderMissing,
    TwoMains,
    UnsupportedDrive,
    CloudFolder,
    WaitingToTidy,
}

impl From<LookOnlyReason> for LookOnlyReasonView {
    fn from(r: LookOnlyReason) -> Self {
        use LookOnlyReasonView as V;
        match r {
            LookOnlyReason::SafeMode => V::SafeMode,
            LookOnlyReason::OtherWindowsUser => V::OtherWindowsUser,
            LookOnlyReason::MovedByAnotherTool => V::MovedByAnotherTool,
            LookOnlyReason::RestorePointsMoved => V::RestorePointsMoved,
            LookOnlyReason::OtherWindow => V::OtherWindow,
            LookOnlyReason::HistoryDamaged => V::HistoryDamaged,
            LookOnlyReason::NewerHistory => V::NewerHistory,
            LookOnlyReason::ProgramFilesNoPermission => V::ProgramFilesNoPermission,
            LookOnlyReason::MainKeptOutside => V::MainKeptOutside,
            LookOnlyReason::MainFolderMissing | LookOnlyReason::MainUnusable => {
                V::MainFolderMissing
            }
            LookOnlyReason::TwoMains | LookOnlyReason::MainLinkedToAccount => V::TwoMains,
            LookOnlyReason::UnsupportedDrive => V::UnsupportedDrive,
            LookOnlyReason::CloudFolder => V::CloudFolder,
            LookOnlyReason::WaitingToTidy => V::WaitingToTidy,
        }
    }
}

/// The contract's `VersionCard`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(rename = "VersionCard")]
pub enum VersionCardView {
    Linked {
        count: u32,
        #[ts(as = "TimeTs")]
        checked_at: String,
    },
    PatchUnlinked {
        count: u32,
        #[ts(as = "Vec<AccountIdTs>")]
        account_ids: Vec<AccountId>,
    },
    SmallFix {
        count: u32,
        #[ts(as = "Vec<AccountIdTs>")]
        account_ids: Vec<AccountId>,
    },
    MainChanged {
        things: Vec<LinkThing>,
        count: u32,
    },
    NewAccount {
        #[ts(as = "AccountIdTs")]
        account_id: AccountId,
    },
    NotLinked {
        count: u32,
    },
    NotSetUp,
    SettingsReset,
    NeverPlayed,
    OnlyOneAccount,
    AccountQuestion {
        question: AccountQuestion,
        #[ts(as = "AccountIdTs")]
        account_id: AccountId,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        drive: Option<String>,
    },
    LookOnly {
        reason: LookOnlyReasonView,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional, as = "Option<Vec<AccountIdTs>>")]
        account_ids: Option<Vec<AccountId>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        cloud_service: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        linkstone_version: Option<String>,
        /// A plain step a person can take to put things right, when one is known (from
        /// what recovery or a run found). Filled by the app.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        recovery_step: Option<String>,
    },
}

impl VersionCardView {
    /// Adds the recovery step to a look-only card; other cards are left as they are.
    pub fn set_recovery_step(&mut self, step: Option<String>) {
        if let VersionCardView::LookOnly { recovery_step, .. } = self {
            *recovery_step = step;
        }
    }
}

impl VersionCardView {
    /// The card in the contract's terms, with the settings groups behind detection's
    /// "game settings" (`changed_groups`, from the watch).
    pub fn of(c: &Card, changed_groups: &[SettingsGroup]) -> Self {
        let mut v = VersionCardView::from(c);
        if let (
            VersionCardView::MainChanged { things: t, .. },
            Card::MainChanged { things: raw, .. },
        ) = (&mut v, c)
        {
            *t = things(raw, changed_groups);
        }
        v
    }
}

impl From<&Card> for VersionCardView {
    fn from(c: &Card) -> Self {
        use VersionCardView as V;
        match c.clone() {
            Card::Linked { count, checked_at } => V::Linked { count, checked_at },
            Card::PatchUnlinked { count, account_ids } => V::PatchUnlinked { count, account_ids },
            Card::SmallFix { count, account_ids } => V::SmallFix { count, account_ids },
            Card::MainChanged { things: raw, count } => V::MainChanged {
                things: things(&raw, &[]),
                count,
            },
            Card::NewAccount { account_id } => V::NewAccount { account_id },
            Card::NotLinked { count } => V::NotLinked { count },
            Card::NotSetUp => V::NotSetUp,
            Card::SettingsReset => V::SettingsReset,
            Card::NeverPlayed => V::NeverPlayed,
            Card::OnlyOneAccount => V::OnlyOneAccount,
            Card::AccountQuestion {
                question,
                account_id,
                drive,
            } => V::AccountQuestion {
                question,
                account_id,
                drive,
            },
            Card::LookOnly {
                reason,
                account_ids,
                cloud_service,
                linkstone_version,
            } => V::LookOnly {
                reason: reason.into(),
                account_ids,
                cloud_service,
                linkstone_version,
                recovery_step: None,
            },
        }
    }
}

/// The contract's `Blocker`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(rename = "Blocker")]
pub enum BlockerView {
    GameRunning,
    BattleNetUpdating,
    UnsupportedDrive,
    CloudFolder,
    MovedByAnotherTool,
    RestorePointsMoved,
    OtherWindowsUser,
    OtherWindow,
    NotEnoughSpace {
        drive: String,
        #[ts(type = "number")]
        needed_bytes: u64,
        #[ts(type = "number")]
        free_bytes: u64,
    },
}

impl From<&Blocker> for BlockerView {
    fn from(b: &Blocker) -> Self {
        use BlockerView as V;
        match b {
            Blocker::GameRunning => V::GameRunning,
            Blocker::BattleNetUpdating => V::BattleNetUpdating,
            Blocker::UnsupportedDrive => V::UnsupportedDrive,
            // The service's name travels on the look-only card (`cloudService`).
            Blocker::CloudFolder { .. } => V::CloudFolder,
            Blocker::MovedByAnotherTool => V::MovedByAnotherTool,
            Blocker::RestorePointsMoved => V::RestorePointsMoved,
            Blocker::OtherWindowsUser => V::OtherWindowsUser,
            Blocker::OtherWindow => V::OtherWindow,
            Blocker::NotEnoughSpace {
                drive,
                needed_bytes,
                free_bytes,
            } => V::NotEnoughSpace {
                drive: drive.clone(),
                needed_bytes: *needed_bytes,
                free_bytes: *free_bytes,
            },
        }
    }
}

/// Every blocker in the checks, in the contract's shape.
pub fn blockers(checks: &Checks) -> Vec<BlockerView> {
    checks.blockers.iter().map(BlockerView::from).collect()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VersionSummary {
    #[ts(as = "VersionIdTs")]
    pub id: VersionId,
    pub code: VersionCode,
    /// Classic and its test realm only, from the build; null when unknown.
    pub expansion: Option<Expansion>,
    /// Battle.net no longer manages it. Shown (greyed) after the others, unless hidden.
    pub old_install: bool,
    /// The person hid this version (`set_version_hidden`): it sits in the hidden drawer,
    /// out of the list, "Link all versions" and "Back up now". It changes nothing else:
    /// recovery, the game check, changes, Undo and History ignore it. False, whatever
    /// was stored, while the version needs the person: something on it is broken or
    /// unfinished (R7-1, `CONTRACT.md`); what was stored is kept, so it is hidden again
    /// once that is settled.
    pub hidden: bool,
    /// The person removed this old install from the list (`set_version_removed`): it is
    /// shown nowhere but in Settings, where it can be put back, and is left out of
    /// everything hiding leaves out. Only ever true while it is an old install: once
    /// Battle.net lists it again it is false, whatever was stored. Independent of
    /// `hidden`; a version can be both. False, as `hidden` is, while the version needs
    /// the person; removed again once that is settled.
    pub removed: bool,
    #[ts(as = "Option<TimeTs>")]
    pub last_played: Option<String>,
    pub played_account_count: u32,
    pub first_run_state: FirstRunState,
    pub card: VersionCardView,
    /// Every account's status, for the rail dot; the same as the rows.
    pub statuses: Vec<Status>,
    pub game_running: bool,
    /// Always false today: there is no reliable signal yet (LK-04).
    pub battle_net_busy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VersionDetail {
    pub version: VersionSummary,
    #[ts(as = "Option<AccountIdTs>")]
    pub main: Option<AccountId>,
    /// Licence order: this login's accounts, then each other login, then old-style
    /// accounts whose login is unknown; never sorted by status.
    pub accounts: Vec<AccountView>,
    pub card: VersionCardView,
    /// The drive letter holding the version (`C:`), or empty when there is none.
    pub drive: String,
    /// The main was found from links another tool made, and the one-time "found your
    /// accounts already linked" note has not been dismissed.
    pub show_found_linked_note: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    /// Every version found, old installs and hidden ones included, in the rail's order:
    /// old installs after the others.
    pub versions: Vec<VersionSummary>,
    pub not_found: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ProposalReasonView {
    AlreadyLinked,
    MostPlayed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "MainProposal")]
pub struct MainProposalView {
    #[ts(as = "AccountIdTs")]
    pub account_id: AccountId,
    #[ts(inline)]
    pub reason: ProposalReasonView,
    /// Accounts are already linked to this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<AccountIdTs>")]
    pub linked_to: Option<AccountId>,
    /// Two mains found: the two most recently played, newest first.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<(AccountIdTs, AccountIdTs)>")]
    pub two_mains: Option<(AccountId, AccountId)>,
}

// ---------------------------------------------------------------------------------------
// Building the views

/// Inputs beyond the scan and the evaluation.
pub struct ViewContext<'a> {
    pub now: Timestamp,
    pub prefs: &'a Preferences,
    /// The ids of the versions to send as hidden: what the person hid, less what the app
    /// shows anyway (a version that [`needs_you`], the never-empty rule). Only marks them
    /// (`hidden`); every version is still sent.
    pub hidden_versions: &'a BTreeSet<String>,
    /// The ids of the old installs to send as removed from the list, worked out as
    /// `hidden_versions` is. Only marks them (`removed`), and only a version that is an
    /// old install; every version is still sent.
    pub removed_versions: &'a BTreeSet<String>,
}

fn time(t: Option<Timestamp>) -> Option<String> {
    t.map(|t| t.to_string())
}

fn last_played(p: PlayTime) -> LastPlayedView {
    match p {
        PlayTime::Played(t) => LastPlayedView::At {
            when: t.to_string(),
        },
        PlayTime::NotPlayedHere => LastPlayedView::NotOnThisPc,
        PlayTime::Unknown(_) => LastPlayedView::Unknown,
    }
}

pub fn place_view(p: &Place) -> PlaceView {
    match p {
        Place::Realm(name) => PlaceView::Realm { name: name.clone() },
        Place::Playstyle(value) => PlaceView::Playstyle { value: *value },
    }
}

/// The `AddOns.txt` cluster is only a hint (CHARACTERS 4): without a game list, with a
/// list covering every folder, or with no cluster at all, every character counts as listed.
fn probably_listed(account: &Account, c: &Character) -> bool {
    let covered = account
        .listed_count
        .is_none_or(|n| n as usize >= account.characters.len());
    let no_cluster = !account
        .characters
        .iter()
        .any(|x| x.in_newest_addons_cluster);
    covered || no_cluster || c.in_newest_addons_cluster
}

pub fn character_view(account: &Account, c: &Character) -> CharacterView {
    CharacterView {
        id: c.id.clone(),
        name: c.name.clone(),
        place: c.place.as_ref().map(place_view),
        last_played: last_played(c.last_played),
        listed: probably_listed(account, c),
        class_id: c.class_id,
    }
}

/// `list_characters` order: dated first, newest first; then unknown; then not on this
/// PC; ties by name, A to Z, ignoring case.
fn list_order(a: &Character, b: &Character) -> Ordering {
    let rank = |p: PlayTime| match p {
        PlayTime::Played(_) => 0,
        PlayTime::Unknown(_) => 1,
        PlayTime::NotPlayedHere => 2,
    };
    rank(a.last_played)
        .cmp(&rank(b.last_played))
        .then_with(|| b.last_played.time().cmp(&a.last_played.time()))
        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        .then_with(|| a.id.cmp(&b.id))
}

/// The full list for the details panel (`list_characters`), in the contract's order.
pub fn character_list(account: &Account) -> Vec<CharacterView> {
    let mut chars: Vec<&Character> = account.characters.iter().collect();
    chars.sort_by(|a, b| list_order(a, b));
    chars
        .into_iter()
        .map(|c| character_view(account, c))
        .collect()
}

/// CONTRACT `topCharacters`: up to three; listed characters only when any are listed;
/// dated or unknown first, newest first; characters not played on this PC only when the
/// account has no other kind.
pub fn top_characters(account: &Account) -> Vec<CharacterView> {
    let mut pool: Vec<&Character> = account
        .characters
        .iter()
        .filter(|c| probably_listed(account, c))
        .collect();
    if pool.is_empty() {
        pool = account.characters.iter().collect();
    }
    pool.sort_by(|a, b| list_order(a, b));
    let played: Vec<&Character> = pool
        .iter()
        .copied()
        .filter(|c| !matches!(c.last_played, PlayTime::NotPlayedHere))
        .collect();
    let chosen = if played.is_empty() { pool } else { played };
    chosen
        .into_iter()
        .take(3)
        .map(|c| character_view(account, c))
        .collect()
}

pub fn proposal_view(version: &Version, p: &Proposal) -> MainProposalView {
    let two_mains = match &p.existing {
        ExistingSharing::Split(ids) if ids.len() >= 2 => {
            let mut ids: Vec<&AccountId> = ids.iter().collect();
            ids.sort_by_key(|id| {
                std::cmp::Reverse(version.account(&id.0).and_then(|a| a.last_played.time()))
            });
            Some((ids[0].clone(), ids[1].clone()))
        }
        _ => None,
    };
    MainProposalView {
        account_id: two_mains
            .as_ref()
            .map_or_else(|| p.account_id.clone(), |(first, _)| first.clone()),
        reason: match p.reason {
            ProposalReason::AlreadyShared => ProposalReasonView::AlreadyLinked,
            ProposalReason::MostPlayed => ProposalReasonView::MostPlayed,
        },
        linked_to: match &p.existing {
            ExistingSharing::One(id) => Some(id.clone()),
            _ => None,
        },
        two_mains,
    }
}

/// The proposal for the pick screen: a saved main is proposed as itself.
pub fn main_proposal(version: &Version, status: &VersionStatus) -> Option<MainProposalView> {
    if let Some(main) = &status.main {
        return Some(MainProposalView {
            account_id: main.clone(),
            reason: ProposalReasonView::AlreadyLinked,
            linked_to: Some(main.clone()),
            two_mains: None,
        });
    }
    status.proposal.as_ref().map(|p| proposal_view(version, p))
}

/// Sort key for licence order (CONTRACT `VersionDetail.accounts`).
fn licence_order(group: LoginGroupView, acc: &Account) -> (u32, u32, String) {
    let g = match group {
        LoginGroupView::Yours => 0,
        LoginGroupView::Other { n } => n,
        LoginGroupView::Legacy => u32::MAX,
    };
    (
        g,
        acc.licence_index,
        acc.folder_name.to_string_lossy().to_lowercase(),
    )
}

fn account_view(
    version: &Version,
    acc: &Account,
    status: &VersionStatus,
    group: LoginGroupView,
    ctx: &ViewContext<'_>,
) -> Option<AccountView> {
    let row = status.row(&acc.id)?;
    let prefs = ctx.prefs.version(&version.id);
    let (count, source) = acc.character_count();
    let old_style = acc.legacy_name.is_some();
    let reason = row.reason.and_then(StatusReasonView::from_reason);
    let watch = status.watch.as_ref().and_then(|w| w.account(&acc.id));
    let mut conditions = row.conditions.clone();
    // A row the evaluation could not read (K9) is sent as "not linked" (see
    // `StatusReasonView`), never as linked.
    if row.reason == Some(Reason::CouldNotRead) && !conditions.contains(&Condition::NotLinked) {
        conditions.push(Condition::NotLinked);
    }
    Some(AccountView {
        id: acc.id.clone(),
        licence_name: if old_style {
            acc.licence_name.to_uppercase()
        } else {
            acc.licence_name.clone()
        },
        licence_index: acc.licence_index,
        old_style,
        folder: acc.folder_name.to_string_lossy().into_owned(),
        nickname: prefs
            .and_then(|p| p.account(&acc.id))
            .and_then(|a| a.nickname.clone()),
        login_group: group,
        last_played: last_played(acc.last_played),
        character_count: count,
        character_count_source: match source {
            CountSource::GameList => CountSourceView::GameList,
            CountSource::Folders => CountSourceView::Folders,
        },
        top_characters: top_characters(acc),
        realm_summary: match acc.realm_summary() {
            RealmSummary::Single(p) => RealmSummaryView::Single {
                place: place_view(&p),
            },
            RealmSummary::Many => RealmSummaryView::Many,
            RealmSummary::None => RealmSummaryView::None,
        },
        old_character_count: acc.old_character_count(ctx.now),
        leftover_folder_count: acc.older_folder_count(),
        is_main: row.is_main,
        include: row.include,
        is_new: row.is_new,
        conditions,
        reason,
        own_things: things(&row.own_things, &[]),
        uses: things(
            &row.uses,
            &watch.map(|w| w.settings_copied.clone()).unwrap_or_default(),
        ),
        broken: things(&row.broken, &[]),
        notes: row.notes.clone(),
        addon_data_size: match propose::addon_data_size(version, acc) {
            AddonDataSize::None => AddonDataSizeView::None,
            AddonDataSize::Little => AddonDataSizeView::Little,
            AddonDataSize::Normal => AddonDataSizeView::Normal,
        },
        before_linking: None,
        unlinked_by_choice: None,
    })
}

/// Every account of a version in licence order.
pub fn account_views(
    version: &Version,
    status: &VersionStatus,
    ctx: &ViewContext<'_>,
) -> Vec<AccountView> {
    let effective = status
        .main
        .clone()
        .or_else(|| status.proposal.as_ref().map(|p| p.account_id.clone()));
    let groups = propose::login_groups(version, effective.as_ref());
    let mut rows: Vec<(LoginGroupView, &Account)> = version
        .accounts
        .iter()
        .map(|acc| {
            let group = match groups.get(&acc.id) {
                Some(LoginGroup::Other(n)) => LoginGroupView::Other { n: *n },
                Some(LoginGroup::Legacy) => LoginGroupView::Legacy,
                _ => LoginGroupView::Yours,
            };
            (group, acc)
        })
        .collect();
    rows.sort_by_key(|(g, a)| licence_order(*g, a));
    rows.into_iter()
        .filter_map(|(g, acc)| account_view(version, acc, status, g, ctx))
        .collect()
}

/// One version's summary, from the scan and one evaluation ([`crate::status`]), with the
/// live checks when the caller has them. `hidden`: the person hid it. `removed`: the
/// person removed it from the list; ignored unless it is an old install.
pub fn version_summary(
    version: &Version,
    status: &VersionStatus,
    checks: Option<&Checks>,
    hidden: bool,
    removed: bool,
) -> VersionSummary {
    VersionSummary {
        id: version.id.clone(),
        code: version.code,
        expansion: version.expansion,
        old_install: version.old_install,
        hidden,
        removed: removed && version.old_install,
        last_played: time(version.last_played()),
        played_account_count: version.played_account_count() as u32,
        first_run_state: status.first_run_state,
        card: card_of(status),
        statuses: status.rows.iter().map(|r| r.status).collect(),
        game_running: checks.is_some_and(|c| c.game.running),
        battle_net_busy: false,
    }
}

/// R7-1: something on this version is broken or unfinished and needs the person, so a
/// hidden or removed version is sent as neither until it is settled (the app also counts
/// what only it knows: attention items, a recovery held, a change running). From the
/// evaluation alone:
///
/// - a run left unfinished or running (`lookOnly` `waitingToTidy`);
/// - Linkstone's own record or restore points damaged or moved (`lookOnly`
///   `historyDamaged`, `restorePointsMoved`);
/// - the main unusable (`lookOnly` `mainFolderMissing`, which also carries `mainUnusable`);
/// - links broken (`patchUnlinked`, `smallFix`, the `linkBroke`, `playedWhileUnlinked` and
///   `unpluggedDrive` questions), or any row `needsFixing`.
///
/// Not these, which are routine nudges or the way a PC is set up, and would otherwise keep
/// a version the person hid from staying hidden: an update available (`mainChanged`, rows
/// `needsUpdate`), accounts to link (`newAccount`, `notLinked`, `notSetUp`,
/// `settingsReset`), another tool's folder (`outsideFolder`), and every other look-only
/// reason (two mains, the drive, a cloud folder, safe mode, another window or Windows
/// user, permissions, a newer Linkstone's history, a folder moved by another tool, the
/// main kept outside).
pub fn needs_you(status: &VersionStatus) -> bool {
    use LookOnlyReason as L;
    let card = match &status.card {
        Card::PatchUnlinked { .. } | Card::SmallFix { .. } => true,
        Card::AccountQuestion { question, .. } => {
            !matches!(question, AccountQuestion::OutsideFolder)
        }
        Card::LookOnly { reason, .. } => matches!(
            reason,
            L::WaitingToTidy
                | L::HistoryDamaged
                | L::RestorePointsMoved
                | L::MainFolderMissing
                | L::MainUnusable
        ),
        Card::Linked { .. }
        | Card::MainChanged { .. }
        | Card::NewAccount { .. }
        | Card::NotLinked { .. }
        | Card::NotSetUp
        | Card::SettingsReset
        | Card::NeverPlayed
        | Card::OnlyOneAccount => false,
    };
    card || status.rows.iter().any(|r| r.status == Status::NeedsFixing)
}

/// The card in the contract's terms. A version whose main is set but where no other
/// account is linked (after "Unlink all", say) is sent as `notLinked`, the card of the
/// "nothing linked yet" state, never as `linked`.
fn card_of(status: &VersionStatus) -> VersionCardView {
    let changed = status
        .watch
        .as_ref()
        .map(|w| w.settings_changed.clone())
        .unwrap_or_default();
    let card = VersionCardView::of(&status.card, &changed);
    if let VersionCardView::Linked { .. } = card {
        let others: Vec<_> = status.rows.iter().filter(|r| !r.is_main).collect();
        let linked = others
            .iter()
            .any(|r| matches!(r.status, Status::Linked | Status::NeedsUpdate));
        if status.main.is_some() && !others.is_empty() && !linked {
            return VersionCardView::NotLinked {
                count: others.len() as u32,
            };
        }
    }
    card
}

/// One version for its page. `found_linked_dismissed`: the user pressed "Got it" on the
/// one-time "already linked" note.
pub fn version_detail(
    version: &Version,
    status: &VersionStatus,
    checks: Option<&Checks>,
    ctx: &ViewContext<'_>,
    found_linked_dismissed: bool,
) -> VersionDetail {
    let summary = version_summary(
        version,
        status,
        checks,
        ctx.hidden_versions.contains(&version.id.0),
        ctx.removed_versions.contains(&version.id.0),
    );
    VersionDetail {
        main: status.main.clone(),
        accounts: account_views(version, status, ctx),
        card: summary.card.clone(),
        drive: checks.map(|c| c.drive.drive.clone()).unwrap_or_default(),
        show_found_linked_note: status.found_linked && !found_linked_dismissed,
        version: summary,
    }
}

/// Every version found, in the left rail's order: old installs after the others. Hidden
/// and removed versions and old installs are sent like the rest, marked (`hidden`,
/// `removed`, `oldInstall`); the interface decides where they sit. `evaluate` gives each version's evaluation and,
/// optionally, its live checks.
pub fn scan_result(
    scan: &Scan,
    evaluate: &dyn Fn(&Version) -> (VersionStatus, Option<Checks>),
    ctx: &ViewContext<'_>,
) -> ScanResult {
    let mut all: Vec<&Version> = scan.versions().collect();
    all.sort_by_key(|v| (v.old_install, v.code.rail_order()));
    ScanResult {
        versions: all
            .into_iter()
            .map(|v| {
                let (status, checks) = evaluate(v);
                let hidden = ctx.hidden_versions.contains(&v.id.0);
                let removed = ctx.removed_versions.contains(&v.id.0);
                version_summary(v, &status, checks.as_ref(), hidden, removed)
            })
            .collect(),
        not_found: scan.not_found(),
    }
}
