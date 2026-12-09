//! What the interface reads (FLOW section 9 with the CHARACTERS refinements). Separate from
//! the internal types so the internal ones can keep lossless paths and richer states.
//! Times are RFC 3339 in UTC; the interface does the wording (FLOW 4.6). Names follow
//! `src/api/types.ts` as of 2026-12-09 where it is more specific than FLOW.

use jiff::Timestamp;
use serde::Serialize;

use linkstone_core::model::{AccountId, VersionId};

use crate::checks::{BattleNetState, Checks};
use crate::codes::{Expansion, Playstyle, VersionCode};
use crate::detect::{
    Account, Character, CountSource, LinkedPart, Place, PlayTime, RealmSummary, Scan, SettingsTree,
    Version,
};
use crate::propose::{
    self, AddonDataSize, ExistingSharing, LoginGroup, MainWarning, Proposal, ProposalReason,
};
use crate::settings::Preferences;
pub use crate::status::FirstRunState;
use crate::status::{Card, CardAction, Condition, LinkThing, Note, Reason, Status, VersionStatus};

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

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: AccountId,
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
    /// A licence that appeared since the last link.
    pub is_new: bool,
    /// From the same evaluation as the version's card ([`crate::status`]).
    pub status: Status,
    pub conditions: Vec<Condition>,
    pub reason: Option<Reason>,
    pub own_things: Vec<LinkThing>,
    pub uses: Vec<LinkThing>,
    pub broken: Vec<LinkThing>,
    pub notes: Vec<Note>,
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
    pub account_id: AccountId,
    pub reason: ProposalReasonView,
    /// Accounts are already linked to this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linked_to: Option<AccountId>,
    /// Two mains found: the two most recently played, newest first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub two_mains: Option<[AccountId; 2]>,
    /// The warning for this account if picked (also from `propose::check_main`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<MainWarningView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alternative: Option<AccountId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionView {
    pub id: VersionId,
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
    pub card: Card,
    /// The card's buttons, quieter first (DIRECTION ruling 10).
    pub actions: Vec<CardAction>,
    /// Every account's status, for the rail dot; the same as the rows.
    pub statuses: Vec<Status>,
    pub game_running: bool,
    /// Always false today: no reliable signal (LK-04); see `battle_net_state`.
    pub battle_net_busy: bool,
    pub battle_net_state: BattleNetState,
    /// The saved main (or the journal's, if preferences were lost); null before first run,
    /// when `proposal` is preselected.
    pub main: Option<AccountId>,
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

/// Inputs beyond the scan and the evaluation.
pub struct ViewContext<'a> {
    pub now: Timestamp,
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
            let mut ids: Vec<&AccountId> = ids.iter().collect();
            ids.sort_by_key(|id| {
                std::cmp::Reverse(version.account(&id.0).and_then(|a| a.last_played.time()))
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

/// One version for the interface, from the scan and one evaluation ([`crate::status`]),
/// with the live checks when the caller has them.
pub fn version_view(
    version: &Version,
    status: &VersionStatus,
    checks: Option<&Checks>,
    ctx: &ViewContext<'_>,
) -> VersionView {
    let prefs = ctx.prefs.version(&version.id);
    let effective = status
        .main
        .clone()
        .or_else(|| status.proposal.as_ref().map(|p| p.account_id.clone()));
    let groups = propose::login_groups(version, effective.as_ref());

    let accounts = version
        .accounts
        .iter()
        .filter_map(|acc| {
            let row = status.row(&acc.id)?;
            let (count, source) = acc.character_count();
            Some(AccountView {
                id: acc.id.clone(),
                licence_name: acc.licence_name.clone(),
                licence_index: acc.licence_index,
                legacy_name: acc.legacy_name.clone(),
                folder: acc.folder_name.to_string_lossy().into_owned(),
                nickname: prefs
                    .and_then(|p| p.account(&acc.id))
                    .and_then(|a| a.nickname.clone()),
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
                is_main: row.is_main,
                include: row.include,
                is_new: row.is_new,
                status: row.status,
                conditions: row.conditions.clone(),
                reason: row.reason,
                own_things: row.own_things.clone(),
                uses: row.uses.clone(),
                broken: row.broken.clone(),
                notes: row.notes.clone(),
            })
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
        ) || checks.is_some_and(|c| c.moved_by_another_tool),
        last_played: time(version.last_played()),
        played_account_count: version.played_account_count() as u32,
        first_run_state: status.first_run_state,
        card: status.card.clone(),
        actions: status.actions.clone(),
        statuses: status.rows.iter().map(|r| r.status).collect(),
        game_running: checks.is_some_and(|c| c.game.running),
        battle_net_busy: false,
        battle_net_state: checks.map_or(BattleNetState::Unknown, |c| c.battle_net),
        main: status.main.clone(),
        proposal: status.proposal.as_ref().map(|p| proposal_view(version, p)),
        accounts,
    }
}

/// Every version, in the left rail's order; old installs included and flagged.
/// `evaluate` gives each version's evaluation and, optionally, its live checks.
pub fn scan_view(
    scan: &Scan,
    evaluate: &dyn Fn(&Version) -> (VersionStatus, Option<Checks>),
    ctx: &ViewContext<'_>,
) -> ScanView {
    let mut versions: Vec<VersionView> = scan
        .versions()
        .map(|v| {
            let (status, checks) = evaluate(v);
            version_view(v, &status, checks.as_ref(), ctx)
        })
        .collect();
    versions.sort_by_key(|v| (v.old_install, v.code.rail_order()));
    ScanView {
        versions,
        hidden_old_installs: scan.hidden_old_installs() as u32,
        not_found: scan.not_found(),
    }
}
