//! History for the look-only build: what each version's journal and restore points say,
//! read without the lock and without changing anything. Empty when Linkstone has never
//! changed that version. Phase 2 replaces this with the engine's own history, which knows
//! the record conventions in full; this reads only the `begin` conventions the detection
//! crate documents (`linkstone_scan::history::conventions`) and the restore points'
//! manifests.

use std::collections::{BTreeMap, HashMap};

use linkstone_core::journal::{self, Record, steps};
use linkstone_core::model::OpId;
use linkstone_core::platform::Fs;
use linkstone_core::restore::{Check, Store};
use linkstone_scan::detect::Version;
use linkstone_scan::history::conventions;
use linkstone_scan::status::LinkThing;

use crate::wire::{BackupState, HistoryEntry, HistoryKind};

fn kind_of(name: &str) -> Option<HistoryKind> {
    Some(match name {
        "share" | "link" => HistoryKind::Link,
        "repair" => HistoryKind::Repair,
        "update" => HistoryKind::Update,
        "changeMain" => HistoryKind::ChangeMain,
        "stopSharing" | "unlinkAll" => HistoryKind::UnlinkAll,
        "bringBack" => HistoryKind::BringBack,
        "backup" => HistoryKind::Backup,
        _ => return None,
    })
}

fn thing_of(key: &str) -> Option<LinkThing> {
    Some(match key {
        "addonSettings" => LinkThing::AddonSettings,
        "keybinds" => LinkThing::Keybinds,
        "macros" => LinkThing::Macros,
        "hudLayout" => LinkThing::HudLayout,
        "gameSettings" => LinkThing::GameSettings,
        "chatWindows" => LinkThing::ChatWindows,
        _ => return None,
    })
}

/// What the restore points say, by operation.
fn restore_points(fs: &dyn Fs, version: &Version) -> HashMap<OpId, (BackupState, u64)> {
    let store = Store::new(&version.path);
    let mut out = HashMap::new();
    let Ok(ids) = store.list(fs) else {
        return out;
    };
    for id in ids {
        match store.check(fs, &id) {
            Ok(Check::Complete(m)) => {
                out.insert(m.op, (BackupState::Ok, m.total_bytes()));
            }
            Ok(Check::Partial {
                manifest,
                have,
                total,
            }) => {
                out.insert(
                    manifest.op,
                    (BackupState::Partial { have, total }, manifest.total_bytes()),
                );
            }
            _ => {}
        }
    }
    out
}

/// One version's committed operations, newest first (by journal sequence, never by time).
pub fn entries(fs: &dyn Fs, version: &Version) -> Vec<HistoryEntry> {
    let path = version
        .path
        .join(journal::LINKSTONE_DIR)
        .join(journal::JOURNAL_FILE);
    let Ok(contents) = journal::read(fs, &path) else {
        return Vec::new();
    };
    if contents.missing || contents.records.is_empty() {
        return Vec::new();
    }
    let mut ops: BTreeMap<OpId, Vec<&Record>> = BTreeMap::new();
    for r in &contents.records {
        ops.entry(r.op).or_default().push(r);
    }
    let points = restore_points(fs, version);
    let order: HashMap<&std::ffi::OsStr, (u32, usize)> = version
        .accounts
        .iter()
        .enumerate()
        .map(|(i, a)| (a.folder_name.as_os_str(), (a.licence_index, i)))
        .collect();

    let mut out: Vec<(u64, HistoryEntry)> = Vec::new();
    for (op, records) in ops {
        if !records.iter().any(|r| r.step == steps::COMMIT) {
            continue;
        }
        let Some(begin) = records.iter().find(|r| r.step == steps::BEGIN) else {
            continue;
        };
        let Some(kind) = begin
            .data
            .get(conventions::KIND)
            .and_then(|k| k.as_str())
            .and_then(kind_of)
        else {
            continue;
        };
        let mut units: Vec<&std::ffi::OsStr> = Vec::new();
        let mut things: Vec<LinkThing> = Vec::new();
        for r in &records {
            if let Some(u) = &r.unit
                && !units.contains(&u.as_os_str())
            {
                units.push(u.as_os_str());
            }
            if conventions::LINKED_STEPS.contains(&r.step.as_str())
                || conventions::UNLINKED_STEPS.contains(&r.step.as_str())
            {
                things.push(LinkThing::AddonSettings);
            }
            if let Some(t) = r
                .data
                .get(conventions::THING)
                .and_then(|t| t.as_str())
                .and_then(thing_of)
            {
                things.push(t);
            }
        }
        units.sort_by_key(|u| order.get(u).copied().unwrap_or((u32::MAX, usize::MAX)));
        things.sort();
        things.dedup();
        let (backup, bytes) = points
            .get(&op)
            .copied()
            .unwrap_or((BackupState::Missing, 0));
        let last_seq = records.iter().map(|r| r.seq).max().unwrap_or(0);
        out.push((
            last_seq,
            HistoryEntry {
                id: op.to_string(),
                version_id: version.id.0.clone(),
                when: begin.ts.clone(),
                kind,
                account_ids: units
                    .iter()
                    .map(|u| u.to_string_lossy().into_owned())
                    .collect(),
                things,
                new_main: (kind == HistoryKind::ChangeMain)
                    .then(|| {
                        begin
                            .data
                            .get(conventions::MAIN)
                            .and_then(|m| m.as_str())
                            .map(str::to_string)
                    })
                    .flatten(),
                undid: None,
                undone_by: None,
                // Bringing back needs the engine (phase 2).
                undoable: false,
                backup,
                restore_point_bytes: bytes,
                saved_to: None,
            },
        ));
    }
    out.sort_by_key(|e| std::cmp::Reverse(e.0));
    out.into_iter().map(|(_, e)| e).collect()
}

/// The restore point folder of a history entry, if one exists.
pub fn restore_point_path(
    fs: &dyn Fs,
    version: &Version,
    history_id: &str,
) -> Option<std::path::PathBuf> {
    let op = OpId::parse(history_id)?;
    let store = Store::new(&version.path);
    for id in store.list(fs).ok()? {
        match store.check(fs, &id) {
            Ok(Check::Complete(m)) if m.op == op => return Some(store.root().join(id.as_str())),
            Ok(Check::Partial { manifest, .. }) if manifest.op == op => {
                return Some(store.root().join(id.as_str()));
            }
            _ => {}
        }
    }
    None
}
