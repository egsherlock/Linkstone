//! Each account's addon settings folder P, classified K0-K9 by the core (FAILURE-MODES
//! section 2) against the main's folder M and every other account's P, and turned into
//! what detection, the proposal and statuses need. Read-only: classification never
//! changes anything, and an account folder that is itself a link is never entered (EX-09).

use std::path::{Component, Path, PathBuf};

use linkstone_core::classify::{self, Classification, Context, Kind, OtherSettings};
use linkstone_core::model::AccountId;
use linkstone_core::platform::{Node, Platform};
use linkstone_engine::case_names::{self, CASE_BLIND_GAME};

use crate::detect::{Account, Version};
use crate::propose::{LinkInput, LinkStates};

pub const SETTINGS_FOLDER: &str = "SavedVariables";

/// What an account's addon settings are, relative to the main.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkState {
    /// Its own real folder or none (K0, K1, K2).
    Own,
    /// Linked to the main (K3).
    LinkedToMain,
    /// Linked to another account that is itself linked on to the main (K4 chain, EX-11).
    LinkedThroughAnother(AccountId),
    /// Linked to another account of this version (K4).
    LinkedToAccount(AccountId),
    /// Linked to a folder outside this version (K5, EX-16).
    LinkedOutside,
    /// A link that cannot be followed (K6). `missing_drive` is set when its target is on
    /// a drive letter that is not there now (EX-05, "unplugged drive").
    Broken { missing_drive: Option<String> },
    /// A file where the folder belongs (K7, EX-14).
    StrayFile,
    /// Another kind of reparse point (K8, EX-15).
    OtherReparse,
    /// The read was refused (K9).
    Unreadable,
    /// The whole account folder is a link (EX-09): never classified.
    AccountFolderIsLink,
}

#[derive(Clone, Debug)]
pub struct AccountLink {
    pub account: AccountId,
    /// The account folder treats names case-sensitively, or that cannot be told (EX-25):
    /// Linkstone leaves the account alone.
    pub unsupported_folder: bool,
    /// The K-class; `None` for an account folder that is a link.
    pub kind: Option<Kind>,
    pub state: LinkState,
    pub classification: Option<Classification>,
}

impl AccountLink {
    /// For K1/K2: the number of files inside.
    pub fn files(&self) -> Option<u64> {
        self.classification
            .as_ref()
            .and_then(|c| c.contents)
            .map(|t| t.files)
    }
}

pub fn settings_path(account: &Account) -> PathBuf {
    account.path.join(SETTINGS_FOLDER)
}

/// Classify every account of `version`, comparing against `main`'s folder when given
/// (without a main, links to it come back as K4 to that account). Never fails as a whole:
/// an account that cannot be read is [`LinkState::Unreadable`].
pub fn classify_accounts(
    platform: &Platform,
    version: &Version,
    main: Option<&AccountId>,
) -> Vec<AccountLink> {
    let identity = platform.identity.as_ref();
    let paths: Vec<Option<PathBuf>> = version
        .accounts
        .iter()
        .map(|a| (!a.folder_is_link).then(|| settings_path(a)))
        .collect();
    let others: Vec<Option<OtherSettings>> = paths
        .iter()
        .enumerate()
        .map(|(key, p)| {
            let p = p.as_ref()?;
            let no_follow = identity.identity_no_follow(p).ok()?;
            Some(OtherSettings {
                key,
                no_follow,
                followed: identity.identity(p).ok(),
            })
        })
        .collect();
    let main_index = main.and_then(|m| version.accounts.iter().position(|a| &a.id == m));
    let main_identity = main_index
        .and_then(|i| paths[i].as_ref())
        .and_then(|p| identity.identity(p).ok());

    version
        .accounts
        .iter()
        .enumerate()
        .map(|(i, account)| {
            let Some(p) = &paths[i] else {
                return AccountLink {
                    account: account.id.clone(),
                    unsupported_folder: false,
                    kind: None,
                    state: LinkState::AccountFolderIsLink,
                    classification: None,
                };
            };
            let ctx = Context {
                main: if Some(i) == main_index {
                    None
                } else {
                    main_identity
                },
                // Every other account's P, never P's own or the main's (core `Context`).
                others: others
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i && Some(*j) != main_index)
                    .filter_map(|(_, o)| *o)
                    .collect(),
            };
            match classify::classify(platform.links.as_ref(), platform.fs.as_ref(), p, &ctx) {
                Ok(c) => {
                    let state = state_of(platform, version, &c);
                    AccountLink {
                        account: account.id.clone(),
                        unsupported_folder: unsupported_folder(platform, &account.path),
                        kind: Some(c.kind),
                        state,
                        classification: Some(c),
                    }
                }
                Err(_) => AccountLink {
                    account: account.id.clone(),
                    unsupported_folder: unsupported_folder(platform, &account.path),
                    kind: Some(Kind::Unreadable),
                    state: LinkState::Unreadable,
                    classification: None,
                },
            }
        })
        .collect()
}

fn state_of(platform: &Platform, version: &Version, c: &Classification) -> LinkState {
    let other = |key: Option<usize>| -> Option<AccountId> {
        key.and_then(|k| version.accounts.get(k))
            .map(|a| a.id.clone())
    };
    match c.kind {
        Kind::Absent | Kind::RealWithContent | Kind::RealEmpty => LinkState::Own,
        Kind::SharedWithMain => LinkState::LinkedToMain,
        Kind::SharedWithAccount => match other(c.other) {
            Some(id) if c.chain_to_main => LinkState::LinkedThroughAnother(id),
            Some(id) => LinkState::LinkedToAccount(id),
            None => LinkState::LinkedOutside,
        },
        Kind::SharedOutside => LinkState::LinkedOutside,
        Kind::Broken => LinkState::Broken {
            missing_drive: c
                .link()
                .and_then(|l| l.target_path.as_deref())
                .and_then(|t| missing_drive(platform, t)),
        },
        Kind::File => LinkState::StrayFile,
        Kind::OtherReparse => LinkState::OtherReparse,
        Kind::Unreadable => LinkState::Unreadable,
    }
}

/// `E:` when `target` is on a drive letter whose root is not there now. Windows only.
fn missing_drive(platform: &Platform, target: &Path) -> Option<String> {
    let Some(Component::Prefix(prefix)) = target.components().next() else {
        return None;
    };
    let letter = match prefix.kind() {
        std::path::Prefix::Disk(l) | std::path::Prefix::VerbatimDisk(l) => l as char,
        _ => return None,
    };
    let root = PathBuf::from(format!("{letter}:\\"));
    match platform.links.inspect(&root) {
        Ok(Node::Absent) | Err(_) => Some(format!("{letter}:")),
        _ => None,
    }
}

/// EX-25: a case-sensitive account folder, where `SavedVariables` and `savedvariables` can
/// both exist. An error means "cannot tell" and refuses the account. On Linux every folder
/// is case-sensitive while the game, through Wine, reads names without case: there the
/// account is refused when names in it, in its addon settings folder or among the account
/// folders differ only in case, or a name Linkstone uses is spelled otherwise (the
/// engine's `case_names`, the same rule the planner applies; DECISIONS 2026-12-10 night 6).
fn unsupported_folder(platform: &Platform, account_dir: &Path) -> bool {
    if CASE_BLIND_GAME {
        return match (account_dir.parent(), account_dir.file_name()) {
            (Some(accounts), Some(folder)) => {
                case_names::account_clash(platform.fs.as_ref(), accounts, folder)
            }
            _ => true,
        };
    }
    platform
        .volumes
        .case_sensitive_dir(account_dir)
        .unwrap_or(true)
}

/// The proposal's inputs from real link states.
pub fn link_inputs(links: &[AccountLink], main: Option<&AccountId>) -> LinkStates {
    links
        .iter()
        .map(|l| {
            let input = match &l.state {
                LinkState::Own => LinkInput::Own,
                LinkState::LinkedToMain => match main {
                    Some(m) => LinkInput::SharesWith(m.clone()),
                    None => LinkInput::SharesOutside,
                },
                LinkState::LinkedThroughAnother(id) | LinkState::LinkedToAccount(id) => {
                    LinkInput::SharesWith(id.clone())
                }
                LinkState::LinkedOutside => LinkInput::SharesOutside,
                LinkState::Broken { .. } => LinkInput::Broken,
                LinkState::StrayFile => LinkInput::StrayFile,
                LinkState::OtherReparse
                | LinkState::Unreadable
                | LinkState::AccountFolderIsLink => LinkInput::Unusable,
            };
            let input = if l.unsupported_folder {
                LinkInput::Unusable
            } else {
                input
            };
            (l.account.clone(), input)
        })
        .collect()
}
