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
use linkstone_core::model::EncodedPath;
use linkstone_core::platform::denial::{self, Denial};
use linkstone_core::platform::{
    FileIdentity, LinkKind, Node, Platform, PlatformError, PlatformErrorKind,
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
    /// A re-created link at P stores exactly the recorded target (bring back).
    VerifyLink {
        at: EncodedPath,
        stored: EncodedPath,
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

fn unexpected(what: impl Into<String>) -> StepError {
    StepError::Failed(EngineError::Core(CoreError::Unexpected {
        what: what.into(),
    }))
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
                            let cause = match denial::diagnose(path) {
                                Ok(Denial::HeldBy { holders }) => {
                                    InUseCause::ProgramsHaveFilesOpen {
                                        programs: holders.into_iter().map(|h| h.name).collect(),
                                    }
                                }
                                Ok(Denial::ItemHeld) => InUseCause::ItemHeld,
                                Ok(Denial::HeldUnnamed) => InUseCause::HeldUnnamed,
                                Ok(Denial::NoPermission) => InUseCause::NoPermission,
                                Ok(Denial::Unknown) | Err(_) => match e.kind {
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
        Ok(restore::sha256_hex(&self.platform.fs.read_file(p)?))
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
        let original = what.as_path().with_file_name(name);
        let slot = self
            .store
            .prepare_item(fs, self.platform.links.as_ref(), &point, &original)?;
        let from = self.abs(what);
        self.fenced(&from)?;
        self.fenced(&slot)?;
        self.linkstone_ok(&[&EncodedPath::from(Path::new(LINKSTONE_DIR))])?;
        self.act(&from, || fs.move_exclusive(&from, &slot))?;
        Ok(())
    }

    /// An empty plain folder at one of this step's own temp names: what a link creation
    /// cut off between making the folder and writing its reparse data leaves (M-2).
    fn remove_torn_folder(&self, p: &Path) -> Result<(), StepError> {
        let info = self.platform.fs.file_info(p)?;
        self.fenced(p)?;
        self.platform.fs.remove_own_empty_dir(p, info.identity)?;
        Ok(())
    }

    fn is_empty_dir(&self, p: &Path) -> Result<bool, StepError> {
        Ok(self.platform.fs.read_dir(p)?.is_empty())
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
                ctx.store.create_with_links(fs, manifest, inner)?
            };
            for slot in slots {
                ctx.store.prepare_item(fs, links, &point, slot.as_path())?;
            }
            Ok(json!({ "id": point.identity }))
        }
        Step::Move { from, to, id, .. } => {
            let (f, t) = (ctx.abs(from), ctx.abs(to));
            ctx.fenced(&f)?;
            ctx.fenced(&t)?;
            ctx.linkstone_ok(&[from, to])?;
            let expected = ctx.resolve_id(*id, outs, steps)?;
            let found = ctx.id_at(&f)?;
            if expected.is_none() || found != expected {
                return Err(unexpected(format!(
                    "{} is not what the plan expected",
                    f.display()
                )));
            }
            ctx.act(&f, || fs.move_exclusive(&f, &t))?;
            if let Some(parent) = t.parent() {
                fs.sync_dir(parent)?;
            }
            Ok(json!({}))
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
            let kind = note.kind.unwrap_or(LinkKind::Junction);
            let print = note.print.as_ref().map(EncodedPath::as_os_str);
            match links.recreate_dir_link(&t, kind, note.stored.as_os_str(), print) {
                Ok(r) => Ok(json!({ "id": r.link_identity, "linkId": r.link_identity })),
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
                return Err(unexpected(format!("{} is not the new link", t.display())));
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
                    a.display()
                )))
            }
        }
        Step::VerifyLink { at, stored } => match ctx.node(&ctx.abs(at))? {
            Node::DirLink(l) if l.stored_target == stored.as_os_str() => Ok(json!({})),
            Node::DirLink(_) => Ok(json!({ "fallback": "junction" })),
            _ => Err(unexpected(format!(
                "{} did not come back as a link",
                ctx.abs(at).display()
            ))),
        },
        Step::VerifyMoved { at, id } => {
            let expected = ctx.resolve_id(*id, outs, steps)?;
            let found = ctx.id_at(&ctx.abs(at))?;
            if expected.is_some() && found == expected {
                Ok(json!({}))
            } else {
                Err(unexpected(format!(
                    "{} did not come back as expected",
                    ctx.abs(at).display()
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
            temp, source, sha, ..
        } => {
            let (t, s) = (ctx.abs(temp), ctx.abs(source));
            ctx.fenced(&t)?;
            let bytes = fs.read_file(&s)?;
            if &restore::sha256_hex(&bytes) != sha {
                return Err(unexpected("the main's file changed since the plan"));
            }
            let id = fs.write_new_file(&t, &bytes)?;
            drop(bytes);
            // CP-05: the temp holds exactly the main's bytes, and the main's file is
            // unchanged at the end.
            let ok = ctx.sha_of(&t)? == *sha && ctx.sha_of(&s)? == *sha;
            if !ok {
                fs.remove_own_file(&t, id)?;
                return Err(unexpected("the copied file did not verify"));
            }
            Ok(json!({ "id": id }))
        }
        Step::CopyTree { source, temp, .. } => {
            let (src, t) = (ctx.target(source), ctx.abs(temp));
            ctx.fenced(&t)?;
            let dir_id = fs.create_dir(&t)?;
            let entries = walk::walk(fs, &src)?;
            let mut hashes = Vec::new();
            let mut skipped = 0u64;
            let mut bytes_total = 0u64;
            for e in &entries {
                match e.kind {
                    linkstone_core::platform::EntryKind::Directory => {
                        fs.create_dir(&t.join(&e.rel))?;
                    }
                    linkstone_core::platform::EntryKind::File => {
                        let bytes = fs.read_file(&src.join(&e.rel))?;
                        fs.write_new_file(&t.join(&e.rel), &bytes)?;
                        bytes_total += bytes.len() as u64;
                        hashes.push((e.rel.clone(), restore::sha256_hex(&bytes)));
                    }
                    linkstone_core::platform::EntryKind::Link => skipped += 1,
                }
            }
            // UN-04: verify count, bytes and hashes of the copy.
            let copied = walk::totals(&walk::walk(fs, &t)?);
            if copied.files != hashes.len() as u64 || copied.bytes != bytes_total {
                return Err(unexpected("the copied folder did not verify"));
            }
            for (rel, sha) in &hashes {
                if ctx.sha_of(&t.join(rel))? != *sha {
                    return Err(unexpected("the copied folder did not verify"));
                }
            }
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
            from, to, id, rp, ..
        } => {
            let (f, t) = (ctx.abs(from), ctx.abs(to));
            let expected = ctx.resolve_id(*id, outs, steps)?;
            let at_from = ctx.id_at(&f)?;
            let at_to = ctx.id_at(&t)?;
            match (expected, at_from, at_to) {
                // Never moved: the source holds it. Whatever is at the destination is not
                // ours (M-1).
                (Some(x), Some(a), _) if a == x => Ok(()),
                (Some(x), from_now, Some(b)) if b == x => {
                    if from_now.is_some() {
                        // Something appeared where ours must go back (the game, another
                        // tool). Set it aside into the restore point, never over it.
                        match (rp, ctx.node(&f)?) {
                            (Some(rp), Node::Directory { .. } | Node::File { .. }) => {
                                ctx.set_aside(rp, from, "appeared during the change")?
                            }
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
                Node::Directory { .. } if ctx.is_empty_dir(&t)? => ctx.remove_torn_folder(&t),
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
                Node::Directory { .. } if ctx.is_empty_dir(&t)? => ctx.remove_torn_folder(&t),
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
                fs.remove_own_file(&t, found)?;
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
