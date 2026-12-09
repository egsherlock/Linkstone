//! What the interface reads (FLOW section 9 with the CHARACTERS refinements). Separate from
//! the internal types so the internal ones can keep lossless paths and richer states.
//! Times are RFC 3339 in UTC; the interface does the wording (FLOW 4.6). Names follow
//! `src/api/types.ts` as of 2026-12-09 where it is more specific than FLOW.

use jiff::Timestamp;
use serde::Serialize;

use crate::codes::{Expansion, Playstyle, VersionCode};
use crate::detect::{
    Account, Character, CountSource, LinkedPart, Place, PlayTime, RealmSummary, Scan, SettingsTree,
    Version,
};
use crate::propose::{
    self, AddonDataSize, ExistingSharing, IncludeReason, LinkStates, LoginGroup, MainWarning,
    Proposal, ProposalReason,
};
use crate::settings::Preferences;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PlaceView {
    Realm { name: String },
    Playstyle { value: Playstyle },
}

/// The three outcomes of CHARACTERS 2.3.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LastPlayedView {
    At {
        when: String,
    },
    NotOnThisPc,
    /// Times reset in bulk, in the future, or not readable.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterView {
    pub id: String,
    pub name: String,
    pub place: Option<PlaceView>,
    pub last_played: LastPlayedView,
    /// Probably still on the game's own list: in the newest `AddOns.txt` cluster, or
    /// always true when the count comes from folders only.
    pub listed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RealmSummaryView {
    Single { place: PlaceView },
    Many,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LoginGroupView {
    Yours,
    Other { n: u32 },
    Legacy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CountSourceView {
    GameList,
    Folders,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AddonDataSizeView {
    None,
    Little,
    Normal,
}

/// Matches the interface's `StatusReason` names for Not included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum IncludeReasonView {
    TurnedOff,
    DifferentLogin,
    NotPlayedForAYear,
    SetUpByAnotherTool,
    ManagedByAnotherProgram,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: String,
    pub licence_name: String,
    pub licence_index: u32,
    /// The old-style account name, for Details only. Null for numbered folders.
    pub legacy_name: Option<String>,
    /// Details panel only.
    pub folder: String,
    pub nickname: Option<String>,
    pub login_group: LoginGroupView,
    pub last_played: LastPlayedView,
    /// "Unknown" times on this account came from a bulk copy or restore; say so once.
    pub bulk_reset_suspected: bool,
    pub character_count: u32,
    pub character_count_source: CountSourceView,
    /// Folders beyond the game's list: "Older characters on this PC (n)".
    pub leftover_folder_count: u32,
    pub top_characters: Vec<CharacterView>,
    pub realm_summary: RealmSummaryView,
    /// Played over a year ago, for the folded group's count.
    pub old_character_count: u32,
    pub addon_data_size: AddonDataSizeView,
    /// True only for a saved main.
    pub is_main: bool,
    /// Against the saved main, or the proposal before one is saved.
    pub include: bool,
    pub include_reason: Option<IncludeReasonView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MainWarningView {
    NoCharacters,
    LittleAddonData,
    OthersShareAnother,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProposalReasonView {
    AlreadyLinked,
    MostPlayed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MainProposalView {
    pub account_id: String,
    pub reason: ProposalReasonView,
    /// Accounts are already linked to this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linked_to: Option<String>,
    /// Two mains found: the two most recently played, newest first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub two_mains: Option<[String; 2]>,
    /// The warning for this account if picked (also from `propose::check_main`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<MainWarningView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alternative: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FirstRunState {
    NeedsPick,
    /// Every played account already shares one main. Phase B must also confirm nothing
    /// differs from the main before the screens are skipped (FLOW 6.4).
    AlreadyLinkedNothingToDecide,
    TwoMains,
    Linked,
    /// "Do this later" was chosen.
    PutOff,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionView {
    pub id: String,
    pub code: VersionCode,
    pub folder: String,
    pub build_version: Option<String>,
    pub expansion: Option<Expansion>,
    pub old_install: bool,
    pub never_launched: bool,
    /// `WTF`, `Account` or the version folder is a link: look only (EX-10).
    pub moved_by_another_tool: bool,
    pub last_played: Option<String>,
    pub played_account_count: u32,
    pub first_run_state: FirstRunState,
    /// The saved main only; before first run it is null and `proposal` is preselected.
    pub main: Option<String>,
    pub proposal: Option<MainProposalView>,
    pub accounts: Vec<AccountView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanView {
    pub versions: Vec<VersionView>,
    pub hidden_old_installs: u32,
    pub not_found: bool,
}

/// Inputs beyond the scan.
pub struct ViewContext<'a> {
    pub now: Timestamp,
    /// Per version id, each account's link state (phase A: from the caller).
    pub links: &'a dyn Fn(&str) -> LinkStates,
    pub prefs: &'a Preferences,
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
    }
}

/// The full list for the details panel, newest first (`list_characters`).
pub fn character_list(account: &Account) -> Vec<CharacterView> {
    account
        .characters
        .iter()
        .map(|c| character_view(account, c))
        .collect()
}

pub fn proposal_view(version: &Version, p: &Proposal) -> MainProposalView {
    let two_mains = match &p.existing {
        ExistingSharing::Split(ids) => {
            let mut ids: Vec<&String> = ids.iter().collect();
            ids.sort_by_key(|id| {
                std::cmp::Reverse(version.account(id).and_then(|a| a.last_played.time()))
            });
            Some([ids[0].clone(), ids[1].clone()])
        }
        _ => None,
    };
    MainProposalView {
        account_id: p.account_id.clone(),
        reason: match p.reason {
            ProposalReason::AlreadyShared => ProposalReasonView::AlreadyLinked,
            ProposalReason::MostPlayed => ProposalReasonView::MostPlayed,
        },
        linked_to: match &p.existing {
            ExistingSharing::One(id) => Some(id.clone()),
            _ => None,
        },
        two_mains,
        warning: p.warning.map(warning_view),
        alternative: p.alternative.clone(),
    }
}

pub fn warning_view(w: MainWarning) -> MainWarningView {
    match w {
        MainWarning::NoCharacters => MainWarningView::NoCharacters,
        MainWarning::LittleAddonData => MainWarningView::LittleAddonData,
        MainWarning::OthersShareAnother => MainWarningView::OthersShareAnother,
    }
}

fn reason_view(r: IncludeReason) -> IncludeReasonView {
    match r {
        IncludeReason::TurnedOff => IncludeReasonView::TurnedOff,
        IncludeReason::DifferentLogin => IncludeReasonView::DifferentLogin,
        IncludeReason::NotPlayedForAYear => IncludeReasonView::NotPlayedForAYear,
        IncludeReason::SetUpByAnotherTool => IncludeReasonView::SetUpByAnotherTool,
        IncludeReason::ManagedByAnotherProgram => IncludeReasonView::ManagedByAnotherProgram,
    }
}

pub fn version_view(version: &Version, ctx: &ViewContext<'_>) -> VersionView {
    let links = (ctx.links)(&version.id);
    let prefs = ctx.prefs.version(&version.id);
    let proposal = propose::propose_main(version, &links, ctx.now);
    let saved_main = prefs
        .and_then(|p| p.main.clone())
        .filter(|m| version.account(m).is_some());
    // Before a main is chosen, groups and default Include are worked out against the
    // proposal, which the pick screen preselects (FLOW 6.4).
    let effective_main = saved_main
        .clone()
        .or(proposal.as_ref().map(|p| p.account_id.clone()));
    let groups = propose::login_groups(version, effective_main.as_deref());
    let includes = effective_main
        .as_deref()
        .map(|m| propose::default_include(version, &links, m, ctx.now))
        .unwrap_or_default();

    let first_run_state = if saved_main.is_some() {
        FirstRunState::Linked
    } else if prefs.is_some_and(|p| p.first_run_put_off) {
        FirstRunState::PutOff
    } else {
        match proposal.as_ref().map(|p| &p.existing) {
            Some(ExistingSharing::Split(_)) => FirstRunState::TwoMains,
            Some(ExistingSharing::One(m)) => {
                let all = version
                    .accounts
                    .iter()
                    .filter(|a| a.has_game_files && &a.id != m)
                    .all(|a| {
                        includes.get(&a.id).is_some_and(|i| i.include)
                            && matches!(links.get(&a.id), Some(propose::LinkInput::SharesWith(_)))
                    });
                if all {
                    FirstRunState::AlreadyLinkedNothingToDecide
                } else {
                    FirstRunState::NeedsPick
                }
            }
            _ => FirstRunState::NeedsPick,
        }
    };

    let accounts = version
        .accounts
        .iter()
        .map(|acc| {
            let is_main = saved_main.as_deref() == Some(acc.id.as_str());
            let saved = prefs.and_then(|p| p.accounts.get(&acc.id));
            let default = includes.get(&acc.id).copied().unwrap_or(propose::Include {
                include: true,
                reason: None,
            });
            let inc = propose::apply_preference(
                default,
                saved.and_then(|s| s.include),
                effective_main.as_deref() == Some(acc.id.as_str()),
            );
            let (count, source) = acc.character_count();
            AccountView {
                id: acc.id.clone(),
                licence_name: acc.licence_name.clone(),
                licence_index: acc.licence_index,
                legacy_name: acc.legacy_name.clone(),
                folder: acc.folder_name.to_string_lossy().into_owned(),
                nickname: saved.and_then(|s| s.nickname.clone()),
                login_group: match groups.get(&acc.id) {
                    Some(LoginGroup::Other(n)) => LoginGroupView::Other { n: *n },
                    Some(LoginGroup::Legacy) => LoginGroupView::Legacy,
                    _ => LoginGroupView::Yours,
                },
                last_played: last_played(acc.last_played),
                bulk_reset_suspected: acc.bulk_reset_suspected,
                character_count: count,
                character_count_source: match source {
                    CountSource::GameList => CountSourceView::GameList,
                    CountSource::Folders => CountSourceView::Folders,
                },
                leftover_folder_count: acc.older_folder_count(),
                top_characters: acc
                    .top_characters()
                    .into_iter()
                    .map(|c| character_view(acc, c))
                    .collect(),
                realm_summary: match acc.realm_summary() {
                    RealmSummary::Single(p) => RealmSummaryView::Single {
                        place: place_view(&p),
                    },
                    RealmSummary::Many => RealmSummaryView::Many,
                    RealmSummary::None => RealmSummaryView::None,
                },
                old_character_count: acc.old_character_count(ctx.now),
                addon_data_size: match propose::addon_data_size(version, acc) {
                    AddonDataSize::None => AddonDataSizeView::None,
                    AddonDataSize::Little => AddonDataSizeView::Little,
                    AddonDataSize::Normal => AddonDataSizeView::Normal,
                },
                is_main,
                include: inc.include,
                include_reason: inc.reason.map(reason_view),
            }
        })
        .collect();

    VersionView {
        id: version.id.clone(),
        code: version.code,
        folder: version.folder_name.to_string_lossy().into_owned(),
        build_version: version.build_version.clone(),
        expansion: version.expansion,
        old_install: version.old_install,
        never_launched: version.settings == SettingsTree::NeverLaunched,
        moved_by_another_tool: matches!(
            version.settings,
            SettingsTree::Linked(LinkedPart::VersionFolder | LinkedPart::Wtf | LinkedPart::Account)
        ),
        last_played: time(version.last_played()),
        played_account_count: version.played_account_count() as u32,
        first_run_state,
        main: saved_main,
        proposal: proposal.as_ref().map(|p| proposal_view(version, p)),
        accounts,
    }
}

/// Every version, in the left rail's order; old installs included and flagged.
pub fn scan_view(scan: &Scan, ctx: &ViewContext<'_>) -> ScanView {
    let mut versions: Vec<VersionView> = scan.versions().map(|v| version_view(v, ctx)).collect();
    versions.sort_by_key(|v| (v.old_install, v.code.rail_order()));
    ScanView {
        versions,
        hidden_old_installs: scan.hidden_old_installs() as u32,
        not_found: scan.not_found(),
    }
}
