//! The write-ahead journal (FAILURE-MODES I-4, section 4, CR-02, CR-03, CR-07).
//!
//! One file per game version, `<version>\Linkstone\journal.jsonl`, one JSON object per
//! line: `{"v","seq","op","unit","step","phase","ts","data","crc"}`. `crc` is the CRC-32
//! (IEEE) of the line's bytes with `,"crc":N` removed, so the check does not depend on how
//! a reader re-serialises `data`. Each append is flushed to disk before it returns.
//!
//! Reading: a damaged *last* run of lines is a torn tail (its action never started,
//! CR-02) and is ignored. A damaged line anywhere else, a sequence number that does not
//! increase, or a bad checksum before the end means safe mode (CR-03). A record with a
//! newer `v` means read-only (CR-07). When a writer opens a journal with a torn tail it
//! appends a `torn_tail` record naming the damaged bytes, so the next reader knows they
//! were seen and skips them instead of going to safe mode.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::CoreError;
use crate::model::{EncodedPath, OpId};
use crate::platform::{Clock, FileLock, Fs, PlatformErrorKind};

pub const SCHEMA_VERSION: u32 = 1;
/// `<version>\Linkstone`.
pub const LINKSTONE_DIR: &str = "Linkstone";
pub const JOURNAL_FILE: &str = "journal.jsonl";
pub const LOCK_FILE: &str = "lock";

/// Step names the base layer itself uses or reserves. The engine adds its own (S1..S5,
/// C1..C3, U1..U4...) as plain strings.
pub mod steps {
    /// An operation starts; `data` describes it.
    pub const BEGIN: &str = "begin";
    /// The operation is finished. Written with [`super::Phase::Done`].
    pub const COMMIT: &str = "commit";
    /// The operation was put back or abandoned. Written with [`super::Phase::Done`].
    pub const ABANDON: &str = "abandon";
    /// A healthy link found on disk was adopted (EX-01).
    pub const ADOPTED: &str = "adopted";
    /// Acknowledges a torn tail (written by [`super::Journal::open`]).
    pub const TORN_TAIL: &str = "torn_tail";
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Intent,
    Done,
}

/// One journal record. Field order is the on-disk order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub v: u32,
    pub seq: u64,
    pub op: OpId,
    /// The account the record is about, by folder name (lossless), if any.
    pub unit: Option<EncodedPath>,
    pub step: String,
    pub phase: Phase,
    /// UTC, RFC 3339. Informational only: order comes from `seq` (CR-06).
    pub ts: String,
    pub data: Value,
}

/// A damaged region of the journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamagedRegion {
    /// Byte offset of the first damaged byte.
    pub offset: u64,
    /// Length in bytes, not counting the newline that ends the region, if any.
    pub len: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Health {
    Healthy,
    /// CR-03: a damaged line before the end. `line` is 1-based.
    Damaged {
        line: usize,
        reason: String,
    },
    /// CR-07: written by a newer Linkstone.
    Newer {
        found: u32,
    },
}

/// Everything read from a journal file.
#[derive(Debug, Clone, PartialEq)]
pub struct Contents {
    /// Valid records in file order, torn-tail acknowledgements included.
    pub records: Vec<Record>,
    /// No journal file exists (CR-04: rebuild from disk, never assume nothing was done).
    pub missing: bool,
    /// A torn tail not yet acknowledged (CR-02); ignored.
    pub torn_tail: Option<DamagedRegion>,
    pub health: Health,
}

impl Contents {
    /// Operations that have records but neither a `commit` nor an `abandon`, in order of
    /// their first record.
    pub fn unfinished_ops(&self) -> Vec<OpId> {
        let mut order: Vec<OpId> = Vec::new();
        let mut finished = std::collections::HashSet::new();
        for r in &self.records {
            if r.step == steps::TORN_TAIL {
                continue;
            }
            if !order.contains(&r.op) {
                order.push(r.op);
            }
            if r.phase == Phase::Done && (r.step == steps::COMMIT || r.step == steps::ABANDON) {
                finished.insert(r.op);
            }
        }
        order.retain(|op| !finished.contains(op));
        order
    }

    /// Records of one operation, in sequence order.
    pub fn records_of(&self, op: OpId) -> impl Iterator<Item = &Record> {
        self.records.iter().filter(move |r| r.op == op)
    }

    pub fn last_seq(&self) -> u64 {
        self.records.last().map_or(0, |r| r.seq)
    }
}

// ---------------------------------------------------------------------------------------
// Encoding

/// CRC-32 (IEEE 802.3, reflected, polynomial 0xEDB88320).
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

const CRC_KEY: &str = ",\"crc\":";

/// One record as a line, without the trailing newline.
pub fn encode_line(record: &Record) -> Result<String, CoreError> {
    let body = serde_json::to_string(record).map_err(|e| CoreError::Encoding {
        what: "journal record",
        detail: e.to_string(),
    })?;
    let crc = crc32(body.as_bytes());
    let mut line = body;
    line.pop(); // the closing brace
    line.push_str(CRC_KEY);
    line.push_str(&crc.to_string());
    line.push('}');
    Ok(line)
}

#[derive(Debug)]
enum LineError {
    Bad(String),
    Newer(u32),
}

fn decode_line(line: &[u8]) -> Result<Record, LineError> {
    let text = std::str::from_utf8(line).map_err(|_| LineError::Bad("not UTF-8".into()))?;
    let without_brace = text
        .strip_suffix('}')
        .ok_or_else(|| LineError::Bad("does not end with }".into()))?;
    let at = without_brace
        .rfind(CRC_KEY)
        .ok_or_else(|| LineError::Bad("no crc".into()))?;
    let digits = &without_brace[at + CRC_KEY.len()..];
    let stored: u32 = digits
        .parse()
        .map_err(|_| LineError::Bad("crc is not a number".into()))?;
    let body = format!("{}}}", &without_brace[..at]);
    if crc32(body.as_bytes()) != stored {
        return Err(LineError::Bad("checksum mismatch".into()));
    }
    let value: Value =
        serde_json::from_str(&body).map_err(|e| LineError::Bad(format!("json: {e}")))?;
    let v = value
        .get("v")
        .and_then(Value::as_u64)
        .ok_or_else(|| LineError::Bad("no schema version".into()))?;
    let v = u32::try_from(v).map_err(|_| LineError::Bad("schema version too large".into()))?;
    if v > SCHEMA_VERSION {
        return Err(LineError::Newer(v));
    }
    serde_json::from_value(value).map_err(|e| LineError::Bad(format!("record: {e}")))
}

/// Parse a whole journal file's bytes.
pub fn parse(bytes: &[u8]) -> Contents {
    struct Line<'a> {
        offset: u64,
        bytes: &'a [u8],
    }
    let mut lines: Vec<Line> = Vec::new();
    let mut start = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\n' {
            lines.push(Line {
                offset: start as u64,
                bytes: &bytes[start..i],
            });
            start = i + 1;
        }
    }
    if start < bytes.len() {
        lines.push(Line {
            offset: start as u64,
            bytes: &bytes[start..],
        });
    }

    let mut contents = Contents {
        records: Vec::new(),
        missing: false,
        torn_tail: None,
        health: Health::Healthy,
    };
    let damaged = |line: usize, reason: String| Health::Damaged { line, reason };
    let mut i = 0usize;
    let mut last_seq: Option<u64> = None;
    while i < lines.len() {
        match decode_line(lines[i].bytes) {
            Ok(rec) => {
                if last_seq.is_some_and(|s| rec.seq <= s) {
                    contents.health = damaged(i + 1, "sequence number does not increase".into());
                    return contents;
                }
                last_seq = Some(rec.seq);
                contents.records.push(rec);
                i += 1;
            }
            Err(LineError::Newer(v)) => {
                contents.health = Health::Newer { found: v };
                return contents;
            }
            Err(LineError::Bad(reason)) => {
                // A run of damaged lines: torn tail if nothing valid follows, otherwise it
                // must be acknowledged by the very next record.
                let first = i;
                let region_start = lines[i].offset;
                let mut j = i;
                let mut next_valid: Option<Record> = None;
                while j < lines.len() {
                    match decode_line(lines[j].bytes) {
                        Ok(r) => {
                            next_valid = Some(r);
                            break;
                        }
                        Err(LineError::Newer(v)) => {
                            contents.health = Health::Newer { found: v };
                            return contents;
                        }
                        Err(LineError::Bad(_)) => j += 1,
                    }
                }
                let last_bad = &lines[j - 1];
                let region = DamagedRegion {
                    offset: region_start,
                    len: last_bad.offset + last_bad.bytes.len() as u64 - region_start,
                };
                match next_valid {
                    None => {
                        contents.torn_tail = Some(region);
                        return contents;
                    }
                    Some(ack) if is_ack_for(&ack, region) => {
                        i = j; // the ack itself is pushed on the next turn
                    }
                    Some(_) => {
                        contents.health = damaged(first + 1, reason);
                        return contents;
                    }
                }
            }
        }
    }
    contents
}

fn is_ack_for(record: &Record, region: DamagedRegion) -> bool {
    record.step == steps::TORN_TAIL
        && serde_json::from_value::<DamagedRegion>(record.data.clone()).ok() == Some(region)
}

/// Read a journal without taking the lock (status, `--check` mode, safe mode display).
pub fn read(fs: &dyn Fs, path: &Path) -> Result<Contents, CoreError> {
    match fs.read_own_file(path) {
        Ok(bytes) => Ok(parse(&bytes)),
        Err(e) if e.kind == PlatformErrorKind::NotFound => Ok(Contents {
            records: Vec::new(),
            missing: true,
            torn_tail: None,
            health: Health::Healthy,
        }),
        Err(e) => Err(e.into()),
    }
}

/// Whether another window holds this install's lock in `linkstone_dir`, without taking
/// it (CR-05, look-only screens). Never creates the lock file. See [`Fs::lock_held`]
/// for what "without taking it" means on Unix.
pub fn lock_held(fs: &dyn Fs, linkstone_dir: &Path) -> Result<bool, CoreError> {
    fs.lock_held(&linkstone_dir.join(LOCK_FILE))
        .map_err(CoreError::from)
}

// ---------------------------------------------------------------------------------------
// Writer

/// An open, locked journal. Holding it holds the per-install lock (I-6); dropping it
/// releases the lock.
pub struct Journal {
    fs: Arc<dyn Fs>,
    clock: Arc<dyn Clock>,
    path: PathBuf,
    next_seq: Mutex<u64>,
    _lock: FileLock,
}

impl std::fmt::Debug for Journal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Journal").field("path", &self.path).finish()
    }
}

impl Journal {
    /// Take the install lock in `linkstone_dir` (which must exist), read the journal,
    /// and get ready to append. Refuses with [`CoreError::RestorePointsMoved`] when
    /// `linkstone_dir` is not a plain folder (a link, EX-21), before anything is made in
    /// it; [`CoreError::MovedByAnotherTool`] when the lock or the journal is a link
    /// (N3-8, look-only); [`CoreError::OtherWindow`] when the lock is held (CR-05);
    /// [`CoreError::HistoryDamaged`] in safe mode (CR-03) and
    /// [`CoreError::NewerHistory`] for a newer schema (CR-07). A torn tail is
    /// acknowledged with a `torn_tail` record before anything else is written (CR-02).
    pub fn open(
        fs: Arc<dyn Fs>,
        clock: Arc<dyn Clock>,
        linkstone_dir: &Path,
    ) -> Result<(Journal, Contents), CoreError> {
        // N3-8: the Linkstone folder must be a plain folder before anything is created in
        // it (exec and recovery check it too, through Store::prepare and inspect).
        match fs.file_info(linkstone_dir) {
            Ok(i) if i.is_dir && !i.is_link => {}
            Ok(_) => return Err(CoreError::RestorePointsMoved),
            Err(e) => return Err(e.into()),
        }
        let lock = match fs.try_lock(&linkstone_dir.join(LOCK_FILE)) {
            Ok(l) => l,
            Err(e)
                if matches!(
                    e.kind,
                    PlatformErrorKind::Locked | PlatformErrorKind::SharingViolation
                ) =>
            {
                return Err(CoreError::OtherWindow);
            }
            Err(e) => return Err(e.into()),
        };
        let path = linkstone_dir.join(JOURNAL_FILE);
        let contents = read(fs.as_ref(), &path)?;
        match &contents.health {
            Health::Healthy => {}
            Health::Damaged { line, reason } => {
                return Err(CoreError::HistoryDamaged {
                    line: *line,
                    reason: reason.clone(),
                });
            }
            Health::Newer { found } => return Err(CoreError::NewerHistory { found: *found }),
        }
        let journal = Journal {
            fs,
            clock,
            path,
            next_seq: Mutex::new(contents.last_seq() + 1),
            _lock: lock,
        };
        if let Some(region) = contents.torn_tail {
            // The tail may lack its newline; start the acknowledgement on a fresh line.
            let raw = journal.fs.read_own_file(&journal.path)?;
            let prefix = if raw.last() == Some(&b'\n') { "" } else { "\n" };
            let data = serde_json::to_value(region).map_err(|e| CoreError::Encoding {
                what: "torn tail",
                detail: e.to_string(),
            })?;
            journal.append_with_prefix(
                prefix,
                OpId::new(),
                None,
                steps::TORN_TAIL,
                Phase::Done,
                data,
            )?;
        }
        let contents = read(journal.fs.as_ref(), &journal.path)?;
        Ok((journal, contents))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Append one record and flush it to disk. Returns its sequence number. If this
    /// fails, nothing may be changed on disk for it (I-4).
    pub fn append(
        &self,
        op: OpId,
        unit: Option<EncodedPath>,
        step: &str,
        phase: Phase,
        data: Value,
    ) -> Result<u64, CoreError> {
        self.append_with_prefix("", op, unit, step, phase, data)
    }

    /// `append` with [`Phase::Intent`].
    pub fn intent(
        &self,
        op: OpId,
        unit: Option<EncodedPath>,
        step: &str,
        data: Value,
    ) -> Result<u64, CoreError> {
        self.append(op, unit, step, Phase::Intent, data)
    }

    /// `append` with [`Phase::Done`].
    pub fn done(
        &self,
        op: OpId,
        unit: Option<EncodedPath>,
        step: &str,
        data: Value,
    ) -> Result<u64, CoreError> {
        self.append(op, unit, step, Phase::Done, data)
    }

    fn append_with_prefix(
        &self,
        prefix: &str,
        op: OpId,
        unit: Option<EncodedPath>,
        step: &str,
        phase: Phase,
        data: Value,
    ) -> Result<u64, CoreError> {
        let mut next = self.next_seq.lock().unwrap_or_else(|p| p.into_inner());
        let record = Record {
            v: SCHEMA_VERSION,
            seq: *next,
            op,
            unit,
            step: step.to_string(),
            phase,
            ts: self.clock.now().to_string(),
            data,
        };
        let mut bytes = String::from(prefix);
        bytes.push_str(&encode_line(&record)?);
        bytes.push('\n');
        self.fs.append_sync(&self.path, bytes.as_bytes())?;
        *next += 1;
        Ok(record.seq)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    fn rec(seq: u64, step: &str) -> Record {
        Record {
            v: SCHEMA_VERSION,
            seq,
            op: OpId::from_uuid(uuid::Uuid::nil()),
            unit: Some(EncodedPath::new("123#1")),
            step: step.into(),
            phase: Phase::Intent,
            ts: "2026-12-09T10:00:00Z".into(),
            data: serde_json::json!({"z": 1, "a": [1, 2]}),
        }
    }

    #[test]
    fn line_round_trip() {
        let r = rec(1, "S1");
        let line = encode_line(&r).unwrap();
        assert!(line.ends_with('}'));
        assert!(!line.contains('\n'));
        assert_eq!(decode_line(line.as_bytes()).unwrap(), r);
    }

    #[test]
    fn a_flipped_byte_fails_the_checksum() {
        let line = encode_line(&rec(1, "S1")).unwrap().replace("S1", "S2");
        assert!(matches!(
            decode_line(line.as_bytes()),
            Err(LineError::Bad(_))
        ));
    }
}
