//! The primitive steps every operation is built from, and how each is done, probed on
//! disk and put back. Every step is journalled with an intent before and a done after
//! (I-4) by [`crate::runner`]; recovery uses [`probe`] only for the one step whose intent
//! has no done record, and [`undo`] is idempotent ("make it not done"), so recovery can
//! itself crash and run again (FAILURE-MODES section 4).
//!
//! Probes and put-back judge a step by its *source* and its own temp names, never by a
//! destination it does not own: a rename that failed because something appeared at the
//! destination did not happen, whatever is there (review M-1). A platform call cut off by
//! a power cut leaves only shapes recognised here: an empty folder or a partial file at
//! the step's own unique temp name (review M-2).
//!
//! Paths inside steps are relative to the version folder (UN-09) and stored losslessly
//! (A-08). Every path a step changes passes the version fence first.

use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use linkstone_core::CoreError;
use linkstone_core::journal::LINKSTONE_DIR;
use linkstone_core::model::{EncodedPath, short_path};
use linkstone_core::platform::denial::{self, Denial, DenialReason};
use linkstone_core::platform::{
    Attributes, FileIdentity, LinkKind, Node, Platform, PlatformError, PlatformErrorKind,
};
use linkstone_core::restore::{self, InnerLink, Manifest, RestorePoint, RestorePointId, Store};
use linkstone_core::walk;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::attention::{Attention, AttentionKind};
use crate::error::{EngineError, InUseCause};
use crate::fence::Fence;
use crate::input::SETTINGS;

/// Where a link points, or where a copy is read from: inside the version folder
/// (relative, preferred) or anywhere (absolute, as the platform reported it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "at", content = "path", rename_all = "camelCase")]
pub enum Target {
    Rel(EncodedPath),
    Abs(EncodedPath),
}

/// A link that is set aside, with what is needed to bring it back exactly (EX-05, EX-16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkNote {
    /// The target exactly as stored.
    pub stored: EncodedPath,
    /// The first hop as an openable absolute path, when there is one.
    pub target: Option<EncodedPath>,
    /// Junction or symbolic link, for exact re-creation.
    #[serde(default)]
    pub kind: Option<LinkKind>,
    /// The print name as stored.
    #[serde(default)]
    pub print: Option<EncodedPath>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MoveRole {
    /// Something replaced goes into a restore point.
    Aside,
    /// An old link is renamed beside P until the new link is in place.
    Park,
    /// The main's real folder moves to the new main (MC-01 step 2).
    Relocate,
    /// A verified temp file or copied folder is renamed into place.
    Install,
    /// Something comes back out of a restore point (bring back).
    Restore,
}

/// Where a move's expected identity comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", content = "value", rename_all = "camelCase")]
pub enum IdSource {
    Known(FileIdentity),
    /// The `id` in the output of an earlier step of the same unit.
    Step(usize),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Step {
    /// Section 4 S1, U1: the restore point folder, its manifest and text file, the list of
    /// links kept inside its items, and the folders its items need.
    MakeRestorePoint {
        manifest: Manifest,
        slots: Vec<EncodedPath>,
        #[serde(default)]
        links: Vec<InnerLink>,
    },
    /// An exclusive same-volume rename (S2, MC-01 step 2, U2, U3).
    Move {
        from: EncodedPath,
        to: EncodedPath,
        id: IdSource,
        role: MoveRole,
        link: Option<LinkNote>,
        /// The unit's restore point, where anything that appears at `from` while this
        /// move is being put back is set aside (M-1).
        #[serde(default)]
        rp: Option<RestorePointId>,
        /// CP-08: a read-only file the plan asked about and the user said "Replace it",
        /// with its attributes as planned. Only such a move may clear read-only: when
        /// the rename is refused (macOS refuses to rename a Locked file; Windows and
        /// Linux rename a read-only file as it is), read-only is cleared on the file
        /// itself and the rename tried again; the done record says so (`unlocked`).
        /// The file then stays unlocked in the restore point, so bring back and
        /// removing old restore points can move it. Putting the move back puts the
        /// read-only back (`Fs::restore_read_only`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unlock: Option<Attributes>,
        /// CP-08: a file the plan saw unlocked, which the user was therefore never asked
        /// about. If it is read-only (or Locked) when the move comes, someone locked it
        /// after the review: the move is refused and the change rolled back, rather than
        /// replacing a locked file without the user's word (a rename succeeds on a
        /// read-only file on Windows and Linux).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        refuse_read_only: bool,
    },
    /// Build a new link at the temporary name T (I-5, S3). `pin`: the identity the target
    /// (the main's settings folder) must have, as a plain folder inside the version (H-2).
    MakeLink {
        temp: EncodedPath,
        target: Target,
        #[serde(default)]
        pin: Option<FileIdentity>,
    },
    /// Re-create a recorded link exactly at T, its target need not exist (bring back).
    RecreateLink { temp: EncodedPath, note: LinkNote },
    /// Rename T onto P (S4). `link`: the new link's own identity, for a re-created link
    /// whose target may not resolve.
    Place {
        temp: EncodedPath,
        at: EncodedPath,
        target: Target,
        #[serde(default)]
        link: Option<IdSource>,
    },
    /// P resolves to the target by identity and lists (S5); with `pin`, the target is
    /// still that plain folder inside the version (H-2).
    Verify {
        at: EncodedPath,
        target: Target,
        #[serde(default)]
        pin: Option<FileIdentity>,
    },
    /// A re-created link at P stores exactly the recorded target (bring back). A different
    /// target is accepted only when step `from_step` (its re-creation) recorded that it
    /// fell back to a junction (second review N-11).
    VerifyLink {
        at: EncodedPath,
        stored: EncodedPath,
        #[serde(default)]
        from_step: Option<usize>,
    },
    /// Take a link found inside a folder out of it, through its own handle, before the
    /// folder moves into a restore point: restore points never hold links (second review
    /// N-1). Recorded exactly in `note`; put back by re-creating it at `temp` and renaming
    /// it into place.
    TakeOutLink {
        at: EncodedPath,
        temp: EncodedPath,
        note: LinkNote,
    },
    /// What came back has the identity it had in the restore point (U4).
    VerifyMoved { at: EncodedPath, id: IdSource },
    /// Remove a parked old link through its own handle (I-7). The done record says
    /// whether read-only was cleared on the link (PM-03).
    DropParked {
        park: EncodedPath,
        stored: EncodedPath,
    },
    /// A healthy link found on disk is adopted (EX-01). Changes nothing on disk.
    Adopt {
        at: EncodedPath,
        stored: EncodedPath,
        id: FileIdentity,
    },
    /// Write the main's file fresh to a temp name beside the target and verify it
    /// (CP-05, CP-09). A partial temp left by a power cut goes into `rp` (M-2).
    WriteTemp {
        temp: EncodedPath,
        source: EncodedPath,
        sha: String,
        #[serde(default)]
        rp: Option<RestorePointId>,
        /// Chosen settings (`docs/COPY-OPTIONS.md`): instead of a copy of `source`, the
        /// temp holds the merge of `source` (the main's `config-cache.wtf`) into
        /// `target` for these names, recomputed from both files now and refused unless
        /// it is exactly what was planned (`sha`).
        #[serde(default)]
        merge: Option<MergeSpec>,
    },
    /// A record only, no disk change (the C0 "planned" record of a copy).
    Mark { data: Value },
    /// Copy a folder, skipping links inside, into T as a real folder, and verify it
    /// (UN-04).
    CopyTree {
        source: Target,
        temp: EncodedPath,
        rp: RestorePointId,
    },
}

impl Step {
    pub fn name(&self) -> &'static str {
        match self {
            Step::MakeRestorePoint { .. } => "makeRestorePoint",
            Step::Move { .. } => "move",
            Step::MakeLink { .. } => "makeLink",
            Step::RecreateLink { .. } => "recreateLink",
            Step::Place { .. } => "place",
            Step::Verify { .. } => "verify",
            Step::VerifyLink { .. } => "verifyLink",
            Step::TakeOutLink { .. } => "takeOutLink",
            Step::VerifyMoved { .. } => "verifyMoved",
            Step::DropParked { .. } => "dropParked",
            Step::Adopt { .. } => "adopt",
            Step::WriteTemp { .. } => "writeTemp",
            Step::CopyTree { .. } => "copyTree",
            Step::Mark { .. } => "mark",
        }
    }

    /// Once done it cannot be put back.
    pub fn irreversible(&self) -> bool {
        matches!(self, Step::DropParked { .. })
    }
}

pub(crate) enum Probe {
    Done,
    NotDone,
}

#[derive(Debug)]
pub(crate) enum StepError {
    /// The step failed and changed nothing it could not put back.
    Failed(EngineError),
    /// What is on disk matches no expected state: stop, never guess (I-3, section 4.5).
    Unknown(Box<Attention>),
}

impl From<EngineError> for StepError {
    fn from(e: EngineError) -> Self {
        StepError::Failed(e)
    }
}
impl From<CoreError> for StepError {
    fn from(e: CoreError) -> Self {
        StepError::Failed(e.into())
    }
}
impl From<PlatformError> for StepError {
    fn from(e: PlatformError) -> Self {
        StepError::Failed(e.into())
    }
}

/// The kind a recorded link that names none is re-created as (records written before
/// kinds were recorded): a junction on Windows, a relative symlink elsewhere.
fn default_link_kind() -> LinkKind {
    if cfg!(windows) {
        LinkKind::Junction
    } else {
        LinkKind::Symlink { relative: true }
    }
}

fn unexpected(what: impl Into<String>) -> StepError {
    StepError::Failed(EngineError::Core(CoreError::Unexpected {
        what: what.into(),
    }))
}

/// CP-08: a file (not a folder) at `p` that is read-only or Locked now. Used only for a
/// move the plan made of a file it saw unlocked (`Step::Move::refuse_read_only`); an
/// unreadable file reads as not locked, and the move itself then fails as before.
pub(crate) fn locked_since_plan(fs: &dyn linkstone_core::platform::Fs, p: &Path) -> bool {
    fs.file_info(p)
        .is_ok_and(|i| !i.is_dir && !i.is_link && i.attributes.read_only)
}

/// That refusal (R5-1): `planChanged` for the account, with the path inside the version
/// folder only (it reaches the player's "Copy report", so no user or drive names).
pub(crate) fn locked_since_plan_error(from: &EncodedPath) -> EngineError {
    EngineError::LockedSincePlan {
        file: from.display_shown(),
    }
}

fn attention(kind: AttentionKind, path: &EncodedPath, other: Option<&EncodedPath>) -> StepError {
    StepError::Unknown(Box::new(Attention::new(kind, path, other)))
}

/// `WTF\Account\<x>\SavedVariables`.
fn is_settings(p: &EncodedPath) -> bool {
    p.as_path().file_name().is_some_and(|n| n == SETTINGS) && p.as_path().components().count() == 4
}

/// The kind of attention a two-places move gets.
fn two_places(from: &EncodedPath, to: &EncodedPath) -> StepError {
    let kind = if is_settings(from) || is_settings(to) {
        AttentionKind::SettingsInTwoPlaces
    } else {
        AttentionKind::CopiedFile {
            file: from
                .as_path()
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        }
    };
    attention(kind, from, Some(to))
}

fn under_linkstone(p: &EncodedPath) -> bool {
    matches!(p.as_path().components().next(), Some(Component::Normal(n)) if n == LINKSTONE_DIR)
}

/// Everything a step needs.
pub(crate) struct Ctx<'a> {
    pub platform: &'a Platform,
    pub fence: &'a Fence,
    pub store: &'a Store,
    pub retry: &'a [Duration],
    /// The `Linkstone` folder's identity when the run started; checked before every move
    /// into or out of a restore point, since a held lock does not stop a rename on every
    /// platform (L-8).
    pub linkstone_id: Option<FileIdentity>,
}

impl Ctx<'_> {
    pub fn version(&self) -> &Path {
        self.fence.version()
    }

    pub fn abs(&self, rel: &EncodedPath) -> PathBuf {
        self.version().join(rel.as_path())
    }

    pub fn target(&self, t: &Target) -> PathBuf {
        match t {
            Target::Rel(r) => self.abs(r),
            Target::Abs(a) => a.to_path_buf(),
        }
    }

    fn fenced(&self, p: &Path) -> Result<(), StepError> {
        self.fence
            .check(self.platform.fs.as_ref(), p)
            .map_err(StepError::Failed)
    }

    fn linkstone_ok(&self, rels: &[&EncodedPath]) -> Result<(), StepError> {
        if !rels.iter().any(|r| under_linkstone(r)) {
            return Ok(());
        }
        let Some(expected) = self.linkstone_id else {
            return Ok(());
        };
        let dir = self.version().join(LINKSTONE_DIR);
        match self.platform.identity.identity_no_follow(&dir) {
            Ok(id) if id == expected => Ok(()),
            _ => Err(StepError::Failed(EngineError::Core(
                CoreError::RestorePointsMoved,
            ))),
        }
    }

    /// PM-01: short retries with backoff on "in use", then the cause from the core's
    /// diagnosis (A-10).
    fn act<T>(
        &self,
        path: &Path,
        mut f: impl FnMut() -> Result<T, PlatformError>,
    ) -> Result<T, StepError> {
        let mut delays = self.retry.iter();
        loop {
            match f() {
                Err(e)
                    if matches!(
                        e.kind,
                        PlatformErrorKind::AccessDenied | PlatformErrorKind::SharingViolation
                    ) =>
                {
                    match delays.next() {
                        Some(d) => {
                            if !d.is_zero() {
                                std::thread::sleep(*d);
                            }
                        }
                        None => {
                            // explain is diagnose on Windows; on macOS it also tells the
                            // Locked flag, system protection and privacy protection apart.
                            let cause = match denial::explain(path) {
                                Ok(DenialReason::Diagnosed {
                                    denial: Denial::HeldBy { holders },
                                }) => InUseCause::ProgramsHaveFilesOpen {
                                    programs: holders.into_iter().map(|h| h.name).collect(),
                                },
                                Ok(DenialReason::Diagnosed {
                                    denial: Denial::ItemHeld,
                                }) => InUseCause::ItemHeld,
                                Ok(DenialReason::Diagnosed {
                                    denial: Denial::HeldUnnamed,
                                }) => InUseCause::HeldUnnamed,
                                Ok(DenialReason::Diagnosed {
                                    denial: Denial::NoPermission,
                                })
                                | Ok(DenialReason::OtherOwner { .. }) => InUseCause::NoPermission,
                                Ok(DenialReason::Locked { .. }) => InUseCause::Locked,
                                Ok(DenialReason::SystemProtected { .. }) => {
                                    InUseCause::SystemProtected
                                }
                                Ok(DenialReason::PrivacyProtected) => InUseCause::PrivacyProtected,
                                // Unknown, a cause a newer core adds, or the probe failing.
                                Ok(_) | Err(_) => match e.kind {
                                    PlatformErrorKind::SharingViolation => InUseCause::ItemHeld,
                                    _ => InUseCause::Unknown,
                                },
                            };
                            return Err(StepError::Failed(EngineError::InUse {
                                cause,
                                path: path.to_path_buf(),
                            }));
                        }
                    }
                }
                Err(e) => return Err(e.into()),
                Ok(v) => return Ok(v),
            }
        }
    }

    /// Identity of the object at `p` itself, `None` when nothing is there.
    fn id_at(&self, p: &Path) -> Result<Option<FileIdentity>, StepError> {
        match self.platform.identity.identity_no_follow(p) {
            Ok(id) => Ok(Some(id)),
            Err(e) if e.is_not_found() => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn node(&self, p: &Path) -> Result<Node, StepError> {
        Ok(self.platform.links.inspect(p)?)
    }

    /// H-2: the main's settings folder is still the plain folder the plan saw, inside the
    /// version folder by identity walk.
    fn pinned(&self, target: &Target, pin: FileIdentity) -> Result<(), StepError> {
        let t = self.target(target);
        let changed = || StepError::Failed(EngineError::MainFolderChanged { path: t.clone() });
        match self.node(&t)? {
            Node::Directory { identity, .. } if identity == pin => {}
            _ => return Err(changed()),
        }
        if self.fence.check(self.platform.fs.as_ref(), &t).is_err() {
            return Err(changed());
        }
        Ok(())
    }

    fn resolve_id(
        &self,
        src: IdSource,
        outs: &[Option<Value>],
        steps: &[Step],
    ) -> Result<Option<FileIdentity>, StepError> {
        match src {
            IdSource::Known(id) => Ok(Some(id)),
            IdSource::Step(k) => {
                if let Some(Some(out)) = outs.get(k)
                    && let Some(id) = out.get("id")
                    && let Ok(id) = serde_json::from_value::<FileIdentity>(id.clone())
                {
                    return Ok(Some(id));
                }
                // The producing step's done record is missing (a crash right after it):
                // its item, found by its own unique temp name, is the one.
                match steps.get(k) {
                    Some(Step::WriteTemp { temp, .. })
                    | Some(Step::CopyTree { temp, .. })
                    | Some(Step::RecreateLink { temp, .. }) => self.id_at(&self.abs(temp)),
                    _ => Ok(None),
                }
            }
        }
    }

    fn point(&self, id: &RestorePointId) -> Result<RestorePoint, StepError> {
        let path = self.store.root().join(id.as_str());
        let info = self.platform.fs.file_info(&path)?;
        Ok(RestorePoint {
            id: id.clone(),
            path,
            identity: info.identity,
        })
    }

    fn sha_of(&self, p: &Path) -> Result<String, StepError> {
        Ok(self.platform.fs.hash_file(p)?.sha256)
    }

    /// Re-create a recorded link at `temp` and rename it onto `at` (idempotent): the way
    /// a link taken out of a folder is put back.
    fn bring_link(
        &self,
        temp: &EncodedPath,
        at: &EncodedPath,
        note: &LinkNote,
    ) -> Result<(), StepError> {
        let fs = self.platform.fs.as_ref();
        let links = self.platform.links.as_ref();
        let (t, a) = (self.abs(temp), self.abs(at));
        self.fenced(&t)?;
        self.fenced(&a)?;
        match self.node(&a)? {
            Node::DirLink(l) if l.stored_target == note.stored.as_os_str() => {
                if let Node::DirLink(tl) = self.node(&t)? {
                    self.act(&t, || links.remove_dir_link(&t, &tl.stored_target))?;
                }
                return Ok(());
            }
            Node::Absent => {}
            _ => return Err(attention(AttentionKind::Changed, at, None)),
        }
        match self.node(&t)? {
            Node::DirLink(_) => {}
            Node::Absent => recreate(self, &t, note)?,
            Node::Directory { .. } if self.is_empty_dir(&t)? => {
                self.remove_torn_folder(&t, temp)?;
                recreate(self, &t, note)?;
            }
            _ => return Err(attention(AttentionKind::UnexpectedTempItem, temp, None)),
        }
        self.act(&t, || fs.move_exclusive(&t, &a))?;
        Ok(())
    }

    /// Note, in the restore point, the links that were inside something set aside.
    fn note_appeared(
        &self,
        rp: &RestorePointId,
        what: &EncodedPath,
        inside: &[crate::content::Inside],
    ) -> Result<(), StepError> {
        let point = self.point(rp)?;
        let key = restore::sha256_hex(what.display_lossy().as_bytes());
        let file = point.path.join(format!("appeared-{}.json", &key[..12]));
        if self.id_at(&file)?.is_some() {
            return Ok(());
        }
        let list: Vec<InnerLink> = inside.iter().map(|l| l.inner(what)).collect();
        let bytes = serde_json::to_vec_pretty(&json!({ "item": what, "links": list }))
            .map_err(|e| unexpected(e.to_string()))?;
        self.fenced(&file)?;
        self.platform.fs.write_new_file(&file, &bytes)?;
        Ok(())
    }

    /// Move an item at one of this step's own temp names, or something that appeared in
    /// the way, into the restore point under `<original> (<why>)`, never deleting it.
    fn set_aside(
        &self,
        rp: &RestorePointId,
        what: &EncodedPath,
        why: &str,
    ) -> Result<(), StepError> {
        let fs = self.platform.fs.as_ref();
        let point = self.point(rp)?;
        let mut name = what
            .as_path()
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_default();
        name.push(format!(" ({why})"));
        let original = what.as_path().with_file_name(&name);
        let from = self.abs(what);
        match self.node(&from)? {
            // A link appeared: moved aside beside itself as a link object, never followed,
            // and noted in the restore point (second review N-5). Restore points never hold
            // links (N-1).
            Node::DirLink(l) | Node::FileLink(l) => {
                let top = crate::content::Inside {
                    rel: EncodedPath::new(""),
                    dir_link: true,
                    info: l,
                };
                self.note_appeared(rp, what, &[top])?;
                let beside = self.abs(&EncodedPath::from(original.as_path()));
                self.fenced(&from)?;
                self.fenced(&beside)?;
                self.act(&from, || fs.move_exclusive(&from, &beside))?;
                return Ok(());
            }
            // A folder: links inside are recorded, then taken out, before it moves.
            Node::Directory { .. } => {
                let d = crate::content::describe(
                    fs,
                    self.platform.links.as_ref(),
                    &from,
                    what.clone(),
                    String::new(),
                    false,
                )
                .map_err(StepError::from)?;
                if d.inside.iter().any(|l| !l.dir_link) {
                    return Err(attention(AttentionKind::Changed, what, None));
                }
                if !d.inside.is_empty() {
                    self.note_appeared(rp, what, &d.inside)?;
                    for l in &d.inside {
                        let at = from.join(l.rel.as_path());
                        self.fenced(&at)?;
                        self.act(&at, || {
                            self.platform
                                .links
                                .remove_dir_link(&at, &l.info.stored_target)
                        })?;
                    }
                }
            }
            _ => {}
        }
        let slot = self
            .store
            .prepare_item(fs, self.platform.links.as_ref(), &point, &original)?;
        self.fenced(&from)?;
        self.fenced(&slot)?;
        self.linkstone_ok(&[&EncodedPath::from(Path::new(LINKSTONE_DIR))])?;
        self.act(&from, || fs.move_exclusive(&from, &slot))?;
        Ok(())
    }

    /// An empty plain folder at one of this step's own temp names: what a link creation
    /// cut off between making the folder and writing its reparse data leaves (M-2).
    /// If something appeared in it meanwhile (Finder's `.DS_Store` on macOS), the folder
    /// is left as it is and reported, never emptied (I-11).
    fn remove_torn_folder(&self, p: &Path, temp: &EncodedPath) -> Result<(), StepError> {
        let info = self.platform.fs.file_info(p)?;
        self.fenced(p)?;
        match self.platform.fs.remove_own_empty_dir(p, info.identity) {
            Err(e) if e.kind == PlatformErrorKind::DirectoryNotEmpty => {
                Err(attention(AttentionKind::UnexpectedTempItem, temp, None))
            }
            other => Ok(other?),
        }
    }

    fn is_empty_dir(&self, p: &Path) -> Result<bool, StepError> {
        Ok(self.platform.fs.read_dir(p)?.is_empty())
    }

    /// Empty but for the system's litter (Finder's `.DS_Store` on macOS).
    fn is_empty_but_litter(&self, p: &Path) -> Result<bool, StepError> {
        let fs = self.platform.fs.as_ref();
        Ok(fs.read_dir(p)?.iter().all(|e| {
            e.kind == linkstone_core::platform::EntryKind::File && fs.is_system_litter(&e.name)
        }))
    }

    /// The item at `p` carries the macOS Locked flag (or the test kit's fake of it).
    pub(crate) fn is_locked(&self, p: &Path) -> bool {
        self.platform
            .fs
            .file_info(p)
            .is_ok_and(|i| i.attributes.lock_flags != 0)
    }

    /// Putting back a link creation: a torn folder at this step's own temp name is
    /// removed when empty. One that holds Finder's litter or is Locked is left where it
    /// is, never emptied or unlocked (I-11): the start-up tidy (EX-18) moves it into a
    /// restore point, or reports it if it cannot. Undo then carries on, so it never
    /// leaves the version stuck.
    fn undo_torn_folder(&self, p: &Path) -> Result<(), StepError> {
        let info = self.platform.fs.file_info(p)?;
        self.fenced(p)?;
        match self.platform.fs.remove_own_empty_dir(p, info.identity) {
            Err(e) if e.kind == PlatformErrorKind::DirectoryNotEmpty => Ok(()),
            Err(e) if e.kind == PlatformErrorKind::AccessDenied && self.is_locked(p) => Ok(()),
            other => Ok(other?),
        }
    }
}

/// Do the step. Returns what its done record should hold.
pub(crate) fn run(
    ctx: &Ctx,
    steps: &[Step],
    i: usize,
    outs: &[Option<Value>],
) -> Result<Value, StepError> {
    let fs = ctx.platform.fs.as_ref();
    let links = ctx.platform.links.as_ref();
    match &steps[i] {
        Step::MakeRestorePoint {
            manifest,
            slots,
            links: inner,
        } => {
            let path = ctx.store.root().join(manifest.id.as_str());
            ctx.fenced(&path)?;
            ctx.linkstone_ok(&[&EncodedPath::from(Path::new(LINKSTONE_DIR))])?;
            let point = if inner.is_empty() {
                ctx.store.create(fs, manifest)?
            } else {
                make_point_with_links(ctx, manifest, inner)?
            };
            for slot in slots {
                ctx.store.prepare_item(fs, links, &point, slot.as_path())?;
            }
            Ok(json!({ "id": point.identity }))
        }
        Step::Move {
            from,
            to,
            id,
            unlock,
            refuse_read_only,
            ..
        } => {
            // CP-08: a move either may unlock (agreed) or must refuse a lock, never both.
            debug_assert!(
                !(unlock.is_some() && *refuse_read_only),
                "a move both unlocks and refuses read-only: {from:?}"
            );
            let (f, t) = (ctx.abs(from), ctx.abs(to));
            ctx.fenced(&f)?;
            ctx.fenced(&t)?;
            ctx.linkstone_ok(&[from, to])?;
            let expected = ctx.resolve_id(*id, outs, steps)?;
            let found = ctx.id_at(&f)?;
            let Some(x) = expected.filter(|_| found == expected) else {
                return Err(unexpected(format!(
                    "{} is not what the plan expected",
                    from.display_shown()
                )));
            };
            if *refuse_read_only && locked_since_plan(fs, &f) {
                return Err(StepError::Failed(locked_since_plan_error(from)));
            }
            let mut unlocked = false;
            match unlock.map(|_| fs.move_exclusive(&f, &t)) {
                None => ctx.act(&f, || fs.move_exclusive(&f, &t))?,
                Some(Ok(())) => {}
                Some(Err(e)) if e.kind == PlatformErrorKind::AccessDenied => {
                    unlocked = ctx.act(&f, || fs.clear_read_only(&f, x))?;
                    ctx.act(&f, || fs.move_exclusive(&f, &t))?;
                }
                Some(Err(_)) => ctx.act(&f, || fs.move_exclusive(&f, &t))?,
            }
            if let Some(parent) = t.parent() {
                fs.sync_dir(parent)?;
            }
            Ok(if unlocked {
                json!({ "unlocked": true })
            } else {
                json!({})
            })
        }
        Step::MakeLink { temp, target, pin } => {
            let t = ctx.abs(temp);
            ctx.fenced(&t)?;
            if let Some(pin) = pin {
                ctx.pinned(target, *pin)?;
            }
            let target = ctx.target(target);
            let created = ctx.act(&t, || links.create_dir_link(&t, &target))?;
            Ok(json!({
                "id": created.link_identity,
                "linkId": created.link_identity,
                "stored": EncodedPath::from(created.stored_target),
            }))
        }
        Step::RecreateLink { temp, note } => {
            let t = ctx.abs(temp);
            ctx.fenced(&t)?;
            let kind = note.kind.unwrap_or_else(default_link_kind);
            let print = note.print.as_ref().map(EncodedPath::as_os_str);
            match links.recreate_dir_link(&t, kind, note.stored.as_os_str(), print) {
                Ok(r) => Ok(json!({ "id": r.link_identity, "linkId": r.link_identity })),
                // Retried and diagnosed like a move (on Unix a folder the user may not
                // write refuses the new link itself).
                Err(e)
                    if matches!(
                        e.kind,
                        PlatformErrorKind::AccessDenied | PlatformErrorKind::SharingViolation
                    ) =>
                {
                    let r = ctx.act(&t, || {
                        links.recreate_dir_link(&t, kind, note.stored.as_os_str(), print)
                    })?;
                    Ok(json!({ "id": r.link_identity, "linkId": r.link_identity }))
                }
                // EX-13: a directory symbolic link cannot be made without Developer Mode;
                // it comes back as a junction to the same folder, when that folder exists.
                Err(e) if e.kind == PlatformErrorKind::Unsupported => {
                    let Some(target) = note.target.as_ref() else {
                        return Err(e.into());
                    };
                    let created = ctx.act(&t, || links.create_dir_link(&t, target.as_path()))?;
                    Ok(json!({
                        "id": created.link_identity,
                        "linkId": created.link_identity,
                        "fallback": "junction",
                        "stored": EncodedPath::from(created.stored_target),
                    }))
                }
                Err(e) => Err(e.into()),
            }
        }
        Step::Place { temp, at, .. } => {
            let (t, a) = (ctx.abs(temp), ctx.abs(at));
            ctx.fenced(&t)?;
            ctx.fenced(&a)?;
            if !matches!(ctx.node(&t)?, Node::DirLink(_)) {
                return Err(unexpected(format!(
                    "{} is not the new link",
                    temp.display_shown()
                )));
            }
            ctx.act(&t, || fs.move_exclusive(&t, &a))?;
            if let Some(parent) = a.parent() {
                fs.sync_dir(parent)?;
            }
            Ok(json!({}))
        }
        Step::Verify { at, target, pin } => {
            let (a, t) = (ctx.abs(at), ctx.target(target));
            if let Some(pin) = pin {
                ctx.pinned(target, *pin)?;
            }
            let idp = ctx.platform.identity.as_ref();
            let reached = idp.identity(&a).ok();
            let ok = reached.is_some()
                && reached == idp.identity(&t).ok()
                && pin.is_none_or(|p| reached == Some(p))
                && fs.read_dir(&a).is_ok();
            if ok {
                Ok(json!({}))
            } else {
                Err(unexpected(format!(
                    "{} does not reach the main's settings",
                    at.display_shown()
                )))
            }
        }
        Step::VerifyLink {
            at,
            stored,
            from_step,
        } => {
            let fell_back = from_step
                .and_then(|k| outs.get(k))
                .and_then(Option::as_ref)
                .is_some_and(|o| o.get("fallback").is_some());
            match ctx.node(&ctx.abs(at))? {
                Node::DirLink(l) if l.stored_target == stored.as_os_str() => Ok(json!({})),
                Node::DirLink(_) if fell_back => Ok(json!({ "fallback": "junction" })),
                _ => Err(unexpected(format!(
                    "{} did not come back as recorded",
                    at.display_shown()
                ))),
            }
        }
        Step::TakeOutLink { at, note, .. } => {
            let a = ctx.abs(at);
            ctx.fenced(&a)?;
            match ctx.node(&a)? {
                Node::DirLink(l) if l.stored_target == note.stored.as_os_str() => {}
                _ => {
                    return Err(unexpected(format!(
                        "{} changed since the plan",
                        at.display_shown()
                    )));
                }
            }
            let removed = ctx.act(&a, || links.remove_dir_link(&a, note.stored.as_os_str()))?;
            Ok(json!({ "clearedReadOnly": removed.cleared_read_only }))
        }
        Step::VerifyMoved { at, id } => {
            let expected = ctx.resolve_id(*id, outs, steps)?;
            let found = ctx.id_at(&ctx.abs(at))?;
            if expected.is_some() && found == expected {
                Ok(json!({}))
            } else {
                Err(unexpected(format!(
                    "{} did not come back as expected",
                    at.display_shown()
                )))
            }
        }
        Step::DropParked { park, stored } => {
            let p = ctx.abs(park);
            ctx.fenced(&p)?;
            let removed = ctx.act(&p, || links.remove_dir_link(&p, stored.as_os_str()))?;
            Ok(json!({ "clearedReadOnly": removed.cleared_read_only }))
        }
        Step::Adopt { .. } | Step::Mark { .. } => Ok(json!({})),
        Step::WriteTemp {
            temp,
            source,
            sha,
            merge: Some(spec),
            ..
        } => {
            let (t, s) = (ctx.abs(temp), ctx.abs(source));
            ctx.fenced(&t)?;
            let main = read_settings(fs, &s)?;
            let target = read_settings(fs, &ctx.abs(&spec.target))?;
            let names: Vec<&str> = spec.names.iter().map(String::as_str).collect();
            let merged = crate::settings::merge(main.as_deref(), target.as_deref(), &names);
            if merged.refused {
                return Err(unexpected("the merged settings file failed its check"));
            }
            if restore::sha256_hex(&merged.bytes) != *sha {
                return Err(unexpected("the settings files changed since the plan"));
            }
            // Retried and diagnosed like a move: on Unix a folder the user may not write
            // refuses the new file itself (Windows never refuses a new name for a held
            // file).
            let id = ctx.act(&t, || fs.write_new_file(&t, &merged.bytes))?;
            if ctx.sha_of(&t)? != *sha {
                fs.remove_own_file(&t, id)?;
                return Err(unexpected("the merged settings file did not verify"));
            }
            Ok(json!({ "id": id }))
        }
        Step::WriteTemp {
            temp, source, sha, ..
        } => {
            let (t, s) = (ctx.abs(temp), ctx.abs(source));
            ctx.fenced(&t)?;
            // Streamed, written fresh (CP-09); the digest is of what was written.
            let copied = ctx.act(&t, || fs.copy_file_fresh(&s, &t))?;
            // CP-05: the temp holds exactly the main's bytes as planned.
            if copied.digest.sha256 != *sha {
                fs.remove_own_file(&t, copied.identity)?;
                return Err(unexpected("the main's file changed since the plan"));
            }
            Ok(json!({ "id": copied.identity }))
        }
        Step::CopyTree { source, temp, .. } => {
            let (src, t) = (ctx.target(source), ctx.abs(temp));
            ctx.fenced(&t)?;
            let dir_id = ctx.act(&t, || fs.create_dir(&t))?;
            let entries = walk::walk(fs, &src)?;
            let mut hashes = Vec::new();
            let mut skipped = 0u64;
            let mut bytes_total = 0u64;
            for e in &entries {
                match e.kind {
                    linkstone_core::platform::EntryKind::Directory => {
                        fs.create_dir(&t.join(&e.rel))?;
                    }
                    // Finder's litter (macOS) is not settings: never copied.
                    linkstone_core::platform::EntryKind::File if walk::is_litter(fs, e) => {}
                    linkstone_core::platform::EntryKind::File => {
                        let c = fs.copy_file_fresh(&src.join(&e.rel), &t.join(&e.rel))?;
                        bytes_total += c.digest.len;
                        hashes.push((e.rel.clone(), c.digest.sha256));
                    }
                    linkstone_core::platform::EntryKind::Link => skipped += 1,
                }
            }
            // UN-04: verify count, bytes and hashes of the copy.
            let copied = walk::content_totals(fs, &walk::walk(fs, &t)?);
            if copied.files != hashes.len() as u64 || copied.bytes != bytes_total {
                return Err(unexpected("the copied folder did not verify"));
            }
            // Each file's digest was taken while it was written (copy_file_fresh); the
            // walk above checks that every one is there with its size.
            Ok(json!({
                "id": dir_id,
                "files": hashes.len(),
                "bytes": bytes_total,
                "skippedLinks": skipped,
            }))
        }
    }
}

/// Whether the step happened, judged from disk. Only used for a step whose intent has
/// no done record. A state that matches neither answer is [`StepError::Unknown`].
pub(crate) fn probe(
    ctx: &Ctx,
    steps: &[Step],
    i: usize,
    outs: &[Option<Value>],
) -> Result<Probe, StepError> {
    match &steps[i] {
        Step::MakeRestorePoint { manifest, .. } => {
            let path = ctx.store.root().join(manifest.id.as_str());
            Ok(match ctx.node(&path)? {
                Node::Absent => Probe::NotDone,
                _ => Probe::Done,
            })
        }
        Step::Move { from, to, id, .. } => {
            let expected = ctx.resolve_id(*id, outs, steps)?;
            let f = ctx.id_at(&ctx.abs(from))?;
            let t = ctx.id_at(&ctx.abs(to))?;
            match (expected, f, t) {
                // N3-9: an interrupted fallback move (see `drop_second_name`): not done.
                (Some(x), Some(a), Some(b)) if a == x && b == x => {
                    drop_second_name(ctx, to, x)?;
                    Ok(Probe::NotDone)
                }
                // The source still holds the item: not moved, whatever is at the
                // destination (it is never ours to judge by).
                (Some(x), Some(a), _) if a == x => Ok(Probe::NotDone),
                (Some(x), _, Some(b)) if b == x => Ok(Probe::Done),
                // The item that should move was never made (its producer was put back).
                (None, None, None) => Ok(Probe::NotDone),
                _ => Err(two_places(from, to)),
            }
        }
        Step::MakeLink { temp, .. } | Step::RecreateLink { temp, .. } => {
            let t = ctx.abs(temp);
            match ctx.node(&t)? {
                Node::Absent => Ok(Probe::NotDone),
                Node::DirLink(_) => Ok(Probe::Done),
                Node::Directory { .. } if ctx.is_empty_dir(&t)? => Ok(Probe::NotDone),
                _ => Err(attention(AttentionKind::UnexpectedTempItem, temp, None)),
            }
        }
        Step::Place {
            temp,
            at,
            target,
            link,
        } => {
            let t = ctx.node(&ctx.abs(temp))?;
            let a = ctx.node(&ctx.abs(at))?;
            let link_id = match link {
                Some(src) => ctx.resolve_id(*src, outs, steps)?,
                None => None,
            };
            let target_id = ctx.platform.identity.identity(&ctx.target(target)).ok();
            match (t, a) {
                (Node::DirLink(_), _) => Ok(Probe::NotDone),
                (Node::Absent, Node::DirLink(l))
                    if (link_id.is_some() && Some(l.identity) == link_id)
                        || (link.is_none()
                            && target_id.is_some()
                            && l.resolves_to.ok() == target_id) =>
                {
                    Ok(Probe::Done)
                }
                _ => Err(attention(AttentionKind::Changed, at, Some(temp))),
            }
        }
        Step::Verify { .. } | Step::VerifyMoved { .. } | Step::VerifyLink { .. } => {
            Ok(Probe::NotDone)
        }
        Step::TakeOutLink { at, note, .. } => match ctx.node(&ctx.abs(at))? {
            Node::Absent => Ok(Probe::Done),
            Node::DirLink(l) if l.stored_target == note.stored.as_os_str() => Ok(Probe::NotDone),
            _ => Err(attention(AttentionKind::Changed, at, None)),
        },
        Step::DropParked { park, stored } => match ctx.node(&ctx.abs(park))? {
            Node::Absent => Ok(Probe::Done),
            Node::DirLink(l) if l.stored_target == stored.as_os_str() => Ok(Probe::NotDone),
            _ => Err(attention(AttentionKind::UnexpectedTempItem, park, None)),
        },
        Step::Adopt { .. } | Step::Mark { .. } => Ok(Probe::Done),
        Step::WriteTemp { temp, .. } | Step::CopyTree { temp, .. } => {
            Ok(match ctx.id_at(&ctx.abs(temp))? {
                None => Probe::NotDone,
                Some(_) => Probe::Done,
            })
        }
    }
}

/// Make the step not done, whatever part of it happened. Idempotent.
/// N3-9: on a volume without an exclusive rename the core moves a file or link by
/// linking it at its new name, then removing the old one. Interrupted in between, both
/// names are one object (folders cannot be hard-linked, so this is never a folder). The
/// new name is this step's own destination, recorded in its intent: it is removed by
/// identity, so a restore point never shares a file with the live folder.
fn drop_second_name(ctx: &Ctx, to: &EncodedPath, x: FileIdentity) -> Result<(), StepError> {
    let dest = ctx.abs(to);
    ctx.fenced(&dest)?;
    ctx.platform.fs.remove_own_file(&dest, x)?;
    Ok(())
}

/// CP-08: after a move of a file the user agreed to replace is put back, the read-only
/// it had (`before`, as planned) goes back on it, if the move cleared it: by its done
/// record, or with none (stopped part-way) when the file was read-only as planned and is
/// not now. Never adds what it did not have. A failure leaves the file unlocked and is
/// not an error: the file itself is back, only its read-only is not.
fn put_back_read_only(
    ctx: &Ctx,
    at: &Path,
    x: FileIdentity,
    before: Option<&Attributes>,
    done: Option<&Value>,
) {
    let Some(before) = before else {
        return;
    };
    let fs = ctx.platform.fs.as_ref();
    let cleared = match done {
        Some(o) => o.get("unlocked").and_then(Value::as_bool) == Some(true),
        None => {
            before.read_only
                && fs
                    .file_info(at)
                    .is_ok_and(|i| i.identity == x && !i.attributes.read_only)
        }
    };
    if cleared && ctx.fenced(at).is_ok() {
        let _ = fs.restore_read_only(at, x, before);
    }
}

pub(crate) fn undo(
    ctx: &Ctx,
    steps: &[Step],
    i: usize,
    outs: &[Option<Value>],
) -> Result<(), StepError> {
    let fs = ctx.platform.fs.as_ref();
    let links = ctx.platform.links.as_ref();
    match &steps[i] {
        // A restore point is never removed; an unused one is marked abandoned by the
        // journal (section 4 S1).
        Step::MakeRestorePoint { .. }
        | Step::Verify { .. }
        | Step::VerifyLink { .. }
        | Step::VerifyMoved { .. }
        | Step::Adopt { .. }
        | Step::Mark { .. } => Ok(()),
        Step::Move {
            from,
            to,
            id,
            rp,
            unlock,
            ..
        } => {
            let (f, t) = (ctx.abs(from), ctx.abs(to));
            let expected = ctx.resolve_id(*id, outs, steps)?;
            let at_from = ctx.id_at(&f)?;
            let at_to = ctx.id_at(&t)?;
            let done = outs.get(i).and_then(Option::as_ref);
            match (expected, at_from, at_to) {
                // N3-9: an interrupted fallback move left one object at both names: the
                // destination name goes, the source keeps it.
                (Some(x), Some(a), Some(b)) if a == x && b == x => {
                    drop_second_name(ctx, to, x)?;
                    put_back_read_only(ctx, &f, x, unlock.as_ref(), done);
                    Ok(())
                }
                // Never moved: the source holds it. Whatever is at the destination is not
                // ours (M-1). Read-only may have been cleared before the rename failed.
                (Some(x), Some(a), _) if a == x => {
                    put_back_read_only(ctx, &f, x, unlock.as_ref(), done);
                    Ok(())
                }
                (Some(x), from_now, Some(b)) if b == x => {
                    if from_now.is_some() {
                        // Something appeared where ours must go back (the game, another
                        // tool). Set it aside, never over it: a file or folder into the
                        // restore point (links inside taken out first), a link beside
                        // itself as a link object (second review N-1, N-5).
                        match (rp, ctx.node(&f)?) {
                            (
                                Some(rp),
                                Node::Directory { .. }
                                | Node::File { .. }
                                | Node::DirLink(_)
                                | Node::FileLink(_),
                            ) => ctx.set_aside(rp, from, "appeared during the change")?,
                            _ => return Err(two_places(from, to)),
                        }
                    }
                    ctx.fenced(&f)?;
                    ctx.fenced(&t)?;
                    ctx.linkstone_ok(&[from, to])?;
                    ctx.act(&t, || fs.move_exclusive(&t, &f))?;
                    if let Some(parent) = f.parent() {
                        fs.sync_dir(parent)?;
                    }
                    put_back_read_only(ctx, &f, x, unlock.as_ref(), done);
                    Ok(())
                }
                (None, None, None) => Ok(()),
                _ => Err(two_places(from, to)),
            }
        }
        Step::MakeLink { temp, target, .. } => {
            let t = ctx.abs(temp);
            match ctx.node(&t)? {
                Node::Absent => Ok(()),
                Node::DirLink(l) => {
                    // Ours: the name carries this operation's ID, creation never carries
                    // on over an existing name (A-04), and the identity or target match.
                    let recorded = outs
                        .get(i)
                        .and_then(Option::as_ref)
                        .and_then(|o| o.get("linkId"))
                        .and_then(|v| serde_json::from_value::<FileIdentity>(v.clone()).ok());
                    let target_id = ctx.platform.identity.identity(&ctx.target(target)).ok();
                    let ours = match recorded {
                        Some(r) => r == l.identity,
                        None => target_id.is_none() || l.resolves_to.ok() == target_id,
                    };
                    if !ours {
                        return Err(attention(AttentionKind::UnexpectedTempItem, temp, None));
                    }
                    ctx.fenced(&t)?;
                    ctx.act(&t, || links.remove_dir_link(&t, &l.stored_target))?;
                    Ok(())
                }
                Node::Directory { .. } if ctx.is_empty_but_litter(&t)? => ctx.undo_torn_folder(&t),
                _ => Err(attention(AttentionKind::UnexpectedTempItem, temp, None)),
            }
        }
        Step::RecreateLink { temp, .. } => {
            let t = ctx.abs(temp);
            match ctx.node(&t)? {
                Node::Absent => Ok(()),
                Node::DirLink(l) => {
                    let recorded = outs
                        .get(i)
                        .and_then(Option::as_ref)
                        .and_then(|o| o.get("linkId"))
                        .and_then(|v| serde_json::from_value::<FileIdentity>(v.clone()).ok());
                    if recorded.is_some_and(|r| r != l.identity) {
                        return Err(attention(AttentionKind::UnexpectedTempItem, temp, None));
                    }
                    ctx.fenced(&t)?;
                    ctx.act(&t, || links.remove_dir_link(&t, &l.stored_target))?;
                    Ok(())
                }
                Node::Directory { .. } if ctx.is_empty_but_litter(&t)? => ctx.undo_torn_folder(&t),
                _ => Err(attention(AttentionKind::UnexpectedTempItem, temp, None)),
            }
        }
        Step::Place {
            temp,
            at,
            target,
            link,
        } => {
            let (t, a) = (ctx.abs(temp), ctx.abs(at));
            let link_id = match link {
                Some(src) => ctx.resolve_id(*src, outs, steps)?,
                None => None,
            };
            let target_id = ctx.platform.identity.identity(&ctx.target(target)).ok();
            match (ctx.node(&t)?, ctx.node(&a)?) {
                // Not placed: the new link is still at T, whatever is at P.
                (Node::DirLink(_), _) => Ok(()),
                (Node::Absent, Node::DirLink(l))
                    if (link_id.is_some() && Some(l.identity) == link_id)
                        || (link.is_none()
                            && target_id.is_some()
                            && l.resolves_to.ok() == target_id) =>
                {
                    ctx.fenced(&t)?;
                    ctx.fenced(&a)?;
                    ctx.act(&a, || fs.move_exclusive(&a, &t))?;
                    Ok(())
                }
                (Node::Absent, Node::Absent) => Ok(()),
                _ => Err(attention(AttentionKind::Changed, at, Some(temp))),
            }
        }
        Step::DropParked { park, stored } => match ctx.node(&ctx.abs(park))? {
            Node::DirLink(l) if l.stored_target == stored.as_os_str() => Ok(()),
            _ => Err(attention(AttentionKind::OldLinkGone, park, None)),
        },
        Step::TakeOutLink { at, temp, note } => ctx.bring_link(temp, at, note),
        Step::WriteTemp { temp, sha, rp, .. } => {
            let t = ctx.abs(temp);
            let Some(found) = ctx.id_at(&t)? else {
                return Ok(());
            };
            let recorded = outs
                .get(i)
                .and_then(Option::as_ref)
                .and_then(|o| o.get("id"))
                .and_then(|v| serde_json::from_value::<FileIdentity>(v.clone()).ok());
            let whole = match recorded {
                Some(r) => r == found,
                None => ctx.sha_of(&t)? == *sha,
            };
            if whole {
                ctx.fenced(&t)?;
                match fs.remove_own_file(&t, found) {
                    // Locked (macOS) after it was written: left in place, never unlocked;
                    // the start-up tidy (EX-18) reports it. Never leaves the version stuck.
                    Err(e) if e.kind == PlatformErrorKind::AccessDenied && ctx.is_locked(&t) => {}
                    r => r?,
                }
                return Ok(());
            }
            // A partial write cut off by a power cut (M-2): kept, never deleted.
            match rp {
                Some(rp) => ctx.set_aside(rp, temp, "unfinished copy"),
                None => Err(attention(AttentionKind::UnexpectedTempItem, temp, None)),
            }
        }
        Step::CopyTree { temp, rp, .. } => {
            let t = ctx.abs(temp);
            match ctx.node(&t)? {
                Node::Absent => Ok(()),
                // UN-04: an unfinished copy is moved into the restore point, never
                // deleted.
                Node::Directory { .. } => ctx.set_aside(rp, temp, "unfinished copy"),
                _ => Err(attention(AttentionKind::UnexpectedTempItem, temp, None)),
            }
        }
    }
}

/// Re-create a recorded link exactly at `t` (EX-13: a directory symbolic link that cannot
/// be made comes back as a junction to the same folder, when that folder exists).
fn recreate(ctx: &Ctx, t: &Path, note: &LinkNote) -> Result<(), StepError> {
    let links = ctx.platform.links.as_ref();
    let kind = note.kind.unwrap_or_else(default_link_kind);
    let print = note.print.as_ref().map(EncodedPath::as_os_str);
    match links.recreate_dir_link(t, kind, note.stored.as_os_str(), print) {
        Ok(_) => Ok(()),
        Err(e) if e.kind == PlatformErrorKind::Unsupported => match note.target.as_ref() {
            Some(target) => {
                ctx.act(t, || links.create_dir_link(t, target.as_path()))?;
                Ok(())
            }
            None => Err(e.into()),
        },
        Err(e) => Err(e.into()),
    }
}

/// The list of links taken out of a restore point's items (N-1), in the core's
/// `LinkList` format, written beside the manifest. A restore point holds no links.
pub const LINKS_TAKEN_OUT_FILE: &str = "links-taken-out.json";

/// The links-taken-out list of a restore point: `Ok(None)` when it has none.
pub(crate) fn read_links_taken_out(
    fs: &dyn linkstone_core::platform::Fs,
    store: &Store,
    id: &RestorePointId,
) -> Result<Option<Vec<InnerLink>>, String> {
    let path = store.root().join(id.as_str()).join(LINKS_TAKEN_OUT_FILE);
    match fs.read_own_file(&path) {
        Ok(bytes) => match serde_json::from_slice::<linkstone_core::restore::LinkList>(&bytes) {
            Ok(l) if &l.id == id => Ok(Some(l.links)),
            Ok(l) => Err(format!("the list names {}", l.id)),
            Err(e) => Err(e.to_string()),
        },
        Err(e) if e.is_not_found() => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// A restore point whose items had links inside: those links were taken out first
/// (second review N-1), so the point holds none. `links-taken-out.json` records them exactly, and
/// the text file says where each pointed and that bringing the backup back puts them back.
fn make_point_with_links(
    ctx: &Ctx,
    manifest: &Manifest,
    inner: &[InnerLink],
) -> Result<RestorePoint, StepError> {
    use linkstone_core::restore::{FILES_DIR, HOW_TO_FILE, LinkList, MANIFEST_FILE};
    let fs = ctx.platform.fs.as_ref();
    let path = ctx.store.root().join(manifest.id.as_str());
    let identity = fs.create_dir(&path)?;
    fs.create_dir(&path.join(FILES_DIR))?;
    let bytes = serde_json::to_vec_pretty(manifest).map_err(|e| unexpected(e.to_string()))?;
    fs.write_new_file(&path.join(MANIFEST_FILE), &bytes)?;
    let list = LinkList {
        v: linkstone_core::restore::MANIFEST_VERSION,
        id: manifest.id.clone(),
        links: inner.to_vec(),
    };
    let bytes = serde_json::to_vec_pretty(&list).map_err(|e| unexpected(e.to_string()))?;
    fs.write_new_file(&path.join(LINKS_TAKEN_OUT_FILE), &bytes)?;
    let mut text = restore::how_to_text(manifest);
    text.push_str(
        "\r\nSome folders inside were shared from other places by links. Linkstone took those\r\n",
    );
    text.push_str(
        "links out before moving the settings here (nothing they pointed at was changed), so\r\n",
    );
    text.push_str(
        "this backup holds no links. Bringing this backup back puts them back. To put one back\r\n",
    );
    text.push_str("by hand, make a folder link at the place listed, pointing where it says:\r\n");
    for l in inner {
        text.push_str(&format!(
            "  - {}{}{} pointed at {}\r\n",
            l.item.display_lossy(),
            std::path::MAIN_SEPARATOR,
            l.path.display_lossy(),
            l.stored_target.display_lossy()
        ));
    }
    fs.write_new_file(&path.join(HOW_TO_FILE), text.as_bytes())?;
    Ok(RestorePoint {
        id: manifest.id.clone(),
        path,
        identity,
    })
}

/// What a settings merge writes: the account's file and the chosen names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeSpec {
    /// The account's `config-cache.wtf`, relative to the version folder.
    pub target: EncodedPath,
    pub names: Vec<String>,
}

/// Why a settings file is not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsRefusal {
    /// Larger than [`crate::settings::MAX_SETTINGS_FILE`]: not a settings file.
    TooLarge,
    /// A link (never followed) or a folder.
    NotAPlainFile,
    /// N3-4: the merged file failed the check made after composing it; the account's
    /// file is left exactly as it is.
    ComposedCheckFailed,
    /// The account's file is read-only (the Windows attribute, no write bit or the macOS
    /// Locked flag): players lock it on purpose to keep their game options. It is left
    /// exactly as it is, never unlocked, and no question is asked; the user can clear it
    /// themself. A read-only main file is only read, so it is never refused for this.
    ReadOnly,
}

/// Read a settings file: `None` when absent; refused when it is a link, a folder or over
/// the size cap. Never follows a link.
pub(crate) fn read_settings_checked(
    fs: &dyn linkstone_core::platform::Fs,
    path: &Path,
) -> Result<Result<Option<Vec<u8>>, SettingsRefusal>, PlatformError> {
    let info = match fs.file_info(path) {
        Ok(i) => i,
        Err(e) if e.is_not_found() => return Ok(Ok(None)),
        Err(e) => return Err(e),
    };
    if info.is_link || info.is_dir {
        return Ok(Err(SettingsRefusal::NotAPlainFile));
    }
    if info.len > crate::settings::MAX_SETTINGS_FILE {
        return Ok(Err(SettingsRefusal::TooLarge));
    }
    Ok(Ok(Some(fs.read_file(path)?)))
}

fn read_settings(
    fs: &dyn linkstone_core::platform::Fs,
    path: &Path,
) -> Result<Option<Vec<u8>>, StepError> {
    match read_settings_checked(fs, path)? {
        Ok(b) => Ok(b),
        Err(r) => Err(unexpected(format!(
            "{} is not a settings file Linkstone reads ({r:?})",
            short_path(path)
        ))),
    }
}
