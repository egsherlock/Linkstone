//! The journal records the engine writes: step names, phases and data shapes, for other
//! readers of the journal (the detection crate reads it without the lock). Names follow
//! FAILURE-MODES section 4 where it has one.
//!
//! Every record's `unit` is the account folder the step touches (for a main change, the
//! account of that particular step). Records of one operation:
//!
//! - `begin` (intent): [`OpHeader`]: `kind` (see [`OpKind`] for the strings), `main` (the
//!   main's folder name *after* the operation, as a string), `mainPath` (the same,
//!   lossless), `previousMain`, `from` (bring back), `labels`.
//! - [`UNIT`] (intent): `{u, spec}`, the whole unit with every step.
//! - a step record (intent `{u, i, ...extra}`, done `{u, i, out, ...extra}`) named by
//!   [`name_steps`]; see the constants below for what each done record guarantees.
//! - [`UNDO`] (intent and done `{u, i}`) when a step is put back.
//! - [`UNIT_COMMIT`] / [`UNIT_ABANDON`] (done `{u}`): the unit finished, or was put back
//!   exactly as it was. A done step record inside an abandoned unit says nothing about the
//!   end state.
//! - `commit` / `abandon` (done): the operation is over (`commit` if any unit committed).

use std::path::Component;

use linkstone_core::model::EncodedPath;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::input::{CopyFile, SETTINGS};
use crate::steps::{IdSource, MoveRole, Step};

pub use crate::plan::{OpHeader, OpKind};

pub const UNIT: &str = "unit";
pub const UNDO: &str = "undo";
pub const UNIT_COMMIT: &str = "unit_commit";
pub const UNIT_ABANDON: &str = "unit_abandon";

/// Done: the restore point folder exists with its `manifest.json`, the text file, and the
/// folders its items need (section 4 S1).
pub const S1: &str = "S1";
/// Done: P (a real folder, a stray file or an old link) is no longer at P: a real one is
/// in the restore point, an old link is parked beside P under a Linkstone temp name.
pub const S2: &str = "S2";
/// Done: the new link exists at the temporary name T beside P and resolves to its target.
pub const S3: &str = "S3";
/// Done: the link is at P (renamed from T); T is gone.
pub const S4: &str = "S4";
/// Done: P resolves to the main's folder by identity and lists. In a committed unit the
/// account was left linked to the main.
pub const S5: &str = "S5";
/// Done: the parked old link was removed through its own handle; `out.clearedReadOnly`
/// says whether read-only was cleared on the link first (PM-03).
pub const REMOVE_OLD_LINK: &str = "removeOldLink";
/// A healthy link was adopted (EX-01). Changes nothing on disk.
pub use linkstone_core::journal::steps::ADOPTED;
/// Done, no disk change: a file copy is planned. Data `{thing, file, sourceSha256,
/// targetSha256}` (`targetSha256` null when the target did not exist).
pub const C0: &str = "C0";
/// Done: the old target file is in the restore point (moved there, not copied).
pub const C1: &str = "C1";
/// Done: the main's bytes are in a fresh temp file beside the target, verified by hash.
pub const C2: &str = "C2";
/// Done: the temp file is the target now. Data `{thing, file, sha256}`.
pub const C3: &str = "C3";
/// Done: the restore point for a bring back or unlink exists (U1).
pub const U1: &str = "U1";
/// Done: P's present state is saved: a real folder moved into the new restore point, or
/// a link parked beside P (U2). Also used for a copied file saved before bring back.
pub const U2: &str = "U2";
/// Done: what comes back is at P (a folder out of the restore point, a link, or a real
/// copy of the main's folder for unlink) (U3).
pub const U3: &str = "U3";
/// Done: what came back verified (U4). In a committed unit the account was left
/// unlinked, unless the thing brought back was a link to the main ([`S5`] is used then).
pub const U4: &str = "U4";
/// Done: a real copy of the folder an account used is at T, verified (UN-04).
pub const U_COPY: &str = "Ucopy";
/// Done: a link being brought back exists at T (bring back of an old link).
pub const U_LINK: &str = "Ulink";
/// Done: a copied file came back out of a restore point. Data `{thing, file}`: the copies
/// of that file made by the operation brought back, and any after it, no longer hold.
pub const U_FILE: &str = "Ufile";
/// Done (main change): the new main's own folder is in the restore point, or its link is
/// parked (MC-01 step 1, MC-02).
pub const M1: &str = "M1";
/// Done (main change): the old main's real folder is now the new main's P (MC-01 step 2).
pub const M2: &str = "M2";
/// Done (second review N-1): a link found inside a folder that is about to go into a
/// restore point was removed through its own handle, after being recorded exactly; the
/// restore point holds no link. Put back by re-creating it.
pub const TAKE_OUT_LINK: &str = "takeOutLink";
/// Done, no disk change (Finding A of the rehearsal): a copied thing was included for this
/// account and its file was already identical to the main's (or the main has none:
/// `sha256` null), so nothing was written. Data `{thing, file, sha256, same: true}`.
/// Detection treats it like a copy when asking "has the main changed since".
pub const COPY_SAME: &str = "Csame";
/// Done: a bring back set a copied file aside (it was absent before the operation being
/// brought back). Data `{thing, file}`. With [`U_FILE`], ends that operation's copies of
/// the file (Finding B).
pub const U_FILE_ASIDE: &str = "UfileAside";
/// Done (start-up tidy, EX-18): a leftover temp item is in a restore point.
pub const SWEEP: &str = "sweep";

/// The record name of one step, its account and its extra data fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepRecord {
    pub name: String,
    pub account: Option<EncodedPath>,
    #[serde(default)]
    pub extra: Value,
}

/// Which family of operation a unit belongs to, for naming.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    Link,
    ChangeMain,
    Unlink,
    BringBack,
    Sweep,
}

/// The account folder a path inside the version folder belongs to.
fn account_of(p: &EncodedPath) -> Option<EncodedPath> {
    let mut c = p.as_path().components();
    match (c.next(), c.next(), c.next()) {
        (Some(Component::Normal(w)), Some(Component::Normal(a)), Some(Component::Normal(x)))
            if w == "WTF" && a == "Account" =>
        {
            Some(EncodedPath::new(x))
        }
        _ => None,
    }
}

fn is_settings(p: &EncodedPath) -> bool {
    let path = p.as_path();
    account_of(p).is_some()
        && path.file_name().is_some_and(|n| n == SETTINGS)
        && path.components().count() == 4
}

fn copy_file(p: &EncodedPath) -> Option<CopyFile> {
    let name = p.as_path().file_name()?.to_str()?;
    CopyFile::ALL.into_iter().find(|f| f.file_name() == name)
}

pub(crate) fn thing(f: CopyFile) -> Value {
    serde_json::to_value(f.loss()).unwrap_or(Value::Null)
}

fn step_paths(step: &Step) -> Vec<&EncodedPath> {
    match step {
        Step::MakeRestorePoint { .. } | Step::Mark { .. } => Vec::new(),
        Step::Move { from, to, .. } => vec![from, to],
        Step::MakeLink { temp, .. }
        | Step::RecreateLink { temp, .. }
        | Step::TakeOutLink { temp, .. }
        | Step::WriteTemp { temp, .. }
        | Step::CopyTree { temp, .. } => {
            vec![temp]
        }
        Step::Place { at, .. }
        | Step::Verify { at, .. }
        | Step::VerifyMoved { at, .. }
        | Step::VerifyLink { at, .. }
        | Step::Adopt { at, .. } => vec![at],
        Step::DropParked { park, .. } => vec![park],
    }
}

/// Names, accounts and extra fields for every step of a unit.
pub(crate) fn name_steps(
    family: Family,
    steps: &[Step],
    default_account: Option<&EncodedPath>,
) -> Vec<StepRecord> {
    steps
        .iter()
        .map(|s| {
            let account = step_paths(s)
                .into_iter()
                .find_map(account_of)
                .or_else(|| default_account.cloned());
            let undo_like = matches!(family, Family::BringBack | Family::Unlink);
            let (name, extra) = match s {
                Step::Mark { data } if data.get("same").is_some() => (COPY_SAME, data.clone()),
                Step::Mark { data } => (C0, data.clone()),
                Step::Adopt { .. } => (ADOPTED, Value::Null),
                Step::MakeRestorePoint { .. } if undo_like => (U1, Value::Null),
                Step::MakeRestorePoint { .. } => (S1, Value::Null),
                Step::Move {
                    from, to, role, id, ..
                } => match role {
                    MoveRole::Aside | MoveRole::Park if family == Family::Sweep => {
                        (SWEEP, Value::Null)
                    }
                    MoveRole::Aside | MoveRole::Park if is_settings(from) => match family {
                        Family::ChangeMain
                            if *role == MoveRole::Aside || relocates_to(steps, from) =>
                        {
                            (M1, Value::Null)
                        }
                        _ if undo_like => (U2, Value::Null),
                        _ => (S2, Value::Null),
                    },
                    // A copied file set aside by a bring back: it no longer holds the copy.
                    MoveRole::Aside if family == Family::BringBack => {
                        (U_FILE_ASIDE, file_extra(from))
                    }
                    MoveRole::Aside | MoveRole::Park if undo_like => (U2, Value::Null),
                    MoveRole::Aside | MoveRole::Park => (C1, Value::Null),
                    MoveRole::Relocate => (M2, Value::Null),
                    MoveRole::Install if is_settings(to) => (U3, Value::Null),
                    MoveRole::Install => {
                        let sha = match id {
                            IdSource::Step(w) => match steps.get(*w) {
                                Some(Step::WriteTemp { sha, .. }) => Some(sha.clone()),
                                _ => None,
                            },
                            IdSource::Known(_) => None,
                        };
                        let file = to
                            .as_path()
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned());
                        let extra = match copy_file(to) {
                            Some(f) => json!({ "thing": thing(f), "file": file, "sha256": sha }),
                            None => Value::Null,
                        };
                        (C3, extra)
                    }
                    MoveRole::Restore if is_settings(to) => (U3, Value::Null),
                    MoveRole::Restore => (U_FILE, file_extra(to)),
                },
                Step::WriteTemp { .. } => (C2, Value::Null),
                Step::CopyTree { .. } => (U_COPY, Value::Null),
                Step::MakeLink { .. } if family == Family::BringBack => (U_LINK, Value::Null),
                Step::MakeLink { .. } => (S3, Value::Null),
                Step::Place { .. } if family == Family::BringBack => (U3, Value::Null),
                Step::Place { .. } => (S4, Value::Null),
                Step::Verify { .. } if family == Family::BringBack => (U4, Value::Null),
                Step::Verify { .. } => (S5, Value::Null),
                Step::VerifyMoved { .. } | Step::VerifyLink { .. } => (U4, Value::Null),
                Step::RecreateLink { .. } => (U_LINK, Value::Null),
                Step::TakeOutLink { .. } => (TAKE_OUT_LINK, Value::Null),
                Step::DropParked { .. } => (REMOVE_OLD_LINK, Value::Null),
            };
            StepRecord {
                name: name.to_string(),
                account,
                extra,
            }
        })
        .collect()
}

/// In a main change, the new main's P is where the old main's folder moves to.
fn relocates_to(steps: &[Step], p: &EncodedPath) -> bool {
    steps
        .iter()
        .any(|s| matches!(s, Step::Move { to, role: MoveRole::Relocate, .. } if to == p))
}

/// `{thing, file}` for a copied file's path, when it is one.
fn file_extra(p: &EncodedPath) -> Value {
    match copy_file(p) {
        Some(f) => json!({
            "thing": thing(f),
            "file": p.as_path().file_name().map(|n| n.to_string_lossy().into_owned()),
        }),
        None => Value::Null,
    }
}

/// What the journal says was last copied (or confirmed the same) into an account, per
/// file: the one reading of copy records that the engine and detection share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyRecord {
    pub seq: u64,
    pub op: linkstone_core::model::OpId,
    /// The account written to, by folder name.
    pub account: EncodedPath,
    /// The `LinkThing` key, such as `keybinds`.
    pub thing: String,
    pub file: String,
    /// The main's file hash at the time (none: the main had no such file).
    pub source_sha: Option<String>,
    /// The account's file hash before (none: it did not exist). Copies only.
    pub target_before: Option<String>,
    /// What was written; none for a confirmation ([`COPY_SAME`]).
    pub written_sha: Option<String>,
    /// A confirmation that the account's file already matched: nothing written.
    pub same: bool,
}

/// Copy facts from a journal, oldest first. Only committed operations, never units that
/// were put back. A committed bring back ends the copies (and confirmations) of each
/// file it moved, made by the operation it brought back and any later one: the account
/// then reads against the copy before (Finding B).
pub fn copy_history(c: &linkstone_core::journal::Contents) -> Vec<CopyRecord> {
    use linkstone_core::journal::{Phase, steps as core_steps};
    use linkstone_core::model::OpId;
    use std::collections::{HashMap, HashSet};
    let committed: HashSet<OpId> = c
        .records
        .iter()
        .filter(|r| r.phase == Phase::Done && r.step == core_steps::COMMIT)
        .map(|r| r.op)
        .collect();
    let unit_of = |r: &linkstone_core::journal::Record| r.data.get("u").and_then(Value::as_u64);
    let abandoned: HashSet<(OpId, u64)> = c
        .records
        .iter()
        .filter(|r| r.phase == Phase::Done && r.step == UNIT_ABANDON)
        .filter_map(|r| unit_of(r).map(|u| (r.op, u)))
        .collect();
    let mut first_seq: HashMap<OpId, u64> = HashMap::new();
    let mut from_of: HashMap<OpId, OpId> = HashMap::new();
    for r in &c.records {
        first_seq.entry(r.op).or_insert(r.seq);
        if r.step == core_steps::BEGIN
            && let Some(from) = r
                .data
                .get("from")
                .and_then(Value::as_str)
                .and_then(OpId::parse)
        {
            from_of.insert(r.op, from);
        }
    }
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    // Keyed by thing too: one settings merge plans a C0 per chosen group, all finished by
    // the one C3 of the file.
    let mut planned: HashMap<(OpId, Option<u64>, EncodedPath, String), Vec<CopyRecord>> =
        HashMap::new();
    let mut out: Vec<CopyRecord> = Vec::new();
    for r in &c.records {
        if r.phase != Phase::Done || !committed.contains(&r.op) {
            continue;
        }
        let u = unit_of(r);
        if u.is_some_and(|u| abandoned.contains(&(r.op, u))) {
            continue;
        }
        let (Some(account), Some(file)) = (r.unit.clone(), text(&r.data, "file")) else {
            continue;
        };
        let thing_key = text(&r.data, "thing").unwrap_or_default();
        match r.step.as_str() {
            C0 => {
                planned
                    .entry((r.op, u, account.clone(), file.clone()))
                    .or_default()
                    .push(CopyRecord {
                        seq: r.seq,
                        op: r.op,
                        account,
                        thing: thing_key,
                        file,
                        source_sha: text(&r.data, "sourceSha256"),
                        target_before: text(&r.data, "targetSha256"),
                        written_sha: None,
                        same: false,
                    });
            }
            C3 => {
                for mut f in planned
                    .remove(&(r.op, u, account, file))
                    .unwrap_or_default()
                {
                    f.seq = r.seq;
                    f.written_sha = text(&r.data, "sha256");
                    out.push(f);
                }
            }
            COPY_SAME => out.push(CopyRecord {
                seq: r.seq,
                op: r.op,
                account,
                thing: thing_key,
                file,
                source_sha: text(&r.data, "sha256"),
                target_before: text(&r.data, "sha256"),
                written_sha: None,
                same: true,
            }),
            U_FILE | U_FILE_ASIDE => {
                if let Some(cut) = from_of.get(&r.op).and_then(|f| first_seq.get(f)) {
                    out.retain(|x| !(x.account == account && x.file == file && x.seq >= *cut));
                }
            }
            _ => {}
        }
    }
    out.sort_by_key(|x| x.seq);
    out
}
