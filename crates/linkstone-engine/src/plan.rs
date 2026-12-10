//! The planner: turns a request into a plan without changing anything. A plan carries a
//! hash of everything it was built from (`basis`); `exec` rebuilds the plan under the
//! install lock and refuses a stale one (I-3).
//!
//! The main comes from the install, not only from the caller (review H-1): the last
//! committed operation in the journal that names a main is the main. A caller whose main
//! disagrees gets [`Blocker::MainChanged`] (and `exec` the error
//! [`EngineError::MainChanged`]); read it with [`current_main`] and ask again.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use linkstone_core::ErrorCode;
use linkstone_core::classify::{self, Classification, Context, Kind, OtherSettings};
use linkstone_core::journal::{self, Contents, Health, JOURNAL_FILE, LINKSTONE_DIR};
use linkstone_core::model::{AccountId, EncodedPath, OpId, VersionId, temp_names};
use linkstone_core::platform::{FileIdentity, LinkInfo, Node, Platform, PlatformErrorKind};
use linkstone_core::restore::{
    self, FILES_DIR, InnerLink, MANIFEST_VERSION, Manifest, ManifestItem, RESTORE_POINTS_DIR,
    RemovedLinkNote, RestorePointId, Store,
};
use linkstone_core::walk;
use serde::{Deserialize, Serialize};

use crate::case_names::{self, CASE_BLIND_GAME};
use crate::error::EngineError;
use crate::fence::Fence;
use crate::game::GameCheck;
use crate::input::{
    AccountInput, CopyFile, Loss, Request, RequestKind, SETTINGS, VersionInput, Winner,
    account_rel, settings_rel,
};
use crate::records::{Family, S5, name_steps, thing};
use crate::runner::{End, OpView, UnitSpec, view};
use crate::settings::SettingsGroup;
use crate::steps::{IdSource, LinkNote, MoveRole, Step, Target};

// ---------------------------------------------------------------------------------------
// Public plan types

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub request: Request,
    pub version: VersionId,
    pub accounts: Vec<AccountPlan>,
    pub questions: Vec<Question>,
    pub blockers: Vec<Blocker>,
    /// Bytes this needs on the version's drive (FS-13, UN-03).
    pub needed_bytes: u64,
    pub free_bytes: Option<u64>,
    /// A hash of everything the plan was built from.
    pub basis: String,
}

impl Plan {
    /// No blockers and no unanswered question that must be answered first.
    pub fn can_apply(&self) -> bool {
        self.blockers.is_empty() && !self.questions.iter().any(Question::blocking)
    }

    /// Whether applying it would change anything.
    pub fn changes_anything(&self) -> bool {
        self.accounts.iter().any(|a| !a.actions.is_empty())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountPlan {
    pub account: AccountId,
    pub label: String,
    pub is_main: bool,
    /// What is at the account's addon settings folder now.
    pub found: Option<Kind>,
    pub change: Change,
    pub actions: Vec<Action>,
    /// Replaced and kept in a backup.
    pub loses: Vec<Loss>,
    /// For bring back: what comes back.
    pub comes_back: Vec<Loss>,
    pub notes: Vec<Note>,
    /// Chosen settings groups whose values this account loses ("its own camera
    /// settings"); its whole original file is kept in the backup.
    #[serde(default)]
    pub loses_settings: Vec<SettingsGroup>,
    /// Per chosen settings group: which named settings change, are added, are removed or
    /// are left as they were.
    #[serde(default)]
    pub settings: Vec<SettingsChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Change {
    Main,
    Nothing,
    AlreadyLinked,
    Link,
    Relink,
    Copy,
    Unlink,
    BringBack,
    ChangeMain,
    NotIncluded { reason: ErrorCode },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    SaveBackup,
    MoveIntoBackup,
    SetAsideOldLink,
    Link,
    Check,
    RemoveOldLink,
    CopyFile {
        file: CopyFile,
    },
    /// Chosen settings merged into the account's `config-cache.wtf`.
    CopySettings {
        groups: Vec<SettingsGroup>,
    },
    CopyFolder,
    MoveMainSettings,
    BringBack,
    Adopt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Note {
    AlreadyLinked,
    /// CP-03. `main_count`, `own_count`: how many keybinds or macros the main's file and
    /// the account's own file hold (the reset guard's measure: `bind` lines, macros);
    /// `None` for any other file, or when a file could not be measured, including one
    /// that counts none but is not empty (`hashed_count`). Never raised for an account
    /// keybinds or macros file that is empty in fact (no bytes, or only blank lines):
    /// nothing would be lost.
    NewerThanMain {
        file: CopyFile,
        #[serde(default)]
        main_count: Option<u64>,
        #[serde(default)]
        own_count: Option<u64>,
    },
    /// EX-14.
    StrayFile,
    /// CP-01.
    MainFileMissing {
        file: CopyFile,
    },
    /// CP-02.
    MainFileEmpty {
        file: CopyFile,
    },
    /// CP-08, skipped until answered.
    ReadOnlySkipped {
        file: CopyFile,
    },
    /// EX-07.
    SavedWhileSharingOff,
    /// EX-06.
    EmptyFolder,
    /// EX-17.
    CopyOfMain,
    /// EX-02.
    OlderBackups {
        count: u32,
    },
    /// EX-04, EX-11.
    SharedWithAccount {
        account: Option<AccountId>,
        chain: bool,
    },
    /// EX-16.
    SharedOutside,
    /// EX-05, EX-12. `code` is the OS error of the follow-open.
    Broken {
        code: Option<i32>,
    },
    /// CP-07.
    CharactersKeepOwn {
        count: u32,
    },
    /// Links inside a folder are not copied (UN-04).
    LinksInsideSkipped {
        count: u64,
    },
    /// Not used any more: a settings folder holding links is backed up with them
    /// ([`Note::LinksInsideKept`]). Kept so older plans still read.
    LinksInside,
    /// A file Linkstone does not replace (a folder, a link...).
    TargetNotAFile {
        file: CopyFile,
    },
    NotLinked,
    /// EX-09.
    AccountFolderIsLink,
    /// EX-19 / EX-20 at bring back.
    BackupMissing,
    BackupPartial {
        have: u64,
        total: u64,
    },
    /// A link to a folder that no longer exists: it comes back exactly, still broken.
    LinkTargetGone,
    /// The main's own folder is never replaced.
    IsMain,
    /// MC-06: nothing is copied by a main change.
    NothingCopied,
    /// Departure 7: this account's real folder is the one `count` other accounts use now;
    /// it goes into the backup and they will use the main's instead.
    UsedByOthers {
        count: u32,
    },
    /// EX-25 / L-5: the account folder treats names case-sensitively; left alone.
    CaseSensitiveFolder,
    /// M-4: linked before by another tool and reset by a game update (an empty folder,
    /// or one holding only the game's own Blizzard files). Fix links it again.
    ResetByGameUpdate,
    /// Links found inside the settings folder are recorded exactly and taken out before it
    /// goes into the backup (which then holds no link), and are re-created when it comes
    /// back (second review N-1).
    LinksInsideKept {
        count: u32,
    },
    /// N-1 / N-3: a link that comes back points at something that is no longer a folder;
    /// it comes back as recorded.
    LinkTargetNotAFolder {
        target: String,
    },
    /// The recorded link had empty text (macOS lets other tools make one). It led nowhere
    /// and cannot be made again, so bring back leaves its name free instead.
    LinkNotRecreated,
    /// N-1: this account's backup holds a link it should not: not brought back.
    BackupHoldsLinks,
    /// N-4: this account's backup is damaged or from a newer Linkstone: not brought back.
    BackupDamaged,
    /// N-6: two accounts given are the same folder; this one is left alone.
    SameFolderAsAnother,
    /// A settings file (the main's, or this account's) is a link, a folder or over the
    /// size cap: no settings are copied to this account and its file is left alone.
    /// The reset guard held this copy back for this account until the question is
    /// answered; the account keeps its own file.
    CopyHeldBack {
        file: CopyFile,
        reason: HeldBack,
    },
    /// The same for a settings group: the account keeps its own values for it.
    SettingsHeldBack {
        group: SettingsGroup,
        reason: HeldBack,
    },
    SettingsFileRefused {
        on_main: bool,
        reason: crate::steps::SettingsRefusal,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Question {
    /// EX-16: "Share your main's instead?" Default: leave it.
    TakeOver { account: AccountId },
    /// CP-08: "Replace it anyway?" Default: skip.
    ReplaceReadOnly { account: AccountId, file: CopyFile },
    /// MC-02: "Which should everyone use?" Must be answered.
    Winner { new_main: AccountId },
    /// EX-20: "Bring back what's there?" Must be answered.
    AcceptPartial { have: u64, total: u64 },
    /// Second review N-2: with no history, existing links lead to `account`, not to the
    /// chosen main. "Your accounts already use WoW1's addon settings. Making WoW2 the main
    /// replaces what they all use; WoW1's are kept as a backup." Answered by
    /// `Answers::replace_shared`.
    OthersUseAnotherMain { account: AccountId, count: u32 },
    /// N-1: the list of links taken out of this account's backup is missing, damaged or
    /// differs from the history. Answered by `Answers::accept_changed_links`: then the
    /// history's own record is used.
    LinkRecordDamaged { account: AccountId },
    /// N-3: an old link that would come back now leads into the game folder. Answered by
    /// `Answers::accept_changed_links`.
    OldLinkLeadsIntoGame { account: AccountId },
    /// IMPROVEMENTS 1.3: the main's file for `thing` is missing, empty or lost most of its content
    /// compared with what the accounts hold from the last copy (`before`, `now` in that
    /// thing's measure: keybinds, macros, bytes). Not blocking: unless
    /// `Answers::copy_reset_main` names it, the thing is left out and the rest proceeds.
    MainLooksReset {
        thing: CopyFile,
        before: u64,
        now: u64,
    },
    /// IMPROVEMENTS 1.3 for settings: every name of `group` vanished from the main's file
    /// (`before` names on an account, `now` 0). Answered by `copy_reset_settings`.
    SettingsLookReset {
        group: SettingsGroup,
        before: u64,
        now: u64,
    },
    /// N3-1: a first copy (no earlier copy of `thing` to this account, as on a first link
    /// or after a lost history): the main's file holds far less than an account's own
    /// (`main` against `theirs`, in the thing's measure, same floors and fraction as
    /// `MainLooksReset`). `account` is the one holding the most among those that trip.
    /// Not blocking: unless `Answers::copy_reset_main` names `thing`, it is left out for
    /// the accounts that trip, and only those (each gets `Note::CopyHeldBack`).
    MainHasFarLess {
        thing: CopyFile,
        account: AccountId,
        theirs: u64,
        main: u64,
    },
    /// N3-1 for settings: on a first copy the main's file is missing, empty or holds none
    /// of `group`'s settings while an account holds some (`theirs`, the most among those
    /// that trip). Answered by `Answers::copy_reset_settings`; unanswered, the group is
    /// left out for those accounts only (each gets `Note::SettingsHeldBack`).
    SettingsMissingOnMain {
        group: SettingsGroup,
        account: AccountId,
        theirs: u64,
    },
}

/// Why a copy was held back for an account (the reset guard, IMPROVEMENTS 1.3 and N3-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HeldBack {
    /// The main's file lost most of what the accounts hold from the last copy
    /// (`Question::MainLooksReset` or `Question::SettingsLookReset`): left out for every
    /// account in this run.
    MainLooksReset,
    /// First copy: the main holds far less than this account's own file
    /// (`Question::MainHasFarLess` or `Question::SettingsMissingOnMain`).
    MainHasFarLess,
}

impl Question {
    pub fn blocking(&self) -> bool {
        matches!(
            self,
            Question::Winner { .. }
                | Question::AcceptPartial { .. }
                | Question::OthersUseAnotherMain { .. }
                | Question::LinkRecordDamaged { .. }
                | Question::OldLinkLeadsIntoGame { .. }
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Blocker {
    GameRunning,
    /// FS-01, FS-03.
    UnsupportedDrive,
    /// FS-14.
    CloudFolder,
    /// FS-13, UN-03.
    NotEnoughSpace {
        needed: u64,
        free: u64,
    },
    /// EX-21.
    RestorePointsMoved,
    /// CR-05.
    OtherWindow,
    /// EX-10 (or the main's account folder is a link, EX-09).
    MovedByAnotherTool,
    MainNotChosen,
    /// EX-08 broken, MC-05.
    MainMissing,
    /// EX-08: the main's folder is a link (to another account when `sharedWith` is set).
    MainIsLink {
        shared_with: Option<AccountId>,
    },
    /// Start-up recovery has not run (section 4).
    RecoveryNeeded,
    /// CR-03, CR-07, or recovery found a state it could not match.
    LookOnly {
        code: ErrorCode,
    },
    /// EX-19.
    BackupMissing,
    /// MC-04: the new main's folder needs fixing first.
    NewMainNeedsFixing,
    /// The past operation cannot be brought back from here.
    NotUndoable,
    /// H-1: the caller's main is not the main the install records. `main` is the
    /// install's main (when it is one of the accounts given), `folder` its folder name.
    MainChanged {
        main: Option<AccountId>,
        folder: Option<String>,
    },
    /// H-1: the operation was done before the main changed; bringing it back now could
    /// replace the folder the accounts use. Change the main back first.
    MainChangedSince,
}

// ---------------------------------------------------------------------------------------
// Entry points

/// Build a plan. Changes nothing on disk and never takes the install lock (M-3).
pub fn plan(
    platform: &Platform,
    version: &VersionInput,
    request: &Request,
    game: &dyn GameCheck,
) -> Result<Plan, EngineError> {
    Ok(build(
        platform,
        version,
        request,
        Some(game),
        OpId::new(),
        false,
        false,
    )?
    .plan)
}

/// The main as the install's journal records it (the last committed operation that names
/// one), by account; `Ok(None)` when no operation has named one yet (or the journal is
/// missing, CR-04). An `Err` for a journal that cannot be read.
pub fn current_main(
    platform: &Platform,
    version: &VersionInput,
) -> Result<Option<AccountId>, EngineError> {
    let path = version.folder.join(LINKSTONE_DIR).join(JOURNAL_FILE);
    let contents = journal::read(platform.fs.as_ref(), &path)?;
    Ok(journal_main(&view(&contents))
        .and_then(|f| version.account_by_folder(f.as_os_str()))
        .map(|a| a.id.clone()))
}

/// The main's folder name by the last committed operation that names one.
pub(crate) fn journal_main(ops: &[OpView]) -> Option<EncodedPath> {
    let mut main = None;
    for o in ops {
        if o.end != Some(End::Committed) {
            continue;
        }
        if let Some(h) = o
            .header
            .as_ref()
            .and_then(|h| serde_json::from_value::<OpHeader>(h.clone()).ok())
            && h.kind != OpKind::Sweep
            && let Some(m) = h.main_path
        {
            main = Some(m);
        }
    }
    main
}

/// The kinds of operation as the journal and History name them.
/// Serialised names match the interface's request kinds (`share`, `repair`, `update`,
/// `changeMain`, `stopSharing`, `bringBack`) plus `takeOver` and `sweep`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OpKind {
    #[serde(rename = "share")]
    Link,
    #[serde(rename = "repair")]
    Fix,
    Update,
    ChangeMain,
    #[serde(rename = "stopSharing")]
    UnlinkAll,
    TakeOver,
    BringBack,
    /// Start-up tidy of leftovers (EX-18).
    Sweep,
}

/// The `begin` record of an operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpHeader {
    pub kind: OpKind,
    pub version_name: String,
    /// The main's folder name after the operation, as text (display; see `main_path`).
    pub main: Option<String>,
    /// The same, lossless. The engine reads the main back from this (H-1).
    pub main_path: Option<EncodedPath>,
    /// For a main change: the main before it.
    pub previous_main: Option<EncodedPath>,
    pub from: Option<OpId>,
    pub labels: Vec<(EncodedPath, String)>,
    /// Link, Fix and Update: the settings groups chosen for this run (detection watches
    /// only the groups the latest such run chose).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<Vec<SettingsGroup>>,
}

pub(crate) struct Built {
    pub plan: Plan,
    pub units: Vec<UnitSpec>,
    pub header: OpHeader,
    pub new_main: Option<AccountId>,
}

pub(crate) fn op_kind(kind: &RequestKind) -> OpKind {
    match kind {
        RequestKind::Link => OpKind::Link,
        RequestKind::Fix => OpKind::Fix,
        RequestKind::Update => OpKind::Update,
        RequestKind::ChangeMain { .. } => OpKind::ChangeMain,
        RequestKind::UnlinkAll => OpKind::UnlinkAll,
        RequestKind::TakeOver => OpKind::TakeOver,
        RequestKind::BringBack { .. } => OpKind::BringBack,
    }
}

// ---------------------------------------------------------------------------------------
// Survey: everything read from disk once

pub(crate) struct Facts {
    pub input: AccountInput,
    pub dir: PathBuf,
    pub p: PathBuf,
    /// The account folder is not a plain folder (EX-09), is case-sensitive (EX-25), or
    /// could not be read.
    pub dir_problem: Option<ErrorCode>,
    pub case_sensitive: bool,
    /// N-6: another account given names the same folder.
    pub alias: bool,
    pub class: Option<Classification>,
}

impl Facts {
    pub fn kind(&self) -> Option<Kind> {
        self.class.as_ref().map(|c| c.kind)
    }
    fn folder(&self) -> &OsStr {
        &self.input.folder
    }
}

pub(crate) struct Survey {
    pub fence: Option<Fence>,
    pub blockers: Vec<Blocker>,
    pub contents: Option<Contents>,
    pub ops: Vec<OpView>,
    pub accounts: Vec<Facts>,
    pub main: Option<usize>,
    pub main_id: Option<FileIdentity>,
    pub basis: Vec<String>,
}

fn push_blocker(list: &mut Vec<Blocker>, b: Blocker) {
    if !list.contains(&b) {
        list.push(b);
    }
}

pub(crate) fn survey(
    platform: &Platform,
    version: &VersionInput,
    game: Option<&dyn GameCheck>,
    lock_held_by_us: bool,
) -> Result<Survey, EngineError> {
    let fs = platform.fs.as_ref();
    let idp = platform.identity.as_ref();
    let links = platform.links.as_ref();
    let vdir = &version.folder;
    let mut s = Survey {
        fence: None,
        blockers: Vec::new(),
        contents: None,
        ops: Vec::new(),
        accounts: Vec::new(),
        main: None,
        main_id: None,
        basis: Vec::new(),
    };

    // EX-10: the version folder, WTF and Account must be plain folders.
    match Fence::new(fs, idp, vdir) {
        Ok(f) => {
            s.basis.push(format!("version {}", f.identity()));
            s.fence = Some(f);
        }
        Err(EngineError::Core(linkstone_core::CoreError::Platform(e))) if e.is_not_found() => {
            return Err(EngineError::BadRequest(
                "the version folder is missing".into(),
            ));
        }
        Err(_) => {
            s.blockers.push(Blocker::MovedByAnotherTool);
            return Ok(s);
        }
    }
    // Linux (DECISIONS 2026-12-10 night 6): `WTF` or `Account` spelled otherwise, or with a
    // twin that differs only in case, would be one folder to the game: refused as a whole,
    // as a settings tree another tool has rearranged (EX-10).
    if CASE_BLIND_GAME && case_names::settings_tree_clash(fs, vdir) {
        s.blockers.push(Blocker::MovedByAnotherTool);
        return Ok(s);
    }
    let accounts_dir = vdir.join("WTF").join("Account");
    if let Err(e) = idp.require_real_components(&accounts_dir, vdir) {
        match e.kind {
            PlatformErrorKind::NotFound => {
                return Err(EngineError::BadRequest("no WTF\\Account folder".into()));
            }
            _ => {
                s.blockers.push(Blocker::MovedByAnotherTool);
                return Ok(s);
            }
        }
    }

    // FS-01, FS-03, FS-14: judged on the final path by the platform.
    match platform.volumes.volume(vdir) {
        Ok(v) if !v.supports_links || v.is_remote => {
            push_blocker(&mut s.blockers, Blocker::UnsupportedDrive)
        }
        Ok(_) => {}
        Err(_) => push_blocker(&mut s.blockers, Blocker::UnsupportedDrive),
    }
    if platform.volumes.cloud_sync(vdir).is_some() {
        push_blocker(&mut s.blockers, Blocker::CloudFolder);
    }

    // EX-21: Linkstone's own folders, if they exist, must be plain folders on this volume.
    let ls = vdir.join(LINKSTONE_DIR);
    let mut ls_exists = false;
    for dir in [ls.clone(), ls.join(RESTORE_POINTS_DIR)] {
        match links.inspect(&dir)? {
            Node::Absent => break,
            Node::Directory { identity, .. } => {
                ls_exists = true;
                if let Some(f) = &s.fence
                    && identity.volume != f.identity().volume
                {
                    push_blocker(&mut s.blockers, Blocker::RestorePointsMoved);
                }
            }
            _ => {
                push_blocker(&mut s.blockers, Blocker::RestorePointsMoved);
                break;
            }
        }
    }

    // The journal: CR-03, CR-07, unfinished operations.
    if !s.blockers.contains(&Blocker::RestorePointsMoved) {
        let contents = journal::read(fs, &ls.join(JOURNAL_FILE))?;
        match &contents.health {
            Health::Healthy => {}
            Health::Damaged { .. } => push_blocker(
                &mut s.blockers,
                Blocker::LookOnly {
                    code: ErrorCode::HistoryDamaged,
                },
            ),
            Health::Newer { .. } => push_blocker(
                &mut s.blockers,
                Blocker::LookOnly {
                    code: ErrorCode::NewerHistory,
                },
            ),
        }
        if !contents.unfinished_ops().is_empty() {
            push_blocker(&mut s.blockers, Blocker::RecoveryNeeded);
        }
        s.ops = view(&contents);
        s.contents = Some(contents);
    }

    // CR-05: another window holds the lock. Asked without taking it (M-3).
    if !lock_held_by_us && ls_exists && journal::lock_held(fs, &ls).unwrap_or(false) {
        push_blocker(&mut s.blockers, Blocker::OtherWindow);
    }

    if let Some(g) = game
        && g.is_running()
    {
        push_blocker(&mut s.blockers, Blocker::GameRunning);
    }

    // Accounts: I-2 walk, EX-25, then K0-K9 (I-3).
    for a in &version.accounts {
        let dir = vdir.join(account_rel(&a.folder));
        let p = dir.join(SETTINGS);
        let mut case_sensitive = false;
        let mut dir_problem = match idp.require_real_components(&dir, vdir) {
            Ok(()) => None,
            Err(e) => Some(match e.kind {
                PlatformErrorKind::ComponentIsLink { .. } => ErrorCode::SetUpByAnotherTool,
                PlatformErrorKind::AccessDenied | PlatformErrorKind::SharingViolation => {
                    ErrorCode::AccessDenied
                }
                _ => ErrorCode::Unknown,
            }),
        };
        // L-5 / EX-25: on Windows and macOS a case-sensitive folder is the unusual case
        // and is refused, as is one whose setting cannot be told. Linux file systems are
        // case-sensitive throughout while the game, through Wine, reads names without
        // case: there the account is refused when names in it differ only in case, or a
        // name Linkstone uses is spelled otherwise (`case_names`, DECISIONS 2026-12-10
        // night 6).
        let case_problem = || {
            if CASE_BLIND_GAME {
                case_names::account_clash(fs, &accounts_dir, &a.folder)
            } else {
                !matches!(platform.volumes.case_sensitive_dir(&dir), Ok(false))
            }
        };
        if dir_problem.is_none() && case_problem() {
            case_sensitive = true;
            dir_problem = Some(ErrorCode::Unknown);
        }
        s.accounts.push(Facts {
            input: a.clone(),
            dir,
            p,
            dir_problem,
            case_sensitive,
            alias: false,
            class: None,
        });
    }
    s.main = version
        .main
        .as_ref()
        .and_then(|m| s.accounts.iter().position(|f| &f.input.id == m));
    // N-6: two inputs naming one folder (by case, say) would let one stand for the other.
    // The main keeps its place; any other name for the same folder is left alone.
    let mut by_identity: BTreeMap<FileIdentity, usize> = BTreeMap::new();
    let mut order: Vec<usize> = (0..s.accounts.len()).collect();
    if let Some(m) = s.main {
        order.retain(|&j| j != m);
        order.insert(0, m);
    }
    for j in order {
        if s.accounts[j].dir_problem.is_some() {
            continue;
        }
        if let Ok(id) = idp.identity_no_follow(&s.accounts[j].dir) {
            if let std::collections::btree_map::Entry::Vacant(e) = by_identity.entry(id) {
                e.insert(j);
            } else {
                s.accounts[j].alias = true;
                s.accounts[j].dir_problem = Some(ErrorCode::Unknown);
            }
        }
    }
    let main_p = s
        .main
        .filter(|&m| s.accounts[m].dir_problem.is_none())
        .map(|m| s.accounts[m].p.clone());
    s.main_id = match &main_p {
        Some(m) => match links.inspect(m)? {
            Node::Directory { identity, .. } => Some(identity),
            _ => None,
        },
        None => None,
    };
    let mut others_all = Vec::new();
    for (j, f) in s.accounts.iter().enumerate() {
        if f.dir_problem.is_some() || Some(j) == s.main {
            continue;
        }
        let no_follow = match idp.identity_no_follow(&f.p) {
            Ok(id) => id,
            Err(_) => continue,
        };
        others_all.push(OtherSettings {
            key: j,
            no_follow,
            followed: idp.identity(&f.p).ok(),
        });
    }
    for j in 0..s.accounts.len() {
        if s.accounts[j].dir_problem.is_some() {
            s.basis.push(format!(
                "acct {:?} problem {:?}",
                s.accounts[j].folder(),
                s.accounts[j].dir_problem
            ));
            continue;
        }
        let is_main = Some(j) == s.main;
        let ctx = Context {
            main: if is_main { None } else { s.main_id },
            others: others_all.iter().filter(|o| o.key != j).copied().collect(),
        };
        let c = classify::classify(links, fs, &s.accounts[j].p, &ctx)?;
        s.basis.push(basis_line(&s.accounts[j], &c));
        s.accounts[j].class = Some(c);
    }
    if let Some(m) = s.main_id {
        s.basis.push(format!("main {m}"));
    }

    // H-1: the install's main against the caller's.
    if let Some(jm) = journal_main(&s.ops) {
        let caller = s.main.map(|m| s.accounts[m].input.folder.clone());
        if caller.as_deref() != Some(jm.as_os_str()) {
            push_blocker(
                &mut s.blockers,
                Blocker::MainChanged {
                    main: version
                        .account_by_folder(jm.as_os_str())
                        .map(|a| a.id.clone()),
                    folder: Some(jm.display_lossy()),
                },
            );
        }
    }
    Ok(s)
}

fn basis_line(f: &Facts, c: &Classification) -> String {
    let (id, stored) = match &c.node {
        Node::Directory { identity, .. } | Node::File { identity, .. } => (Some(*identity), None),
        Node::DirLink(l) | Node::FileLink(l) => (Some(l.identity), Some(l.stored_target.clone())),
        _ => (None, None),
    };
    format!(
        "acct {:?} {} {:?} {:?} {:?} {:?}",
        f.folder(),
        c.kind.label(),
        id,
        stored,
        c.contents,
        c.other
    )
}

/// What is needed to set an old link aside and bring it back exactly.
fn link_note(l: &LinkInfo) -> LinkNote {
    LinkNote {
        stored: EncodedPath::new(&l.stored_target),
        target: l.target_path.as_deref().map(EncodedPath::from),
        kind: Some(l.kind),
        print: l.print_name.as_ref().map(EncodedPath::new),
    }
}

// ---------------------------------------------------------------------------------------
// Building

/// Accounts with links Linkstone made or adopted, from committed units (EX-06, EX-07).
fn linked_before(ops: &[OpView]) -> BTreeSet<OsString> {
    let mut out = BTreeSet::new();
    for o in ops {
        for uv in o.units.values() {
            if uv.end != Some(End::Committed) {
                continue;
            }
            for a in &uv.spec.accounts {
                let p = EncodedPath::from(settings_rel(a.as_os_str()));
                let linked = uv.spec.steps.iter().any(|s| match s {
                    Step::Place { at, .. } | Step::Adopt { at, .. } => *at == p,
                    _ => false,
                });
                if linked {
                    out.insert(a.as_os_str().to_os_string());
                }
            }
            // A later unlink or bring back that put a real folder at P ends it.
            for a in &uv.spec.accounts {
                let p = EncodedPath::from(settings_rel(a.as_os_str()));
                let unlinked = uv.spec.steps.iter().any(|s| {
                    matches!(s, Step::Move { to, role: MoveRole::Install | MoveRole::Restore, .. } if *to == p)
                });
                if unlinked {
                    out.remove(a.as_os_str());
                }
            }
        }
    }
    out
}

struct Builder<'a> {
    platform: &'a Platform,
    version: &'a VersionInput,
    request: &'a Request,
    op: OpId,
    now: jiff::Timestamp,
    s: Survey,
    units: Vec<UnitSpec>,
    plans: BTreeMap<usize, AccountPlan>,
    questions: Vec<Question>,
    blockers: Vec<Blocker>,
    needed: u64,
    /// L-4: every folder or file is read and hashed once per build.
    described: HashMap<PathBuf, crate::content::Described>,
    /// Links found inside each item, by item, for taking them out (N-1).
    inside: HashMap<EncodedPath, Vec<crate::content::Inside>>,
    /// Hash content (a run under the lock); a plan only counts (L-4).
    hash: bool,
    /// The last copy fact per (account folder, file) the journal holds (Finding A).
    last_copy: BTreeMap<(OsString, String, String), Option<String>>,
    /// IMPROVEMENTS 1.3: per thing key, whether it is left out of this run because the main looks
    /// reset (decided once per build).
    reset_seen: HashMap<String, bool>,
    /// N3-1: per thing key, the accounts left out because the main holds far less than
    /// their own file on a first copy (decided once per build).
    far_less: HashMap<String, BTreeSet<usize>>,
}

/// One unit under construction.
#[derive(Default)]
struct UnitDraft {
    items: Vec<ManifestItem>,
    inner: Vec<InnerLink>,
    removed: Vec<RemovedLinkNote>,
    steps: Vec<Step>,
    pivot: Option<usize>,
}

fn rel(p: impl AsRef<Path>) -> EncodedPath {
    EncodedPath::from(p.as_ref())
}

fn slot_rel(rp: &RestorePointId, original: &Path) -> EncodedPath {
    rel(Path::new(LINKSTONE_DIR)
        .join(RESTORE_POINTS_DIR)
        .join(rp.as_str())
        .join(FILES_DIR)
        .join(original))
}

fn mv(
    from: EncodedPath,
    to: EncodedPath,
    id: IdSource,
    role: MoveRole,
    link: Option<LinkNote>,
) -> Step {
    Step::Move {
        from,
        to,
        id,
        role,
        link,
        rp: None,
        unlock: None,
        refuse_read_only: false,
    }
}

/// CP-08: the move setting aside an account file the plan saw unlocked, which the user
/// was therefore never asked about: refused at run time if it has been locked since.
fn refuse_if_locked(mut s: Step) -> Step {
    if let Step::Move {
        refuse_read_only, ..
    } = &mut s
    {
        *refuse_read_only = true;
    }
    s
}

impl<'a> Builder<'a> {
    fn fs(&self) -> &'a dyn linkstone_core::platform::Fs {
        self.platform.fs.as_ref()
    }

    fn account_plan(&self, j: usize) -> AccountPlan {
        let f = &self.s.accounts[j];
        AccountPlan {
            account: f.input.id.clone(),
            label: f.input.label.clone(),
            is_main: Some(j) == self.s.main,
            found: f.kind(),
            change: if Some(j) == self.s.main {
                Change::Main
            } else {
                Change::Nothing
            },
            actions: Vec::new(),
            loses: Vec::new(),
            comes_back: Vec::new(),
            notes: Vec::new(),
            loses_settings: Vec::new(),
            settings: Vec::new(),
        }
    }

    fn plan_mut(&mut self, j: usize) -> &mut AccountPlan {
        if !self.plans.contains_key(&j) {
            let p = self.account_plan(j);
            self.plans.insert(j, p);
        }
        self.plans.get_mut(&j).expect("inserted")
    }

    fn label(&self, j: usize) -> String {
        self.s.accounts[j].input.label.clone()
    }

    fn main_label(&self) -> String {
        self.s.main.map(|m| self.label(m)).unwrap_or_default()
    }

    /// Read and hash a folder or file once, keeping links inside it as links.
    fn describe(
        &mut self,
        path: &Path,
        original: EncodedPath,
        label: String,
    ) -> Result<(ManifestItem, Vec<InnerLink>), linkstone_core::CoreError> {
        let d = match self.described.get(path) {
            Some(d) => d.clone(),
            None => {
                let d = crate::content::describe(
                    self.platform.fs.as_ref(),
                    self.platform.links.as_ref(),
                    path,
                    original.clone(),
                    label.clone(),
                    self.hash,
                )?;
                self.s.basis.extend(
                    d.fingerprint
                        .iter()
                        .map(|l| format!("{} {l}", path.display())),
                );
                self.described.insert(path.to_path_buf(), d.clone());
                d
            }
        };
        let mut item = d.item.clone();
        item.label = label;
        item.original = original.clone();
        let inner = d.inside.iter().map(|l| l.inner(&original)).collect();
        self.inside.insert(original, d.inside);
        Ok((item, inner))
    }

    /// N-1: each link inside an item going into a restore point is recorded and taken out
    /// first, so the restore point holds none. `false` when one cannot be (a file symbolic
    /// link): the item is then left alone.
    fn take_out(&mut self, d: &mut UnitDraft, inner: &[InnerLink]) -> bool {
        let Some(first) = inner.first() else {
            return true;
        };
        let item = first.item.clone();
        let inside = self.inside.get(&item).cloned().unwrap_or_default();
        if inside.iter().any(|l| !l.dir_link) {
            return false;
        }
        for l in &inside {
            let at = item.as_path().join(l.rel.as_path());
            let name = at.file_name().map(|n| n.to_os_string()).unwrap_or_default();
            let temp = at.with_file_name(temp_names::for_folder(&name, self.op));
            d.steps.push(Step::TakeOutLink {
                at: rel(&at),
                temp: rel(&temp),
                note: link_note(&l.info),
            });
        }
        d.inner.extend(inner.iter().cloned());
        true
    }

    fn new_manifest(
        &self,
        label: String,
        items: Vec<ManifestItem>,
        removed: Vec<RemovedLinkNote>,
    ) -> Manifest {
        Manifest {
            v: MANIFEST_VERSION,
            id: RestorePointId::generate(self.now),
            op: self.op,
            created: self.now.to_string(),
            label,
            version_name: self.version.name.clone(),
            version_folder: EncodedPath::new(
                self.version
                    .folder
                    .file_name()
                    .unwrap_or_else(|| OsStr::new("")),
            ),
            product: self.version.product.clone(),
            items,
            removed_links: removed,
        }
    }

    /// Turn a draft into a unit: a restore point first when anything is kept (or a temp
    /// item could be left by a power cut), with every slot placeholder rewritten to the
    /// restore point's own path.
    fn finish(
        &self,
        draft: UnitDraft,
        rp_label: String,
        account: Option<&OsStr>,
        accounts: Vec<&OsStr>,
        before: Option<Kind>,
        family: Family,
    ) -> Option<UnitSpec> {
        if draft.steps.is_empty() {
            return None;
        }
        let mut steps = Vec::new();
        let mut offset = 0;
        let needs_rp = !draft.items.is_empty()
            || !draft.removed.is_empty()
            || draft
                .steps
                .iter()
                .any(|s| matches!(s, Step::CopyTree { .. } | Step::WriteTemp { .. }));
        let mut rp_id = None;
        if needs_rp {
            let slots: Vec<EncodedPath> = draft.items.iter().map(|i| i.original.clone()).collect();
            let manifest = self.new_manifest(rp_label, draft.items, draft.removed);
            rp_id = Some(manifest.id.clone());
            steps.push(Step::MakeRestorePoint {
                manifest,
                slots,
                links: draft.inner,
            });
            offset = 1;
        }
        for mut st in draft.steps {
            rewrite(&mut st, rp_id.as_ref(), offset);
            steps.push(st);
        }
        let pivot = draft.pivot.map(|p| p + offset).unwrap_or(steps.len() - 1);
        let account = account.map(EncodedPath::new);
        let records = name_steps(family, &steps, account.as_ref());
        Some(UnitSpec {
            account,
            accounts: accounts.into_iter().map(EncodedPath::new).collect(),
            steps,
            pivot,
            before: before.map(|k| k.label().to_string()),
            records,
        })
    }
}

/// Placeholder slot paths start with this; `finish` rewrites them to the restore
/// point's `files` folder once its ID is known.
const SLOT: &str = "<slot>";

fn slot_placeholder(original: &Path) -> EncodedPath {
    rel(Path::new(SLOT).join(original))
}

fn rewrite(step: &mut Step, rp: Option<&RestorePointId>, offset: usize) {
    if let Some(rp) = rp {
        let fix = |p: &mut EncodedPath| {
            if let Ok(rest) = p.as_path().strip_prefix(SLOT) {
                *p = slot_rel(rp, rest);
            }
        };
        match step {
            Step::Move {
                from, to, rp: r, ..
            } => {
                fix(from);
                fix(to);
                *r = Some(rp.clone());
            }
            Step::CopyTree { rp: r, .. } => *r = rp.clone(),
            Step::WriteTemp { rp: r, .. } => *r = Some(rp.clone()),
            _ => {}
        }
    }
    match step {
        Step::Move {
            id: IdSource::Step(k),
            ..
        }
        | Step::VerifyMoved {
            id: IdSource::Step(k),
            ..
        }
        | Step::Place {
            link: Some(IdSource::Step(k)),
            ..
        }
        | Step::VerifyLink {
            from_step: Some(k), ..
        } => *k += offset,
        _ => {}
    }
}

pub(crate) fn build(
    platform: &Platform,
    version: &VersionInput,
    request: &Request,
    game: Option<&dyn GameCheck>,
    op: OpId,
    lock_held_by_us: bool,
    hash: bool,
) -> Result<Built, EngineError> {
    let s = survey(platform, version, game, lock_held_by_us)?;
    let blockers = s.blockers.clone();
    let mut b = Builder {
        platform,
        version,
        request,
        op,
        now: platform.clock.now(),
        s,
        units: Vec::new(),
        plans: BTreeMap::new(),
        questions: Vec::new(),
        blockers,
        needed: 0,
        described: HashMap::new(),
        inside: HashMap::new(),
        hash,
        last_copy: BTreeMap::new(),
        reset_seen: HashMap::new(),
        far_less: HashMap::new(),
    };
    if let Some(c) = &b.s.contents {
        for f in crate::records::copy_history(c) {
            b.last_copy
                .insert((f.account.into_os_string(), f.thing, f.file), f.source_sha);
        }
    }
    for a in &request.accounts {
        if version.account(a).is_none() {
            // R6-2: no id in the text: an account's id is its folder name.
            return Err(EngineError::BadRequest(
                "an account in the request is not one of this version's".into(),
            ));
        }
    }
    let mut new_main = None;
    if b.s.fence.is_some() && !b.s.accounts.is_empty() {
        for j in 0..b.s.accounts.len() {
            if b.s.accounts[j].case_sensitive {
                b.not_included(j, ErrorCode::Unknown, Some(Note::CaseSensitiveFolder));
            }
            if b.s.accounts[j].alias {
                b.not_included(j, ErrorCode::Unknown, Some(Note::SameFolderAsAnother));
            }
        }
        match &request.kind {
            RequestKind::Link => b.link_like(LinkMode::Link)?,
            RequestKind::TakeOver => b.link_like(LinkMode::TakeOver)?,
            RequestKind::Fix => b.link_like(LinkMode::Fix)?,
            RequestKind::Update => b.update()?,
            RequestKind::UnlinkAll => b.unlink_all()?,
            RequestKind::ChangeMain { new_main: nm } => {
                b.change_main(nm)?;
                new_main = Some(nm.clone());
            }
            RequestKind::BringBack { from } => b.bring_back(*from)?,
        }
    }
    let units = std::mem::take(&mut b.units);

    // FS-13 / UN-03.
    let free = platform.volumes.free_space(&version.folder).ok();
    let needed = if b.needed > 0 {
        b.needed + (1 << 20)
    } else {
        0
    };
    if let Some(free) = free
        && needed > free
    {
        push_blocker(&mut b.blockers, Blocker::NotEnoughSpace { needed, free });
    }

    let mut basis = b.s.basis.clone();
    basis.push(format!(
        "request {}",
        serde_json::to_string(request).unwrap_or_default()
    ));
    for u in &units {
        basis.push(unit_basis(u));
    }
    let basis = restore::sha256_hex(basis.join("\n").as_bytes());

    let accounts: Vec<AccountPlan> = (0..b.s.accounts.len())
        .map(|j| {
            b.plans
                .get(&j)
                .cloned()
                .unwrap_or_else(|| b.account_plan(j))
        })
        .collect();
    let old_main =
        b.s.main
            .map(|m| EncodedPath::new(&b.s.accounts[m].input.folder));
    let main_after = new_main
        .as_ref()
        .and_then(|id| version.account(id))
        .map(|a| EncodedPath::new(&a.folder))
        .or_else(|| old_main.clone());
    let header = OpHeader {
        kind: op_kind(&request.kind),
        version_name: version.name.clone(),
        main: main_after.as_ref().map(EncodedPath::display_lossy),
        main_path: main_after,
        previous_main: if new_main.is_some() { old_main } else { None },
        from: match request.kind {
            RequestKind::BringBack { from } => Some(from),
            _ => None,
        },
        labels: version
            .accounts
            .iter()
            .map(|a| (EncodedPath::new(&a.folder), a.label.clone()))
            .collect(),
        settings: match request.kind {
            RequestKind::Link | RequestKind::Fix | RequestKind::Update => {
                Some(request.settings.chosen())
            }
            _ => None,
        },
    };
    Ok(Built {
        plan: Plan {
            request: request.clone(),
            version: version.id.clone(),
            accounts,
            questions: b.questions,
            blockers: b.blockers,
            needed_bytes: needed,
            free_bytes: free,
            basis,
        },
        units,
        header,
        new_main,
    })
}

/// What in a unit depends on the disk, without the parts that change every build (the
/// operation ID in temp names, the random restore point IDs, times).
fn unit_basis(u: &UnitSpec) -> String {
    let mut parts = Vec::new();
    for s in &u.steps {
        match s {
            Step::MakeRestorePoint {
                manifest, links, ..
            } => {
                for i in &manifest.items {
                    parts.push(format!(
                        "item {:?} {}",
                        i.original,
                        i.entries
                            .iter()
                            .map(|e| format!("{:?}:{}", e.path, e.bytes))
                            .collect::<Vec<_>>()
                            .join(",")
                    ));
                }
                for l in &manifest.removed_links {
                    parts.push(format!("link {:?} {:?}", l.at, l.stored_target));
                }
                for l in links {
                    parts.push(format!("inner {:?} {:?}", l.path, l.stored_target));
                }
            }
            Step::Move { id, role, .. } => parts.push(format!("move {role:?} {id:?}")),
            Step::WriteTemp { source, sha, .. } => parts.push(format!("copy {source:?} {sha}")),
            Step::Adopt { id, .. } => parts.push(format!("adopt {id}")),
            Step::MakeLink { pin, .. } => parts.push(format!("link pin {pin:?}")),
            other => parts.push(other.name().to_string()),
        }
    }
    format!("unit {:?} {}", u.accounts, parts.join(";"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LinkMode {
    Link,
    TakeOver,
    Fix,
}

impl Builder<'_> {
    /// The accounts the request names, or every account but the main.
    fn chosen(&self) -> Vec<usize> {
        let all: Vec<usize> = (0..self.s.accounts.len())
            .filter(|&j| Some(j) != self.s.main)
            .filter(|&j| !self.s.accounts[j].case_sensitive)
            .collect();
        if self.request.accounts.is_empty() {
            all
        } else {
            all.into_iter()
                .filter(|&j| self.request.accounts.contains(&self.s.accounts[j].input.id))
                .collect()
        }
    }

    /// The main must be a real folder in a real account folder (EX-08, EX-09).
    fn require_main(&mut self) -> Option<usize> {
        let Some(m) = self.s.main else {
            push_blocker(&mut self.blockers, Blocker::MainNotChosen);
            return None;
        };
        let f = &self.s.accounts[m];
        if f.dir_problem.is_some() {
            push_blocker(&mut self.blockers, Blocker::MovedByAnotherTool);
            return None;
        }
        match f.class.as_ref().map(|c| (c.kind, c.other)) {
            Some((Kind::RealWithContent | Kind::RealEmpty, _)) => Some(m),
            Some((Kind::Absent | Kind::Broken, _)) => {
                push_blocker(&mut self.blockers, Blocker::MainMissing);
                None
            }
            Some((Kind::SharedWithAccount, other)) => {
                let shared_with = other.map(|o| self.s.accounts[o].input.id.clone());
                push_blocker(&mut self.blockers, Blocker::MainIsLink { shared_with });
                None
            }
            _ => {
                push_blocker(
                    &mut self.blockers,
                    Blocker::MainIsLink { shared_with: None },
                );
                None
            }
        }
    }

    fn not_included(&mut self, j: usize, reason: ErrorCode, note: Option<Note>) {
        let p = self.plan_mut(j);
        p.change = Change::NotIncluded { reason };
        if let Some(n) = note
            && !p.notes.contains(&n)
        {
            p.notes.push(n);
        }
    }

    /// Notes common to every review: other tools' backups (EX-02).
    fn common_notes(&mut self, j: usize) {
        let dir = self.s.accounts[j].dir.clone();
        let count = older_backups(self.fs(), &dir).len() as u32;
        if count > 0 {
            self.plan_mut(j).notes.push(Note::OlderBackups { count });
        }
    }

    /// M-4: linked before by another tool and reset by a game update, judged without the
    /// journal. The rule: the main is established (checked by the caller), the request
    /// names this account explicitly, and its settings folder is absent, empty, or holds
    /// only the game's own `Blizzard_*` files; or, whatever the request says, the old
    /// script's `SavedVariables_backup_*` folder sits beside an absent or empty one.
    fn reset_by_game_update(&self, j: usize, c: &Classification) -> bool {
        let f = &self.s.accounts[j];
        let old_script = older_backups(self.fs(), &f.dir).iter().any(|n| {
            n.to_string_lossy()
                .to_ascii_lowercase()
                .starts_with("savedvariables_backup_")
        });
        let named = self.request.accounts.contains(&f.input.id);
        match c.kind {
            Kind::Absent | Kind::RealEmpty => named || old_script,
            Kind::RealWithContent => named && only_game_files(self.fs(), &f.p),
            _ => false,
        }
    }

    fn link_like(&mut self, mode: LinkMode) -> Result<(), EngineError> {
        let Some(m) = self.require_main() else {
            return Ok(());
        };
        let before = linked_before(&self.s.ops);
        // N-2: with no history naming a main, links that already lead to another account
        // mean that account's settings are what everyone uses now; replacing them needs an
        // explicit answer.
        if journal_main(&self.s.ops).is_none() && !self.request.answers.replace_shared {
            let mut used: BTreeMap<usize, u32> = BTreeMap::new();
            for f in &self.s.accounts {
                if let Some(c) = &f.class
                    && c.kind == Kind::SharedWithAccount
                    && !c.chain_to_main
                    && let Some(o) = c.other
                    && o != m
                {
                    *used.entry(o).or_insert(0) += 1;
                }
            }
            for (o, count) in used {
                self.questions.push(Question::OthersUseAnotherMain {
                    account: self.s.accounts[o].input.id.clone(),
                    count,
                });
            }
        }
        let main_p = self.s.accounts[m].p.clone();
        let main_rel = rel(settings_rel(self.s.accounts[m].folder()));
        let _ = main_rel;
        let main_items = listing(self.fs(), &main_p);
        let share = if mode == LinkMode::Fix {
            None
        } else {
            Some(self.request.share)
        };
        let link_folder = mode == LinkMode::Fix || self.request.share.addon_settings;
        let mut first = Vec::new();
        let mut second = Vec::new();
        for j in self.chosen() {
            self.common_notes(j);
            if let Some(code) = self.s.accounts[j].dir_problem {
                self.not_included(j, code, Some(Note::AccountFolderIsLink));
                continue;
            }
            let Some(c) = self.s.accounts[j].class.clone() else {
                continue;
            };
            let folder = self.s.accounts[j].input.folder.clone();
            let id = self.s.accounts[j].input.id.clone();
            let journal_says = before.contains(&folder);
            let reset = mode == LinkMode::Fix && !journal_says && self.reset_by_game_update(j, &c);
            let was_linked = journal_says || reset;
            // Which kinds this request acts on.
            let act = match (mode, c.kind) {
                (_, Kind::OtherReparse) => {
                    self.not_included(j, ErrorCode::ManagedByAnotherProgram, None);
                    continue;
                }
                (_, Kind::Unreadable) => {
                    self.not_included(j, ErrorCode::FileInUse, None);
                    continue;
                }
                (_, Kind::File) if matches!(c.node, Node::FileLink(_)) => {
                    self.not_included(j, ErrorCode::SetUpByAnotherTool, Some(Note::StrayFile));
                    continue;
                }
                (
                    LinkMode::TakeOver,
                    Kind::SharedWithAccount | Kind::SharedOutside | Kind::Broken,
                ) => true,
                (LinkMode::TakeOver, _) => false,
                (_, Kind::SharedOutside) => {
                    if self.request.answers.take_over.contains(&id) {
                        true
                    } else {
                        self.questions.push(Question::TakeOver {
                            account: id.clone(),
                        });
                        self.plan_mut(j).notes.push(Note::SharedOutside);
                        false
                    }
                }
                (LinkMode::Fix, Kind::Broken | Kind::SharedWithAccount) => true,
                (
                    LinkMode::Fix,
                    Kind::Absent | Kind::RealEmpty | Kind::RealWithContent | Kind::File,
                ) => was_linked,
                (LinkMode::Fix, _) => false,
                (LinkMode::Link, _) => true,
            };
            self.kind_notes(j, &c, main_items.as_ref(), journal_says);
            if reset && act {
                self.plan_mut(j).notes.push(Note::ResetByGameUpdate);
            }
            if !act {
                if c.kind == Kind::SharedWithMain {
                    self.plan_mut(j).change = Change::AlreadyLinked;
                    self.plan_mut(j).notes.push(Note::AlreadyLinked);
                }
                continue;
            }
            let fix_label = mode == LinkMode::Fix && journal_says;
            if let Some(unit) = self.link_unit(j, m, &c, share, link_folder, fix_label, &before)? {
                if matches!(
                    c.kind,
                    Kind::SharedWithMain
                        | Kind::SharedWithAccount
                        | Kind::SharedOutside
                        | Kind::Broken
                ) {
                    first.push(unit);
                } else {
                    second.push(unit);
                }
            }
        }
        // Re-point links first: an account linked to another included account must not
        // be left pointing at a folder that has just moved (EX-04).
        self.units.extend(first);
        self.units.extend(second);
        Ok(())
    }

    fn kind_notes(
        &mut self,
        j: usize,
        c: &Classification,
        main_items: Option<&BTreeSet<(PathBuf, u64)>>,
        was_linked: bool,
    ) {
        let mut notes = Vec::new();
        match c.kind {
            Kind::SharedWithAccount => notes.push(Note::SharedWithAccount {
                account: c.other.map(|o| self.s.accounts[o].input.id.clone()),
                chain: c.chain_to_main,
            }),
            Kind::Broken => notes.push(Note::Broken { code: c.code }),
            Kind::File => notes.push(Note::StrayFile),
            Kind::RealEmpty if was_linked => notes.push(Note::EmptyFolder),
            Kind::RealWithContent if was_linked => notes.push(Note::SavedWhileSharingOff),
            Kind::RealWithContent => {
                // EX-17 by names and sizes only: the main's content is never read for a
                // note (first review L-4).
                let p = self.s.accounts[j].p.clone();
                let same = main_items.is_some_and(|mi| listing(self.fs(), &p).as_ref() == Some(mi));
                if same {
                    notes.push(Note::CopyOfMain);
                }
            }
            _ => {}
        }
        // Departure 7: a real folder other accounts use now.
        if matches!(c.kind, Kind::RealWithContent | Kind::RealEmpty) {
            let count = self
                .s
                .accounts
                .iter()
                .filter(|f| {
                    f.class
                        .as_ref()
                        .is_some_and(|o| o.kind == Kind::SharedWithAccount && o.other == Some(j))
                })
                .count() as u32;
            if count > 0 {
                notes.push(Note::UsedByOthers { count });
            }
        }
        self.plan_mut(j).notes.extend(notes);
    }

    /// The link part and the copies for one account (FAILURE-MODES section 4 "Share one
    /// account", "Copy one file").
    #[allow(clippy::too_many_arguments)]
    fn link_unit(
        &mut self,
        j: usize,
        m: usize,
        c: &Classification,
        share: Option<linkstone_core::model::ShareSet>,
        link_folder: bool,
        fix_label: bool,
        before: &BTreeSet<OsString>,
    ) -> Result<Option<UnitSpec>, EngineError> {
        let folder = self.s.accounts[j].input.folder.clone();
        let label = self.label(j);
        let main_label = self.main_label();
        let mut d = UnitDraft::default();
        let mut actions = Vec::new();
        let mut loses = Vec::new();

        if let Some(share) = share {
            self.copies(j, m, &share, &mut d, &mut actions, &mut loses)?;
        }

        let p_rel = settings_rel(&folder);
        let t_rel =
            account_rel(&folder).join(temp_names::for_folder(OsStr::new(SETTINGS), self.op));
        let park_rel = account_rel(&folder).join(temp_names::for_folder(
            OsStr::new("SavedVariables-old"),
            self.op,
        ));
        let m_rel = settings_rel(&self.s.accounts[m].input.folder);
        let target = Target::Rel(rel(&m_rel));
        let pin = self.s.main_id;
        let mut change = if d.steps.is_empty() {
            Change::Nothing
        } else {
            Change::Copy
        };
        if link_folder {
            match c.kind {
                Kind::SharedWithMain => {
                    change = Change::AlreadyLinked;
                    if !before.contains(&folder)
                        && let Some(l) = c.link()
                    {
                        // EX-01: adopt, never rewrite a healthy link.
                        d.steps.push(Step::Adopt {
                            at: rel(&p_rel),
                            stored: EncodedPath::new(&l.stored_target),
                            id: l.identity,
                        });
                        actions.push(Action::Adopt);
                    }
                    self.plan_mut(j).notes.push(Note::AlreadyLinked);
                }
                Kind::Absent => {
                    change = Change::Link;
                    push_link_steps(&mut d, &t_rel, &p_rel, &target, pin, &mut actions);
                }
                Kind::RealWithContent | Kind::RealEmpty | Kind::File => {
                    change = Change::Link;
                    let item_label = match c.kind {
                        Kind::RealWithContent if fix_label => format!(
                            "Addon settings {label} saved while sharing was off, {}",
                            self.now.strftime("%Y-%m-%d")
                        ),
                        Kind::RealEmpty => format!("{label}'s empty addon settings folder"),
                        Kind::RealWithContent
                            if only_game_files(self.fs(), &self.s.accounts[j].p) =>
                        {
                            format!(
                                "{label}'s interface files the game saved, kept in case they \
                                 hold your own layout"
                            )
                        }
                        Kind::File => {
                            format!("A stray file where {label}'s addon settings belong")
                        }
                        _ => format!("{label}'s addon settings"),
                    };
                    let p = self.s.accounts[j].p.clone();
                    let (item, inner) = match self.describe(&p, rel(&p_rel), item_label) {
                        Ok(x) => x,
                        Err(linkstone_core::CoreError::Unexpected { .. }) => {
                            self.not_included(
                                j,
                                ErrorCode::ManagedByAnotherProgram,
                                Some(Note::LinksInside),
                            );
                            return Ok(None);
                        }
                        Err(e) => return Err(e.into()),
                    };
                    let id = match &c.node {
                        Node::Directory { identity, .. } | Node::File { identity, .. } => *identity,
                        _ => return Ok(None),
                    };
                    if !inner.is_empty() {
                        self.plan_mut(j).notes.push(Note::LinksInsideKept {
                            count: inner.len() as u32,
                        });
                    }
                    if !self.take_out(&mut d, &inner) {
                        self.not_included(
                            j,
                            ErrorCode::ManagedByAnotherProgram,
                            Some(Note::LinksInside),
                        );
                        return Ok(None);
                    }
                    d.items.push(item);
                    if c.kind == Kind::RealWithContent {
                        loses.push(Loss::AddonSettings);
                    }
                    d.steps.push(mv(
                        rel(&p_rel),
                        slot_placeholder(&p_rel),
                        IdSource::Known(id),
                        MoveRole::Aside,
                        None,
                    ));
                    actions.push(Action::MoveIntoBackup);
                    push_link_steps(&mut d, &t_rel, &p_rel, &target, pin, &mut actions);
                }
                Kind::SharedWithAccount | Kind::SharedOutside | Kind::Broken => {
                    change = Change::Relink;
                    let Some(l) = c.link() else {
                        return Ok(None);
                    };
                    let note = link_note(l);
                    d.removed.push(RemovedLinkNote {
                        at: rel(&p_rel),
                        stored_target: note.stored.clone(),
                        label: format!("{label}'s addon settings"),
                    });
                    d.steps.push(mv(
                        rel(&p_rel),
                        rel(&park_rel),
                        IdSource::Known(l.identity),
                        MoveRole::Park,
                        Some(note.clone()),
                    ));
                    actions.push(Action::SetAsideOldLink);
                    push_link_steps(&mut d, &t_rel, &p_rel, &target, pin, &mut actions);
                    d.steps.push(Step::DropParked {
                        park: rel(&park_rel),
                        stored: note.stored,
                    });
                    actions.push(Action::RemoveOldLink);
                }
                _ => return Ok(None),
            }
        }
        let rp_label = format!("Before linking {label} to {main_label}");
        let unit = self.finish(
            d,
            rp_label,
            Some(&folder),
            vec![&folder],
            Some(c.kind),
            Family::Link,
        );
        let p = self.plan_mut(j);
        p.change = change;
        if let Some(u) = &unit
            && !record_only(u)
        {
            if p.change == Change::Nothing {
                p.change = Change::Copy;
            }
            if matches!(u.steps.first(), Some(Step::MakeRestorePoint { .. })) {
                actions.insert(0, Action::SaveBackup);
            }
        }
        p.actions = actions;
        p.loses = loses;
        Ok(unit)
    }

    /// CP-01 to CP-14 for one account: which files to copy, each as write temp, move the
    /// old one into the restore point, move the temp into place.
    fn copies(
        &mut self,
        j: usize,
        m: usize,
        share: &linkstone_core::model::ShareSet,
        d: &mut UnitDraft,
        actions: &mut Vec<Action>,
        loses: &mut Vec<Loss>,
    ) -> Result<(), EngineError> {
        let fs = self.fs();
        let links = self.platform.links.as_ref();
        let folder = self.s.accounts[j].input.folder.clone();
        let main_folder = self.s.accounts[m].input.folder.clone();
        let label = self.label(j);
        let id = self.s.accounts[j].input.id.clone();
        let mut notes = Vec::new();
        let mut keybind_like = false;
        for file in CopyFile::ALL {
            if !file.wanted(share) {
                continue;
            }
            let name = file.file_name();
            let src_rel = account_rel(&main_folder).join(name);
            let src = self.version.folder.join(&src_rel);
            // IMPROVEMENTS 1.3: a main whose file looks reset is not copied without an answer.
            if let Some(reason) = self.held_back(j, file, &src) {
                notes.push(Note::CopyHeldBack { file, reason });
                continue;
            }
            let src_info = match fs.file_info(&src) {
                Ok(i) if !i.is_dir && !i.is_link => i,
                Ok(_) => {
                    notes.push(Note::MainFileMissing { file });
                    self.confirm_same(d, &folder, file, None);
                    continue;
                }
                Err(e) if e.is_not_found() => {
                    notes.push(Note::MainFileMissing { file });
                    self.confirm_same(d, &folder, file, None);
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            if src_info.len == 0 {
                notes.push(Note::MainFileEmpty { file });
                self.confirm_same(d, &folder, file, None);
                continue;
            }
            let sha = fs.hash_file(&src)?.sha256;
            let tgt_rel = account_rel(&folder).join(name);
            let tgt = self.version.folder.join(&tgt_rel);
            let mut existing_attrs = None;
            let (existing, target_sha) = match links.inspect(&tgt)? {
                Node::Absent => (None, None),
                Node::File {
                    identity,
                    attributes,
                    ..
                } => {
                    // CP-10: a hard link to the main's file already matches.
                    if identity == src_info.identity {
                        self.confirm_same(d, &folder, file, Some(sha.clone()));
                        continue;
                    }
                    let item = crate::content::describe(
                        fs,
                        links,
                        &tgt,
                        rel(&tgt_rel),
                        format!("{label}'s {}", file.label()),
                        true,
                    )?
                    .item;
                    let tsha = item
                        .entries
                        .first()
                        .map(|e| e.sha256.clone())
                        .unwrap_or_default();
                    if tsha == sha {
                        self.confirm_same(d, &folder, file, Some(sha.clone()));
                        continue;
                    }
                    if attributes.read_only
                        && !self
                            .request
                            .answers
                            .replace_read_only
                            .contains(&(id.clone(), file))
                    {
                        self.questions.push(Question::ReplaceReadOnly {
                            account: id.clone(),
                            file,
                        });
                        notes.push(Note::ReadOnlySkipped { file });
                        continue;
                    }
                    let tinfo = fs.file_info(&tgt)?;
                    if let (Some(a), Some(b)) = (tinfo.modified, src_info.modified)
                        && a > b
                    {
                        let (main_count, own_count) = match file {
                            CopyFile::Keybinds | CopyFile::Macros => (
                                hashed_count(fs, file, &src, &sha),
                                hashed_count(fs, file, &tgt, &tsha),
                            ),
                            _ => (None, None),
                        };
                        // An account file that is empty in fact loses nothing (it is
                        // still replaced and kept in the restore point).
                        if own_count != Some(0) {
                            notes.push(Note::NewerThanMain {
                                file,
                                main_count,
                                own_count,
                            });
                        }
                    }
                    self.s
                        .basis
                        .push(format!("target {tgt_rel:?} {identity} {tsha}"));
                    d.items.push(item);
                    existing_attrs = Some(attributes);
                    (Some(identity), Some(tsha))
                }
                _ => {
                    notes.push(Note::TargetNotAFile { file });
                    continue;
                }
            };
            self.s.basis.push(format!("source {src_rel:?} {sha}"));
            let temp_rel =
                account_rel(&folder).join(temp_names::for_file(OsStr::new(name), self.op));
            d.steps.push(Step::Mark {
                data: serde_json::json!({
                    "thing": thing(file),
                    "file": name,
                    "sourceSha256": sha,
                    "targetSha256": target_sha,
                }),
            });
            let w = d.steps.len();
            d.steps.push(Step::WriteTemp {
                temp: rel(&temp_rel),
                source: rel(&src_rel),
                sha,
                rp: None,
                merge: None,
            });
            if let Some(tid) = existing {
                let mut aside = mv(
                    rel(&tgt_rel),
                    slot_placeholder(&tgt_rel),
                    IdSource::Known(tid),
                    MoveRole::Aside,
                    None,
                );
                // CP-08: asked about and answered "Replace it" (above). Otherwise the file
                // was not read-only when planned, and must not be when it is moved.
                match (&mut aside, existing_attrs) {
                    (Step::Move { unlock, .. }, Some(a)) if a.read_only => *unlock = Some(a),
                    _ => aside = refuse_if_locked(aside),
                }
                d.steps.push(aside);
                if !loses.contains(&file.loss()) {
                    loses.push(file.loss());
                }
            }
            d.steps.push(mv(
                rel(&temp_rel),
                rel(&tgt_rel),
                IdSource::Step(w),
                MoveRole::Install,
                None,
            ));
            self.needed += src_info.len;
            actions.push(Action::CopyFile { file });
            if matches!(file, CopyFile::Keybinds | CopyFile::Macros) {
                keybind_like = true;
            }
        }
        if keybind_like {
            let count = characters_with_own(fs, &self.s.accounts[j].dir);
            if count > 0 {
                notes.push(Note::CharactersKeepOwn { count });
            }
        }
        self.settings_copy(j, m, d, actions, &mut notes)?;
        self.plan_mut(j).notes.extend(notes);
        Ok(())
    }

    fn update(&mut self) -> Result<(), EngineError> {
        let Some(m) = self.require_main() else {
            return Ok(());
        };
        let share = self.request.share;
        for j in self.chosen() {
            if let Some(code) = self.s.accounts[j].dir_problem {
                self.not_included(j, code, Some(Note::AccountFolderIsLink));
                continue;
            }
            let Some(c) = self.s.accounts[j].class.clone() else {
                continue;
            };
            let linked = c.kind == Kind::SharedWithMain
                || (c.kind == Kind::SharedWithAccount && c.chain_to_main);
            if !linked {
                self.plan_mut(j).notes.push(Note::NotLinked);
                continue;
            }
            let mut d = UnitDraft::default();
            let mut actions = Vec::new();
            let mut loses = Vec::new();
            self.copies(j, m, &share, &mut d, &mut actions, &mut loses)?;
            let folder = self.s.accounts[j].input.folder.clone();
            let label = format!(
                "{}'s files before an update from {}",
                self.label(j),
                self.main_label()
            );
            if let Some(u) = self.finish(
                d,
                label,
                Some(&folder),
                vec![&folder],
                Some(c.kind),
                Family::Link,
            ) {
                let only_records = record_only(&u);
                self.units.push(u);
                let p = self.plan_mut(j);
                if only_records {
                    p.change = Change::AlreadyLinked;
                } else {
                    actions.insert(0, Action::SaveBackup);
                    p.change = Change::Copy;
                    p.actions = actions;
                    p.loses = loses;
                }
            } else {
                self.plan_mut(j).change = Change::AlreadyLinked;
            }
        }
        Ok(())
    }

    /// UN-04 for every account: a real copy of what it uses now.
    fn unlink_all(&mut self) -> Result<(), EngineError> {
        let Some(m) = self.require_main() else {
            return Ok(());
        };
        let fs = self.fs();
        let m_rel = settings_rel(&self.s.accounts[m].input.folder);
        let mut extra = 0u64;
        for j in self.chosen() {
            self.common_notes(j);
            if let Some(code) = self.s.accounts[j].dir_problem {
                self.not_included(j, code, Some(Note::AccountFolderIsLink));
                continue;
            }
            let Some(c) = self.s.accounts[j].class.clone() else {
                continue;
            };
            let folder = self.s.accounts[j].input.folder.clone();
            let source = match c.kind {
                Kind::SharedWithMain => Target::Rel(rel(&m_rel)),
                Kind::SharedWithAccount | Kind::SharedOutside => {
                    match self.platform.identity.final_path(&self.s.accounts[j].p) {
                        Ok(p) => Target::Abs(EncodedPath::from(p)),
                        Err(_) => continue,
                    }
                }
                Kind::Broken => {
                    self.plan_mut(j).notes.push(Note::Broken { code: c.code });
                    continue;
                }
                Kind::OtherReparse => {
                    self.not_included(j, ErrorCode::ManagedByAnotherProgram, None);
                    continue;
                }
                Kind::Unreadable => {
                    self.not_included(j, ErrorCode::FileInUse, None);
                    continue;
                }
                _ => continue,
            };
            let Some(l) = c.link() else {
                continue;
            };
            let src_path = match &source {
                Target::Rel(r) => self.version.folder.join(r.as_path()),
                Target::Abs(a) => a.to_path_buf(),
            };
            // Without Finder's litter: a .DS_Store written into the main after planning
            // neither makes the plan stale nor is copied (`Step::CopyTree`).
            let entries = walk::walk(fs, &src_path)?;
            let totals = walk::content_totals(fs, &entries);
            self.s
                .basis
                .push(format!("unlink source {src_path:?} {totals:?}"));
            extra += totals.bytes;
            let p_rel = settings_rel(&folder);
            let t_rel =
                account_rel(&folder).join(temp_names::for_folder(OsStr::new(SETTINGS), self.op));
            let park_rel = account_rel(&folder).join(temp_names::for_folder(
                OsStr::new("SavedVariables-old"),
                self.op,
            ));
            let label = self.label(j);
            let note = link_note(l);
            let mut d = UnitDraft::default();
            d.removed.push(RemovedLinkNote {
                at: rel(&p_rel),
                stored_target: note.stored.clone(),
                label: format!("{label}'s addon settings"),
            });
            let copy_index = d.steps.len();
            d.steps.push(Step::CopyTree {
                source,
                temp: rel(&t_rel),
                rp: RestorePointId::new(self.now, 0),
            });
            d.steps.push(mv(
                rel(&p_rel),
                rel(&park_rel),
                IdSource::Known(l.identity),
                MoveRole::Park,
                Some(note.clone()),
            ));
            d.pivot = Some(d.steps.len());
            d.steps.push(mv(
                rel(&t_rel),
                rel(&p_rel),
                IdSource::Step(copy_index),
                MoveRole::Install,
                None,
            ));
            d.steps.push(Step::VerifyMoved {
                at: rel(&p_rel),
                id: IdSource::Step(copy_index),
            });
            d.steps.push(Step::DropParked {
                park: rel(&park_rel),
                stored: note.stored,
            });
            let rp_label = format!("{label}'s link before unlinking");
            if let Some(u) = self.finish(
                d,
                rp_label,
                Some(&folder),
                vec![&folder],
                Some(c.kind),
                Family::Unlink,
            ) {
                self.units.push(u);
                let p = self.plan_mut(j);
                p.change = Change::Unlink;
                p.actions = vec![
                    Action::SaveBackup,
                    Action::CopyFolder,
                    Action::SetAsideOldLink,
                    Action::Check,
                    Action::RemoveOldLink,
                ];
                if totals.links > 0 {
                    p.notes.push(Note::LinksInsideSkipped {
                        count: totals.links,
                    });
                }
            }
        }
        // UN-03: the main's size per account plus 10 % and 100 MB.
        if extra > 0 {
            self.needed += extra + extra / 10 + 100 * 1024 * 1024;
        }
        Ok(())
    }

    /// MC-01 to MC-05: one unit for the whole change, pivot "A's folder moved to B" (or,
    /// when B's own settings win, "A linked to B").
    fn change_main(&mut self, new_main: &AccountId) -> Result<(), EngineError> {
        let Some(a) = self.require_main() else {
            return Ok(());
        };
        let Some(bj) = self.s.accounts.iter().position(|f| &f.input.id == new_main) else {
            return Err(EngineError::BadRequest("unknown new main".into()));
        };
        if bj == a {
            return Err(EngineError::BadRequest(
                "that account is already the main".into(),
            ));
        }
        if self.s.accounts[bj].dir_problem.is_some() {
            push_blocker(&mut self.blockers, Blocker::NewMainNeedsFixing);
            return Ok(());
        }
        let Some(bc) = self.s.accounts[bj].class.clone() else {
            return Ok(());
        };
        let b_linked = bc.kind == Kind::SharedWithMain
            || (bc.kind == Kind::SharedWithAccount && bc.chain_to_main);
        let winner = match bc.kind {
            Kind::RealWithContent => match self.request.answers.winner {
                Some(w) => w,
                None => {
                    self.questions.push(Question::Winner {
                        new_main: new_main.clone(),
                    });
                    return Ok(());
                }
            },
            Kind::Absent | Kind::RealEmpty | Kind::Broken => Winner::Current,
            _ if b_linked => Winner::Current,
            _ => {
                push_blocker(&mut self.blockers, Blocker::NewMainNeedsFixing);
                return Ok(());
            }
        };
        let a_folder = self.s.accounts[a].input.folder.clone();
        let b_folder = self.s.accounts[bj].input.folder.clone();
        let a_p = settings_rel(&a_folder);
        let b_p = settings_rel(&b_folder);
        let b_target = Target::Rel(rel(&b_p));
        let a_label = self.label(a);
        let b_label = self.label(bj);
        let a_id = match &self.s.accounts[a].class.as_ref().map(|c| c.node.clone()) {
            Some(Node::Directory { identity, .. }) => *identity,
            _ => return Ok(()),
        };
        let mut d = UnitDraft::default();
        let mut drops = Vec::new();
        let mut touched: Vec<OsString> = vec![a_folder.clone(), b_folder.clone()];

        let park = |folder: &OsStr, op: OpId| {
            account_rel(folder).join(temp_names::for_folder(OsStr::new("SavedVariables-old"), op))
        };
        let temp = |folder: &OsStr, op: OpId| {
            account_rel(folder).join(temp_names::for_folder(OsStr::new(SETTINGS), op))
        };

        // H-2: what every link made here must reach, by identity: the folder that is the
        // shared settings after the change.
        let pin = match winner {
            Winner::Current => a_id,
            Winner::NewMainsOwn => match &bc.node {
                Node::Directory { identity, .. } => *identity,
                _ => return Ok(()),
            },
        };

        match winner {
            Winner::Current => {
                // B's own place is cleared first (MC-03, MC-02 "shared settings win").
                match bc.kind {
                    Kind::RealWithContent | Kind::RealEmpty => {
                        let bpath = self.s.accounts[bj].p.clone();
                        let (item, inner) = self.describe(
                            &bpath,
                            rel(&b_p),
                            format!("{b_label}'s own addon settings"),
                        )?;
                        if !self.take_out(&mut d, &inner) {
                            push_blocker(&mut self.blockers, Blocker::NewMainNeedsFixing);
                            return Ok(());
                        }
                        d.items.push(item);
                        let id = match &bc.node {
                            Node::Directory { identity, .. } => *identity,
                            _ => return Ok(()),
                        };
                        d.steps.push(mv(
                            rel(&b_p),
                            slot_placeholder(&b_p),
                            IdSource::Known(id),
                            MoveRole::Aside,
                            None,
                        ));
                    }
                    Kind::Absent => {}
                    _ => {
                        let Some(l) = bc.link() else {
                            return Ok(());
                        };
                        let note = link_note(l);
                        d.removed.push(RemovedLinkNote {
                            at: rel(&b_p),
                            stored_target: note.stored.clone(),
                            label: format!("{b_label}'s addon settings"),
                        });
                        let pk = park(&b_folder, self.op);
                        d.steps.push(mv(
                            rel(&b_p),
                            rel(&pk),
                            IdSource::Known(l.identity),
                            MoveRole::Park,
                            Some(note.clone()),
                        ));
                        drops.push(Step::DropParked {
                            park: rel(&pk),
                            stored: note.stored,
                        });
                    }
                }
                // MC-01 step 2: the pivot.
                d.pivot = Some(d.steps.len());
                d.steps.push(mv(
                    rel(&a_p),
                    rel(&b_p),
                    IdSource::Known(a_id),
                    MoveRole::Relocate,
                    None,
                ));
                let ta = temp(&a_folder, self.op);
                d.steps.push(Step::MakeLink {
                    temp: rel(&ta),
                    target: b_target.clone(),
                    pin: Some(pin),
                });
                d.steps.push(Step::Place {
                    temp: rel(&ta),
                    at: rel(&a_p),
                    target: b_target.clone(),
                    link: None,
                });
                d.steps.push(Step::Verify {
                    at: rel(&a_p),
                    target: b_target.clone(),
                    pin: Some(pin),
                });
            }
            Winner::NewMainsOwn => {
                let apath = self.s.accounts[a].p.clone();
                let (item, inner) = self.describe(
                    &apath,
                    rel(&a_p),
                    format!("Shared addon settings before {b_label} became main"),
                )?;
                if !self.take_out(&mut d, &inner) {
                    push_blocker(&mut self.blockers, Blocker::NewMainNeedsFixing);
                    return Ok(());
                }
                d.items.push(item);
                d.steps.push(mv(
                    rel(&a_p),
                    slot_placeholder(&a_p),
                    IdSource::Known(a_id),
                    MoveRole::Aside,
                    None,
                ));
                let ta = temp(&a_folder, self.op);
                d.steps.push(Step::MakeLink {
                    temp: rel(&ta),
                    target: b_target.clone(),
                    pin: Some(pin),
                });
                d.pivot = Some(d.steps.len());
                d.steps.push(Step::Place {
                    temp: rel(&ta),
                    at: rel(&a_p),
                    target: b_target.clone(),
                    link: None,
                });
                d.steps.push(Step::Verify {
                    at: rel(&a_p),
                    target: b_target.clone(),
                    pin: Some(pin),
                });
            }
        }
        // MC-01 step 4: every other account shared with A is re-pointed to B.
        for o in 0..self.s.accounts.len() {
            if o == a || o == bj || self.s.accounts[o].dir_problem.is_some() {
                continue;
            }
            let Some(oc) = self.s.accounts[o].class.clone() else {
                continue;
            };
            let linked = oc.kind == Kind::SharedWithMain
                || (oc.kind == Kind::SharedWithAccount && oc.chain_to_main);
            if !linked {
                continue;
            }
            let Some(l) = oc.link() else { continue };
            let of = self.s.accounts[o].input.folder.clone();
            let op_ = settings_rel(&of);
            let note = link_note(l);
            d.removed.push(RemovedLinkNote {
                at: rel(&op_),
                stored_target: note.stored.clone(),
                label: format!("{}'s addon settings", self.label(o)),
            });
            let pk = park(&of, self.op);
            let tk = temp(&of, self.op);
            d.steps.push(mv(
                rel(&op_),
                rel(&pk),
                IdSource::Known(l.identity),
                MoveRole::Park,
                Some(note.clone()),
            ));
            d.steps.push(Step::MakeLink {
                temp: rel(&tk),
                target: b_target.clone(),
                pin: Some(pin),
            });
            d.steps.push(Step::Place {
                temp: rel(&tk),
                at: rel(&op_),
                target: b_target.clone(),
                link: None,
            });
            d.steps.push(Step::Verify {
                at: rel(&op_),
                target: b_target.clone(),
                pin: Some(pin),
            });
            drops.push(Step::DropParked {
                park: rel(&pk),
                stored: note.stored,
            });
            touched.push(of);
            let p = self.plan_mut(o);
            p.change = Change::Relink;
            p.actions = vec![
                Action::SetAsideOldLink,
                Action::Link,
                Action::Check,
                Action::RemoveOldLink,
            ];
        }
        // Old links are removed only once everything else is done, so any failure before
        // can still be put back completely.
        d.steps.extend(drops);
        let rp_label = format!("Before {b_label} became main instead of {a_label}");
        let touched_refs: Vec<&OsStr> = touched.iter().map(OsString::as_os_str).collect();
        if let Some(u) = self.finish(
            d,
            rp_label,
            Some(&b_folder),
            touched_refs,
            Some(bc.kind),
            Family::ChangeMain,
        ) {
            self.units.push(u);
        }
        let pa = self.plan_mut(a);
        pa.change = Change::ChangeMain;
        pa.actions = match winner {
            Winner::Current => vec![Action::MoveMainSettings, Action::Link, Action::Check],
            Winner::NewMainsOwn => vec![
                Action::SaveBackup,
                Action::MoveIntoBackup,
                Action::Link,
                Action::Check,
            ],
        };
        if winner == Winner::NewMainsOwn {
            pa.loses.push(Loss::AddonSettings);
        }
        let pb = self.plan_mut(bj);
        pb.change = Change::ChangeMain;
        pb.notes.push(Note::NothingCopied);
        if winner == Winner::Current && bc.kind == Kind::RealWithContent {
            pb.loses.push(Loss::AddonSettings);
            pb.actions = vec![
                Action::SaveBackup,
                Action::MoveIntoBackup,
                Action::MoveMainSettings,
            ];
        } else {
            pb.actions = vec![Action::MoveMainSettings];
        }
        Ok(())
    }
}

/// The link part of a unit: build at T (pinned to the main's folder), put in place,
/// verify.
fn push_link_steps(
    d: &mut UnitDraft,
    t_rel: &Path,
    p_rel: &Path,
    target: &Target,
    pin: Option<FileIdentity>,
    actions: &mut Vec<Action>,
) {
    d.steps.push(Step::MakeLink {
        temp: rel(t_rel),
        target: target.clone(),
        pin,
    });
    d.pivot = Some(d.steps.len());
    d.steps.push(Step::Place {
        temp: rel(t_rel),
        at: rel(p_rel),
        target: target.clone(),
        link: None,
    });
    d.steps.push(Step::Verify {
        at: rel(p_rel),
        target: target.clone(),
        pin,
    });
    actions.push(Action::Link);
    actions.push(Action::Check);
}

// ---------------------------------------------------------------------------------------
// Bring back

/// What an account had before an operation, as its unit recorded it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PastP {
    Unchanged,
    Absent,
    Folder { slot: EncodedPath },
    Link(LinkNote),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PastFile {
    File { slot: EncodedPath },
    Absent,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Past {
    pub p: PastP,
    pub files: Vec<(EncodedPath, PastFile)>,
    /// N-1: links taken out of P's folder before it went into the restore point, by
    /// path inside the folder, as the history recorded them.
    pub inner: Vec<(EncodedPath, LinkNote)>,
    /// The same, as the restore point's `links-taken-out.json` was written.
    pub recorded: Vec<InnerLink>,
}

pub(crate) fn past_of(spec: &UnitSpec, folder: &OsStr) -> Past {
    let p_rel = rel(settings_rel(folder));
    let acct = account_rel(folder);
    let mut past = Past {
        p: PastP::Unchanged,
        files: Vec::new(),
        inner: Vec::new(),
        recorded: Vec::new(),
    };
    for s in &spec.steps {
        match s {
            Step::TakeOutLink { at, note, .. } => {
                if let Ok(inside) = at.as_path().strip_prefix(p_rel.as_path()) {
                    past.inner.push((rel(inside), note.clone()));
                }
            }
            Step::MakeRestorePoint { links, .. } => {
                past.recorded
                    .extend(links.iter().filter(|l| l.item == p_rel).cloned());
            }
            _ => {}
        }
        if let Step::Move {
            from,
            to,
            role,
            link,
            ..
        } = s
        {
            let is_file = |p: &EncodedPath| {
                *p != p_rel
                    && p.as_path().parent() == Some(acct.as_path())
                    && temp_names::parse(p.as_path().file_name().unwrap_or_default()).is_none()
            };
            match role {
                MoveRole::Aside if *from == p_rel && past.p == PastP::Unchanged => {
                    past.p = PastP::Folder { slot: to.clone() }
                }
                MoveRole::Park if *from == p_rel && past.p == PastP::Unchanged => {
                    if let Some(n) = link {
                        past.p = PastP::Link(n.clone());
                    }
                }
                MoveRole::Aside if is_file(from) => {
                    if !past.files.iter().any(|(f, _)| f == from) {
                        past.files
                            .push((from.clone(), PastFile::File { slot: to.clone() }));
                    }
                }
                MoveRole::Install | MoveRole::Restore if is_file(to) => {
                    if !past.files.iter().any(|(f, _)| f == to) {
                        past.files.push((to.clone(), PastFile::Absent));
                    }
                }
                MoveRole::Install | MoveRole::Restore
                    if *to == p_rel && past.p == PastP::Unchanged =>
                {
                    past.p = PastP::Absent
                }
                _ => {}
            }
        }
        if let Step::Place { at, .. } = s
            && *at == p_rel
            && past.p == PastP::Unchanged
        {
            past.p = PastP::Absent;
        }
    }
    past
}

/// The restore point a slot path lies in.
pub(crate) fn slot_rp(slot: &EncodedPath) -> Option<RestorePointId> {
    let mut c = slot.as_path().components();
    let (a, b, id) = (c.next()?, c.next()?, c.next()?);
    if a.as_os_str() != LINKSTONE_DIR || b.as_os_str() != RESTORE_POINTS_DIR {
        return None;
    }
    RestorePointId::parse(id.as_os_str().to_str()?)
}

fn loss_for_file(target: &EncodedPath) -> Option<Loss> {
    let name = target.as_path().file_name()?.to_str()?;
    CopyFile::ALL
        .iter()
        .find(|f| f.file_name() == name)
        .map(|f| f.loss())
}

pub(crate) fn header_of(o: &OpView) -> Option<OpHeader> {
    o.header
        .as_ref()
        .and_then(|h| serde_json::from_value::<OpHeader>(h.clone()).ok())
}

/// Committed units of a past operation that can be brought back, per account folder.
pub(crate) fn undoable_units(o: &OpView) -> Vec<(OsString, UnitSpec)> {
    let kind = header_of(o).map(|h| h.kind);
    if matches!(kind, None | Some(OpKind::ChangeMain) | Some(OpKind::Sweep)) {
        return Vec::new();
    }
    o.units
        .values()
        .filter(|u| u.end == Some(End::Committed))
        .filter_map(|u| {
            let a = u.spec.account.as_ref()?.as_os_str().to_os_string();
            let past = past_of(&u.spec, &a);
            (past.p != PastP::Unchanged || !past.files.is_empty()).then(|| (a, u.spec.clone()))
        })
        .collect()
}

/// H-1: a committed main change after `from`.
/// H-1 and rehearsal Finding C: an operation can be brought back only while the main of
/// record is the account that was the main when it was committed. A main change after it
/// that was later changed back to that same account does not refuse it: the shared
/// settings are again in that account's folder, every account's link points there, and
/// each unit is re-checked against the disk as usual, so nothing it saved can land where
/// the accounts now reach their shared settings. A main of record that differs (or an
/// operation with no recorded main, older than a main change) is refused.
pub(crate) fn main_changed_since(ops: &[OpView], from: &OpView) -> bool {
    let changed_after = ops.iter().any(|o| {
        o.first_seq > from.first_seq
            && o.end == Some(End::Committed)
            && header_of(o).is_some_and(|h| h.kind == OpKind::ChangeMain)
    });
    if !changed_after {
        return false;
    }
    let then = header_of(from).and_then(|h| h.main_path);
    then.is_none() || then != journal_main(ops)
}

impl Builder<'_> {
    /// Bring back, as a forward operation (A-09). The rule for the main (H-1): the main
    /// must be the one the install records and a real folder, the main's own account is
    /// never brought back, and an operation committed before a later main change is
    /// refused as a whole ([`Blocker::MainChangedSince`]): what it saved was saved against
    /// another main, so bringing it back could put an old folder where the accounts now
    /// reach their shared settings. Change the main back first.
    fn bring_back(&mut self, from: OpId) -> Result<(), EngineError> {
        if self.require_main().is_none() {
            return Ok(());
        }
        let Some(o) = self.s.ops.iter().find(|o| o.op == from).cloned() else {
            push_blocker(&mut self.blockers, Blocker::NotUndoable);
            return Ok(());
        };
        if o.end.is_none() {
            push_blocker(&mut self.blockers, Blocker::RecoveryNeeded);
            return Ok(());
        }
        if main_changed_since(&self.s.ops, &o) {
            push_blocker(&mut self.blockers, Blocker::MainChangedSince);
            return Ok(());
        }
        let candidates = undoable_units(&o);
        if candidates.is_empty() {
            push_blocker(&mut self.blockers, Blocker::NotUndoable);
            return Ok(());
        }
        let store = Store::new(&self.version.folder);
        let mut checks: BTreeMap<RestorePointId, restore::Check> = BTreeMap::new();
        let mut have_total = (0u64, 0u64);
        let mut any_missing = false;
        let mut any_unit = false;
        for (folder, spec) in candidates {
            let Some(j) = self
                .s
                .accounts
                .iter()
                .position(|f| f.input.folder == folder)
            else {
                continue;
            };
            if !self.request.accounts.is_empty()
                && !self.request.accounts.contains(&self.s.accounts[j].input.id)
            {
                continue;
            }
            if Some(j) == self.s.main {
                self.not_included(j, ErrorCode::Unknown, Some(Note::IsMain));
                continue;
            }
            if let Some(code) = self.s.accounts[j].dir_problem {
                self.not_included(j, code, Some(Note::AccountFolderIsLink));
                continue;
            }
            let past = past_of(&spec, &folder);
            for slot in past_slots(&past) {
                if let Some(rp) = slot_rp(&slot)
                    && !checks.contains_key(&rp)
                {
                    let c = store.check(self.fs(), &rp)?;
                    checks.insert(rp, c);
                }
            }
            let mut partial = false;
            let mut unusable = None;
            for slot in past_slots(&past) {
                match slot_rp(&slot).and_then(|rp| checks.get(&rp)) {
                    Some(restore::Check::Complete(_)) => {}
                    Some(restore::Check::Partial { have, total, .. }) => {
                        partial = true;
                        have_total = (*have, *total);
                    }
                    Some(restore::Check::Missing) | None => {
                        any_missing = true;
                        unusable = Some(Note::BackupMissing);
                    }
                    // N-4: damaged, or written by a newer Linkstone: never brought back.
                    Some(_) => {
                        any_missing = true;
                        unusable = Some(Note::BackupDamaged);
                    }
                }
            }
            if let Some(note) = unusable {
                self.not_included(j, ErrorCode::BackupMissing, Some(note));
                continue;
            }
            // N-1: the folder in the restore point must hold no link, and the list of
            // links taken out must agree with the history's record.
            if let PastP::Folder { slot } = &past.p {
                let at = self.version.folder.join(slot.as_path());
                let holds_link =
                    matches!(self.platform.links.inspect(&at), Ok(Node::Directory { .. }))
                        && walk::walk(self.fs(), &at)
                            .map(|e| {
                                e.iter()
                                    .any(|x| x.kind == linkstone_core::platform::EntryKind::Link)
                            })
                            .unwrap_or(true);
                if holds_link {
                    self.not_included(j, ErrorCode::BackupMissing, Some(Note::BackupHoldsLinks));
                    continue;
                }
                if !past.inner.is_empty() || !past.recorded.is_empty() {
                    let from_history: BTreeSet<(EncodedPath, EncodedPath)> = past
                        .inner
                        .iter()
                        .map(|(p, n)| (p.clone(), n.stored.clone()))
                        .collect();
                    let in_point = slot_rp(slot)
                        .and_then(|rp| {
                            crate::steps::read_links_taken_out(self.fs(), &store, &rp)
                                .ok()
                                .flatten()
                        })
                        .map(|l| {
                            l.into_iter()
                                .filter(|x| x.item == past_item(&past))
                                .map(|x| (x.path, x.stored_target))
                                .collect::<BTreeSet<_>>()
                        });
                    if in_point.as_ref() != Some(&from_history)
                        && !self.request.answers.accept_changed_links
                    {
                        let account = self.s.accounts[j].input.id.clone();
                        self.questions.push(Question::LinkRecordDamaged { account });
                    }
                }
            }
            if partial && !self.request.answers.accept_partial {
                let (have, total) = have_total;
                if !self
                    .questions
                    .contains(&Question::AcceptPartial { have, total })
                {
                    self.questions.push(Question::AcceptPartial { have, total });
                }
                self.plan_mut(j)
                    .notes
                    .push(Note::BackupPartial { have, total });
            }
            if let Some(u) = self.bring_back_unit(j, &past)? {
                self.units.push(u);
                any_unit = true;
            }
        }
        if !any_unit && any_missing {
            push_blocker(&mut self.blockers, Blocker::BackupMissing);
        }
        Ok(())
    }

    fn bring_back_unit(&mut self, j: usize, past: &Past) -> Result<Option<UnitSpec>, EngineError> {
        let fs = self.fs();
        let links = self.platform.links.as_ref();
        let folder = self.s.accounts[j].input.folder.clone();
        let label = self.label(j);
        let Some(c) = self.s.accounts[j].class.clone() else {
            return Ok(None);
        };
        if matches!(c.kind, Kind::OtherReparse | Kind::Unreadable) {
            self.not_included(j, ErrorCode::ManagedByAnotherProgram, None);
            return Ok(None);
        }
        let mut d = UnitDraft::default();
        let mut notes = Vec::new();
        let mut comes_back = Vec::new();
        let mut loses = Vec::new();
        let mut actions = vec![Action::SaveBackup];
        let mut last_bring = None;
        for (target, pf) in &past.files {
            let tgt = self.version.folder.join(target.as_path());
            let current = match links.inspect(&tgt)? {
                Node::Absent => None,
                Node::File { identity, .. } => Some(identity),
                _ => continue,
            };
            let slot_id = match pf {
                PastFile::File { slot } => {
                    match fs.file_info(&self.version.folder.join(slot.as_path())) {
                        Ok(i) if !i.is_dir && !i.is_link => Some((slot.clone(), i.identity)),
                        _ => {
                            notes.push(Note::BackupMissing);
                            continue;
                        }
                    }
                }
                PastFile::Absent => None,
            };
            if slot_id.is_none() && current.is_none() {
                continue;
            }
            if let Some(cur) = current {
                let (item, _) = self.describe(
                    &tgt,
                    target.clone(),
                    format!("{label}'s {}", target.display_lossy()),
                )?;
                d.items.push(item);
                d.steps.push(mv(
                    target.clone(),
                    slot_placeholder(target.as_path()),
                    IdSource::Known(cur),
                    MoveRole::Aside,
                    None,
                ));
                if let Some(l) = loss_for_file(target) {
                    loses.push(l);
                }
            }
            if let Some((slot, sid)) = slot_id {
                last_bring = Some(d.steps.len());
                d.steps.push(mv(
                    slot,
                    target.clone(),
                    IdSource::Known(sid),
                    MoveRole::Restore,
                    None,
                ));
                if let Some(l) = loss_for_file(target) {
                    comes_back.push(l);
                }
            }
        }
        let p_rel = settings_rel(&folder);
        let park_rel = account_rel(&folder).join(temp_names::for_folder(
            OsStr::new("SavedVariables-old"),
            self.op,
        ));
        let t_rel =
            account_rel(&folder).join(temp_names::for_folder(OsStr::new(SETTINGS), self.op));
        // What comes back to P, if anything can.
        let bring_p: Option<PastP> = match &past.p {
            PastP::Unchanged => None,
            PastP::Absent => Some(PastP::Absent),
            PastP::Folder { slot } => {
                match links.inspect(&self.version.folder.join(slot.as_path()))? {
                    Node::Directory { .. } | Node::File { .. } => Some(past.p.clone()),
                    _ => {
                        notes.push(Note::BackupMissing);
                        None
                    }
                }
            }
            PastP::Link(n) => {
                // Re-created exactly, even when its target is gone (it comes back broken,
                // as it was).
                let reachable = n
                    .target
                    .as_ref()
                    .is_some_and(|t| self.platform.identity.identity(t.as_path()).is_ok());
                if !reachable {
                    notes.push(Note::LinkTargetGone);
                }
                if let Some(note) = self.not_a_folder(n) {
                    notes.push(note);
                }
                // N-3: an old link that now leads into the game folder (anywhere but the
                // main's own settings) is asked about.
                let into_game = self.leads_into_game(n);
                // A link back to the main's own folder is simply "linked" again.
                let to_the_main = self.s.main_id.is_some()
                    && n.target.as_ref().is_some_and(|t| {
                        self.platform.identity.identity(t.as_path()).ok() == self.s.main_id
                    });
                if into_game && !to_the_main && !self.request.answers.accept_changed_links {
                    let account = self.s.accounts[j].input.id.clone();
                    self.questions
                        .push(Question::OldLinkLeadsIntoGame { account });
                }
                Some(past.p.clone())
            }
        };
        let mut drop = None;
        let mut to_main = false;
        if let Some(bp) = &bring_p {
            let nothing_to_do = *bp == PastP::Absent && c.kind == Kind::Absent;
            if !nothing_to_do {
                match c.kind {
                    Kind::Absent => {}
                    Kind::RealWithContent | Kind::RealEmpty | Kind::File => {
                        if matches!(c.node, Node::FileLink(_)) {
                            self.not_included(j, ErrorCode::SetUpByAnotherTool, None);
                            return Ok(None);
                        }
                        let p = self.s.accounts[j].p.clone();
                        let (item, inner) = match self.describe(
                            &p,
                            rel(&p_rel),
                            format!("{label}'s addon settings"),
                        ) {
                            Ok(i) => i,
                            Err(linkstone_core::CoreError::Unexpected { .. }) => {
                                self.not_included(
                                    j,
                                    ErrorCode::ManagedByAnotherProgram,
                                    Some(Note::LinksInside),
                                );
                                return Ok(None);
                            }
                            Err(e) => return Err(e.into()),
                        };
                        let id = match &c.node {
                            Node::Directory { identity, .. } | Node::File { identity, .. } => {
                                *identity
                            }
                            _ => return Ok(None),
                        };
                        if !self.take_out(&mut d, &inner) {
                            self.not_included(
                                j,
                                ErrorCode::ManagedByAnotherProgram,
                                Some(Note::LinksInside),
                            );
                            return Ok(None);
                        }
                        d.items.push(item);
                        if c.kind == Kind::RealWithContent {
                            loses.push(Loss::AddonSettings);
                        }
                        last_bring = Some(d.steps.len());
                        d.steps.push(mv(
                            rel(&p_rel),
                            slot_placeholder(&p_rel),
                            IdSource::Known(id),
                            MoveRole::Aside,
                            None,
                        ));
                    }
                    _ => {
                        let Some(l) = c.link() else { return Ok(None) };
                        let note = link_note(l);
                        d.removed.push(RemovedLinkNote {
                            at: rel(&p_rel),
                            stored_target: note.stored.clone(),
                            label: format!("{label}'s addon settings"),
                        });
                        last_bring = Some(d.steps.len());
                        d.steps.push(mv(
                            rel(&p_rel),
                            rel(&park_rel),
                            IdSource::Known(l.identity),
                            MoveRole::Park,
                            Some(note.clone()),
                        ));
                        drop = Some(Step::DropParked {
                            park: rel(&park_rel),
                            stored: note.stored,
                        });
                    }
                }
                match bp {
                    PastP::Folder { slot } => {
                        let sid = self
                            .platform
                            .identity
                            .identity_no_follow(&self.version.folder.join(slot.as_path()))?;
                        last_bring = Some(d.steps.len());
                        d.steps.push(mv(
                            slot.clone(),
                            rel(&p_rel),
                            IdSource::Known(sid),
                            MoveRole::Restore,
                            None,
                        ));
                        d.steps.push(Step::VerifyMoved {
                            at: rel(&p_rel),
                            id: IdSource::Known(sid),
                        });
                        // N-1: the links taken out come back exactly, from the history's
                        // record (never from what the restore point says now).
                        for (inside, note) in &past.inner {
                            if note.stored.as_os_str().is_empty() {
                                notes.push(Note::LinkNotRecreated);
                                continue;
                            }
                            let at = p_rel.join(inside.as_path());
                            let name = at.file_name().map(|n| n.to_os_string()).unwrap_or_default();
                            let temp = at.with_file_name(temp_names::for_folder(&name, self.op));
                            if let Some(n) = self.not_a_folder(note) {
                                notes.push(n);
                            }
                            // N3-13: a link that was inside the settings folder and now
                            // leads into the game (the main's settings or another
                            // account's) is asked about, as the folder's own link is.
                            if self.leads_into_game(note)
                                && !self.request.answers.accept_changed_links
                            {
                                let q = Question::OldLinkLeadsIntoGame {
                                    account: self.s.accounts[j].input.id.clone(),
                                };
                                if !self.questions.contains(&q) {
                                    self.questions.push(q);
                                }
                            }
                            let k = d.steps.len();
                            d.steps.push(Step::RecreateLink {
                                temp: rel(&temp),
                                note: note.clone(),
                            });
                            d.steps.push(Step::Place {
                                temp: rel(&temp),
                                at: rel(&at),
                                target: Target::Abs(
                                    note.target.clone().unwrap_or_else(|| note.stored.clone()),
                                ),
                                link: Some(IdSource::Step(k)),
                            });
                            d.steps.push(Step::VerifyLink {
                                at: rel(&at),
                                stored: note.stored.clone(),
                                from_step: Some(k),
                            });
                        }
                        comes_back.push(Loss::AddonSettings);
                    }
                    PastP::Link(n) if n.stored.as_os_str().is_empty() => {
                        notes.push(Note::LinkNotRecreated);
                    }
                    PastP::Link(n) => {
                        to_main = self.s.main_id.is_some()
                            && n.target.as_ref().is_some_and(|t| {
                                self.platform.identity.identity(t.as_path()).ok() == self.s.main_id
                            });
                        let k = d.steps.len();
                        d.steps.push(Step::RecreateLink {
                            temp: rel(&t_rel),
                            note: n.clone(),
                        });
                        last_bring = Some(d.steps.len());
                        d.steps.push(Step::Place {
                            temp: rel(&t_rel),
                            at: rel(&p_rel),
                            target: Target::Abs(
                                n.target.clone().unwrap_or_else(|| n.stored.clone()),
                            ),
                            link: Some(IdSource::Step(k)),
                        });
                        d.steps.push(Step::VerifyLink {
                            at: rel(&p_rel),
                            stored: n.stored.clone(),
                            from_step: Some(k),
                        });
                        comes_back.push(Loss::AddonSettings);
                    }
                    _ => {}
                }
            }
        }
        if let Some(dp) = drop {
            d.steps.push(dp);
        }
        d.pivot = last_bring;
        actions.push(Action::BringBack);
        let rp_label = format!("{label}'s settings before bringing back an older backup");
        let mut unit = self.finish(
            d,
            rp_label,
            Some(&folder),
            vec![&folder],
            Some(c.kind),
            Family::BringBack,
        );
        // A link to the main that comes back leaves the account linked: say so.
        if to_main && let Some(u) = unit.as_mut() {
            for (st, r) in u.steps.iter().zip(u.records.iter_mut()) {
                if matches!(st, Step::VerifyLink { .. }) {
                    r.name = S5.to_string();
                }
            }
        }
        let p = self.plan_mut(j);
        p.notes.extend(notes);
        if unit.is_some() {
            p.change = Change::BringBack;
            p.actions = actions;
            p.loses = loses;
            p.comes_back = comes_back;
        }
        Ok(unit)
    }
}

fn past_slots(past: &Past) -> Vec<EncodedPath> {
    let mut out = Vec::new();
    if let PastP::Folder { slot } = &past.p {
        out.push(slot.clone());
    }
    for (_, f) in &past.files {
        if let PastFile::File { slot } = f {
            out.push(slot.clone());
        }
    }
    out
}

// ---------------------------------------------------------------------------------------
// Helpers

/// Every file under `p` by relative path and size, never following links.
fn listing(fs: &dyn linkstone_core::platform::Fs, p: &Path) -> Option<BTreeSet<(PathBuf, u64)>> {
    let entries = walk::walk(fs, p).ok()?;
    Some(
        entries
            .into_iter()
            .filter(|e| e.kind == linkstone_core::platform::EntryKind::File)
            .filter(|e| !walk::is_litter(fs, e))
            .map(|e| (e.rel, e.len))
            .collect(),
    )
}

/// M-4: every file in the folder is one the game writes for its own interface
/// (`Blizzard_*`), at the top level. UNVERIFIED which files a real client recreates.
fn only_game_files(fs: &dyn linkstone_core::platform::Fs, p: &Path) -> bool {
    let Ok(entries) = walk::walk(fs, p) else {
        return false;
    };
    entries.iter().all(|e| match e.kind {
        // Finder's .DS_Store (macOS) is not a file the user or an addon wrote.
        linkstone_core::platform::EntryKind::File if walk::is_litter(fs, e) => true,
        linkstone_core::platform::EntryKind::File => {
            e.rel.components().count() == 1
                && e.rel
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .starts_with("blizzard_")
        }
        _ => false,
    })
}

/// EX-02: siblings of P that another tool left (`SavedVariables_backup_*`, `.old`,
/// `- Copy`...), never Linkstone's own temp names. Never moved or counted as P.
pub(crate) fn older_backups(
    fs: &dyn linkstone_core::platform::Fs,
    account_dir: &Path,
) -> Vec<OsString> {
    let Ok(entries) = fs.read_dir(account_dir) else {
        return Vec::new();
    };
    entries
        .into_iter()
        .filter(|e| {
            let n = e.name.to_string_lossy();
            n.len() > SETTINGS.len()
                && n.get(..SETTINGS.len())
                    .is_some_and(|h| h.eq_ignore_ascii_case(SETTINGS))
                && temp_names::parse(&e.name).is_none()
        })
        .map(|e| e.name)
        .collect()
}

/// CP-07: characters with their own keybinds or macros, which are never touched.
fn characters_with_own(fs: &dyn linkstone_core::platform::Fs, account_dir: &Path) -> u32 {
    use linkstone_core::platform::EntryKind;
    let mut n = 0;
    let Ok(realms) = fs.read_dir(account_dir) else {
        return 0;
    };
    for r in realms.iter().filter(|e| e.kind == EntryKind::Directory) {
        if r.name.to_string_lossy().eq_ignore_ascii_case(SETTINGS) {
            continue;
        }
        let Ok(chars) = fs.read_dir(&account_dir.join(&r.name)) else {
            continue;
        };
        for ch in chars.iter().filter(|e| e.kind == EntryKind::Directory) {
            if let Ok(files) = fs.read_dir(&account_dir.join(&r.name).join(&ch.name))
                && files.iter().any(|f| {
                    f.kind == EntryKind::File
                        && (f.name == "bindings-cache.wtf" || f.name == "macros-cache.txt")
                })
            {
                n += 1;
            }
        }
    }
    n
}

impl Builder<'_> {
    /// N-1, N-3: a link's recorded target exists but is not a folder.
    /// N-3, N3-13: the recorded target now leads inside the game folder (by its final
    /// path, checked by the version fence's identity walk).
    fn leads_into_game(&self, note: &LinkNote) -> bool {
        note.target.as_ref().is_some_and(|t| {
            let fence = self.s.fence.as_ref();
            self.platform
                .identity
                .final_path(t.as_path())
                .ok()
                .is_some_and(|f| fence.is_some_and(|fe| fe.check(self.fs(), &f).is_ok()))
        })
    }

    fn not_a_folder(&self, note: &LinkNote) -> Option<Note> {
        let t = note.target.as_ref()?;
        let not_dir = match self.platform.fs.file_info(t.as_path()) {
            // L4-4: a target that is itself a link is judged by where it leads (on Unix
            // a symlink is never a folder itself). One that leads nowhere is
            // `LinkTargetGone`, not this.
            Ok(i) if i.is_link => matches!(
                self.platform.links.inspect(t.as_path()),
                Ok(Node::DirLink(l) | Node::FileLink(l)) if l.target_is_dir == Some(false)
            ),
            Ok(i) => !i.is_dir,
            Err(_) => false,
        };
        not_dir.then(|| Note::LinkTargetNotAFolder {
            target: t.display_lossy(),
        })
    }
}

/// The restore point item a past folder was stored as.
fn past_item(past: &Past) -> EncodedPath {
    past.recorded
        .first()
        .map(|l| l.item.clone())
        .unwrap_or_else(|| EncodedPath::new(""))
}

impl Builder<'_> {
    /// Finding A: a copied thing included for this account whose file already matches the
    /// main's (or which the main does not have) is recorded as confirmed, so detection can
    /// tell when the main changes later. Not recorded again while the journal's last fact
    /// for that file says the same.
    fn confirm_same(
        &mut self,
        d: &mut UnitDraft,
        folder: &OsStr,
        file: CopyFile,
        sha: Option<String>,
    ) {
        let key = (
            folder.to_os_string(),
            thing_key(file),
            file.file_name().to_string(),
        );
        if self.last_copy.get(&key) == Some(&sha) {
            return;
        }
        self.last_copy.insert(key, sha.clone());
        self.s
            .basis
            .push(format!("same {folder:?} {} {sha:?}", file.file_name()));
        d.steps.push(Step::Mark {
            data: serde_json::json!({
                "thing": thing(file),
                "file": file.file_name(),
                "sha256": sha,
                "same": true,
            }),
        });
    }
}

/// A unit that only writes records (confirmations), changing nothing on disk.
pub(crate) fn record_only(u: &UnitSpec) -> bool {
    u.steps.iter().all(|s| matches!(s, Step::Mark { .. }))
}

/// The journal key of a whole-file thing (`keybinds`, `macros`...).
pub(crate) fn thing_key(f: CopyFile) -> String {
    thing(f).as_str().unwrap_or_default().to_string()
}

/// What a chosen settings group does on one account (the review screen shows the counts,
/// and the names on demand).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsChange {
    pub group: SettingsGroup,
    pub changes: crate::settings::GroupChanges,
}

/// IMPROVEMENTS 1.3 measures: what counts as "most of the content" for each whole-file thing.
/// Keybinds by `bind` lines, macros by macros, the HUD layout by bytes. A main below half
/// of what the accounts hold from the last copy looks reset, but only when that was at
/// least the floor, so small files never trip it. L4-1: a main whose file is there but
/// holds none at all trips it whatever the floor, when the account holds any
/// ([`main_falls_short`]).
pub const RESET_FRACTION_PERCENT: u64 = 50;
pub const RESET_FLOOR_BINDS: u64 = 10;
pub const RESET_FLOOR_MACROS: u64 = 3;
pub const RESET_FLOOR_LAYOUT_BYTES: u64 = 200;

/// The reset guard's measure of a file. A UTF-8 byte-order mark is skipped before lines are
/// counted, so a first `bind ` or `MACRO ` line after one still counts (as in
/// [`hashed_count`]); the HUD layout is measured in bytes as stored.
fn reset_measure(file: CopyFile, bytes: Option<&[u8]>) -> u64 {
    let Some(b) = bytes else { return 0 };
    let body = || b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(b);
    match file {
        CopyFile::Keybinds => crate::settings::count_binds(body()),
        CopyFile::Macros => crate::settings::count_macros(body()),
        _ => b.len() as u64,
    }
}

/// A file read for the reset guard's measures: absent, a link, a folder or over the
/// settings size cap reads as nothing.
fn read_measured(fs: &dyn linkstone_core::platform::Fs, p: &Path) -> Option<Vec<u8>> {
    match fs.file_info(p) {
        Ok(i) if !i.is_dir && !i.is_link && i.len <= crate::settings::MAX_SETTINGS_FILE => {
            fs.read_file(p).ok()
        }
        _ => None,
    }
}

/// CP-03's counts: the file's measure, taken only from bytes that are exactly the content
/// the plan hashed (`sha`, which the basis pins), so a count never describes anything the
/// staleness check does not cover. A UTF-8 byte-order mark is skipped. Zero is a
/// positive finding only: `Some(0)` just for a file that is empty in fact (no bytes, or
/// only blank lines); a file with other content that counts none (UTF-16, a format
/// Linkstone does not know) is `None`. `None` too when the file cannot be read or
/// measured, or changed after it was hashed; never an error.
fn hashed_count(
    fs: &dyn linkstone_core::platform::Fs,
    file: CopyFile,
    p: &Path,
    sha: &str,
) -> Option<u64> {
    let b = read_measured(fs, p)?;
    if restore::sha256_hex(&b) != sha {
        return None;
    }
    let body = b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b);
    match reset_measure(file, Some(body)) {
        0 if !body.iter().all(u8::is_ascii_whitespace) => None,
        n => Some(n),
    }
}

/// The wiped-main guards' test (before/now and first copy alike): `main` against `theirs`
/// in the thing's measure. `main_copies`: the main's file is there and not empty. A
/// missing or empty main file is never copied (`Note::MainFileMissing`,
/// `Note::MainFileEmpty`), so nothing can be lost and only the floors judge it; asking
/// there would only add a question.
fn main_falls_short(file: CopyFile, main: u64, main_copies: bool, theirs: u64) -> bool {
    (main == 0 && main_copies && theirs > 0)
        || (theirs >= reset_floor(file) && main * 100 < theirs * RESET_FRACTION_PERCENT)
}

fn reset_floor(file: CopyFile) -> u64 {
    match file {
        CopyFile::Keybinds => RESET_FLOOR_BINDS,
        CopyFile::Macros => RESET_FLOOR_MACROS,
        _ => RESET_FLOOR_LAYOUT_BYTES,
    }
}

impl Builder<'_> {
    /// Accounts that hold the last copy (or confirmation) of `thing` in `file` with a
    /// main that had it: the "before" side of the reset guard.
    fn holders(&self, thing: &str, file: &str) -> Vec<usize> {
        (0..self.s.accounts.len())
            .filter(|&k| Some(k) != self.s.main && self.s.accounts[k].dir_problem.is_none())
            .filter(|&k| {
                let key = (
                    self.s.accounts[k].input.folder.clone(),
                    thing.to_string(),
                    file.to_string(),
                );
                matches!(self.last_copy.get(&key), Some(Some(_)))
            })
            .collect()
    }

    /// IMPROVEMENTS 1.3: the main's whole file for `file` is missing, empty or has lost most of
    /// what the accounts hold from the last copy. Raises `MainLooksReset` once per run and
    /// returns `true` (leave this thing out) unless the request answered it.
    fn main_looks_reset(&mut self, file: CopyFile, src: &Path) -> bool {
        if let Some(r) = self.reset_seen.get(&thing_key(file)) {
            return *r;
        }
        let fs = self.fs();
        let read = |p: &Path| read_measured(fs, p);
        let main_bytes = read(src);
        let main_copies = main_bytes.as_ref().is_some_and(|b| !b.is_empty());
        let now = reset_measure(file, main_bytes.as_deref());
        let before = self
            .holders(&thing_key(file), file.file_name())
            .into_iter()
            .map(|k| {
                let p = self.s.accounts[k].dir.join(file.file_name());
                reset_measure(file, read(&p).as_deref())
            })
            .max()
            .unwrap_or(0);
        let looks_reset = main_falls_short(file, now, main_copies, before);
        let leave_out = looks_reset && !self.request.answers.copy_reset_main.contains(&file);
        if looks_reset {
            self.s.basis.push(format!("reset {file:?} {before} {now}"));
        }
        if leave_out {
            self.questions.push(Question::MainLooksReset {
                thing: file,
                before,
                now,
            });
        }
        self.reset_seen.insert(thing_key(file), leave_out);
        leave_out
    }

    /// Whether `file` is held back for account `j`: the before/now guard for every
    /// account, then (N3-1) the first-copy guard for the accounts it trips.
    fn held_back(&mut self, j: usize, file: CopyFile, src: &Path) -> Option<HeldBack> {
        if self.main_looks_reset(file, src) {
            return Some(HeldBack::MainLooksReset);
        }
        let key = thing_key(file);
        if !self.far_less.contains_key(&key) {
            let trips = self.first_copy_check(file, src);
            self.far_less.insert(key.clone(), trips);
        }
        self.far_less[&key]
            .contains(&j)
            .then_some(HeldBack::MainHasFarLess)
    }

    /// N3-1: the accounts in this run with no earlier copy of `file` whose own file the
    /// main's falls below, by the same floors and fraction as the before/now guard. Raises
    /// `MainHasFarLess` once and returns them, unless the request answered it.
    fn first_copy_check(&mut self, file: CopyFile, src: &Path) -> BTreeSet<usize> {
        let fs = self.fs();
        let holders = self.holders(&thing_key(file), file.file_name());
        let main_bytes = read_measured(fs, src);
        let main_copies = main_bytes.as_ref().is_some_and(|b| !b.is_empty());
        let main = reset_measure(file, main_bytes.as_deref());
        let mut trips: Vec<(usize, u64)> = Vec::new();
        for j in self.chosen() {
            if self.s.accounts[j].dir_problem.is_some() || holders.contains(&j) {
                continue;
            }
            let p = self.s.accounts[j].dir.join(file.file_name());
            let theirs = reset_measure(file, read_measured(fs, &p).as_deref());
            if main_falls_short(file, main, main_copies, theirs) {
                trips.push((j, theirs));
            }
        }
        let Some(&(top, theirs)) = trips
            .iter()
            .max_by_key(|(j, t)| (*t, std::cmp::Reverse(*j)))
        else {
            return BTreeSet::new();
        };
        self.s.basis.push(format!(
            "far less {file:?} {main} {:?}",
            trips.iter().map(|(j, t)| (*j, *t)).collect::<Vec<_>>()
        ));
        if self.request.answers.copy_reset_main.contains(&file) {
            return BTreeSet::new();
        }
        self.questions.push(Question::MainHasFarLess {
            thing: file,
            account: self.s.accounts[top].input.id.clone(),
            theirs,
            main,
        });
        trips.into_iter().map(|(j, _)| j).collect()
    }

    /// N3-1 for settings: the accounts in this run with no earlier copy of `group` that
    /// hold some of its settings while the main holds none.
    fn settings_first_copy(
        &mut self,
        group: SettingsGroup,
        main: Option<&[u8]>,
    ) -> BTreeSet<usize> {
        use crate::settings::{self as cs, SETTINGS_FILE};
        if cs::group_count(main, group) > 0 {
            return BTreeSet::new();
        }
        let fs = self.fs();
        let holders = self.holders(group.key(), SETTINGS_FILE);
        let mut trips: Vec<(usize, u64)> = Vec::new();
        for j in self.chosen() {
            if self.s.accounts[j].dir_problem.is_some() || holders.contains(&j) {
                continue;
            }
            let p = self.s.accounts[j].dir.join(SETTINGS_FILE);
            if let Ok(Ok(b)) = crate::steps::read_settings_checked(fs, &p) {
                let theirs = cs::group_count(b.as_deref(), group);
                if theirs > 0 {
                    trips.push((j, theirs));
                }
            }
        }
        let Some(&(top, theirs)) = trips
            .iter()
            .max_by_key(|(j, t)| (*t, std::cmp::Reverse(*j)))
        else {
            return BTreeSet::new();
        };
        self.s.basis.push(format!(
            "missing on main {} {:?}",
            group.key(),
            trips.iter().map(|(j, t)| (*j, *t)).collect::<Vec<_>>()
        ));
        if self.request.answers.copy_reset_settings.contains(&group) {
            return BTreeSet::new();
        }
        self.questions.push(Question::SettingsMissingOnMain {
            group,
            account: self.s.accounts[top].input.id.clone(),
            theirs,
        });
        trips.into_iter().map(|(j, _)| j).collect()
    }

    /// `docs/COPY-OPTIONS.md` section 6: the chosen settings groups for one account, as
    /// one merge of the main's `config-cache.wtf` into the account's.
    fn settings_copy(
        &mut self,
        j: usize,
        m: usize,
        d: &mut UnitDraft,
        actions: &mut Vec<Action>,
        notes: &mut Vec<Note>,
    ) -> Result<(), EngineError> {
        use crate::settings::{self as cs, SETTINGS_FILE};
        let groups = self.request.settings.chosen();
        if groups.is_empty() {
            return Ok(());
        }
        let fs = self.fs();
        let folder = self.s.accounts[j].input.folder.clone();
        let label = self.label(j);
        let main_rel = account_rel(&self.s.accounts[m].input.folder).join(SETTINGS_FILE);
        let tgt_rel = account_rel(&folder).join(SETTINGS_FILE);
        let main_path = self.version.folder.join(&main_rel);
        let tgt_path = self.version.folder.join(&tgt_rel);
        let main = match crate::steps::read_settings_checked(fs, &main_path)? {
            Ok(b) => b,
            Err(r) => {
                notes.push(Note::SettingsFileRefused {
                    on_main: true,
                    reason: r,
                });
                return Ok(());
            }
        };
        let target = match crate::steps::read_settings_checked(fs, &tgt_path)? {
            Ok(b) => b,
            Err(r) => {
                notes.push(Note::SettingsFileRefused {
                    on_main: false,
                    reason: r,
                });
                return Ok(());
            }
        };
        // A read-only account file (locked on purpose) is left alone, never unlocked.
        if target.is_some() && fs.file_info(&tgt_path)?.attributes.read_only {
            notes.push(Note::SettingsFileRefused {
                on_main: false,
                reason: crate::steps::SettingsRefusal::ReadOnly,
            });
            self.s.basis.push(format!("settings {folder:?} read-only"));
            return Ok(());
        }
        // IMPROVEMENTS 1.3 for settings: a group whose every name vanished from the main's file
        // while the accounts hold it from the last copy.
        let mut active = Vec::new();
        for g in groups {
            if let Some(leave_out) = self.reset_seen.get(g.key()).copied() {
                if leave_out {
                    notes.push(Note::SettingsHeldBack {
                        group: g,
                        reason: HeldBack::MainLooksReset,
                    });
                } else if self.settings_held_for(j, g, main.as_deref()) {
                    notes.push(Note::SettingsHeldBack {
                        group: g,
                        reason: HeldBack::MainHasFarLess,
                    });
                } else {
                    active.push(g);
                }
                continue;
            }
            let now = cs::group_count(main.as_deref(), g);
            let mut before = 0;
            if now == 0 {
                for k in self.holders(g.key(), SETTINGS_FILE) {
                    let p = self.s.accounts[k].dir.join(SETTINGS_FILE);
                    if let Ok(Ok(b)) = crate::steps::read_settings_checked(fs, &p) {
                        before = before.max(cs::group_count(b.as_deref(), g));
                    }
                }
            }
            let looks_reset = now == 0 && before > 0;
            let leave_out = looks_reset && !self.request.answers.copy_reset_settings.contains(&g);
            if looks_reset {
                self.s
                    .basis
                    .push(format!("reset {} {before} {now}", g.key()));
            }
            if leave_out {
                self.questions.push(Question::SettingsLookReset {
                    group: g,
                    before,
                    now,
                });
            }
            self.reset_seen.insert(g.key().to_string(), leave_out);
            if leave_out {
                notes.push(Note::SettingsHeldBack {
                    group: g,
                    reason: HeldBack::MainLooksReset,
                });
            } else if self.settings_held_for(j, g, main.as_deref()) {
                notes.push(Note::SettingsHeldBack {
                    group: g,
                    reason: HeldBack::MainHasFarLess,
                });
            } else {
                active.push(g);
            }
        }
        if active.is_empty() {
            return Ok(());
        }
        let names: Vec<&str> = active
            .iter()
            .flat_map(|g| g.names().iter().copied())
            .collect();
        let merged = cs::merge(main.as_deref(), target.as_deref(), &names);
        if merged.refused {
            notes.push(Note::SettingsFileRefused {
                on_main: false,
                reason: crate::steps::SettingsRefusal::ComposedCheckFailed,
            });
            return Ok(());
        }
        let mut any_change = false;
        let mut changes = Vec::new();
        for g in &active {
            let source = cs::group_digest(main.as_deref(), *g);
            let before = cs::group_digest(target.as_deref(), *g);
            let gc = merged.group(*g);
            if gc.is_empty() {
                self.confirm_group_same(d, &folder, *g, source);
                if !gc.skipped.is_empty() {
                    changes.push(SettingsChange {
                        group: *g,
                        changes: gc,
                    });
                }
                continue;
            }
            any_change = true;
            d.steps.push(Step::Mark {
                data: serde_json::json!({
                    "thing": g.key(),
                    "file": SETTINGS_FILE,
                    "sourceSha256": source,
                    "targetSha256": before,
                }),
            });
            changes.push(SettingsChange {
                group: *g,
                changes: gc,
            });
        }
        let sha = restore::sha256_hex(&merged.bytes);
        self.s.basis.push(format!("settings {folder:?} {sha}"));
        if any_change && !merged.unchanged {
            let temp_rel =
                account_rel(&folder).join(temp_names::for_file(OsStr::new(SETTINGS_FILE), self.op));
            let w = d.steps.len();
            d.steps.push(Step::WriteTemp {
                temp: rel(&temp_rel),
                source: rel(&main_rel),
                sha,
                rp: None,
                merge: Some(crate::steps::MergeSpec {
                    target: rel(&tgt_rel),
                    names: names.iter().map(|n| n.to_string()).collect(),
                }),
            });
            if target.is_some() {
                // Rule 10: the whole original file goes into the restore point first.
                let item = crate::content::describe(
                    fs,
                    self.platform.links.as_ref(),
                    &tgt_path,
                    rel(&tgt_rel),
                    format!("{label}'s own game settings file"),
                    true,
                )?
                .item;
                let tid = fs.file_info(&tgt_path)?.identity;
                d.items.push(item);
                // A read-only account file is left alone (above), so one locked since the
                // plan is refused at the move, never unlocked.
                d.steps.push(refuse_if_locked(mv(
                    rel(&tgt_rel),
                    slot_placeholder(&tgt_rel),
                    IdSource::Known(tid),
                    MoveRole::Aside,
                    None,
                )));
            }
            d.steps.push(mv(
                rel(&temp_rel),
                rel(&tgt_rel),
                IdSource::Step(w),
                MoveRole::Install,
                None,
            ));
            self.needed += merged.bytes.len() as u64;
            actions.push(Action::CopySettings {
                groups: changes
                    .iter()
                    .filter(|c| !c.changes.is_empty())
                    .map(|c| c.group)
                    .collect(),
            });
        }
        let p = self.plan_mut(j);
        for c in &changes {
            if !c.changes.is_empty() && !p.loses_settings.contains(&c.group) {
                p.loses_settings.push(c.group);
            }
        }
        p.settings.extend(changes);
        Ok(())
    }

    fn settings_held_for(&mut self, j: usize, g: SettingsGroup, main: Option<&[u8]>) -> bool {
        let key = format!("settings:{}", g.key());
        if !self.far_less.contains_key(&key) {
            let trips = self.settings_first_copy(g, main);
            self.far_less.insert(key.clone(), trips);
        }
        self.far_less[&key].contains(&j)
    }

    /// Finding A for a settings group: its values already equal the main's.
    fn confirm_group_same(
        &mut self,
        d: &mut UnitDraft,
        folder: &OsStr,
        group: SettingsGroup,
        digest: String,
    ) {
        let file = crate::settings::SETTINGS_FILE.to_string();
        let key = (folder.to_os_string(), group.key().to_string(), file.clone());
        if self.last_copy.get(&key) == Some(&Some(digest.clone())) {
            return;
        }
        self.last_copy.insert(key, Some(digest.clone()));
        self.s
            .basis
            .push(format!("same {folder:?} {} {digest}", group.key()));
        d.steps.push(Step::Mark {
            data: serde_json::json!({
                "thing": group.key(),
                "file": file,
                "sha256": digest,
                "same": true,
            }),
        });
    }
}
