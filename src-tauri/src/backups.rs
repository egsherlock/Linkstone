//! The record of full backups, in its own files in the app data folder:
//!
//! - `backups.json`: one record per backup made, finished or not, oldest first.
//! - `backup-ledgers/<backup id>.json`: what each backup's run created (the backup
//!   crate's [`Ledger`]), written once and never replaced.
//!
//! Both are written through the app's [`ScopedFs`](crate::guard::ScopedFs) only, never
//! through a link (N3-8), `backups.json` atomically (a fresh temp file, then the one
//! deliberate replace), a ledger as a fresh file moved to its name without replacing
//! anything.
//!
//! The record used to sit in `app-settings.json`, which has a size cap and falls back to
//! defaults over it: years of records would have wiped the settings with them
//! (`docs/DECISIONS.md`, "full backups", item 1). Records found there are moved here once.
//!
//! Nothing here can make a backup look removable that is not: a record without its ledger
//! (every record moved from the old place, and any whose ledger could not be written) is
//! marked so, and a record file that is lost, damaged or too large is said so on the
//! Backups page; the backups themselves are never touched (BK-06).

use std::path::{Path, PathBuf};

use linkstone_backup::{Ledger, Reason};
use linkstone_core::model::EncodedPath;
use linkstone_core::platform::{FileIdentity, Fs, PlatformError, PlatformErrorKind};
use serde::{Deserialize, Serialize};

use crate::app_prefs::{self, BackupRecord as OldRecord};

pub const FILE_NAME: &str = "backups.json";
pub const LEDGER_DIR: &str = "backup-ledgers";
const SCHEMA: u32 = 1;
/// About 50,000 records. Over it the file is set aside, never read in part.
const MAX_BYTES: usize = 32 * 1024 * 1024;
/// A ledger lists every file of one settings folder; 3,000 files is about 1 MB.
const MAX_LEDGER_BYTES: usize = 64 * 1024 * 1024;

/// One backup, finished or not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    /// The History id (`backup-<uuid>`), also the manifest's `backupId`.
    pub id: String,
    pub version_id: String,
    /// The backup folder (its "(unfinished)" name when not complete), lossless.
    pub folder: EncodedPath,
    /// UTC, RFC 3339.
    pub when: String,
    pub files: u64,
    pub files_total: u64,
    pub bytes: u64,
    pub complete: bool,
    /// The folder the backup was made in (the backup folder of the time, or the folder
    /// picked for "Back up everything now").
    #[serde(default)]
    pub root: Option<EncodedPath>,
    #[serde(default)]
    pub root_identity: Option<FileIdentity>,
    #[serde(default)]
    pub folder_name: Option<EncodedPath>,
    #[serde(default)]
    pub folder_identity: Option<FileIdentity>,
    /// The manifest's SHA-256 as written; absent when none was written, and for records
    /// moved from the old place.
    #[serde(default)]
    pub manifest_sha256: Option<String>,
    /// Absent only in records moved from the old place, which were all made by hand.
    #[serde(default)]
    pub reason: Option<Reason>,
    /// Versions backed up together by one press share it. Absent in moved records.
    #[serde(default)]
    pub set_id: Option<String>,
    /// How players named the version then ("Retail").
    #[serde(default)]
    pub label: Option<String>,
    /// That version's first complete backup.
    #[serde(default)]
    pub first: bool,
    /// `backup-ledgers/<id>.json` was written. Without it a backup can never be removed.
    #[serde(default)]
    pub has_ledger: bool,
    /// Moved from `app-settings.json`: no ledger, never removable.
    #[serde(default)]
    pub migrated: bool,
    /// It stopped because the game was opened part-way (BK-05).
    #[serde(default)]
    pub game_started: bool,
}

impl Record {
    pub fn reason(&self) -> Reason {
        self.reason.unwrap_or(Reason::ByHand)
    }

    /// The set it belongs to: its own id when it has no set id.
    pub fn set(&self) -> &str {
        self.set_id.as_deref().unwrap_or(&self.id)
    }
}

/// What the record file said when it was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecordState {
    Ok,
    /// Backups had been recorded (ledgers exist) but the record file is gone.
    Missing,
    Damaged,
    TooLarge,
    /// It could not be read (a link at its name, access refused): it is never written
    /// either, so new backups are recorded for this session only.
    Unreadable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct File {
    schema: u32,
    /// A record file before this one was lost, damaged or too large: some earlier
    /// backups are not listed. Kept so the Backups page keeps saying so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    earlier_record: Option<RecordState>,
    records: Vec<Record>,
}

/// The record in memory.
#[derive(Clone, Debug)]
pub struct Store {
    pub records: Vec<Record>,
    /// What happened to an earlier record file, if anything: said on the Backups page.
    pub earlier: Option<RecordState>,
    /// The file may be written. False when it could not be read and was not set aside.
    pub writable: bool,
}

impl Default for Store {
    fn default() -> Self {
        Store {
            records: Vec::new(),
            earlier: None,
            writable: true,
        }
    }
}

impl Store {
    /// What the Backups page says about the record.
    pub fn state(&self) -> RecordState {
        if !self.writable {
            return RecordState::Unreadable;
        }
        self.earlier.unwrap_or(RecordState::Ok)
    }

    pub fn find(&self, id: &str) -> Option<&Record> {
        self.records.iter().find(|r| r.id == id)
    }

    /// Whether `version_id` already has a complete backup on record.
    pub fn has_complete(&self, version_id: &str) -> bool {
        self.records
            .iter()
            .any(|r| r.version_id == version_id && r.complete)
    }
}

fn stamp(now: jiff::Timestamp) -> String {
    let digits: String = now
        .to_string()
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    format!("{}-{}", &digits[..8], &digits[8..14])
}

/// Moves an unreadable record file aside as `backups.json.<stamp>.damaged`, never
/// replacing anything. Its contents are kept exactly; nothing is deleted.
fn set_aside(fs: &dyn Fs, dir: &Path, now: jiff::Timestamp) -> Result<(), PlatformError> {
    let s = stamp(now);
    for n in 0..100u32 {
        let name = if n == 0 {
            format!("{FILE_NAME}.{s}.damaged")
        } else {
            format!("{FILE_NAME}.{s}-{n}.damaged")
        };
        match fs.move_exclusive(&dir.join(FILE_NAME), &dir.join(name)) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind == PlatformErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(PlatformError::new(
        "set_aside",
        Some(dir),
        PlatformErrorKind::AlreadyExists,
        None,
    ))
}

/// Any ledger file at all: backups had been recorded here.
fn ledgers_exist(fs: &dyn Fs, dir: &Path) -> bool {
    fs.read_dir(&dir.join(LEDGER_DIR)).is_ok_and(|l| {
        l.iter()
            .any(|e| e.name.to_string_lossy().ends_with(".json"))
    })
}

/// Reads `<dir>/backups.json`. Never fails and never loses anything: a damaged or too
/// large file is moved aside (kept) and a fresh record begun that says so; one that cannot
/// be read at all is left exactly as it is and not written this session. `fs` must be the
/// app's `ScopedFs`; `locked`: the app data folder or a file in it is a link (N3-8).
pub fn load(fs: &dyn Fs, dir: &Path, locked: bool, now: jiff::Timestamp) -> Store {
    if locked {
        return Store {
            writable: false,
            ..Store::default()
        };
    }
    let lost = |state: RecordState| Store {
        records: Vec::new(),
        earlier: Some(state),
        writable: true,
    };
    if linkstone_scan::settings::own_place_is_link(fs, dir, FILE_NAME) {
        log::warn!("{FILE_NAME} is a link: not read, not written");
        return Store {
            writable: false,
            ..Store::default()
        };
    }
    let bad = |state: RecordState| match set_aside(fs, dir, now) {
        Ok(()) => {
            log::warn!("{FILE_NAME} was {state:?}; it is kept beside itself and a new one begun");
            lost(state)
        }
        Err(e) => {
            log::error!("{FILE_NAME} was {state:?} and could not be set aside: {e}");
            Store {
                writable: false,
                ..Store::default()
            }
        }
    };
    match fs.read_own_file(&dir.join(FILE_NAME)) {
        Ok(bytes) if bytes.len() > MAX_BYTES => bad(RecordState::TooLarge),
        Ok(bytes) => match serde_json::from_slice::<File>(&bytes) {
            Ok(f) if f.schema <= SCHEMA => Store {
                records: f.records,
                earlier: f.earlier_record,
                writable: true,
            },
            // A newer Linkstone's record: read nothing, write nothing.
            Ok(_) => Store {
                writable: false,
                ..Store::default()
            },
            Err(e) => {
                log::warn!("{FILE_NAME} could not be read: {e}");
                bad(RecordState::Damaged)
            }
        },
        Err(e) if e.is_not_found() => {
            if ledgers_exist(fs, dir) {
                log::warn!("{FILE_NAME} is missing though backups were recorded");
                lost(RecordState::Missing)
            } else {
                Store::default()
            }
        }
        Err(e) => {
            log::warn!("{FILE_NAME} could not be opened: {e}");
            Store {
                writable: false,
                ..Store::default()
            }
        }
    }
}

/// Writes `<dir>/backups.json` atomically.
pub fn save(fs: &dyn Fs, dir: &Path, store: &Store) -> Result<(), PlatformError> {
    if !store.writable {
        return Err(PlatformError::new(
            "save",
            Some(&dir.join(FILE_NAME)),
            PlatformErrorKind::AccessDenied,
            None,
        ));
    }
    let file = File {
        schema: SCHEMA,
        earlier_record: store.earlier,
        records: store.records.clone(),
    };
    let bytes = serde_json::to_vec_pretty(&file).map_err(|_| {
        PlatformError::new("encode", Some(dir), PlatformErrorKind::InvalidName, None)
    })?;
    app_prefs::write_atomic(fs, dir, FILE_NAME, &bytes)
}

/// The record moved from `app-settings.json`: no ledger, made by hand, never removable.
/// `first` is worked out over all of them, oldest first.
pub fn migrate(old: &[OldRecord], store: &mut Store) -> usize {
    let mut moved = 0;
    for o in old {
        if store.find(&o.id).is_some() {
            continue;
        }
        let first = o.complete && !store.has_complete(&o.version_id);
        let path = o.folder.to_path_buf();
        store.records.push(Record {
            id: o.id.clone(),
            version_id: o.version_id.clone(),
            folder: o.folder.clone(),
            when: o.when.clone(),
            files: o.files,
            files_total: o.files_total,
            bytes: o.bytes,
            complete: o.complete,
            root: path.parent().map(EncodedPath::from),
            root_identity: None,
            folder_name: path.file_name().map(EncodedPath::from),
            folder_identity: None,
            manifest_sha256: None,
            reason: Some(Reason::ByHand),
            set_id: None,
            label: None,
            first,
            has_ledger: false,
            migrated: true,
            game_started: false,
        });
        moved += 1;
    }
    moved
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerFile {
    pub schema: u32,
    pub backup_id: String,
    pub version_id: String,
    pub ledger: Ledger,
}

/// A ledger's file name: only ids this app made (`backup-<uuid>`) are accepted.
fn ledger_name(id: &str) -> Option<String> {
    let ok = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| format!("{id}.json"))
}

/// Writes `backup-ledgers/<id>.json` once: a fresh temp file, then moved to its name
/// without replacing anything (an existing ledger is never overwritten).
pub fn write_ledger(fs: &dyn Fs, dir: &Path, file: &LedgerFile) -> Result<(), PlatformError> {
    let ldir = dir.join(LEDGER_DIR);
    let name = ledger_name(&file.backup_id).ok_or_else(|| {
        PlatformError::new(
            "write_ledger",
            Some(&ldir),
            PlatformErrorKind::InvalidName,
            None,
        )
    })?;
    app_prefs::create_dirs(fs, &ldir)?;
    // The ledgers folder is a plain folder (not a link) and nothing but a file may be at
    // the name (N3-8).
    linkstone_scan::settings::check_own_place(fs, &ldir, &name)?;
    let bytes = serde_json::to_vec_pretty(file).map_err(|_| {
        PlatformError::new("encode", Some(&ldir), PlatformErrorKind::InvalidName, None)
    })?;
    let stamp = jiff::Timestamp::now()
        .as_nanosecond()
        .rem_euclid(1_000_000_000_000);
    let temp = ldir.join(format!(".{name}.{stamp}.tmp"));
    let id = fs.write_new_file(&temp, &bytes)?;
    if let Err(e) = fs.move_exclusive(&temp, &ldir.join(&name)) {
        let _ = fs.remove_own_file(&temp, id);
        return Err(e);
    }
    Ok(())
}

/// Reads one ledger, never through a link. `None` when it is missing or damaged.
pub fn read_ledger(fs: &dyn Fs, dir: &Path, id: &str) -> Option<LedgerFile> {
    let name = ledger_name(id)?;
    let bytes = fs.read_own_file(&dir.join(LEDGER_DIR).join(name)).ok()?;
    if bytes.len() > MAX_LEDGER_BYTES {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

/// The ledgers folder, for tests and the report.
pub fn ledger_path(dir: &Path, id: &str) -> Option<PathBuf> {
    ledger_name(id).map(|n| dir.join(LEDGER_DIR).join(n))
}
