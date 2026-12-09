//! What the journal says about a version, read without the lock (FAILURE-MODES section 4,
//! CR-02, CR-03, CR-07). Never writes: the journal belongs to the engine.
//!
//! The base layer fixes only `begin`, `commit`, `abandon`, `adopted` and `torn_tail`. The
//! step names and `data` keys in [`conventions`] are what this crate reads from the
//! engine's records; the engine must write them this way.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ffi::OsString;
use std::path::Path;

use linkstone_core::journal::{self, Contents, Health, Phase, Record, steps};
use linkstone_core::model::OpId;
use linkstone_core::platform::Fs;
use serde_json::Value;

/// The record shapes this crate relies on.
pub mod conventions {
    /// `begin` data: the operation kind (`share`, `repair`, `update`, `changeMain`,
    /// `stopSharing`, `bringBack`).
    pub const KIND: &str = "kind";
    /// `begin` data: the main's account folder name, as a string, for operations that set
    /// or keep a main.
    pub const MAIN: &str = "main";
    /// A `done` record with one of these steps, in a committed operation, means the unit
    /// (an account) was left linked to the main: S5 "verified" (section 4), or `adopted`
    /// (EX-01, which needs no commit).
    pub const LINKED_STEPS: [&str; 2] = ["S5", linkstone_core::journal::steps::ADOPTED];
    /// A `done` record with one of these steps, in a committed operation, means the unit
    /// was left not linked: U2 "current state saved" and U3/U4 of a bring back or "Stop
    /// sharing everything" (section 4).
    pub const UNLINKED_STEPS: [&str; 3] = ["U2", "U3", "U4"];
    /// Copy one file, C0 "planned" (`done`): `data` = `{"thing", "file", "sourceSha256",
    /// "targetSha256"}` where `targetSha256` is null when the target did not exist.
    pub const COPY_PLANNED: &str = "C0";
    /// Copy one file, C3 "replaced" (`done`): `data` = `{"thing", "file", "sha256"}`, the
    /// hash of what was written.
    pub const COPY_REPLACED: &str = "C3";
    pub const THING: &str = "thing";
    pub const FILE: &str = "file";
    pub const SOURCE_SHA: &str = "sourceSha256";
    pub const TARGET_SHA: &str = "targetSha256";
    pub const SHA: &str = "sha256";
}

/// One committed file copy into one account (CP rules), merged from C0 and C3.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyFact {
    pub seq: u64,
    /// The account written to, by folder name.
    pub unit: OsString,
    /// The `LinkThing` key, such as `keybinds`.
    pub thing: String,
    /// The file name, such as `bindings-cache.wtf`.
    pub file: String,
    /// The main's file hash when the copy was planned.
    pub source_sha: Option<String>,
    /// The account's file hash before the copy (none: it did not exist).
    pub target_before: Option<String>,
    /// The hash of what was written.
    pub written_sha: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnitFacts {
    /// Linked after the last committed operation that changed it.
    pub linked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HistoryHealth {
    /// No journal file (nothing done yet, or it was deleted: CR-04).
    Missing,
    Healthy,
    /// CR-03: look only.
    Damaged {
        line: usize,
    },
    /// CR-07: look only.
    Newer {
        found: u32,
    },
    /// The file exists but could not be read.
    Unreadable,
}

#[derive(Clone, Debug)]
pub struct History {
    pub health: HistoryHealth,
    /// Operations without a commit or abandon: recovery must run first.
    pub unfinished: Vec<OpId>,
    /// Every account folder name any record mentions.
    pub known_units: BTreeSet<OsString>,
    /// Per account folder name, the state its last committed link change left.
    pub units: BTreeMap<OsString, UnitFacts>,
    /// The main named by the last committed operation that named one.
    pub main: Option<String>,
    /// At least one operation linked an account and committed.
    pub share_committed: bool,
    pub copies: Vec<CopyFact>,
}

impl History {
    fn empty(health: HistoryHealth) -> History {
        History {
            health,
            unfinished: Vec::new(),
            known_units: BTreeSet::new(),
            units: BTreeMap::new(),
            main: None,
            share_committed: false,
            copies: Vec::new(),
        }
    }

    /// The journal says Linkstone (or an adoption) left this account linked.
    pub fn says_linked(&self, folder: &std::ffi::OsStr) -> bool {
        self.units.get(folder).is_some_and(|u| u.linked)
    }

    pub fn knows(&self, folder: &std::ffi::OsStr) -> bool {
        self.known_units.contains(folder)
    }
}

/// `<version>/Linkstone/journal.jsonl`, read without taking the lock.
pub fn read(fs: &dyn Fs, version_dir: &Path) -> History {
    let path = version_dir
        .join(journal::LINKSTONE_DIR)
        .join(journal::JOURNAL_FILE);
    match journal::read(fs, &path) {
        Ok(c) => from_contents(&c),
        Err(_) => History::empty(HistoryHealth::Unreadable),
    }
}

pub fn from_contents(c: &Contents) -> History {
    let health = match (&c.health, c.missing) {
        (_, true) => HistoryHealth::Missing,
        (Health::Healthy, false) => HistoryHealth::Healthy,
        (Health::Damaged { line, .. }, false) => HistoryHealth::Damaged { line: *line },
        (Health::Newer { found }, false) => HistoryHealth::Newer { found: *found },
    };
    let mut h = History::empty(health);
    h.unfinished = c.unfinished_ops();
    let committed: HashSet<OpId> = c
        .records
        .iter()
        .filter(|r| r.phase == Phase::Done && r.step == steps::COMMIT)
        .map(|r| r.op)
        .collect();

    let mut planned: BTreeMap<(OpId, OsString, String), CopyFact> = BTreeMap::new();
    for r in &c.records {
        if r.step == steps::TORN_TAIL {
            continue;
        }
        let unit = r.unit.as_ref().map(|u| u.as_os_str().to_os_string());
        if let Some(u) = &unit {
            h.known_units.insert(u.clone());
        }
        let is_committed = committed.contains(&r.op);
        if r.step == steps::BEGIN
            && is_committed
            && let Some(m) = r.data.get(conventions::MAIN).and_then(Value::as_str)
        {
            h.main = Some(m.to_string());
        }
        if r.phase != Phase::Done {
            continue;
        }
        let adopted = r.step == steps::ADOPTED;
        if let Some(u) = &unit
            && (is_committed || adopted)
        {
            if conventions::LINKED_STEPS.contains(&r.step.as_str()) {
                h.units.entry(u.clone()).or_default().linked = true;
                h.share_committed = true;
            } else if conventions::UNLINKED_STEPS.contains(&r.step.as_str()) {
                h.units.entry(u.clone()).or_default().linked = false;
            }
        }
        if is_committed && let Some(u) = &unit {
            copy_record(r, u, &mut planned, &mut h.copies);
        }
    }
    h.copies.sort_by_key(|c| c.seq);
    h
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

fn copy_record(
    r: &Record,
    unit: &OsString,
    planned: &mut BTreeMap<(OpId, OsString, String), CopyFact>,
    out: &mut Vec<CopyFact>,
) {
    let (Some(thing), Some(file)) = (
        text(&r.data, conventions::THING),
        text(&r.data, conventions::FILE),
    ) else {
        return;
    };
    let key = (r.op, unit.clone(), file.clone());
    if r.step == conventions::COPY_PLANNED {
        planned.insert(
            key,
            CopyFact {
                seq: r.seq,
                unit: unit.clone(),
                thing,
                file,
                source_sha: text(&r.data, conventions::SOURCE_SHA),
                target_before: text(&r.data, conventions::TARGET_SHA),
                written_sha: None,
            },
        );
    } else if r.step == conventions::COPY_REPLACED
        && let Some(mut fact) = planned.remove(&key)
    {
        fact.seq = r.seq;
        fact.written_sha = text(&r.data, conventions::SHA);
        out.push(fact);
    }
}
