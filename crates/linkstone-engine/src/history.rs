//! History, derived from the journal and the restore points on disk (EX-02, EX-19,
//! EX-20, CR-04). Reads only.

use std::collections::BTreeSet;
use std::ffi::OsString;

use linkstone_core::ErrorCode;
use linkstone_core::journal::{self, Health, JOURNAL_FILE};
use linkstone_core::model::{AccountId, OpId};
use linkstone_core::platform::Platform;
use linkstone_core::restore::{Check, RestorePointId, Store};
use linkstone_core::walk;
use serde::{Deserialize, Serialize};

use crate::error::EngineError;
use crate::exec::unit_accounts;
use crate::input::{VersionInput, account_rel};
use crate::plan::{OpHeader, OpKind, older_backups, undoable_units};
use crate::runner::{End, view};
use crate::steps::Step;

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
        for uv in o.units.values() {
            for s in &uv.spec.steps {
                if let Step::MakeRestorePoint { manifest, .. } = s {
                    known_rps.insert(manifest.id.clone());
                    if uv.end == Some(End::Committed) {
                        rps.push(manifest.id.clone());
                    }
                }
            }
            match uv.end {
                Some(End::Committed) => accounts.extend(unit_accounts(version, &uv.spec)),
                Some(End::Abandoned) => put_back.extend(unit_accounts(version, &uv.spec)),
                None => {}
            }
        }
        if kind == Some(OpKind::Sweep) && accounts.is_empty() {
            continue;
        }
        let state = match o.end {
            None => EntryState::Interrupted,
            Some(_) if accounts.is_empty() => EntryState::PutBack,
            Some(_) => EntryState::Done,
        };
        let mut backup = BackupState::None;
        let mut bytes = 0u64;
        let (mut have_all, mut total_all, mut missing) = (0u64, 0u64, false);
        for id in &rps {
            let check = store.check(fs, id)?;
            let (b, n) = backup_of(&check);
            bytes += n;
            match b {
                BackupState::Missing => missing = true,
                BackupState::Partial { have, total } => {
                    have_all += have;
                    total_all += total;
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
        let undoable =
            o.end.is_some() && !undoable_units(o).is_empty() && backup != BackupState::Missing;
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
                        let t = walk::totals(&e);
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
    Ok(History {
        entries,
        older_backups: older,
        found_on_disk,
        look_only,
    })
}
