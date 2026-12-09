//! Every account's status and reason, and the version's card, from one evaluation so they
//! cannot disagree (DIRECTION rulings 5, 10, 11; CLARITY fix 1; DESIGN "Statuses" and the
//! home card states). The card is never rosier than the worst row; the main's row is
//! always "main"; when Linkstone can only look, every other row is "not checked".

use std::collections::HashMap;

use jiff::Timestamp;
use linkstone_core::classify::Kind;
use linkstone_core::model::{AccountId, VersionId};
use linkstone_core::platform::{Fs, Platform};
use linkstone_core::restore::sha256_hex;
use linkstone_core::walk;
use serde::Serialize;
use ts_rs::TS;

use crate::checks::{Checks, provider_name};
use crate::detect::{Account, SettingsTree, Version};
use crate::history::{self, History, HistoryHealth};
use crate::links::{self, AccountLink, LinkState};
use crate::propose::{self, ExistingSharing, Include, IncludeReason, Proposal};
use crate::settings::Preferences;
use crate::watch::{self, Thing, WatchReport};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "AccountStatus")]
pub enum Status {
    Main,
    Linked,
    NeedsUpdate,
    NeedsFixing,
    NotLinked,
    NewNotLinked,
    NotChecked,
}

impl Status {
    /// Red 3, amber 2, quiet 0 (the interface's `statusSeverity`).
    pub fn severity(self) -> u8 {
        match self {
            Status::NeedsFixing => 3,
            Status::NeedsUpdate | Status::NewNotLinked => 2,
            _ => 0,
        }
    }
}

/// The interface's `StatusReason`, plus `couldNotRead` (new).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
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
    /// The account's addon settings folder could not be read (K9): not checked.
    CouldNotRead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "AccountCondition")]
pub enum Condition {
    NotLinked,
    Changed,
    Broken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "AccountNote")]
pub enum Note {
    CopiesKeepChangingBack,
    OwnAddonSettings,
    TimesReset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LinkThing {
    AddonSettings,
    Keybinds,
    Macros,
    HudLayout,
    GameSettings,
    ChatWindows,
}

impl From<Thing> for LinkThing {
    fn from(t: Thing) -> Self {
        match t {
            Thing::Keybinds => LinkThing::Keybinds,
            Thing::Macros => LinkThing::Macros,
            Thing::HudLayout => LinkThing::HudLayout,
            Thing::GameSettings => LinkThing::GameSettings,
            Thing::ChatWindows => LinkThing::ChatWindows,
        }
    }
}

/// The interface's `LookOnlyReason`, plus `mainLinkedToAccount` and `mainUnusable` (new).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LookOnlyReason {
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
    /// The main's addon settings folder is a link to another account's (EX-08).
    MainLinkedToAccount,
    /// The main's account folder is a link, or its settings folder is a file, another
    /// program's reparse point or unreadable (EX-08, EX-09, EX-14, EX-15).
    MainUnusable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, serde::Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AccountQuestion {
    LinkBroke,
    PlayedWhileUnlinked,
    UnpluggedDrive,
    OutsideFolder,
}

/// The interface's `VersionCard`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Card {
    Linked {
        count: u32,
        checked_at: String,
    },
    PatchUnlinked {
        count: u32,
        account_ids: Vec<AccountId>,
    },
    SmallFix {
        count: u32,
        account_ids: Vec<AccountId>,
    },
    MainChanged {
        things: Vec<LinkThing>,
        count: u32,
    },
    NewAccount {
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
        account_id: AccountId,
        #[serde(skip_serializing_if = "Option::is_none")]
        drive: Option<String>,
    },
    LookOnly {
        reason: LookOnlyReason,
        #[serde(skip_serializing_if = "Option::is_none")]
        account_ids: Option<Vec<AccountId>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        cloud_service: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        linkstone_version: Option<String>,
    },
}

impl Card {
    /// How much the card asks of the user, on the same scale as [`Status::severity`].
    pub fn severity(&self) -> u8 {
        match self {
            Card::PatchUnlinked { .. } | Card::SmallFix { .. } => 3,
            Card::AccountQuestion { question, .. } => match question {
                AccountQuestion::OutsideFolder => 2,
                _ => 3,
            },
            Card::LookOnly { reason, .. } => match reason {
                LookOnlyReason::MainFolderMissing => 3,
                _ => 2,
            },
            Card::MainChanged { .. }
            | Card::NewAccount { .. }
            | Card::NotLinked { .. }
            | Card::NotSetUp
            | Card::SettingsReset => 2,
            Card::Linked { .. } | Card::NeverPlayed | Card::OnlyOneAccount => 0,
        }
    }

    pub fn kind_name(&self) -> &'static str {
        match self {
            Card::Linked { .. } => "linked",
            Card::PatchUnlinked { .. } => "patchUnlinked",
            Card::SmallFix { .. } => "smallFix",
            Card::MainChanged { .. } => "mainChanged",
            Card::NewAccount { .. } => "newAccount",
            Card::NotLinked { .. } => "notLinked",
            Card::NotSetUp => "notSetUp",
            Card::SettingsReset => "settingsReset",
            Card::NeverPlayed => "neverPlayed",
            Card::OnlyOneAccount => "onlyOneAccount",
            Card::AccountQuestion { .. } => "accountQuestion",
            Card::LookOnly { .. } => "lookOnly",
        }
    }
}

/// What the interface should offer on the card (DIRECTION ruling 10), named as the
/// interface's `CardAction`; the first is the quieter one when there are two.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CardAction {
    Repair,
    Update,
    LinkNew,
    LinkRest,
    NotNow,
    PickMain,
    Manage,
    CopyReport,
    CheckAgain,
    ChangeMain,
    History,
    ShowFolder,
}

pub fn card_actions(card: &Card) -> Vec<CardAction> {
    use CardAction as A;
    match card {
        Card::Linked { .. } => vec![A::CheckAgain],
        Card::PatchUnlinked { .. } | Card::SmallFix { .. } => vec![A::Repair],
        Card::MainChanged { .. } => vec![A::Update],
        Card::NewAccount { .. } => vec![A::NotNow, A::LinkNew],
        Card::NotLinked { .. } => vec![A::LinkRest],
        Card::NotSetUp | Card::SettingsReset => vec![A::PickMain],
        Card::NeverPlayed | Card::OnlyOneAccount => vec![],
        Card::AccountQuestion { question, .. } => match question {
            AccountQuestion::LinkBroke => vec![A::Repair],
            AccountQuestion::PlayedWhileUnlinked | AccountQuestion::UnpluggedDrive => {
                vec![A::NotNow, A::Repair]
            }
            AccountQuestion::OutsideFolder => vec![A::NotNow, A::Manage],
        },
        Card::LookOnly { reason, .. } => match reason {
            LookOnlyReason::TwoMains | LookOnlyReason::MainLinkedToAccount => vec![A::PickMain],
            LookOnlyReason::MainFolderMissing => vec![A::History, A::ChangeMain],
            LookOnlyReason::MainKeptOutside => vec![A::CheckAgain, A::ChangeMain],
            LookOnlyReason::MainUnusable => vec![A::ChangeMain],
            LookOnlyReason::RestorePointsMoved => vec![A::ShowFolder, A::CheckAgain],
            LookOnlyReason::SafeMode
            | LookOnlyReason::HistoryDamaged
            | LookOnlyReason::ProgramFilesNoPermission => vec![A::CopyReport],
            LookOnlyReason::UnsupportedDrive
            | LookOnlyReason::CloudFolder
            | LookOnlyReason::OtherWindow
            | LookOnlyReason::MovedByAnotherTool => vec![A::CheckAgain],
            LookOnlyReason::OtherWindowsUser
            | LookOnlyReason::NewerHistory
            | LookOnlyReason::WaitingToTidy => vec![],
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum FirstRunState {
    NeedsPick,
    /// Every played account already shares one main and nothing differs (FLOW 6.4).
    AlreadyLinkedNothingToDecide,
    TwoMains,
    Linked,
    PutOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainSource {
    /// Saved in preferences.
    Preferences,
    /// Named by the journal's last committed operation (preferences lost, AP-02).
    History,
    /// Not saved anywhere, but other accounts' addon settings are linked to this one and
    /// to no other account (an old script or another tool set it up; EX-01, EX-11).
    InferredFromLinks,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub account: AccountId,
    pub status: Status,
    pub reason: Option<Reason>,
    pub conditions: Vec<Condition>,
    pub is_main: bool,
    pub include: bool,
    /// A licence that appeared since the last link (MA-03).
    pub is_new: bool,
    pub kind: Option<Kind>,
    pub link: LinkState,
    pub uses: Vec<LinkThing>,
    pub broken: Vec<LinkThing>,
    pub own_things: Vec<LinkThing>,
    pub notes: Vec<Note>,
    pub needs_update: Vec<LinkThing>,
    /// Its question was answered "Not now" or "Leave it": the row is calm and does not
    /// drive the card.
    pub dismissed: bool,
}

#[derive(Clone, Debug)]
pub struct VersionStatus {
    pub version: VersionId,
    pub main: Option<AccountId>,
    pub main_source: Option<MainSource>,
    pub rows: Vec<Row>,
    pub card: Card,
    pub actions: Vec<CardAction>,
    pub first_run_state: FirstRunState,
    pub proposal: Option<Proposal>,
    pub links: Vec<AccountLink>,
    pub history: History,
    pub watch: Option<WatchReport>,
    /// The main was found from links another tool made (inferred now, or saved from such
    /// an inference): the interface shows the one-time "found your accounts already
    /// linked" note until it is dismissed.
    pub found_linked: bool,
}

impl VersionStatus {
    pub fn row(&self, id: &AccountId) -> Option<&Row> {
        self.rows.iter().find(|r| &r.account == id)
    }
    pub fn look_only(&self) -> bool {
        matches!(self.card, Card::LookOnly { .. })
    }
}

pub struct StatusInput<'a> {
    pub prefs: &'a Preferences,
    /// The checks for this version ([`crate::checks::blockers`]).
    pub checks: &'a Checks,
    pub now: Timestamp,
}

fn reason_of(r: IncludeReason) -> Reason {
    match r {
        IncludeReason::TurnedOff => Reason::TurnedOff,
        IncludeReason::DifferentLogin => Reason::DifferentLogin,
        IncludeReason::NotPlayedForAYear => Reason::NotPlayedForAYear,
        IncludeReason::SetUpByAnotherTool => Reason::SetUpByAnotherTool,
        IncludeReason::ManagedByAnotherProgram => Reason::ManagedByAnotherProgram,
    }
}

fn row(account: &Account, link: Option<&AccountLink>, include: Include) -> Row {
    Row {
        account: account.id.clone(),
        status: Status::NotLinked,
        reason: None,
        conditions: Vec::new(),
        is_main: false,
        include: include.include,
        is_new: false,
        kind: link.and_then(|l| l.kind),
        link: link.map(|l| l.state.clone()).unwrap_or(LinkState::Own),
        uses: Vec::new(),
        broken: Vec::new(),
        own_things: Vec::new(),
        notes: if account.bulk_reset_suspected {
            vec![Note::TimesReset]
        } else {
            Vec::new()
        },
        needs_update: Vec::new(),
        dismissed: false,
    }
}

/// Evaluate one version: link states, the journal, the main's copied files, the checks.
pub fn evaluate(platform: &Platform, version: &Version, input: &StatusInput<'_>) -> VersionStatus {
    evaluate_with(platform, version, input, None)
}

/// As [`evaluate`], with the settings groups switched on now (`None`: the groups the
/// latest Link, Fix or Update chose, from the journal). A group switched off is not
/// watched, so its changes on the main never read "Needs update".
pub fn evaluate_with(
    platform: &Platform,
    version: &Version,
    input: &StatusInput<'_>,
    settings_on: Option<&[linkstone_engine::SettingsGroup]>,
) -> VersionStatus {
    let now = input.now;
    let fs = platform.fs.as_ref();
    let history = history::read(fs, &version.path);
    let vprefs = input.prefs.version(&version.id);
    let readable = version.settings == SettingsTree::Present;

    let pass1 = if readable {
        links::classify_accounts(platform, version, None)
    } else {
        Vec::new()
    };
    let inputs1 = links::link_inputs(&pass1, None);
    let proposal = propose::propose_main(version, &inputs1, now);

    let existing = propose::existing_sharing(version, &inputs1);
    let exists = |id: &str| version.account(id).is_some();
    let (main, main_source) = match (
        vprefs.and_then(|p| p.main.clone()).filter(|m| exists(m)),
        history.main.clone().filter(|m| exists(m)),
        &existing,
    ) {
        (Some(m), _, _) => (Some(AccountId(m)), Some(MainSource::Preferences)),
        (None, Some(m), _) => (Some(AccountId(m)), Some(MainSource::History)),
        // Every link inside this version ends at one account: that account is the main.
        (None, None, ExistingSharing::One(m)) => {
            (Some(m.clone()), Some(MainSource::InferredFromLinks))
        }
        _ => (None, None),
    };
    let found_linked = match main_source {
        Some(MainSource::InferredFromLinks) => true,
        Some(MainSource::Preferences) => vprefs.is_some_and(|p| p.main_found_from_links),
        _ => false,
    };
    let links_now = match &main {
        Some(m) if readable => links::classify_accounts(platform, version, Some(m)),
        _ => pass1,
    };
    let inputs = links::link_inputs(&links_now, main.as_ref());
    let effective = main
        .clone()
        .or_else(|| proposal.as_ref().map(|p| p.account_id.clone()));
    let defaults = effective
        .as_ref()
        .map(|m| propose::default_include(version, &inputs, m, now))
        .unwrap_or_default();
    let include_of = |acc: &Account| -> Include {
        let default = defaults.get(&acc.id).copied().unwrap_or(Include {
            include: true,
            reason: None,
        });
        let saved = vprefs
            .and_then(|p| p.account(&acc.id))
            .and_then(|a| a.include);
        propose::apply_preference(default, saved, effective.as_ref() == Some(&acc.id))
    };
    let link_of = |id: &AccountId| links_now.iter().find(|l| &l.account == id);

    let first_run_state = if main_source.is_some() {
        FirstRunState::Linked
    } else if vprefs.is_some_and(|p| p.first_run_put_off) {
        FirstRunState::PutOff
    } else {
        match &existing {
            ExistingSharing::Split(_) => FirstRunState::TwoMains,
            ExistingSharing::One(m) => {
                let all = version
                    .accounts
                    .iter()
                    .filter(|a| a.has_game_files && &a.id != m)
                    .all(|a| matches!(inputs1.get(&a.id), Some(propose::LinkInput::SharesWith(_))));
                if all {
                    FirstRunState::AlreadyLinkedNothingToDecide
                } else {
                    FirstRunState::NeedsPick
                }
            }
            ExistingSharing::None => FirstRunState::NeedsPick,
        }
    };

    let finish = |rows: Vec<Row>, card: Card, watch: Option<WatchReport>| VersionStatus {
        version: version.id.clone(),
        main: main.clone(),
        main_source,
        actions: card_actions(&card),
        rows,
        card,
        first_run_state,
        proposal: proposal.clone(),
        links: links_now.clone(),
        history: history.clone(),
        watch,
        found_linked,
    };

    // Look only: every row but the main's is "not checked".
    if let Some(card) = look_only(
        version,
        input.checks,
        &history,
        main.as_ref(),
        &links_now,
        &existing,
    ) {
        let rows = version
            .accounts
            .iter()
            .map(|a| {
                let mut r = row(a, link_of(&a.id), include_of(a));
                if main.as_ref() == Some(&a.id) {
                    r.is_main = true;
                    r.status = Status::Main;
                } else {
                    r.status = Status::NotChecked;
                }
                r
            })
            .collect();
        return finish(rows, card, None);
    }

    let played = version.played_account_count();
    let settings_reset = settings_were_reset(platform, version, &history, &links_now);

    let Some(main_id) = main.clone() else {
        // Not set up: nothing is linked unless another tool linked it.
        let linked_target = match &existing {
            ExistingSharing::One(m) => Some(m.clone()),
            _ => None,
        };
        let rows: Vec<Row> = version
            .accounts
            .iter()
            .map(|a| {
                let link = link_of(&a.id);
                let mut r = row(a, link, include_of(a));
                match &r.link {
                    LinkState::Broken { missing_drive } => {
                        r.status = Status::NeedsFixing;
                        r.reason = Some(if missing_drive.is_some() {
                            Reason::DriveNotConnected
                        } else {
                            Reason::LinkBroke
                        });
                        r.conditions.push(Condition::Broken);
                        r.broken.push(LinkThing::AddonSettings);
                    }
                    LinkState::LinkedToAccount(_) | LinkState::LinkedThroughAnother(_)
                        if linked_target.is_some() =>
                    {
                        r.status = Status::Linked;
                        r.uses.push(LinkThing::AddonSettings);
                    }
                    _ => not_linked_reason(&mut r, a, include_of(a)),
                }
                r
            })
            .collect();
        let mut rows = rows;
        apply_overrides(&mut rows, &links_now, vprefs);
        let card = if let Some(q) = question_card(&rows) {
            q
        } else if version.accounts.is_empty() || played == 0 {
            Card::NeverPlayed
        } else if version.accounts.len() == 1 {
            Card::OnlyOneAccount
        } else if settings_reset {
            Card::SettingsReset
        } else {
            Card::NotSetUp
        };
        return finish(rows, card, None);
    };

    let main_acc = version
        .account(&main_id.0)
        .expect("main exists: checked above");
    let watch_report = match settings_on {
        Some(on) => watch::evaluate_with(fs, version, main_acc, &history, on),
        None => watch::evaluate(fs, version, main_acc, &history),
    };

    let mut rows: Vec<Row> = Vec::new();
    for a in &version.accounts {
        let link = link_of(&a.id);
        let mut r = row(a, link, include_of(a));
        if a.id == main_id {
            r.is_main = true;
            r.status = Status::Main;
            if matches!(r.kind, Some(Kind::RealWithContent)) {
                r.own_things.push(LinkThing::AddonSettings);
            }
            rows.push(r);
            continue;
        }
        if settings_reset {
            not_linked_reason(&mut r, a, include_of(a));
            rows.push(r);
            continue;
        }
        let says_linked = history.says_linked(&a.folder_name);
        let w = watch_report.account(&a.id);
        match r.link.clone() {
            LinkState::AccountFolderIsLink => {
                r.status = Status::NotLinked;
                r.reason = Some(Reason::SetUpByAnotherTool);
            }
            LinkState::LinkedToMain => {
                r.status = Status::Linked;
                r.uses.push(LinkThing::AddonSettings);
                if let Some(w) = w {
                    r.uses.extend(w.copied.iter().map(|t| LinkThing::from(*t)));
                    if !w.keeps_changing_back().is_empty() {
                        r.notes.push(Note::CopiesKeepChangingBack);
                    }
                    if r.include && !w.needs_update.is_empty() {
                        r.status = Status::NeedsUpdate;
                        r.conditions.push(Condition::Changed);
                        r.needs_update =
                            w.needs_update.iter().map(|t| LinkThing::from(*t)).collect();
                    }
                }
            }
            LinkState::LinkedThroughAnother(_) | LinkState::LinkedToAccount(_) => {
                r.status = Status::NeedsFixing;
                r.reason = Some(Reason::LinkedThroughAnother);
                r.conditions.push(Condition::Broken);
                r.uses.push(LinkThing::AddonSettings);
            }
            LinkState::LinkedOutside => {
                r.status = Status::NotLinked;
                r.reason = Some(Reason::OutsideFolder);
            }
            LinkState::Broken { missing_drive } => {
                r.status = Status::NeedsFixing;
                r.reason = Some(if missing_drive.is_some() {
                    Reason::DriveNotConnected
                } else {
                    Reason::LinkBroke
                });
                r.conditions.push(Condition::Broken);
                r.broken.push(LinkThing::AddonSettings);
            }
            LinkState::OtherReparse => {
                r.status = Status::NotLinked;
                r.reason = Some(Reason::ManagedByAnotherProgram);
            }
            LinkState::Unreadable => {
                r.status = Status::NotChecked;
                r.reason = Some(Reason::CouldNotRead);
            }
            LinkState::StrayFile if says_linked => {
                r.status = Status::NeedsFixing;
                r.reason = Some(Reason::LinkBroke);
                r.conditions.push(Condition::Broken);
                r.broken.push(LinkThing::AddonSettings);
            }
            LinkState::Own if says_linked => {
                r.status = Status::NeedsFixing;
                r.conditions.push(Condition::Broken);
                r.broken.push(LinkThing::AddonSettings);
                r.reason = Some(match r.kind {
                    Some(Kind::RealWithContent) => {
                        r.notes.push(Note::OwnAddonSettings);
                        r.own_things.push(LinkThing::AddonSettings);
                        if same_content(
                            fs,
                            &links::settings_path(main_acc),
                            &links::settings_path(a),
                        ) {
                            Reason::OldCopy
                        } else {
                            Reason::PlayedWhileUnlinked
                        }
                    }
                    _ => Reason::GameUpdateUnlinked,
                });
            }
            LinkState::Own | LinkState::StrayFile => {
                if matches!(r.kind, Some(Kind::RealWithContent)) {
                    r.own_things.push(LinkThing::AddonSettings);
                }
                let saved = vprefs
                    .and_then(|p| p.account(&a.id))
                    .and_then(|x| x.include);
                r.is_new = history.share_committed
                    && !history.knows(&a.folder_name)
                    && saved.is_none()
                    && r.include;
                not_linked_reason(&mut r, a, include_of(a));
                if r.include {
                    r.conditions.push(Condition::NotLinked);
                    if r.is_new {
                        r.status = Status::NewNotLinked;
                    }
                }
            }
        }
        rows.push(r);
    }

    apply_overrides(&mut rows, &links_now, vprefs);
    let card = if version.accounts.len() == 1 {
        Card::OnlyOneAccount
    } else if settings_reset {
        Card::SettingsReset
    } else {
        main_card(&rows, input.prefs, version, now)
    };
    finish(rows, card, Some(watch_report))
}

/// The question a row would raise, if any.
fn question_of(r: &Row) -> Option<AccountQuestion> {
    match r.reason? {
        Reason::LinkBroke if r.status == Status::NeedsFixing => Some(AccountQuestion::LinkBroke),
        Reason::DriveNotConnected if r.status == Status::NeedsFixing => {
            Some(AccountQuestion::UnpluggedDrive)
        }
        Reason::PlayedWhileUnlinked if r.status == Status::NeedsFixing => {
            Some(AccountQuestion::PlayedWhileUnlinked)
        }
        Reason::OutsideFolder => Some(AccountQuestion::OutsideFolder),
        _ => None,
    }
}

/// Last word on each row: an account folder Linkstone cannot support (EX-25), and
/// questions the user put off (the row keeps its reason but turns calm, so the card stops
/// asking).
fn apply_overrides(
    rows: &mut [Row],
    links_now: &[AccountLink],
    vprefs: Option<&crate::settings::VersionPrefs>,
) {
    for r in rows.iter_mut().filter(|r| !r.is_main) {
        if links_now
            .iter()
            .any(|l| l.account == r.account && l.unsupported_folder)
        {
            r.status = Status::NotLinked;
            r.reason = Some(Reason::UnsupportedFolderSetting);
            r.conditions.clear();
            r.include = false;
            r.is_new = false;
            r.needs_update.clear();
            continue;
        }
        let Some(q) = question_of(r) else {
            continue;
        };
        if vprefs.is_some_and(|p| p.is_dismissed(&r.account, q)) {
            r.dismissed = true;
            if r.status == Status::NeedsFixing {
                r.status = Status::NotLinked;
                r.conditions.retain(|c| *c != Condition::Broken);
                if r.include && !r.conditions.contains(&Condition::NotLinked) {
                    r.conditions.push(Condition::NotLinked);
                }
            }
        }
    }
}

/// A not-linked row's reason from the account folder, K5, K8, K9 and its Include.
fn not_linked_reason(r: &mut Row, a: &Account, include: Include) {
    r.status = Status::NotLinked;
    if a.folder_is_link {
        r.reason = Some(Reason::SetUpByAnotherTool);
        return;
    }
    match r.link {
        LinkState::LinkedOutside => r.reason = Some(Reason::OutsideFolder),
        LinkState::OtherReparse => r.reason = Some(Reason::ManagedByAnotherProgram),
        LinkState::Unreadable => {
            r.status = Status::NotChecked;
            r.reason = Some(Reason::CouldNotRead);
        }
        _ => {}
    }
    if r.reason.is_none() && !include.include {
        r.reason = Some(include.reason.map_or(Reason::TurnedOff, reason_of));
    }
}

/// The card for a version with a main, from the worst row down.
fn main_card(rows: &[Row], prefs: &Preferences, version: &Version, now: Timestamp) -> Card {
    let ids = |reasons: &[Reason]| -> Vec<AccountId> {
        rows.iter()
            .filter(|r| {
                r.reason.is_some_and(|x| reasons.contains(&x)) && r.status == Status::NeedsFixing
            })
            .map(|r| r.account.clone())
            .collect()
    };
    let patch = ids(&[Reason::GameUpdateUnlinked]);
    if !patch.is_empty() {
        return Card::PatchUnlinked {
            count: patch.len() as u32,
            account_ids: patch,
        };
    }
    if let Some(q) = question_card(rows) {
        return q;
    }
    let small = ids(&[Reason::LinkedThroughAnother, Reason::OldCopy]);
    if !small.is_empty() {
        return Card::SmallFix {
            count: small.len() as u32,
            account_ids: small,
        };
    }
    let updating: Vec<&Row> = rows
        .iter()
        .filter(|r| r.status == Status::NeedsUpdate)
        .collect();
    if !updating.is_empty() {
        let mut things: Vec<LinkThing> = updating
            .iter()
            .flat_map(|r| r.needs_update.clone())
            .collect();
        things.sort();
        things.dedup();
        return Card::MainChanged {
            things,
            count: updating.len() as u32,
        };
    }
    if let Some(r) = rows.iter().find(|r| r.status == Status::NewNotLinked) {
        return Card::NewAccount {
            account_id: r.account.clone(),
        };
    }
    let dismissed = |id: &AccountId| {
        prefs
            .version(&version.id)
            .and_then(|p| p.account(id))
            .and_then(|a| a.include)
            == Some(false)
    };
    if let Some(r) = rows
        .iter()
        .find(|r| r.reason == Some(Reason::OutsideFolder) && !r.dismissed && !dismissed(&r.account))
    {
        return Card::AccountQuestion {
            question: AccountQuestion::OutsideFolder,
            account_id: r.account.clone(),
            drive: None,
        };
    }
    let waiting = rows
        .iter()
        .filter(|r| {
            r.status == Status::NotLinked
                && r.include
                && !r.dismissed
                && r.conditions.contains(&Condition::NotLinked)
        })
        .count() as u32;
    if waiting > 0 {
        return Card::NotLinked { count: waiting };
    }
    Card::Linked {
        count: rows
            .iter()
            .filter(|r| matches!(r.status, Status::Main | Status::Linked))
            .count() as u32,
        checked_at: now.to_string(),
    }
}

/// A broken account's question card, worst first.
fn question_card(rows: &[Row]) -> Option<Card> {
    let find = |reason: Reason| {
        rows.iter()
            .find(|r| r.status == Status::NeedsFixing && r.reason == Some(reason))
    };
    if let Some(r) = find(Reason::DriveNotConnected) {
        let drive = match &r.link {
            LinkState::Broken { missing_drive } => missing_drive.clone(),
            _ => None,
        };
        return Some(Card::AccountQuestion {
            question: AccountQuestion::UnpluggedDrive,
            account_id: r.account.clone(),
            drive,
        });
    }
    if let Some(r) = find(Reason::LinkBroke) {
        return Some(Card::AccountQuestion {
            question: AccountQuestion::LinkBroke,
            account_id: r.account.clone(),
            drive: None,
        });
    }
    find(Reason::PlayedWhileUnlinked).map(|r| Card::AccountQuestion {
        question: AccountQuestion::PlayedWhileUnlinked,
        account_id: r.account.clone(),
        drive: None,
    })
}

fn look(reason: LookOnlyReason, ids: Option<Vec<AccountId>>) -> Card {
    Card::LookOnly {
        reason,
        account_ids: ids,
        cloud_service: None,
        linkstone_version: None,
    }
}

/// Why Linkstone can only look at this version, if it can.
fn look_only(
    version: &Version,
    checks: &Checks,
    history: &History,
    main: Option<&AccountId>,
    links_now: &[AccountLink],
    existing: &ExistingSharing,
) -> Option<Card> {
    use LookOnlyReason as L;
    if checks.moved_by_another_tool {
        return Some(look(L::MovedByAnotherTool, None));
    }
    match history.health {
        HistoryHealth::Damaged { .. } | HistoryHealth::Unreadable => {
            return Some(look(L::HistoryDamaged, None));
        }
        HistoryHealth::Newer { .. } => return Some(look(L::NewerHistory, None)),
        _ => {}
    }
    if !history.unfinished.is_empty() {
        return Some(look(L::WaitingToTidy, None));
    }
    if checks.restore_points_moved {
        return Some(look(L::RestorePointsMoved, None));
    }
    if checks.drive.unsupported {
        return Some(look(L::UnsupportedDrive, None));
    }
    if let Some(p) = checks.drive.cloud {
        return Some(Card::LookOnly {
            reason: L::CloudFolder,
            account_ids: None,
            cloud_service: provider_name(p).map(str::to_string),
            linkstone_version: None,
        });
    }
    if checks.other_windows_user() {
        return Some(look(L::OtherWindowsUser, None));
    }
    if checks.other_window {
        return Some(look(L::OtherWindow, None));
    }
    let Some(main) = main else {
        if let ExistingSharing::Split(ids) = existing {
            let mut ids = ids.clone();
            ids.sort_by_key(|id| {
                std::cmp::Reverse(version.account(&id.0).and_then(|a| a.last_played.time()))
            });
            ids.truncate(2);
            return Some(look(L::TwoMains, Some(ids)));
        }
        return None;
    };
    let main_link = links_now.iter().find(|l| &l.account == main)?;
    let just_main = || Some(vec![main.clone()]);
    if main_link.unsupported_folder {
        return Some(look(L::MainUnusable, just_main()));
    }
    match &main_link.state {
        LinkState::AccountFolderIsLink
        | LinkState::StrayFile
        | LinkState::OtherReparse
        | LinkState::Unreadable => return Some(look(L::MainUnusable, just_main())),
        LinkState::LinkedToAccount(x) | LinkState::LinkedThroughAnother(x) => {
            return Some(look(
                L::MainLinkedToAccount,
                Some(vec![main.clone(), x.clone()]),
            ));
        }
        LinkState::LinkedOutside => return Some(look(L::MainKeptOutside, just_main())),
        LinkState::Broken { .. } | LinkState::LinkedToMain => {
            return Some(look(L::MainFolderMissing, just_main()));
        }
        LinkState::Own => {
            let others_depend = links_now
                .iter()
                .any(|l| &l.account != main && matches!(l.state, LinkState::Broken { .. }));
            if main_link.kind == Some(Kind::Absent) && others_depend {
                return Some(look(L::MainFolderMissing, just_main()));
            }
        }
    }
    // Some accounts share another account's own folder: two mains (EX-04).
    if let Some(other) = links_now.iter().find_map(|l| match &l.state {
        LinkState::LinkedToAccount(x) if x != main => Some(x.clone()),
        _ => None,
    }) {
        return Some(look(L::TwoMains, Some(vec![main.clone(), other])));
    }
    None
}

/// EX-22: the journal says accounts were linked, none is linked now, and a renamed
/// settings folder (`WTF_old`, `WTF.old`, `WTF - Copy`...) sits beside `WTF`.
fn settings_were_reset(
    platform: &Platform,
    version: &Version,
    history: &History,
    links_now: &[AccountLink],
) -> bool {
    if !history.units.values().any(|u| u.linked) {
        return false;
    }
    if links_now.iter().any(|l| {
        matches!(
            l.state,
            LinkState::LinkedToMain | LinkState::LinkedToAccount(_)
        )
    }) {
        return false;
    }
    let disk = crate::disk::Disk::new(platform);
    disk.list(&version.path).iter().any(|e| {
        e.kind == crate::disk::Kind::Dir
            && e.name.to_str().is_some_and(|n| {
                let l = n.to_ascii_lowercase();
                l.starts_with("wtf") && l != "wtf"
            })
    })
}

/// EX-17: an account's real folder holds exactly the main's files (names, sizes, hashes).
fn same_content(fs: &dyn Fs, main: &std::path::Path, other: &std::path::Path) -> bool {
    let (Ok(a), Ok(b)) = (walk::walk(fs, main), walk::walk(fs, other)) else {
        return false;
    };
    let list = |entries: &[walk::WalkEntry]| -> HashMap<std::path::PathBuf, u64> {
        entries
            .iter()
            .filter(|e| e.kind == linkstone_core::platform::EntryKind::File)
            // Finder's .DS_Store (macOS) is not settings: it never stops a folder being
            // a copy of the main.
            .filter(|e| !walk::is_litter(fs, e))
            .map(|e| (e.rel.clone(), e.len))
            .collect()
    };
    let (la, lb) = (list(&a), list(&b));
    if la.is_empty() || la != lb {
        return false;
    }
    la.keys().all(|rel| {
        match (
            fs.read_file(&main.join(rel)),
            fs.read_file(&other.join(rel)),
        ) {
            (Ok(x), Ok(y)) => sha256_hex(&x) == sha256_hex(&y),
            _ => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use linkstone_testkit::{FaultyPlatform, TestDir, tree};

    #[test]
    fn litter_never_stops_a_folder_being_a_copy_of_the_main() {
        let dir = TestDir::new();
        let (main, other) = (dir.join("main"), dir.join("other"));
        for d in [&main, &other] {
            tree::mkdir(dir.guard(), d);
            tree::write(dir.guard(), &d.join("Addon.lua"), b"x = 1\n");
        }
        tree::write(dir.guard(), &other.join(".DS_Store"), b"Finder");
        let fs = FaultyPlatform::native();
        // Elsewhere than macOS it is an ordinary file, which makes the folders differ.
        assert_eq!(same_content(&fs, &main, &other), cfg!(target_os = "macos"));
        fs.treat_as_litter(".DS_Store");
        assert!(same_content(&fs, &main, &other));
        // A real difference still counts.
        tree::write(dir.guard(), &other.join("Other.lua"), b"y = 2\n");
        assert!(!same_content(&fs, &main, &other));
    }
}
