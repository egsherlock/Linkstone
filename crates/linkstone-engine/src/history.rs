//! History, derived from the journal and the restore points on disk (EX-02, EX-19,
//! EX-20, CR-04). Reads only.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;

use linkstone_core::ErrorCode;
use linkstone_core::journal::{self, Health, JOURNAL_FILE};
use linkstone_core::model::{AccountId, EncodedPath, OpId};
use linkstone_core::platform::Platform;
use linkstone_core::restore::{Check, RestorePointId, Store};
use linkstone_core::walk;
use serde::{Deserialize, Serialize};

use crate::error::EngineError;
use crate::exec::unit_accounts;
use crate::input::{VersionInput, account_rel};
use crate::plan::{OpHeader, OpKind, older_backups, undoable_units};
use crate::runner::{End, view};
use crate::steps::{MoveRole, Step};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct History {
    /// Newest first.
    pub entries: Vec<HistoryEntry>,
    /// EX-02: backups other tools left beside the settings. Never touched.
    pub older_backups: Vec<OlderBackup>,
    /// CR-04: restore points on disk the journal does not name ("Found on disk").
    pub found_on_disk: Vec<FoundRestorePoint>,
    /// CR-03, CR-07: the journal could not be read; History shows only what is on disk.
    pub look_only: Option<ErrorCode>,
    /// L-7: bytes held by every restore point on disk, including those left by accounts
    /// that were put back (hidden from the list), so space is never unexplained.
    #[serde(default)]
    pub stored_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub op: OpId,
    pub kind: Option<OpKind>,
    /// UTC, RFC 3339, from the journal (informational; order comes from the sequence).
    pub when: String,
    /// Accounts whose change finished.
    pub accounts: Vec<AccountId>,
    /// Accounts that were put back.
    pub put_back: Vec<AccountId>,
    pub state: EntryState,
    /// "Bring back" is possible from here.
    pub undoable: bool,
    pub backup: BackupState,
    /// Bytes held in this entry's restore points.
    pub restore_point_bytes: u64,
    pub restore_points: Vec<RestorePointId>,
    /// Departure 9: what later bring backs took out of this entry's backup ("moved back on
    /// <date>"), which is not counted as missing.
    #[serde(default)]
    pub moved_back: Vec<MovedBack>,
    /// Departure 13: accounts this entry adopted (a link made by another tool). Bring back
    /// cannot undo an adoption; "Unlink all" gives such an account its own copy.
    #[serde(default)]
    pub adopted: Vec<AccountId>,
    /// Why bring back would refuse this entry; `None` exactly when `undoable`.
    #[serde(default)]
    pub not_undoable: Option<NotUndoable>,
}

/// Why an entry cannot be brought back (rehearsal Finding C).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NotUndoable {
    /// The operation did not finish (recovery first).
    NotFinished,
    /// It changed nothing that can come back (a main change, a tidy, adoptions only).
    NothingToBringBack,
    /// The main of record is not the account that was the main when it was done; change
    /// the main back to that account first.
    MainChangedSince,
    /// Its backup is missing (EX-19).
    BackupMissing,
}

/// Files of an entry's backup that a later bring back moved back into place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovedBack {
    /// The bring back that took them.
    pub by: OpId,
    /// UTC, RFC 3339.
    pub when: String,
    pub files: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryState {
    Done,
    /// Every account was put back.
    PutBack,
    /// Not finished: recovery has not run, or left it for attention.
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BackupState {
    /// Nothing was replaced (adopted links, absent folders).
    None,
    Ok,
    /// EX-19.
    Missing,
    /// EX-20.
    Partial {
        have: u64,
        total: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OlderBackup {
    pub account: AccountId,
    /// The folder name exactly, for "Show in File Explorer" (display it lossily).
    pub name: OsString,
    pub bytes: u64,
    pub files: u64,
    pub modified: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundRestorePoint {
    pub id: RestorePointId,
    pub label: Option<String>,
    pub bytes: u64,
    pub backup: BackupState,
}

fn backup_of(check: &Check) -> (BackupState, u64) {
    match check {
        Check::Complete(m) => (BackupState::Ok, m.total_bytes()),
        Check::Partial {
            manifest,
            have,
            total,
        } => (
            BackupState::Partial {
                have: *have,
                total: *total,
            },
            manifest.total_bytes(),
        ),
        _ => (BackupState::Missing, 0),
    }
}

/// The list the History screen shows.
pub fn history(platform: &Platform, version: &VersionInput) -> Result<History, EngineError> {
    let fs = platform.fs.as_ref();
    let store = Store::new(&version.folder);
    let contents = journal::read(fs, &store.linkstone_dir().join(JOURNAL_FILE))?;
    let look_only = match contents.health {
        Health::Healthy => None,
        Health::Damaged { .. } => Some(ErrorCode::HistoryDamaged),
        Health::Newer { .. } => Some(ErrorCode::NewerHistory),
    };
    let ops = view(&contents);
    // Departure 9: slots later bring backs moved back out of a restore point.
    let mut moved: BTreeMap<EncodedPath, (OpId, String)> = BTreeMap::new();
    for o in &ops {
        for uv in o.units.values().filter(|u| u.end == Some(End::Committed)) {
            for s in &uv.spec.steps {
                if let Step::Move {
                    from,
                    role: MoveRole::Restore,
                    ..
                } = s
                {
                    moved.insert(from.clone(), (o.op, o.ts.clone()));
                }
            }
        }
    }
    let mut known_rps: BTreeSet<RestorePointId> = BTreeSet::new();
    let mut entries = Vec::new();
    for o in &ops {
        let header: Option<OpHeader> = o
            .header
            .as_ref()
            .and_then(|h| serde_json::from_value(h.clone()).ok());
        let kind = header.as_ref().map(|h| h.kind);
        let mut accounts = Vec::new();
        let mut put_back = Vec::new();
        let mut rps = Vec::new();
        let mut hidden_bytes = 0u64;
        let mut adopted = Vec::new();
        let mut any_change = false;
        for uv in o.units.values() {
            for s in &uv.spec.steps {
                if let Step::MakeRestorePoint { manifest, .. } = s {
                    known_rps.insert(manifest.id.clone());
                    if uv.end == Some(End::Committed) {
                        rps.push(manifest.id.clone());
                    } else {
                        // L-7: a put-back account's restore point stays on disk.
                        hidden_bytes += point_bytes(fs, &store, &manifest.id);
                    }
                }
                if uv.end == Some(End::Committed) && matches!(s, Step::Adopt { .. }) {
                    adopted.extend(unit_accounts(version, &uv.spec));
                }
            }
            // Confirmations only (records, nothing changed on disk) are not History.
            if crate::plan::record_only(&uv.spec) {
                continue;
            }
            match uv.end {
                Some(End::Committed) => accounts.extend(unit_accounts(version, &uv.spec)),
                Some(End::Abandoned) => put_back.extend(unit_accounts(version, &uv.spec)),
                None => {}
            }
            any_change = true;
        }
        if (kind == Some(OpKind::Sweep) && accounts.is_empty()) || !any_change {
            continue;
        }
        let state = match o.end {
            None => EntryState::Interrupted,
            Some(_) if accounts.is_empty() => EntryState::PutBack,
            Some(_) => EntryState::Done,
        };
        let mut backup = BackupState::None;
        let mut bytes = hidden_bytes;
        let (mut have_all, mut total_all, mut missing) = (0u64, 0u64, false);
        let mut moved_back: BTreeMap<OpId, MovedBack> = BTreeMap::new();
        for id in &rps {
            let check = store.check(fs, id)?;
            let (b, _) = backup_of(&check);
            bytes += point_bytes(fs, &store, id);
            // Entries a later bring back took are not missing.
            let mut taken = 0u64;
            if let Check::Complete(m) | Check::Partial { manifest: m, .. } = &check {
                for item in &m.items {
                    let slot = EncodedPath::from(
                        std::path::Path::new(linkstone_core::journal::LINKSTONE_DIR)
                            .join(linkstone_core::restore::RESTORE_POINTS_DIR)
                            .join(id.as_str())
                            .join(linkstone_core::restore::FILES_DIR)
                            .join(item.original.as_path()),
                    );
                    if let Some((by, when)) = moved.get(&slot) {
                        let n = item.entries.len() as u64;
                        taken += n;
                        moved_back
                            .entry(*by)
                            .or_insert(MovedBack {
                                by: *by,
                                when: when.clone(),
                                files: 0,
                            })
                            .files += n;
                    }
                }
            }
            match b {
                BackupState::Missing => missing = true,
                BackupState::Partial { have, total } => {
                    have_all += have;
                    total_all += total.saturating_sub(taken);
                }
                _ => {}
            }
            if let Check::Complete(m) = &check {
                have_all += m.total_files();
                total_all += m.total_files();
            }
        }
        if !rps.is_empty() {
            backup = if missing && have_all == 0 {
                BackupState::Missing
            } else if missing || have_all < total_all {
                BackupState::Partial {
                    have: have_all,
                    total: total_all,
                }
            } else {
                BackupState::Ok
            };
        }
        // Rehearsal Finding C: undoable means exactly what bring back will accept; when it
        // will refuse, the reason says why (the restore points stay listed and openable).
        let not_undoable = if o.end.is_none() {
            Some(NotUndoable::NotFinished)
        } else if undoable_units(o).is_empty() {
            Some(NotUndoable::NothingToBringBack)
        } else if crate::plan::main_changed_since(&ops, o) {
            Some(NotUndoable::MainChangedSince)
        } else if backup == BackupState::Missing {
            Some(NotUndoable::BackupMissing)
        } else {
            None
        };
        let undoable = not_undoable.is_none();
        entries.push(HistoryEntry {
            op: o.op,
            kind,
            when: o.ts.clone(),
            accounts,
            put_back,
            state,
            undoable,
            backup,
            restore_point_bytes: bytes,
            restore_points: rps,
            moved_back: moved_back.into_values().collect(),
            adopted,
            not_undoable,
        });
    }
    entries.sort_by_key(|e| {
        std::cmp::Reverse(
            ops.iter()
                .find(|o| o.op == e.op)
                .map(|o| o.first_seq)
                .unwrap_or(0),
        )
    });

    let mut found_on_disk = Vec::new();
    for id in store.list(fs)? {
        if known_rps.contains(&id) {
            continue;
        }
        let check = store.check(fs, &id)?;
        let label = match &check {
            Check::Complete(m) | Check::Partial { manifest: m, .. } => Some(m.label.clone()),
            _ => None,
        };
        let (backup, bytes) = backup_of(&check);
        found_on_disk.push(FoundRestorePoint {
            id,
            label,
            bytes,
            backup,
        });
    }

    let mut older = Vec::new();
    for a in &version.accounts {
        let dir = version.folder.join(account_rel(&a.folder));
        if platform
            .identity
            .require_real_components(&dir, &version.folder)
            .is_err()
        {
            continue;
        }
        for name in older_backups(fs, &dir) {
            let path = dir.join(&name);
            let info = fs.file_info(&path).ok();
            let (files, bytes) = match info.as_ref() {
                Some(i) if i.is_dir && !i.is_link => match walk::walk(fs, &path) {
                    Ok(e) => {
                        let t = walk::content_totals(fs, &e);
                        (t.files, t.bytes)
                    }
                    Err(_) => (0, 0),
                },
                Some(i) if !i.is_link => (1, i.len),
                _ => (0, 0),
            };
            older.push(OlderBackup {
                account: a.id.clone(),
                name,
                bytes,
                files,
                modified: info.and_then(|i| i.modified).map(|t| t.to_string()),
            });
        }
    }
    let stored_bytes = store
        .list(fs)?
        .iter()
        .map(|id| point_bytes(fs, &store, id))
        .sum();
    Ok(History {
        entries,
        older_backups: older,
        found_on_disk,
        look_only,
        stored_bytes,
    })
}

/// Bytes actually on disk in a restore point folder (never following links).
fn point_bytes(fs: &dyn linkstone_core::platform::Fs, store: &Store, id: &RestorePointId) -> u64 {
    walk::walk(fs, &store.root().join(id.as_str()))
        .map(|e| walk::totals(&e).bytes)
        .unwrap_or(0)
}

/// Where an account's own addon settings from before it was linked are kept, when
/// bringing them back now would be accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BeforeLinking {
    pub account: AccountId,
    /// The operation whose restore point holds them: bring back `from` this operation,
    /// with only this account in the request.
    pub op: OpId,
    /// When that operation ran.
    pub when: String,
}

/// N3-10: why an account's own settings from before it was linked are not offered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NotOffered {
    /// The main of record changed since that operation (bring back refuses it until the
    /// main is changed back).
    MainChangedSince,
    /// The restore point that holds them is gone.
    BackupMissing,
    /// The restore point is damaged or partly emptied: bring back would ask whether to
    /// bring back what is there (`Question::AcceptPartial`).
    BackupPartial { have: u64, total: u64 },
    /// It was found already linked (by another tool) and adopted: Linkstone never held
    /// its own settings.
    LinkedBeforeLinkstone,
}

/// An account whose settings from before linking are not offered, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotOfferedAccount {
    pub account: AccountId,
    /// The operation that linked it, when there is one.
    pub op: Option<OpId>,
    pub when: Option<String>,
    pub reason: NotOffered,
}

/// [`before_linking`] with the accounts left out and why (N3-10).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BeforeLinkingReport {
    pub offered: Vec<BeforeLinking>,
    pub not_offered: Vec<NotOfferedAccount>,
    /// The history is damaged or from a newer Linkstone: nothing is offered.
    pub look_only: bool,
}

/// Per account (never the main), the operation whose restore point holds the account's
/// own addon settings from before it was linked, with its time. Listed only when bringing
/// that operation back for that account alone would be accepted now: the operation
/// finished, the folder was set aside rather than adopted, its restore point is present
/// and complete, the main has not changed since, and it was not already brought back.
/// After a bring back and a new link, the newer link's restore point is the one named.
/// Reads only: no plan, no lock.
pub fn before_linking(
    platform: &Platform,
    version: &VersionInput,
) -> Result<Vec<BeforeLinking>, EngineError> {
    Ok(before_linking_report(platform, version)?.offered)
}

/// As [`before_linking`], also naming each linked account that is not offered and why
/// (N3-10). Accounts never linked by Linkstone are in neither list.
pub fn before_linking_report(
    platform: &Platform,
    version: &VersionInput,
) -> Result<BeforeLinkingReport, EngineError> {
    let fs = platform.fs.as_ref();
    let store = Store::new(&version.folder);
    let contents = journal::read(fs, &store.linkstone_dir().join(JOURNAL_FILE))?;
    let mut report = BeforeLinkingReport::default();
    if contents.health != Health::Healthy {
        report.look_only = true;
        return Ok(report);
    }
    let ops = view(&contents);
    let main = crate::plan::journal_main(&ops);
    let mut moved: BTreeSet<EncodedPath> = BTreeSet::new();
    for o in &ops {
        for uv in o.units.values().filter(|u| u.end == Some(End::Committed)) {
            for s in &uv.spec.steps {
                if let Step::Move {
                    from,
                    role: MoveRole::Restore,
                    ..
                } = s
                {
                    moved.insert(from.clone());
                }
            }
        }
    }
    for a in &version.accounts {
        if main.as_ref().is_some_and(|m| m.as_os_str() == a.folder) {
            continue;
        }
        // The first finished operation, oldest first, that set this account's own folder
        // aside into a restore point not since brought back.
        let mut found = None;
        let mut adopted_by = None;
        'ops: for o in &ops {
            if o.end != Some(End::Committed) {
                continue;
            }
            for uv in o.units.values().filter(|u| u.end == Some(End::Committed)) {
                if uv.spec.account.as_ref().map(|f| f.as_os_str()) == Some(a.folder.as_os_str())
                    && uv
                        .spec
                        .steps
                        .iter()
                        .any(|s| matches!(s, Step::Adopt { .. }))
                    && adopted_by.is_none()
                {
                    adopted_by = Some(o);
                }
            }
            for (folder, spec) in undoable_units(o) {
                if folder != a.folder || spec.steps.iter().any(|s| matches!(s, Step::Adopt { .. }))
                {
                    continue;
                }
                if let crate::plan::PastP::Folder { slot } = crate::plan::past_of(&spec, &folder).p
                    && !moved.contains(&slot)
                {
                    found = Some((o, spec));
                    break 'ops;
                }
            }
        }
        let not_offered = |o: &crate::runner::OpView, reason| NotOfferedAccount {
            account: a.id.clone(),
            op: Some(o.op),
            when: Some(o.ts.clone()),
            reason,
        };
        let Some((o, spec)) = found else {
            if let Some(o) = adopted_by {
                report
                    .not_offered
                    .push(not_offered(o, NotOffered::LinkedBeforeLinkstone));
            }
            continue;
        };
        if crate::plan::main_changed_since(&ops, o) {
            report
                .not_offered
                .push(not_offered(o, NotOffered::MainChangedSince));
            continue;
        }
        let mut points = 0;
        let mut problem = None;
        for s in &spec.steps {
            if let Step::MakeRestorePoint { manifest, .. } = s {
                points += 1;
                let state = match store.check(fs, &manifest.id) {
                    Ok(check) => backup_of(&check).0,
                    Err(_) => BackupState::Missing,
                };
                match state {
                    BackupState::Ok => {}
                    BackupState::Partial { have, total } => {
                        problem.get_or_insert(NotOffered::BackupPartial { have, total });
                    }
                    _ => problem = Some(NotOffered::BackupMissing),
                }
            }
        }
        if points == 0 {
            problem = Some(NotOffered::BackupMissing);
        }
        if let Some(reason) = problem {
            report.not_offered.push(not_offered(o, reason));
            continue;
        }
        report.offered.push(BeforeLinking {
            account: a.id.clone(),
            op: o.op,
            when: o.ts.clone(),
        });
    }
    Ok(report)
}
