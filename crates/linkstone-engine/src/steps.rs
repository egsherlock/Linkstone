//! The primitive steps every operation is built from, and how each is done, probed on
//! disk and put back. Every step is journalled with an intent before and a done after
//! (I-4) by [`crate::runner`]; recovery uses [`probe`] only for the one step whose intent
//! has no done record, and [`undo`] is idempotent ("make it not done"), so recovery can
//! itself crash and run again (FAILURE-MODES section 4).
//!
//! Paths inside steps are relative to the version folder (UN-09) and stored losslessly
//! (A-08). Every path a step changes passes the version fence first.

use std::path::{Path, PathBuf};
use std::time::Duration;

use linkstone_core::CoreError;
use linkstone_core::model::EncodedPath;
use linkstone_core::platform::{FileIdentity, Node, Platform, PlatformError, PlatformErrorKind};
use linkstone_core::restore::{self, Manifest, RestorePoint, RestorePointId, Store};
use linkstone_core::walk;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::EngineError;
use crate::fence::Fence;

/// Where a link points, or where a copy is read from: inside the version folder
/// (relative, preferred) or anywhere (absolute, as the platform reported it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "at", content = "path", rename_all = "camelCase")]
pub enum Target {
    Rel(EncodedPath),
    Abs(EncodedPath),
}

/// A link that is set aside, with what is needed to bring it back (EX-05, EX-16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkNote {
    /// The target exactly as stored.
    pub stored: EncodedPath,
    /// The first hop as an openable absolute path, when there is one.
    pub target: Option<EncodedPath>,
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
    /// Section 4 S1, U1: the restore point folder, its manifest and text file, and the
    /// folders its items need.
    MakeRestorePoint {
        manifest: Manifest,
        slots: Vec<EncodedPath>,
    },
    /// An exclusive same-volume rename (S2, MC-01 step 2, U2, U3).
    Move {
        from: EncodedPath,
        to: EncodedPath,
        id: IdSource,
        role: MoveRole,
        link: Option<LinkNote>,
    },
    /// Build a new link at the temporary name T (I-5, S3).
    MakeLink { temp: EncodedPath, target: Target },
    /// Rename T onto P (S4).
    Place {
        temp: EncodedPath,
        at: EncodedPath,
        target: Target,
    },
    /// P resolves to the target by identity and lists (S5).
    Verify { at: EncodedPath, target: Target },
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
    /// (CP-05, CP-09).
    WriteTemp {
        temp: EncodedPath,
        source: EncodedPath,
        sha: String,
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
            Step::Place { .. } => "place",
            Step::Verify { .. } => "verify",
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
    Unknown(String),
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

/// Everything a step needs.
pub(crate) struct Ctx<'a> {
    pub platform: &'a Platform,
    pub fence: &'a Fence,
    pub store: &'a Store,
    pub retry: &'a [Duration],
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

    /// PM-01: short retries with backoff on "in use" before giving up.
    fn retry<T>(
        &self,
        mut f: impl FnMut() -> Result<T, PlatformError>,
    ) -> Result<T, PlatformError> {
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
                        None => return Err(e),
                    }
                }
                other => return other,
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
                    Some(Step::WriteTemp { temp, .. }) | Some(Step::CopyTree { temp, .. }) => {
                        self.id_at(&self.abs(temp))
                    }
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
        Step::MakeRestorePoint { manifest, slots } => {
            let path = ctx.store.root().join(manifest.id.as_str());
            ctx.fenced(&path)?;
            let point = ctx.store.create(fs, manifest)?;
            for slot in slots {
                ctx.store.prepare_item(fs, links, &point, slot.as_path())?;
            }
            Ok(json!({ "id": point.identity }))
        }
        Step::Move { from, to, id, .. } => {
            let (f, t) = (ctx.abs(from), ctx.abs(to));
            ctx.fenced(&f)?;
            ctx.fenced(&t)?;
            let expected = ctx.resolve_id(*id, outs, steps)?;
            let found = ctx.id_at(&f)?;
            if expected.is_none() || found != expected {
                return Err(unexpected(format!(
                    "{} is not what the plan expected",
                    f.display()
                )));
            }
            ctx.retry(|| fs.move_exclusive(&f, &t))?;
            if let Some(parent) = t.parent() {
                fs.sync_dir(parent)?;
            }
            Ok(json!({}))
        }
        Step::MakeLink { temp, target } => {
            let t = ctx.abs(temp);
            ctx.fenced(&t)?;
            let target = ctx.target(target);
            let created = ctx.retry(|| links.create_dir_link(&t, &target))?;
            Ok(json!({
                "linkId": created.link_identity,
                "stored": EncodedPath::from(created.stored_target),
            }))
        }
        Step::Place { temp, at, .. } => {
            let (t, a) = (ctx.abs(temp), ctx.abs(at));
            ctx.fenced(&t)?;
            ctx.fenced(&a)?;
            if !matches!(ctx.node(&t)?, Node::DirLink(_)) {
                return Err(unexpected(format!("{} is not the new link", t.display())));
            }
            ctx.retry(|| fs.move_exclusive(&t, &a))?;
            if let Some(parent) = a.parent() {
                fs.sync_dir(parent)?;
            }
            Ok(json!({}))
        }
        Step::Verify { at, target } => {
            let (a, t) = (ctx.abs(at), ctx.target(target));
            let idp = ctx.platform.identity.as_ref();
            let ok = matches!((idp.identity(&a), idp.identity(&t)), (Ok(x), Ok(y)) if x == y)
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
            let removed = ctx.retry(|| links.remove_dir_link(&p, stored.as_os_str()))?;
            Ok(json!({ "clearedReadOnly": removed.cleared_read_only }))
        }
        Step::Adopt { .. } | Step::Mark { .. } => Ok(json!({})),
        Step::WriteTemp { temp, source, sha } => {
            let (t, s) = (ctx.abs(temp), ctx.abs(source));
            ctx.fenced(&t)?;
            let bytes = fs.read_file(&s)?;
            if &restore::sha256_hex(&bytes) != sha {
                return Err(unexpected("the main's file changed since the plan"));
            }
            let id = fs.write_new_file(&t, &bytes)?;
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
                (Some(x), Some(a), None) if a == x => Ok(Probe::NotDone),
                (Some(x), None, Some(b)) if b == x => Ok(Probe::Done),
                // The item that should move was never made (its producer was put back).
                (None, None, None) => Ok(Probe::NotDone),
                _ => Err(StepError::Unknown(format!(
                    "move {} -> {}: both or neither",
                    from.display_lossy(),
                    to.display_lossy()
                ))),
            }
        }
        Step::MakeLink { temp, .. } => match ctx.node(&ctx.abs(temp))? {
            Node::Absent => Ok(Probe::NotDone),
            Node::DirLink(_) => Ok(Probe::Done),
            _ => Err(StepError::Unknown(format!(
                "{} is not a link",
                temp.display_lossy()
            ))),
        },
        Step::Place { temp, at, target } => {
            let t = ctx.node(&ctx.abs(temp))?;
            let a = ctx.node(&ctx.abs(at))?;
            let target_id = ctx.platform.identity.identity(&ctx.target(target)).ok();
            match (t, a) {
                (Node::Absent, Node::DirLink(l))
                    if target_id.is_some() && l.resolves_to.ok() == target_id =>
                {
                    Ok(Probe::Done)
                }
                (Node::DirLink(_), Node::Absent) => Ok(Probe::NotDone),
                _ => Err(StepError::Unknown(format!(
                    "place {}: matches no state",
                    at.display_lossy()
                ))),
            }
        }
        Step::Verify { .. } | Step::VerifyMoved { .. } => Ok(Probe::NotDone),
        Step::DropParked { park, stored } => match ctx.node(&ctx.abs(park))? {
            Node::Absent => Ok(Probe::Done),
            Node::DirLink(l) if l.stored_target == stored.as_os_str() => Ok(Probe::NotDone),
            _ => Err(StepError::Unknown(format!(
                "{} is not the parked link",
                park.display_lossy()
            ))),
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
        | Step::VerifyMoved { .. }
        | Step::Adopt { .. }
        | Step::Mark { .. } => Ok(()),
        Step::Move { from, to, id, .. } => {
            let (f, t) = (ctx.abs(from), ctx.abs(to));
            let expected = ctx.resolve_id(*id, outs, steps)?;
            match (expected, ctx.id_at(&f)?, ctx.id_at(&t)?) {
                (Some(x), None, Some(b)) if b == x => {
                    ctx.fenced(&f)?;
                    ctx.fenced(&t)?;
                    ctx.retry(|| fs.move_exclusive(&t, &f))?;
                    if let Some(parent) = f.parent() {
                        fs.sync_dir(parent)?;
                    }
                    Ok(())
                }
                (Some(x), Some(a), None) if a == x => Ok(()),
                (None, None, None) => Ok(()),
                _ => Err(StepError::Unknown(format!(
                    "putting back {}: both or neither",
                    from.display_lossy()
                ))),
            }
        }
        Step::MakeLink { temp, target } => {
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
                        return Err(StepError::Unknown(format!(
                            "{} is a link Linkstone did not make",
                            t.display()
                        )));
                    }
                    ctx.fenced(&t)?;
                    ctx.retry(|| links.remove_dir_link(&t, &l.stored_target))?;
                    Ok(())
                }
                _ => Err(StepError::Unknown(format!("{} is not a link", t.display()))),
            }
        }
        Step::Place { temp, at, target } => {
            let (t, a) = (ctx.abs(temp), ctx.abs(at));
            let target_id = ctx.platform.identity.identity(&ctx.target(target)).ok();
            match (ctx.node(&t)?, ctx.node(&a)?) {
                (Node::Absent, Node::DirLink(l))
                    if target_id.is_some() && l.resolves_to.ok() == target_id =>
                {
                    ctx.fenced(&t)?;
                    ctx.fenced(&a)?;
                    ctx.retry(|| fs.move_exclusive(&a, &t))?;
                    Ok(())
                }
                (Node::DirLink(_), Node::Absent) => Ok(()),
                (Node::Absent, Node::Absent) => Ok(()),
                _ => Err(StepError::Unknown(format!(
                    "taking back {}: matches no state",
                    at.display_lossy()
                ))),
            }
        }
        Step::DropParked { park, stored } => match ctx.node(&ctx.abs(park))? {
            Node::DirLink(l) if l.stored_target == stored.as_os_str() => Ok(()),
            _ => Err(StepError::Unknown(format!(
                "the old link at {} was already removed",
                park.display_lossy()
            ))),
        },
        Step::WriteTemp { temp, sha, .. } => {
            let t = ctx.abs(temp);
            let Some(found) = ctx.id_at(&t)? else {
                return Ok(());
            };
            let recorded = outs
                .get(i)
                .and_then(Option::as_ref)
                .and_then(|o| o.get("id"))
                .and_then(|v| serde_json::from_value::<FileIdentity>(v.clone()).ok());
            let ours = match recorded {
                Some(r) => r == found,
                None => ctx.sha_of(&t)? == *sha,
            };
            if !ours {
                return Err(StepError::Unknown(format!(
                    "{} is not the temp file Linkstone wrote",
                    t.display()
                )));
            }
            ctx.fenced(&t)?;
            fs.remove_own_file(&t, found)?;
            Ok(())
        }
        Step::CopyTree { temp, rp, .. } => {
            let t = ctx.abs(temp);
            match ctx.node(&t)? {
                Node::Absent => Ok(()),
                Node::Directory { .. } => {
                    // UN-04: an unfinished copy is moved into the restore point, never
                    // deleted.
                    let point = ctx.point(rp)?;
                    let slot = ctx.store.prepare_item(fs, links, &point, temp.as_path())?;
                    ctx.fenced(&t)?;
                    ctx.fenced(&slot)?;
                    ctx.retry(|| fs.move_exclusive(&t, &slot))?;
                    Ok(())
                }
                _ => Err(StepError::Unknown(format!(
                    "{} is not the copy Linkstone made",
                    t.display()
                ))),
            }
        }
    }
}
