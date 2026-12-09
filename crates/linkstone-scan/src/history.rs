//! What the journal says about a version, read without the lock (FAILURE-MODES section 4,
//! CR-02, CR-03, CR-07). Never writes: the journal belongs to the engine.
//!
//! Step names, `begin` keys and copy record shapes come from the engine's own
//! [`linkstone_engine::records`], so the two crates cannot drift. How they are read:
//!
//! - Records are grouped into units by `data.u` (the engine writes it on every unit
//!   record). A unit that ends in `unit_abandon` was put back exactly as it was: none of
//!   its done records say anything about the end state, even in an operation that commits.
//!   Records without `u` (written before units existed) form one unit per account.
//! - In a committed operation (or for `adopted`, which needs no commit), the done records
//!   of the units that were not put back decide each account's state, the last one
//!   winning: `S5` (verified linked to the main, also the verify of a bring back of a link
//!   to the main) and `adopted` mean linked; `U2`, `U3`, `U4` (saved, brought back,
//!   verified as its own) and `M1` (the new main's own folder set aside) mean not linked.
//! - `begin.main` is the main after the operation.
//! - Copies: `C0 {thing, file, sourceSha256, targetSha256}` and `C3 {thing, file,
//!   sha256}` of the same unit and file make one [`CopyFact`].

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ffi::OsString;
use std::path::Path;

use linkstone_core::journal::{self, Contents, Health, Phase, Record, steps};
use linkstone_core::model::OpId;
use linkstone_core::platform::Fs;
use linkstone_engine::records;
use serde_json::Value;

/// The record shapes this crate relies on, named from the engine's [`records`].
pub mod conventions {
    use linkstone_engine::records;

    /// `begin` data: the operation kind (`share`, `repair`, `update`, `changeMain`,
    /// `stopSharing`, `takeOver`, `bringBack`, `sweep`).
    pub const KIND: &str = "kind";
    /// `begin` data: the main's account folder name after the operation, as a string.
    pub const MAIN: &str = "main";
    /// Done records that leave the account linked to the main.
    pub const LINKED_STEPS: [&str; 2] = [records::S5, records::ADOPTED];
    /// Done records that leave the account with its own settings (or none linked).
    pub const UNLINKED_STEPS: [&str; 4] = [records::U2, records::U3, records::U4, records::M1];
    /// Copy one file, planned: `{thing, file, sourceSha256, targetSha256}`.
    pub const COPY_PLANNED: &str = records::C0;
    /// Copy one file, replaced: `{thing, file, sha256}`.
    pub const COPY_REPLACED: &str = records::C3;
    pub const THING: &str = "thing";
    pub const FILE: &str = "file";
    pub const SOURCE_SHA: &str = "sourceSha256";
    pub const TARGET_SHA: &str = "targetSha256";
    pub const SHA: &str = "sha256";
    /// The unit number on every unit record.
    pub const UNIT_NUMBER: &str = "u";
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

/// Which unit a record belongs to: `data.u` when present, else one per account.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum UnitKey {
    Numbered(u64),
    Account(OsString),
    None,
}

fn unit_key(r: &Record) -> UnitKey {
    match r.data.get(conventions::UNIT_NUMBER).and_then(Value::as_u64) {
        Some(u) => UnitKey::Numbered(u),
        None => match &r.unit {
            Some(u) => UnitKey::Account(u.as_os_str().to_os_string()),
            None => UnitKey::None,
        },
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
    // Units put back exactly as they were: their records say nothing about the end state.
    let abandoned: HashSet<(OpId, UnitKey)> = c
        .records
        .iter()
        .filter(|r| r.phase == Phase::Done && r.step == records::UNIT_ABANDON)
        .map(|r| (r.op, unit_key(r)))
        .collect();

    let mut planned: BTreeMap<(OpId, UnitKey, OsString, String), CopyFact> = BTreeMap::new();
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
        let key = unit_key(r);
        if abandoned.contains(&(r.op, key.clone())) {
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
            copy_record(r, u, key, &mut planned, &mut h.copies);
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
    key: UnitKey,
    planned: &mut BTreeMap<(OpId, UnitKey, OsString, String), CopyFact>,
    out: &mut Vec<CopyFact>,
) {
    let (Some(thing), Some(file)) = (
        text(&r.data, conventions::THING),
        text(&r.data, conventions::FILE),
    ) else {
        return;
    };
    let key = (r.op, key, unit.clone(), file.clone());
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

#[cfg(test)]
mod tests {
    use super::*;
    use linkstone_core::journal::encode_line;
    use linkstone_core::model::EncodedPath;
    use serde_json::json;

    struct Writer {
        lines: String,
        seq: u64,
    }

    impl Writer {
        fn rec(&mut self, op: OpId, unit: Option<&str>, step: &str, phase: Phase, data: Value) {
            self.seq += 1;
            let r = Record {
                v: 1,
                seq: self.seq,
                op,
                unit: unit.map(EncodedPath::new),
                step: step.into(),
                phase,
                ts: "2026-12-01T10:00:00Z".into(),
                data,
            };
            self.lines.push_str(&encode_line(&r).unwrap());
            self.lines.push('\n');
        }
    }

    /// The engine's shapes: numbered units, a unit put back inside an operation that still
    /// commits, a bring back of a link to the main verified with `S5`.
    #[test]
    fn units_put_back_say_nothing_and_the_last_record_wins() {
        let mut w = Writer {
            lines: String::new(),
            seq: 0,
        };
        let op = OpId::new();
        w.rec(
            op,
            None,
            steps::BEGIN,
            Phase::Intent,
            json!({"kind": "share", "main": "1#1"}),
        );
        // Unit 0 (1#2): linked and verified, then put back.
        w.rec(
            op,
            Some("1#2"),
            records::UNIT,
            Phase::Intent,
            json!({"u": 0}),
        );
        w.rec(
            op,
            Some("1#2"),
            records::S5,
            Phase::Done,
            json!({"u": 0, "i": 4}),
        );
        w.rec(
            op,
            Some("1#2"),
            records::C0,
            Phase::Done,
            json!({"u": 0, "thing": "keybinds", "file": "bindings-cache.wtf", "sourceSha256": "a", "targetSha256": null}),
        );
        w.rec(
            op,
            Some("1#2"),
            records::C3,
            Phase::Done,
            json!({"u": 0, "thing": "keybinds", "file": "bindings-cache.wtf", "sha256": "a"}),
        );
        w.rec(
            op,
            Some("1#2"),
            records::UNIT_ABANDON,
            Phase::Done,
            json!({"u": 0}),
        );
        // Unit 1 (1#3): linked and committed.
        w.rec(
            op,
            Some("1#3"),
            records::S5,
            Phase::Done,
            json!({"u": 1, "i": 4}),
        );
        w.rec(
            op,
            Some("1#3"),
            records::C0,
            Phase::Done,
            json!({"u": 1, "thing": "keybinds", "file": "bindings-cache.wtf", "sourceSha256": "a", "targetSha256": "b"}),
        );
        w.rec(
            op,
            Some("1#3"),
            records::C3,
            Phase::Done,
            json!({"u": 1, "thing": "keybinds", "file": "bindings-cache.wtf", "sha256": "a"}),
        );
        w.rec(
            op,
            Some("1#3"),
            records::UNIT_COMMIT,
            Phase::Done,
            json!({"u": 1}),
        );
        w.rec(op, None, steps::COMMIT, Phase::Done, json!({}));

        // A bring back of 1#3's link: saved (U2), placed (U3), verified as a link to the
        // main (S5): linked again.
        let back = OpId::new();
        w.rec(
            back,
            None,
            steps::BEGIN,
            Phase::Intent,
            json!({"kind": "bringBack", "main": "1#1"}),
        );
        w.rec(
            back,
            Some("1#3"),
            records::U2,
            Phase::Done,
            json!({"u": 0, "i": 1}),
        );
        w.rec(
            back,
            Some("1#3"),
            records::U3,
            Phase::Done,
            json!({"u": 0, "i": 3}),
        );
        w.rec(
            back,
            Some("1#3"),
            records::S5,
            Phase::Done,
            json!({"u": 0, "i": 4}),
        );
        w.rec(
            back,
            Some("1#3"),
            records::UNIT_COMMIT,
            Phase::Done,
            json!({"u": 0}),
        );
        w.rec(back, None, steps::COMMIT, Phase::Done, json!({}));

        let h = from_contents(&journal::parse(w.lines.as_bytes()));
        assert_eq!(h.health, HistoryHealth::Healthy);
        assert!(!h.says_linked(std::ffi::OsStr::new("1#2")));
        assert!(h.says_linked(std::ffi::OsStr::new("1#3")));
        assert_eq!(h.main.as_deref(), Some("1#1"));
        assert!(h.share_committed);
        // Only the committed unit's copy counts.
        assert_eq!(h.copies.len(), 1);
        assert_eq!(h.copies[0].unit, OsString::from("1#3"));
        assert_eq!(h.copies[0].target_before.as_deref(), Some("b"));
        assert!(h.unfinished.is_empty());
    }

    #[test]
    fn unlinked_by_unlink_all_and_main_change() {
        let mut w = Writer {
            lines: String::new(),
            seq: 0,
        };
        let link = OpId::new();
        w.rec(
            link,
            None,
            steps::BEGIN,
            Phase::Intent,
            json!({"kind": "share", "main": "1#1"}),
        );
        w.rec(link, Some("1#2"), records::S5, Phase::Done, json!({"u": 0}));
        w.rec(link, Some("1#3"), records::S5, Phase::Done, json!({"u": 1}));
        w.rec(link, None, steps::COMMIT, Phase::Done, json!({}));
        let unlink = OpId::new();
        w.rec(
            unlink,
            None,
            steps::BEGIN,
            Phase::Intent,
            json!({"kind": "stopSharing", "main": "1#1"}),
        );
        w.rec(
            unlink,
            Some("1#2"),
            records::U2,
            Phase::Done,
            json!({"u": 0}),
        );
        w.rec(
            unlink,
            Some("1#2"),
            records::U_COPY,
            Phase::Done,
            json!({"u": 0}),
        );
        w.rec(
            unlink,
            Some("1#2"),
            records::U4,
            Phase::Done,
            json!({"u": 0}),
        );
        w.rec(unlink, None, steps::COMMIT, Phase::Done, json!({}));
        let change = OpId::new();
        w.rec(
            change,
            None,
            steps::BEGIN,
            Phase::Intent,
            json!({"kind": "changeMain", "main": "1#3", "previousMain": "1#1"}),
        );
        w.rec(
            change,
            Some("1#3"),
            records::M1,
            Phase::Done,
            json!({"u": 0}),
        );
        w.rec(
            change,
            Some("1#1"),
            records::M2,
            Phase::Done,
            json!({"u": 0}),
        );
        w.rec(
            change,
            Some("1#1"),
            records::S5,
            Phase::Done,
            json!({"u": 0}),
        );
        w.rec(change, None, steps::COMMIT, Phase::Done, json!({}));
        let h = from_contents(&journal::parse(w.lines.as_bytes()));
        assert!(!h.says_linked(std::ffi::OsStr::new("1#2")));
        assert!(!h.says_linked(std::ffi::OsStr::new("1#3")), "the new main");
        assert!(h.says_linked(std::ffi::OsStr::new("1#1")), "the old main");
        assert_eq!(h.main.as_deref(), Some("1#3"));
    }
}
