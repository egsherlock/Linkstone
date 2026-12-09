//! Which account to suggest as the main, the warnings for a picked main, login groups and
//! each account's default Include (DESIGN "Is this your main?" and defaults; FLOW 6.4;
//! FAILURE-MODES EX-03, EX-04, EX-08, EX-09, EX-16, MA-01 to MA-03, A-12).
//!
//! In phase A each account's link state is an input; phase B derives it from the core's
//! classification of `SavedVariables` (K0-K9).

use std::collections::{BTreeMap, HashMap};

use jiff::Timestamp;
use linkstone_core::model::AccountId;

use crate::detect::{Account, LoginKey, SettingsFolder, Version};

/// What an account's addon settings folder is, as far as the main is concerned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkInput {
    /// Its own real folder, or none yet (K0, K1, K2).
    Own,
    /// Shared with another account of this version (K3/K4), by account id.
    SharesWith(AccountId),
    /// Shared with a folder outside this version (K5).
    SharesOutside,
    /// A broken link (K6).
    Broken,
    /// A file where the folder belongs (K7, EX-14): moved into a backup when linked, so
    /// it is included by default, but it cannot hold the main's settings.
    StrayFile,
    /// Another kind of reparse point, unreadable, or an account folder that is a link
    /// (K8, K9, EX-09).
    Unusable,
}

/// Link state per account id. Accounts missing from the map count as [`LinkInput::Own`].
pub type LinkStates = HashMap<AccountId, LinkInput>;

fn link<'a>(links: &'a LinkStates, id: &AccountId) -> &'a LinkInput {
    links.get(id).unwrap_or(&LinkInput::Own)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProposalReason {
    /// Other accounts already share its addon settings.
    AlreadyShared,
    /// Most characters played in the last year, then most recent play.
    MostPlayed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainWarning {
    NoCharacters,
    LittleAddonData,
    OthersShareAnother,
}

/// What sharing already exists in the version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExistingSharing {
    None,
    /// Every sharing account resolves to this one.
    One(AccountId),
    /// Two or more mains (EX-04), most sharers first.
    Split(Vec<AccountId>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    pub account_id: AccountId,
    pub reason: ProposalReason,
    pub warning: Option<MainWarning>,
    /// With a warning: the account the user may prefer instead.
    pub alternative: Option<AccountId>,
    pub existing: ExistingSharing,
}

/// The account a sharing account finally resolves to: follows chains (EX-11) within the
/// version, stopping at an account with its own settings. Loops give `None` (EX-12).
fn resolve_target(version: &Version, links: &LinkStates, start: &AccountId) -> Option<AccountId> {
    let mut current = start.clone();
    let mut seen = vec![current.clone()];
    loop {
        match link(links, &current) {
            LinkInput::SharesWith(next) => {
                if seen.contains(next) || version.account(&next.0).is_none() {
                    return None;
                }
                seen.push(next.clone());
                current = next.clone();
            }
            LinkInput::Own => {
                let acc = version.account(&current.0)?;
                return (!acc.folder_is_link).then_some(current);
            }
            _ => return None,
        }
    }
}

/// The mains other accounts already share, most sharers first, then most recently played.
pub fn existing_sharing(version: &Version, links: &LinkStates) -> ExistingSharing {
    let mut counts: BTreeMap<AccountId, usize> = BTreeMap::new();
    for acc in &version.accounts {
        if let LinkInput::SharesWith(_) = link(links, &acc.id)
            && let Some(target) = resolve_target(version, links, &acc.id)
        {
            *counts.entry(target).or_default() += 1;
        }
    }
    let mut mains: Vec<(AccountId, usize)> = counts.into_iter().collect();
    mains.sort_by(|(a, ca), (b, cb)| {
        cb.cmp(ca).then_with(|| {
            let t = |id: &AccountId| version.account(&id.0).and_then(|x| x.last_played.time());
            t(b).cmp(&t(a))
        })
    });
    match mains.len() {
        0 => ExistingSharing::None,
        1 => ExistingSharing::One(mains.remove(0).0),
        _ => ExistingSharing::Split(mains.into_iter().map(|(id, _)| id).collect()),
    }
}

/// Fewer than this share of the largest account's addon files counts as "far less".
const LITTLE_FRACTION_PERCENT: u32 = 25;
/// Below this many files in the largest account, nobody is "far less".
const LITTLE_FLOOR: u32 = 4;

fn largest_other<'a>(version: &'a Version, except: &AccountId) -> Option<&'a Account> {
    version
        .accounts
        .iter()
        .filter(|a| a.id != *except && a.addon_data.folder == SettingsFolder::Real)
        .max_by_key(|a| a.addon_data.files)
}

fn has_little(acc: &Account, largest: u32) -> bool {
    largest >= LITTLE_FLOOR
        && acc.addon_data.folder != SettingsFolder::Link
        && acc.addon_data.files * 100 < largest * LITTLE_FRACTION_PERCENT
}

/// The coarse addon-data size shown for an account (FLOW section 9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddonDataSize {
    None,
    Little,
    Normal,
}

pub fn addon_data_size(version: &Version, acc: &Account) -> AddonDataSize {
    if acc.addon_data.folder == SettingsFolder::Link {
        return AddonDataSize::Normal;
    }
    if acc.addon_data.files == 0 {
        return AddonDataSize::None;
    }
    let largest = version
        .accounts
        .iter()
        .filter(|a| a.addon_data.folder == SettingsFolder::Real)
        .map(|a| a.addon_data.files)
        .max()
        .unwrap_or(0);
    if has_little(acc, largest) {
        AddonDataSize::Little
    } else {
        AddonDataSize::Normal
    }
}

/// The warning for a picked main, if any, and the account to offer instead.
pub fn check_main(
    version: &Version,
    links: &LinkStates,
    picked: &AccountId,
) -> Option<(MainWarning, Option<AccountId>)> {
    let acc = version.account(&picked.0)?;
    match existing_sharing(version, links) {
        ExistingSharing::One(main) if main != *picked => {
            return Some((MainWarning::OthersShareAnother, Some(main)));
        }
        _ => {}
    }
    if acc.characters.is_empty() && acc.listed_count.unwrap_or(0) == 0 {
        let alt = largest_other(version, picked).map(|a| a.id.clone());
        return Some((MainWarning::NoCharacters, alt));
    }
    if let Some(other) = largest_other(version, picked)
        && has_little(acc, other.addon_data.files)
    {
        return Some((MainWarning::LittleAddonData, Some(other.id.clone())));
    }
    None
}

/// Can this account hold the shared settings? Not if its folder is a link (EX-09) or its
/// settings are not its own (EX-08).
fn can_be_main(acc: &Account, links: &LinkStates) -> bool {
    !acc.folder_is_link && *link(links, &acc.id) == LinkInput::Own
}

/// The suggested main, or `None` when no account can be one.
pub fn propose_main(version: &Version, links: &LinkStates, now: Timestamp) -> Option<Proposal> {
    let existing = existing_sharing(version, links);
    let (account_id, reason) = match &existing {
        ExistingSharing::One(id) => (id.clone(), ProposalReason::AlreadyShared),
        // Two mains: the more recently played is preselected (FLOW 6.4); the sort in
        // `existing_sharing` already put the most shared first, so pick by play time.
        ExistingSharing::Split(ids) => {
            let id = ids
                .iter()
                .max_by_key(|id| version.account(&id.0).and_then(|a| a.last_played.time()))
                .cloned()?;
            (id, ProposalReason::AlreadyShared)
        }
        ExistingSharing::None => {
            let best = version
                .accounts
                .iter()
                .filter(|a| can_be_main(a, links))
                .max_by(|a, b| {
                    a.recent_character_count(now)
                        .cmp(&b.recent_character_count(now))
                        .then_with(|| a.last_played.time().cmp(&b.last_played.time()))
                        .then_with(|| a.character_count().0.cmp(&b.character_count().0))
                        .then_with(|| b.licence_index.cmp(&a.licence_index))
                        .then_with(|| b.id.cmp(&a.id))
                })?;
            (best.id.clone(), ProposalReason::MostPlayed)
        }
    };
    let (warning, alternative) = match check_main(version, links, &account_id) {
        Some((w, alt)) => (Some(w), alt),
        None => (None, None),
    };
    Some(Proposal {
        account_id,
        reason,
        warning,
        alternative,
        existing,
    })
}

/// Battle.net login group relative to the main: the main's group is "yours"
/// (FAILURE-MODES MA-01); other numbers are numbered from 1; each old login-name folder is
/// "legacy" unless it is the main.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginGroup {
    Yours,
    Other(u32),
    Legacy,
}

pub fn login_groups(version: &Version, main: Option<&AccountId>) -> HashMap<AccountId, LoginGroup> {
    let main_key = main.and_then(|m| version.account(&m.0)).map(|a| &a.login);
    let mut numbers: Vec<&String> = version
        .accounts
        .iter()
        .filter_map(|a| match &a.login {
            LoginKey::Number(n) if Some(&a.login) != main_key => Some(n),
            _ => None,
        })
        .collect();
    numbers.sort_by(|a, b| (a.len(), a.as_str()).cmp(&(b.len(), b.as_str())));
    numbers.dedup();
    version
        .accounts
        .iter()
        .map(|a| {
            let group = if Some(&a.login) == main_key {
                LoginGroup::Yours
            } else {
                match &a.login {
                    LoginKey::Number(n) => {
                        let pos = numbers.iter().position(|x| *x == n).unwrap_or(0);
                        LoginGroup::Other(pos as u32 + 1)
                    }
                    LoginKey::Legacy(_) => LoginGroup::Legacy,
                }
            };
            (a.id.clone(), group)
        })
        .collect()
}

/// Why an account starts Not included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncludeReason {
    /// The user turned it off in an earlier run.
    TurnedOff,
    DifferentLogin,
    NotPlayedForAYear,
    /// Its folder or its addon settings were set up by another tool (EX-09, EX-16).
    SetUpByAnotherTool,
    /// Its addon settings folder is managed by another program or unreadable (EX-15).
    ManagedByAnotherProgram,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Include {
    pub include: bool,
    pub reason: Option<IncludeReason>,
}

impl Include {
    const YES: Include = Include {
        include: true,
        reason: None,
    };
    fn no(reason: IncludeReason) -> Include {
        Include {
            include: false,
            reason: Some(reason),
        }
    }
}

/// Each account's default Include for `main`. An account already sharing the main is
/// always included, whatever its age or login (FAILURE-MODES A-12, DECISIONS 2026-12-09
/// item 6). A never-played licence is included (MA-03).
pub fn default_include(
    version: &Version,
    links: &LinkStates,
    main: &AccountId,
    now: Timestamp,
) -> HashMap<AccountId, Include> {
    let groups = login_groups(version, Some(main));
    version
        .accounts
        .iter()
        .map(|acc| {
            let inc = if acc.id == *main {
                Include::YES
            } else if acc.folder_is_link {
                Include::no(IncludeReason::SetUpByAnotherTool)
            } else {
                match link(links, &acc.id) {
                    LinkInput::SharesWith(_)
                        if resolve_target(version, links, &acc.id).as_ref() == Some(main) =>
                    {
                        Include::YES
                    }
                    LinkInput::SharesOutside => Include::no(IncludeReason::SetUpByAnotherTool),
                    LinkInput::Unusable => Include::no(IncludeReason::ManagedByAnotherProgram),
                    // Shares another account (split or chain), broken, or its own folder:
                    // the age and login rules apply.
                    _ => {
                        if groups.get(&acc.id).copied() != Some(LoginGroup::Yours) {
                            Include::no(IncludeReason::DifferentLogin)
                        } else if acc.not_played_for_a_year(now) {
                            Include::no(IncludeReason::NotPlayedForAYear)
                        } else {
                            Include::YES
                        }
                    }
                }
            };
            (acc.id.clone(), inc)
        })
        .collect()
}

/// The user's own choice wins over the default, except that the main is always included.
pub fn apply_preference(default: Include, saved: Option<bool>, is_main: bool) -> Include {
    match (is_main, saved) {
        (true, _) => Include::YES,
        (false, Some(true)) => Include::YES,
        (false, Some(false)) => Include::no(IncludeReason::TurnedOff),
        (false, None) => default,
    }
}
