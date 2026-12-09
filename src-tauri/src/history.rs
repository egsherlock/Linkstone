//! History for the interface, from the engine's own reading of the journal and restore
//! points (`linkstone_engine::history`), with what the contract adds: the things each
//! entry changed, the entry a bring back undid, the one that undid it, and the main when
//! it was made. Copied files come from the engine's own reading of copy records
//! (`records::copy_history`): a bring back voids the copies it undid, and a "confirmed
//! the same" record is never a copy. Reads only.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use linkstone_core::journal::{self, Phase, steps};
use linkstone_core::model::OpId;
use linkstone_core::platform::Platform;
use linkstone_core::restore::Store;
use linkstone_engine::history::{BackupState as EBackup, EntryState, NotUndoable as ENot};
use linkstone_engine::records;
use linkstone_engine::{OpKind, VersionInput};
use linkstone_scan::status::LinkThing;
use serde_json::Value;

use crate::wire::{BackupState, HistoryEntry, HistoryKind, MovedBack, NotUndoable};

fn kind_of(k: OpKind) -> Option<HistoryKind> {
    Some(match k {
        OpKind::Link | OpKind::TakeOver => HistoryKind::Link,
        OpKind::Fix => HistoryKind::Repair,
        OpKind::Update => HistoryKind::Update,
        OpKind::ChangeMain => HistoryKind::ChangeMain,
        OpKind::UnlinkAll => HistoryKind::UnlinkAll,
        OpKind::BringBack => HistoryKind::BringBack,
        // Start-up tidying is not something the user did; a kind a newer engine adds is
        // left out rather than misnamed.
        #[allow(unreachable_patterns)]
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

/// What the journal adds per operation: the things changed (from the units that were not
/// put back), the `begin` header's `from` and `main`.
#[derive(Default)]
struct OpFacts {
    things: Vec<LinkThing>,
    from: Option<OpId>,
    main: Option<String>,
}

fn facts(platform: &Platform, input: &VersionInput) -> HashMap<OpId, OpFacts> {
    let path = input
        .folder
        .join(journal::LINKSTONE_DIR)
        .join(journal::JOURNAL_FILE);
    let mut out: HashMap<OpId, OpFacts> = HashMap::new();
    let Ok(contents) = journal::read(platform.fs.as_ref(), &path) else {
        return out;
    };
    let unit = |data: &Value| data.get("u").and_then(Value::as_u64);
    let abandoned: HashSet<(OpId, Option<u64>)> = contents
        .records
        .iter()
        .filter(|r| r.phase == Phase::Done && r.step == records::UNIT_ABANDON)
        .map(|r| (r.op, unit(&r.data)))
        .collect();
    let addon_steps = [
        records::S5,
        records::ADOPTED,
        records::U3,
        records::U4,
        records::M2,
    ];
    // Copies, as the engine reads them: only real copies, never voided ones.
    for c in records::copy_history(&contents) {
        if c.same {
            continue;
        }
        if let Some(t) = thing_of(&c.thing) {
            let f = out.entry(c.op).or_default();
            if !f.things.contains(&t) {
                f.things.push(t);
            }
        }
    }
    for r in &contents.records {
        let f = out.entry(r.op).or_default();
        if r.step == steps::BEGIN {
            f.from = r
                .data
                .get("from")
                .and_then(Value::as_str)
                .and_then(OpId::parse);
            f.main = r
                .data
                .get("main")
                .and_then(Value::as_str)
                .map(str::to_string);
            continue;
        }
        if r.phase != Phase::Done || abandoned.contains(&(r.op, unit(&r.data))) {
            continue;
        }
        if addon_steps.contains(&r.step.as_str()) && !f.things.contains(&LinkThing::AddonSettings) {
            f.things.push(LinkThing::AddonSettings);
        }
    }
    for f in out.values_mut() {
        f.things.sort();
    }
    out
}

/// One version's entries, newest first, the count of other tools' backups and the bytes
/// every restore point on disk holds. `can_undo`: this build can bring things back.
pub fn entries(
    platform: &Platform,
    input: &VersionInput,
    can_undo: bool,
) -> (Vec<HistoryEntry>, u32, u64) {
    let h = match linkstone_engine::history(platform, input) {
        Ok(h) => h,
        Err(e) => {
            log::warn!("history could not be read: {e}");
            return (Vec::new(), 0, 0);
        }
    };
    let facts = facts(platform, input);
    let order: BTreeMap<&linkstone_core::model::AccountId, usize> = input
        .accounts
        .iter()
        .enumerate()
        .map(|(i, a)| (&a.id, i))
        .collect();
    // Bring backs name the entry they undid; the newest one marks it.
    let mut undone_by: HashMap<OpId, OpId> = HashMap::new();
    for e in h.entries.iter().rev() {
        if e.kind == Some(OpKind::BringBack)
            && e.state == EntryState::Done
            && let Some(from) = facts.get(&e.op).and_then(|f| f.from)
        {
            undone_by.insert(from, e.op);
        }
    }
    let mut out = Vec::new();
    for e in &h.entries {
        if e.state != EntryState::Done {
            continue;
        }
        let Some(kind) = e.kind.and_then(kind_of) else {
            continue;
        };
        let f = facts.get(&e.op);
        let mut accounts = e.accounts.clone();
        accounts.sort_by_key(|a| order.get(a).copied().unwrap_or(usize::MAX));
        accounts.dedup();
        let undone = undone_by.get(&e.op).map(|o| o.to_string());
        out.push(HistoryEntry {
            id: e.op.to_string(),
            version_id: input.id.0.clone(),
            when: e.when.clone(),
            kind,
            account_ids: accounts.into_iter().map(|a| a.0).collect(),
            things: f.map(|f| f.things.clone()).unwrap_or_default(),
            new_main: if kind == HistoryKind::ChangeMain {
                f.and_then(|f| f.main.clone())
            } else {
                None
            },
            undid: f.and_then(|f| f.from).map(|o| o.to_string()),
            // Exactly the engine's answer (and never in the look-only build).
            undoable: can_undo && e.undoable,
            undone_by: undone,
            backup: match e.backup {
                EBackup::None | EBackup::Ok => BackupState::Ok,
                EBackup::Missing => BackupState::Missing,
                EBackup::Partial { have, total } => BackupState::Partial { have, total },
                #[allow(unreachable_patterns)]
                _ => BackupState::Missing,
            },
            restore_point_bytes: e.restore_point_bytes,
            saved_to: None,
            adopted: (!e.adopted.is_empty())
                .then(|| e.adopted.iter().map(|a| a.0.clone()).collect()),
            moved_back: (!e.moved_back.is_empty()).then(|| {
                e.moved_back
                    .iter()
                    .map(|m| MovedBack {
                        by: m.by.to_string(),
                        when: m.when.clone(),
                        files: m.files,
                    })
                    .collect()
            }),
            not_undoable: e.not_undoable.map(|n| match n {
                ENot::NotFinished => NotUndoable::NotFinished,
                ENot::NothingToBringBack => NotUndoable::NothingToBringBack,
                ENot::MainChangedSince => NotUndoable::MainChangedSince,
                ENot::BackupMissing => NotUndoable::BackupMissing,
                #[allow(unreachable_patterns)]
                _ => NotUndoable::NothingToBringBack,
            }),
            // The `begin` record names the main after the operation; for anything but a
            // change of main that is the main it was made under.
            main_then: (e.not_undoable == Some(ENot::MainChangedSince))
                .then(|| f.and_then(|f| f.main.clone()))
                .flatten(),
        });
    }
    (out, h.older_backups.len() as u32, h.stored_bytes)
}

/// The restore point folder of a history entry, if it has one on disk.
pub fn restore_point_path(
    platform: &Platform,
    input: &VersionInput,
    history_id: &str,
) -> Option<PathBuf> {
    let op = OpId::parse(history_id)?;
    let h = linkstone_engine::history(platform, input).ok()?;
    let e = h.entries.iter().find(|e| e.op == op)?;
    let store = Store::new(&input.folder);
    e.restore_points
        .iter()
        .map(|id| store.root().join(id.as_str()))
        .find(|p| {
            platform
                .fs
                .file_info(p)
                .is_ok_and(|i| i.is_dir && !i.is_link)
        })
}
