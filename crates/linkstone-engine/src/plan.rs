//! The planner: turns a request into a plan without changing anything. A plan carries a
//! hash of everything it was built from (`basis`); `exec` rebuilds the plan under the
//! install lock and refuses a stale one (I-3).

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use linkstone_core::ErrorCode;
use linkstone_core::classify::{self, Classification, Context, Kind, OtherSettings};
use linkstone_core::journal::{self, Contents, Health, JOURNAL_FILE, LINKSTONE_DIR, LOCK_FILE};
use linkstone_core::model::{AccountId, EncodedPath, OpId, VersionId, temp_names};
use linkstone_core::platform::{FileIdentity, Node, Platform, PlatformErrorKind};
use linkstone_core::restore::{
    self, FILES_DIR, MANIFEST_VERSION, Manifest, ManifestItem, RESTORE_POINTS_DIR, RemovedLinkNote,
    RestorePointId, Store,
};
use linkstone_core::walk;
use serde::{Deserialize, Serialize};

use crate::error::EngineError;
use crate::fence::Fence;
use crate::game::GameCheck;
use crate::input::{
    AccountInput, CopyFile, Loss, Request, RequestKind, SETTINGS, VersionInput, Winner,
    account_rel, settings_rel,
};
use crate::records::{Family, S5, name_steps, thing};
use crate::runner::{End, OpView, UnitSpec, view};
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
    CopyFile { file: CopyFile },
    CopyFolder,
    MoveMainSettings,
    BringBack,
    Adopt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Note {
    AlreadyLinked,
    /// CP-03.
    NewerThanMain {
        file: CopyFile,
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
    /// A link inside the account's own settings; restore points never hold links.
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
    /// A link that pointed at a folder that no longer exists cannot come back.
    LinkTargetGone,
    /// The main's own folder is never replaced.
    IsMain,
    /// MC-06: nothing is copied by a main change.
    NothingCopied,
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
}

impl Question {
    pub fn blocking(&self) -> bool {
        matches!(
            self,
            Question::Winner { .. } | Question::AcceptPartial { .. }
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
}

// ---------------------------------------------------------------------------------------
// Entry point

/// Build a plan. Changes nothing on disk.
pub fn plan(
    platform: &Platform,
    version: &VersionInput,
    request: &Request,
    game: &dyn GameCheck,
) -> Result<Plan, EngineError> {
    Ok(build(platform, version, request, Some(game), OpId::new(), false)?.plan)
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
    /// The same, lossless.
    pub main_path: Option<EncodedPath>,
    /// For a main change: the main before it.
    pub previous_main: Option<EncodedPath>,
    pub from: Option<OpId>,
    pub labels: Vec<(EncodedPath, String)>,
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
    /// The account folder is not a plain folder (EX-09) or could not be read.
    pub dir_problem: Option<ErrorCode>,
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
    lock_held: bool,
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
    for dir in [ls.clone(), ls.join(RESTORE_POINTS_DIR)] {
        match links.inspect(&dir)? {
            Node::Absent => break,
            Node::Directory { identity, .. } => {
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

    // CR-05: another window holds the lock. Only probed when the lock file exists, so
    // planning creates nothing.
    if !lock_held
        && let Ok(Node::File { .. }) = links.inspect(&ls.join(LOCK_FILE))
        && let Err(e) = fs.try_lock(&ls.join(LOCK_FILE))
        && matches!(
            e.kind,
            PlatformErrorKind::Locked | PlatformErrorKind::SharingViolation
        )
    {
        push_blocker(&mut s.blockers, Blocker::OtherWindow);
    }

    if let Some(g) = game
        && g.is_running()
    {
        push_blocker(&mut s.blockers, Blocker::GameRunning);
    }

    // Accounts: I-2 walk, then K0-K9 (I-3).
    for a in &version.accounts {
        let dir = vdir.join(account_rel(&a.folder));
        let p = dir.join(SETTINGS);
        let dir_problem = match idp.require_real_components(&dir, vdir) {
            Ok(()) => None,
            Err(e) => Some(match e.kind {
                PlatformErrorKind::ComponentIsLink { .. } => ErrorCode::SetUpByAnotherTool,
                PlatformErrorKind::AccessDenied | PlatformErrorKind::SharingViolation => {
                    ErrorCode::AccessDenied
                }
                _ => ErrorCode::Unknown,
            }),
        };
        s.accounts.push(Facts {
            input: a.clone(),
            dir,
            p,
            dir_problem,
            class: None,
        });
    }
    s.main = version
        .main
        .as_ref()
        .and_then(|m| s.accounts.iter().position(|f| &f.input.id == m));
    let main_p = s
        .main
        .filter(|&m| s.accounts[m].dir_problem.is_none())
        .map(|m| s.accounts[m].p.clone());
    s.main_id = match &main_p {
        Some(m) => match links.inspect(m)? {
            Node::Directory { .. } => idp.identity(m).ok(),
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
    late_units: Vec<UnitSpec>,
}

/// One unit under construction.
#[derive(Default)]
struct UnitDraft {
    items: Vec<ManifestItem>,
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

impl<'a> Builder<'a> {
    fn fs(&self) -> &dyn linkstone_core::platform::Fs {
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

    /// Turn a draft into a unit: a restore point first when anything is kept, with every
    /// `Slot` placeholder rewritten to the restore point's own path.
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
                .any(|s| matches!(s, Step::CopyTree { .. }));
        let mut rp_id = None;
        if needs_rp {
            let slots: Vec<EncodedPath> = draft.items.iter().map(|i| i.original.clone()).collect();
            let manifest = self.new_manifest(rp_label, draft.items, draft.removed);
            rp_id = Some(manifest.id.clone());
            steps.push(Step::MakeRestorePoint { manifest, slots });
            offset = 1;
        }
        for mut st in draft.steps {
            if let Some(id) = &rp_id {
                rewrite_slots(&mut st, id, offset);
            } else {
                shift_ids(&mut st, offset);
            }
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

fn rewrite_slots(step: &mut Step, rp: &RestorePointId, offset: usize) {
    let fix = |p: &mut EncodedPath| {
        if let Ok(rest) = p.as_path().strip_prefix(SLOT) {
            *p = slot_rel(rp, rest);
        }
    };
    match step {
        Step::Move { from, to, .. } => {
            fix(from);
            fix(to);
        }
        Step::CopyTree { rp: r, .. } => *r = rp.clone(),
        _ => {}
    }
    shift_ids(step, offset);
}

fn shift_ids(step: &mut Step, offset: usize) {
    match step {
        Step::Move {
            id: IdSource::Step(k),
            ..
        }
        | Step::VerifyMoved {
            id: IdSource::Step(k),
            ..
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
    lock_held: bool,
) -> Result<Built, EngineError> {
    let s = survey(platform, version, game, lock_held)?;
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
        late_units: Vec::new(),
    };
    for a in &request.accounts {
        if version.account(a).is_none() {
            return Err(EngineError::BadRequest(format!("unknown account {}", a.0)));
        }
    }
    let mut new_main = None;
    if b.s.fence.is_some() && !b.s.accounts.is_empty() {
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
    let mut units = std::mem::take(&mut b.units);
    units.append(&mut b.late_units);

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
            Step::MakeRestorePoint { manifest, .. } => {
                for i in &manifest.items {
                    parts.push(format!(
                        "item {:?} {}",
                        i.original,
                        i.entries
                            .iter()
                            .map(|e| format!("{:?}:{}", e.path, e.sha256))
                            .collect::<Vec<_>>()
                            .join(",")
                    ));
                }
                for l in &manifest.removed_links {
                    parts.push(format!("link {:?} {:?}", l.at, l.stored_target));
                }
            }
            Step::Move { id, role, .. } => parts.push(format!("move {role:?} {id:?}")),
            Step::WriteTemp { source, sha, .. } => parts.push(format!("copy {source:?} {sha}")),
            Step::Adopt { id, .. } => parts.push(format!("adopt {id}")),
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
        if let Some(n) = note {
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

    fn link_like(&mut self, mode: LinkMode) -> Result<(), EngineError> {
        let Some(m) = self.require_main() else {
            return Ok(());
        };
        let before = linked_before(&self.s.ops);
        let main_items = self.describe_settings(m).ok();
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
            let was_linked = before.contains(&folder);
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
            self.kind_notes(j, &c, main_items.as_ref(), was_linked);
            if !act {
                if c.kind == Kind::SharedWithMain {
                    self.plan_mut(j).change = Change::AlreadyLinked;
                    self.plan_mut(j).notes.push(Note::AlreadyLinked);
                }
                continue;
            }
            let fix_label = mode == LinkMode::Fix && was_linked;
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
        main_items: Option<&ManifestItem>,
        was_linked: bool,
    ) {
        let note = match c.kind {
            Kind::SharedWithAccount => Some(Note::SharedWithAccount {
                account: c.other.map(|o| self.s.accounts[o].input.id.clone()),
                chain: c.chain_to_main,
            }),
            Kind::Broken => Some(Note::Broken { code: c.code }),
            Kind::File => Some(Note::StrayFile),
            Kind::RealEmpty if was_linked => Some(Note::EmptyFolder),
            Kind::RealWithContent if was_linked => Some(Note::SavedWhileSharingOff),
            Kind::RealWithContent => {
                let same = main_items.is_some_and(|mi| {
                    self.describe_settings(j)
                        .map(|own| same_entries(&own, mi))
                        .unwrap_or(false)
                });
                same.then_some(Note::CopyOfMain)
            }
            _ => None,
        };
        if let Some(n) = note {
            self.plan_mut(j).notes.push(n);
        }
    }

    fn describe_settings(&self, j: usize) -> Result<ManifestItem, EngineError> {
        let f = &self.s.accounts[j];
        Ok(restore::describe(
            self.fs(),
            &f.p,
            rel(settings_rel(f.folder())),
            format!("{}'s addon settings", f.input.label),
        )?)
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
        let mut expect_ok = true;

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
                    self.push_link_steps(&mut d, &t_rel, &p_rel, &target, &mut actions);
                }
                Kind::RealWithContent | Kind::RealEmpty | Kind::File => {
                    change = Change::Link;
                    let item_label = match c.kind {
                        Kind::RealWithContent if fix_label => format!(
                            "Addon settings {label} saved while sharing was off, {}",
                            self.now.strftime("%Y-%m-%d")
                        ),
                        Kind::RealEmpty => format!("{label}'s empty addon settings folder"),
                        Kind::File => {
                            format!("A stray file where {label}'s addon settings belong")
                        }
                        _ => format!("{label}'s addon settings"),
                    };
                    let item = match restore::describe(
                        self.fs(),
                        &self.s.accounts[j].p,
                        rel(&p_rel),
                        item_label,
                    ) {
                        Ok(i) => i,
                        Err(linkstone_core::CoreError::Unexpected { .. }) => {
                            self.not_included(j, ErrorCode::Unknown, Some(Note::LinksInside));
                            return Ok(None);
                        }
                        Err(e) => return Err(e.into()),
                    };
                    let id = match &c.node {
                        Node::Directory { identity, .. } | Node::File { identity, .. } => *identity,
                        _ => {
                            expect_ok = false;
                            FileIdentity { volume: 0, file: 0 }
                        }
                    };
                    d.items.push(item);
                    if c.kind == Kind::RealWithContent {
                        loses.push(Loss::AddonSettings);
                    }
                    d.steps.push(Step::Move {
                        from: rel(&p_rel),
                        to: slot_placeholder(&p_rel),
                        id: IdSource::Known(id),
                        role: MoveRole::Aside,
                        link: None,
                    });
                    actions.push(Action::MoveIntoBackup);
                    self.push_link_steps(&mut d, &t_rel, &p_rel, &target, &mut actions);
                }
                Kind::SharedWithAccount | Kind::SharedOutside | Kind::Broken => {
                    change = Change::Relink;
                    let Some(l) = c.link() else {
                        return Ok(None);
                    };
                    let note = LinkNote {
                        stored: EncodedPath::new(&l.stored_target),
                        target: l.target_path.as_deref().map(EncodedPath::from),
                    };
                    d.removed.push(RemovedLinkNote {
                        at: rel(&p_rel),
                        stored_target: note.stored.clone(),
                        label: format!("{label}'s addon settings"),
                    });
                    d.steps.push(Step::Move {
                        from: rel(&p_rel),
                        to: rel(&park_rel),
                        id: IdSource::Known(l.identity),
                        role: MoveRole::Park,
                        link: Some(note.clone()),
                    });
                    actions.push(Action::SetAsideOldLink);
                    self.push_link_steps(&mut d, &t_rel, &p_rel, &target, &mut actions);
                    d.steps.push(Step::DropParked {
                        park: rel(&park_rel),
                        stored: note.stored,
                    });
                    actions.push(Action::RemoveOldLink);
                }
                _ => return Ok(None),
            }
        }
        if !expect_ok {
            return Ok(None);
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
        if let Some(u) = &unit {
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

    fn push_link_steps(
        &self,
        d: &mut UnitDraft,
        t_rel: &Path,
        p_rel: &Path,
        target: &Target,
        actions: &mut Vec<Action>,
    ) {
        d.steps.push(Step::MakeLink {
            temp: rel(t_rel),
            target: target.clone(),
        });
        d.pivot = Some(d.steps.len());
        d.steps.push(Step::Place {
            temp: rel(t_rel),
            at: rel(p_rel),
            target: target.clone(),
        });
        d.steps.push(Step::Verify {
            at: rel(p_rel),
            target: target.clone(),
        });
        actions.push(Action::Link);
        actions.push(Action::Check);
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
        let fs = self.platform.fs.as_ref();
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
            let src_info = match fs.file_info(&src) {
                Ok(i) if !i.is_dir && !i.is_link => i,
                Ok(_) => {
                    notes.push(Note::MainFileMissing { file });
                    continue;
                }
                Err(e) if e.is_not_found() => {
                    notes.push(Note::MainFileMissing { file });
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            if src_info.len == 0 {
                notes.push(Note::MainFileEmpty { file });
                continue;
            }
            let bytes = fs.read_file(&src)?;
            let sha = restore::sha256_hex(&bytes);
            let tgt_rel = account_rel(&folder).join(name);
            let tgt = self.version.folder.join(&tgt_rel);
            let existing = match links.inspect(&tgt)? {
                Node::Absent => None,
                Node::File {
                    identity,
                    attributes,
                    ..
                } => {
                    // CP-10: a hard link to the main's file already matches.
                    if identity == src_info.identity {
                        continue;
                    }
                    let tsha = restore::sha256_hex(&fs.read_file(&tgt)?);
                    if tsha == sha {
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
                        notes.push(Note::NewerThanMain { file });
                    }
                    self.s
                        .basis
                        .push(format!("target {tgt_rel:?} {identity} {tsha}"));
                    Some(identity)
                }
                _ => {
                    notes.push(Note::TargetNotAFile { file });
                    continue;
                }
            };
            self.s.basis.push(format!("source {src_rel:?} {sha}"));
            let temp_rel =
                account_rel(&folder).join(temp_names::for_file(OsStr::new(name), self.op));
            let target_sha = match existing {
                Some(_) => Some(restore::sha256_hex(&fs.read_file(&tgt)?)),
                None => None,
            };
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
            });
            if let Some(tid) = existing {
                let item = restore::describe(
                    fs,
                    &tgt,
                    rel(&tgt_rel),
                    format!("{label}'s {}", file.label()),
                )?;
                d.items.push(item);
                d.steps.push(Step::Move {
                    from: rel(&tgt_rel),
                    to: slot_placeholder(&tgt_rel),
                    id: IdSource::Known(tid),
                    role: MoveRole::Aside,
                    link: None,
                });
                if !loses.contains(&file.loss()) {
                    loses.push(file.loss());
                }
            }
            d.steps.push(Step::Move {
                from: rel(&temp_rel),
                to: rel(&tgt_rel),
                id: IdSource::Step(w),
                role: MoveRole::Install,
                link: None,
            });
            self.needed += bytes.len() as u64;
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
                actions.insert(0, Action::SaveBackup);
                self.units.push(u);
                let p = self.plan_mut(j);
                p.change = Change::Copy;
                p.actions = actions;
                p.loses = loses;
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
        let fs = self.platform.fs.as_ref();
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
            let entries = walk::walk(fs, &src_path)?;
            let totals = walk::totals(&entries);
            self.s
                .basis
                .push(format!("unlink source {:?} {:?}", src_path, totals));
            extra += totals.bytes;
            let p_rel = settings_rel(&folder);
            let t_rel =
                account_rel(&folder).join(temp_names::for_folder(OsStr::new(SETTINGS), self.op));
            let park_rel = account_rel(&folder).join(temp_names::for_folder(
                OsStr::new("SavedVariables-old"),
                self.op,
            ));
            let label = self.label(j);
            let note = LinkNote {
                stored: EncodedPath::new(&l.stored_target),
                target: l.target_path.as_deref().map(EncodedPath::from),
            };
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
            d.steps.push(Step::Move {
                from: rel(&p_rel),
                to: rel(&park_rel),
                id: IdSource::Known(l.identity),
                role: MoveRole::Park,
                link: Some(note.clone()),
            });
            d.pivot = Some(d.steps.len());
            d.steps.push(Step::Move {
                from: rel(&t_rel),
                to: rel(&p_rel),
                id: IdSource::Step(copy_index),
                role: MoveRole::Install,
                link: None,
            });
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
                Some(w) => Some(w),
                None => {
                    self.questions.push(Question::Winner {
                        new_main: new_main.clone(),
                    });
                    return Ok(());
                }
            },
            Kind::Absent | Kind::RealEmpty | Kind::Broken => Some(Winner::Current),
            _ if b_linked => Some(Winner::Current),
            _ => {
                push_blocker(&mut self.blockers, Blocker::NewMainNeedsFixing);
                return Ok(());
            }
        };
        let winner = winner.unwrap_or(Winner::Current);
        let fs = self.platform.fs.as_ref();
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

        match winner {
            Winner::Current => {
                // B's own place is cleared first (MC-03, MC-02 "shared settings win").
                match bc.kind {
                    Kind::RealWithContent | Kind::RealEmpty => {
                        let item = restore::describe(
                            fs,
                            &self.s.accounts[bj].p,
                            rel(&b_p),
                            format!("{b_label}'s own addon settings"),
                        )?;
                        d.items.push(item);
                        let id = match &bc.node {
                            Node::Directory { identity, .. } => *identity,
                            _ => return Ok(()),
                        };
                        d.steps.push(Step::Move {
                            from: rel(&b_p),
                            to: slot_placeholder(&b_p),
                            id: IdSource::Known(id),
                            role: MoveRole::Aside,
                            link: None,
                        });
                    }
                    Kind::Absent => {}
                    _ => {
                        let Some(l) = bc.link() else {
                            return Ok(());
                        };
                        let note = LinkNote {
                            stored: EncodedPath::new(&l.stored_target),
                            target: l.target_path.as_deref().map(EncodedPath::from),
                        };
                        d.removed.push(RemovedLinkNote {
                            at: rel(&b_p),
                            stored_target: note.stored.clone(),
                            label: format!("{b_label}'s addon settings"),
                        });
                        let pk = park(&b_folder, self.op);
                        d.steps.push(Step::Move {
                            from: rel(&b_p),
                            to: rel(&pk),
                            id: IdSource::Known(l.identity),
                            role: MoveRole::Park,
                            link: Some(note.clone()),
                        });
                        drops.push(Step::DropParked {
                            park: rel(&pk),
                            stored: note.stored,
                        });
                    }
                }
                // MC-01 step 2: the pivot.
                d.pivot = Some(d.steps.len());
                d.steps.push(Step::Move {
                    from: rel(&a_p),
                    to: rel(&b_p),
                    id: IdSource::Known(a_id),
                    role: MoveRole::Relocate,
                    link: None,
                });
                let ta = temp(&a_folder, self.op);
                d.steps.push(Step::MakeLink {
                    temp: rel(&ta),
                    target: b_target.clone(),
                });
                d.steps.push(Step::Place {
                    temp: rel(&ta),
                    at: rel(&a_p),
                    target: b_target.clone(),
                });
                d.steps.push(Step::Verify {
                    at: rel(&a_p),
                    target: b_target.clone(),
                });
            }
            Winner::NewMainsOwn => {
                let item = restore::describe(
                    fs,
                    &self.s.accounts[a].p,
                    rel(&a_p),
                    format!("Shared addon settings before {b_label} became main"),
                )?;
                d.items.push(item);
                d.steps.push(Step::Move {
                    from: rel(&a_p),
                    to: slot_placeholder(&a_p),
                    id: IdSource::Known(a_id),
                    role: MoveRole::Aside,
                    link: None,
                });
                let ta = temp(&a_folder, self.op);
                d.steps.push(Step::MakeLink {
                    temp: rel(&ta),
                    target: b_target.clone(),
                });
                d.pivot = Some(d.steps.len());
                d.steps.push(Step::Place {
                    temp: rel(&ta),
                    at: rel(&a_p),
                    target: b_target.clone(),
                });
                d.steps.push(Step::Verify {
                    at: rel(&a_p),
                    target: b_target.clone(),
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
            let note = LinkNote {
                stored: EncodedPath::new(&l.stored_target),
                target: l.target_path.as_deref().map(EncodedPath::from),
            };
            d.removed.push(RemovedLinkNote {
                at: rel(&op_),
                stored_target: note.stored.clone(),
                label: format!("{}'s addon settings", self.label(o)),
            });
            let pk = park(&of, self.op);
            let tk = temp(&of, self.op);
            d.steps.push(Step::Move {
                from: rel(&op_),
                to: rel(&pk),
                id: IdSource::Known(l.identity),
                role: MoveRole::Park,
                link: Some(note.clone()),
            });
            d.steps.push(Step::MakeLink {
                temp: rel(&tk),
                target: b_target.clone(),
            });
            d.steps.push(Step::Place {
                temp: rel(&tk),
                at: rel(&op_),
                target: b_target.clone(),
            });
            d.steps.push(Step::Verify {
                at: rel(&op_),
                target: b_target.clone(),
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
}

pub(crate) fn past_of(spec: &UnitSpec, folder: &OsStr) -> Past {
    let p_rel = rel(settings_rel(folder));
    let acct = account_rel(folder);
    let mut past = Past {
        p: PastP::Unchanged,
        files: Vec::new(),
    };
    for s in &spec.steps {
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

/// Committed units of a past operation that can be brought back, per account folder.
pub(crate) fn undoable_units(o: &OpView) -> Vec<(OsString, UnitSpec)> {
    let kind = o
        .header
        .as_ref()
        .and_then(|h| serde_json::from_value::<OpHeader>(h.clone()).ok())
        .map(|h| h.kind);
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

impl Builder<'_> {
    fn bring_back(&mut self, from: OpId) -> Result<(), EngineError> {
        let Some(o) = self.s.ops.iter().find(|o| o.op == from).cloned() else {
            push_blocker(&mut self.blockers, Blocker::NotUndoable);
            return Ok(());
        };
        if o.end.is_none() {
            push_blocker(&mut self.blockers, Blocker::RecoveryNeeded);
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
            for slot in past_slots(&past) {
                match slot_rp(&slot).and_then(|rp| checks.get(&rp)) {
                    Some(restore::Check::Complete(_)) => {}
                    Some(restore::Check::Partial { have, total, .. }) => {
                        partial = true;
                        have_total = (*have, *total);
                    }
                    _ => any_missing = true,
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
        let fs = self.platform.fs.as_ref();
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
                let item = restore::describe(
                    fs,
                    &tgt,
                    target.clone(),
                    format!("{label}'s {}", target.display_lossy()),
                )?;
                d.items.push(item);
                d.steps.push(Step::Move {
                    from: target.clone(),
                    to: slot_placeholder(target.as_path()),
                    id: IdSource::Known(cur),
                    role: MoveRole::Aside,
                    link: None,
                });
                if let Some(l) = loss_for_file(target) {
                    loses.push(l);
                }
            }
            if let Some((slot, sid)) = slot_id {
                last_bring = Some(d.steps.len());
                d.steps.push(Step::Move {
                    from: slot,
                    to: target.clone(),
                    id: IdSource::Known(sid),
                    role: MoveRole::Restore,
                    link: None,
                });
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
                let ok = n
                    .target
                    .as_ref()
                    .is_some_and(|t| self.platform.identity.identity(t.as_path()).is_ok());
                if ok {
                    Some(past.p.clone())
                } else {
                    notes.push(Note::LinkTargetGone);
                    None
                }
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
                        let item = match restore::describe(
                            fs,
                            &self.s.accounts[j].p,
                            rel(&p_rel),
                            format!("{label}'s addon settings"),
                        ) {
                            Ok(i) => i,
                            Err(linkstone_core::CoreError::Unexpected { .. }) => {
                                self.not_included(j, ErrorCode::Unknown, Some(Note::LinksInside));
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
                        d.items.push(item);
                        if c.kind == Kind::RealWithContent {
                            loses.push(Loss::AddonSettings);
                        }
                        last_bring = Some(d.steps.len());
                        d.steps.push(Step::Move {
                            from: rel(&p_rel),
                            to: slot_placeholder(&p_rel),
                            id: IdSource::Known(id),
                            role: MoveRole::Aside,
                            link: None,
                        });
                    }
                    _ => {
                        let Some(l) = c.link() else { return Ok(None) };
                        let note = LinkNote {
                            stored: EncodedPath::new(&l.stored_target),
                            target: l.target_path.as_deref().map(EncodedPath::from),
                        };
                        d.removed.push(RemovedLinkNote {
                            at: rel(&p_rel),
                            stored_target: note.stored.clone(),
                            label: format!("{label}'s addon settings"),
                        });
                        last_bring = Some(d.steps.len());
                        d.steps.push(Step::Move {
                            from: rel(&p_rel),
                            to: rel(&park_rel),
                            id: IdSource::Known(l.identity),
                            role: MoveRole::Park,
                            link: Some(note.clone()),
                        });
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
                        d.steps.push(Step::Move {
                            from: slot.clone(),
                            to: rel(&p_rel),
                            id: IdSource::Known(sid),
                            role: MoveRole::Restore,
                            link: None,
                        });
                        d.steps.push(Step::VerifyMoved {
                            at: rel(&p_rel),
                            id: IdSource::Known(sid),
                        });
                        comes_back.push(Loss::AddonSettings);
                    }
                    PastP::Link(n) => {
                        let target = Target::Abs(n.target.clone().expect("checked above"));
                        to_main = self.s.main_id.is_some()
                            && self
                                .platform
                                .identity
                                .identity(n.target.as_ref().expect("checked").as_path())
                                .ok()
                                == self.s.main_id;
                        d.steps.push(Step::MakeLink {
                            temp: rel(&t_rel),
                            target: target.clone(),
                        });
                        last_bring = Some(d.steps.len());
                        d.steps.push(Step::Place {
                            temp: rel(&t_rel),
                            at: rel(&p_rel),
                            target: target.clone(),
                        });
                        d.steps.push(Step::Verify {
                            at: rel(&p_rel),
                            target,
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
                if matches!(st, Step::Verify { .. }) {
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

fn same_entries(a: &ManifestItem, b: &ManifestItem) -> bool {
    let set = |i: &ManifestItem| -> BTreeSet<(EncodedPath, String)> {
        i.entries
            .iter()
            .map(|e| (e.path.clone(), e.sha256.clone()))
            .collect()
    };
    set(a) == set(b)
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
