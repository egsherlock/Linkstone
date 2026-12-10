//! Full backups: "Back up everything now" (into a folder the user picks each time) and
//! `back_up_now` (into the backup folder, one version or every version on the rail),
//! through `linkstone-backup`. Both work in both builds: they never write under a game
//! folder. Their writes go through [`BackupFs`] and [`BackupTimes`], which allow only the
//! backup's own folder and never anything inside a game install; every other part of the
//! app keeps the read-only wrapper. The record of each backup and its ledger go through
//! the app's scoped writer into the app data folder (`crate::backups`).
//!
//! Every backup takes the `writing` lock and then `backing_up`, always in that order, so a
//! backup and a change can never run at the same time (BK-07). While it copies, the cancel
//! check also asks, about every [`AppCore::game_wait`], whether that version's game has
//! been opened, and stops the backup if it has (BK-05).

use std::cell::Cell;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{MutexGuard, TryLockError};
use std::time::Instant;

use linkstone_backup::{self as backup, Blocker, End, NativeTimes, Parts, Reason};
use linkstone_core::model::{EncodedPath, short_path};
use linkstone_core::platform::{Fs, Node, PlatformErrorKind};
use linkstone_scan::checks;
use linkstone_scan::detect::Version;

use super::{AppCore, lock};
use crate::backups::{self, LedgerFile, Record};
use crate::engine_map::version_name;
use crate::guard::{BackupFs, BackupScope, BackupTimes};
use crate::wire::{
    BackUpNowResult, BackUpNowVersion, BackupResult, BackupState, ErrorCode, HistoryEntry,
    HistoryKind, ProgressEvent, UiError,
};

type OnProgress<'a> = &'a (dyn Fn(ProgressEvent) + Send + Sync);

/// The drive as players name it (`D:`), for space messages; empty when there is none.
fn drive_of(path: &Path) -> String {
    match path.components().next() {
        Some(Component::Prefix(p)) => match p.kind() {
            std::path::Prefix::Disk(l) | std::path::Prefix::VerbatimDisk(l) => {
                format!("{}:", l as char)
            }
            _ => String::new(),
        },
        _ => String::new(),
    }
}

/// A backup blocker as an error the interface can word.
pub fn blocker_error(b: &Blocker, destination: &Path) -> UiError {
    let named = |code, what: &str| UiError::new(code, what.to_string());
    match b {
        Blocker::GameRunning => named(ErrorCode::GameRunning, "the game is running"),
        Blocker::NotEnoughSpace { needed, free } => {
            let mut e = named(ErrorCode::NotEnoughSpace, "not enough free space");
            e.drive = Some(drive_of(destination).into());
            e.needed_bytes = Some(*needed);
            e.free_bytes = Some(*free);
            e
        }
        Blocker::DestinationInsideGame => named(
            ErrorCode::DestinationInsideGame,
            "the chosen folder is the game folder or inside it",
        ),
        Blocker::DestinationMissing => named(ErrorCode::DestinationNotUsable, "missing"),
        Blocker::DestinationNotAPlainFolder => {
            named(ErrorCode::DestinationNotUsable, "notAPlainFolder")
        }
        Blocker::DestinationReadOnly => named(ErrorCode::DestinationNotUsable, "readOnly"),
        Blocker::DestinationUnreadable => named(ErrorCode::DestinationNotUsable, "unreadable"),
        Blocker::SourceMissing => named(ErrorCode::NothingToBackUp, "sourceMissing"),
        Blocker::NoSettingsFolder => named(ErrorCode::NothingToBackUp, "noSettingsFolder"),
        Blocker::SourceIsLink => named(ErrorCode::NothingToBackUp, "sourceIsLink"),
        // A blocker a newer backup crate adds: named without its fields, which may hold a
        // path (error details reach "Copy report").
        #[allow(unreachable_patterns)]
        _ => UiError::unknown("the backup was refused"),
    }
}

fn empty() -> BackupResult {
    BackupResult {
        path: None,
        bytes: 0,
        files: None,
        files_not_copied: None,
        links_recorded: None,
        unfinished: None,
        cancelled: None,
        game_started: None,
        backup_id: None,
    }
}

/// What one version's backup came to.
pub(super) struct OneRun {
    pub result: BackupResult,
    /// It stopped on an error after its folder was made: what to report.
    pub stopped: Option<UiError>,
}

fn busy(what: &str) -> UiError {
    UiError::new(ErrorCode::Busy, what.to_string())
}

impl AppCore {
    /// The two locks every backup holds, `writing` first and then `backing_up`, always in
    /// that order: no backup runs while a change does, and no change starts while a backup
    /// runs (it is refused `busy`). A lock poisoned by a crash in a test counts as free.
    fn backup_locks(&self) -> Result<(MutexGuard<'_, ()>, MutexGuard<'_, ()>), UiError> {
        let w = match self.writing.try_lock() {
            Ok(g) => g,
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(busy("a change or a backup is running")),
        };
        let b = match self.backing_up.try_lock() {
            Ok(g) => g,
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(busy("a backup is running")),
        };
        Ok((w, b))
    }

    /// Every install root and version folder the scan knows: a backup never writes there.
    pub(super) fn game_folders(&self) -> Vec<PathBuf> {
        let scan = self.current_scan();
        let mut games: Vec<PathBuf> = scan.roots.iter().map(|r| r.path.clone()).collect();
        games.extend(scan.versions().map(|x| x.path.clone()));
        games
    }

    /// The backup's narrow writer for `destination`.
    fn backup_fs(&self, destination: &Path) -> BackupFs {
        BackupFs {
            inner: self.real_fs.clone(),
            scope: BackupScope {
                destination: destination.to_path_buf(),
                games: self.game_folders(),
            },
        }
    }

    /// One backup. `destination`: the folder the user picked; `None` when the picker was
    /// cancelled (nothing happens). Refusals come back as errors the interface can word;
    /// a backup that stops after its folder was made is recorded and listed in History.
    pub fn backup_everything(
        &self,
        version_id: &str,
        destination: Option<PathBuf>,
        on: OnProgress<'_>,
    ) -> Result<BackupResult, UiError> {
        let v = self.with_version(version_id, |v| Ok(v.clone()))?;
        let Some(destination) = destination else {
            return Ok(empty());
        };
        let _locks = self.backup_locks()?;
        self.backup_cancel.store(false, Ordering::SeqCst);
        // R6-3: a close while it copies stops it between files; it is recorded before
        // the close goes ahead (this lives until the record is written).
        let _closing = self.close_guard.backing_up(self.backup_cancel.clone());
        let set_id = format!("set-{}", uuid::Uuid::new_v4());
        let run = self.run_one(&v, &destination, Reason::ByHand, &set_id, on)?;
        match run.stopped {
            Some(e) => Err(e),
            None => Ok(run.result),
        }
    }

    /// "Back up now" on the Backups page: each version (every version shown in the list
    /// when `version_ids` is absent: hidden and removed versions are left out, an old
    /// install neither hidden nor removed is in, both as `scan` sends them, so one that
    /// needs the person is in (R7-1); a list given is honoured as it is) into
    /// the backup folder,
    /// with no picker, as one set. Refused as a whole (`busy`, a backup folder that cannot
    /// be used, an unknown version) with an error; a version that cannot be backed up
    /// (its game is running, nothing to back up, no room) is refused on its own line with
    /// the existing codes and the others still run. The default folder is made here, by
    /// the backup's own writer, only once a version is about to be backed up.
    pub fn back_up_now(
        &self,
        version_ids: Option<Vec<String>>,
        on: OnProgress<'_>,
    ) -> Result<BackUpNowResult, UiError> {
        let versions: Vec<Version> = match version_ids {
            Some(ids) => ids
                .iter()
                .map(|id| self.with_version(id, |v| Ok(v.clone())))
                .collect::<Result<_, _>>()?,
            None => {
                let scan = self.current_scan();
                let hiding = {
                    let (prefs, app) = self.snapshot();
                    self.hiding_in(&scan, &prefs, &app)
                };
                let mut vs: Vec<Version> = scan
                    .versions()
                    .filter(|v| {
                        !hiding.hidden.contains(&v.id.0) && !hiding.removed.contains(&v.id.0)
                    })
                    .cloned()
                    .collect();
                vs.sort_by_key(|v| (v.old_install, v.code.rail_order()));
                vs
            }
        };
        if versions.is_empty() {
            return Err(UiError::new(ErrorCode::NothingToBackUp, "noVersions"));
        }
        let _locks = self.backup_locks()?;
        self.backup_cancel.store(false, Ordering::SeqCst);
        // R6-3: as in `backup_everything`; a close also leaves the versions not yet
        // started `notStarted`.
        let _closing = self.close_guard.backing_up(self.backup_cancel.clone());
        let (folder, mut exists) = self.usable_backup_folder()?;
        let set_id = format!("set-{}", uuid::Uuid::new_v4());
        let mut out = Vec::new();
        for v in versions {
            let mut line = BackUpNowVersion {
                version_id: v.id.0.clone(),
                result: None,
                error: None,
                not_started: None,
            };
            if self.backup_cancel.load(Ordering::SeqCst) {
                line.not_started = Some(true);
                out.push(line);
                continue;
            }
            if checks::game_running(&self.platform, &v).running {
                line.error = Some(blocker_error(&Blocker::GameRunning, &folder));
                out.push(line);
                continue;
            }
            if !exists {
                // R6-9: an error here ends the whole call and drops the lines built so
                // far. Nothing has been backed up yet when it happens: the folder is made
                // just before the first version that is actually backed up, so every
                // earlier line is a refusal (its game running) or `notStarted`, and the
                // whole-call error (the backup folder cannot be used) says more.
                self.make_backup_folder(&folder)?;
                exists = true;
            }
            match self.run_one(&v, &folder, Reason::ByHand, &set_id, on) {
                Ok(run) => {
                    line.result = Some(run.result);
                    line.error = run.stopped;
                }
                Err(e) => line.error = Some(e),
            }
            out.push(line);
        }
        Ok(BackUpNowResult {
            set_id,
            versions: out,
        })
    }

    /// Makes the default backup folder, one level, through the backup's own writer (which
    /// allows only that folder, never anything in a game), and checks it is a plain folder.
    fn make_backup_folder(&self, folder: &Path) -> Result<(), UiError> {
        let fs = self.backup_fs(folder);
        match fs.create_dir(folder) {
            Ok(_) => log::info!("made the backup folder"),
            Err(e) if e.kind == PlatformErrorKind::AlreadyExists => {}
            Err(e) => {
                let mut err = UiError::new(ErrorCode::DestinationNotUsable, "missing");
                err.detail = Some(format!("missing: the backup folder could not be made: {e}"));
                return Err(err);
            }
        }
        match self.platform.links.inspect(folder) {
            Ok(Node::Directory { .. }) => Ok(()),
            Ok(Node::DirLink(_) | Node::FileLink(_) | Node::OtherReparse { .. }) => {
                Err(UiError::new(ErrorCode::DestinationNotUsable, "isLink"))
            }
            _ => Err(UiError::new(
                ErrorCode::DestinationNotUsable,
                "notAPlainFolder",
            )),
        }
    }

    /// One version into `destination` (an existing folder). The caller holds both locks.
    fn run_one(
        &self,
        v: &Version,
        destination: &Path,
        reason: Reason,
        set_id: &str,
        on: OnProgress<'_>,
    ) -> Result<OneRun, UiError> {
        let fs = self.backup_fs(destination);
        let native = NativeTimes;
        let times = BackupTimes {
            inner: &native,
            scope: fs.scope.clone(),
        };
        let parts = Parts {
            fs: &fs,
            // Inspection only: the read-only wrapper refuses any link change.
            links: self.platform.links.as_ref(),
            identity: self.platform.identity.as_ref(),
            volumes: self.platform.volumes.as_ref(),
            clock: self.platform.clock.as_ref(),
            times: &times,
        };
        let (prefs, _) = self.snapshot();
        let vp = prefs.version(&v.id);
        let account_labels = v
            .accounts
            .iter()
            .map(|a| {
                let label = vp
                    .and_then(|p| p.account(&a.id))
                    .and_then(|p| p.nickname.clone())
                    .unwrap_or_else(|| a.licence_name.clone());
                (a.folder_name.clone(), label)
            })
            .collect();
        let backup_id = format!("backup-{}", uuid::Uuid::new_v4());
        let label = version_name(v.code).to_string();
        let request = backup::Request {
            version_folder: v.path.clone(),
            destination_parent: destination.to_path_buf(),
            label: label.clone(),
            game_running: checks::game_running(&self.platform, v).running,
            account_labels,
            backup_id: backup_id.clone(),
            reason,
        };
        let plan = backup::plan(&parts, &request);
        if let Some(b) = plan.blockers.first() {
            return Err(blocker_error(b, destination));
        }
        let vid = v.id.0.clone();
        let mut progress = |p: &backup::Progress| {
            on(ProgressEvent::BackupProgress {
                files_done: p.files_done,
                files_total: p.files_total,
                bytes_done: p.bytes_done,
                bytes_total: p.bytes_total,
                version_id: Some(vid.clone()),
            });
        };
        // BK-05: the person's cancel, and the game opened part-way. The game is asked about
        // every `game_wait` (2 s in the app), between files.
        let last = Cell::new(Instant::now());
        let game_opened = Cell::new(false);
        let cancel = || {
            if self.backup_cancel.load(Ordering::SeqCst) {
                return true;
            }
            if last.get().elapsed() >= self.game_wait {
                last.set(Instant::now());
                if checks::game_running(&self.platform, v).running {
                    log::info!("the game was opened during a backup; it stops");
                    game_opened.set(true);
                    return true;
                }
            }
            false
        };
        let out = backup::run(&parts, &plan, &mut progress, &cancel);

        if let End::Refused { blockers } = &out.end {
            return Err(blockers.first().map_or_else(
                || UiError::unknown("the backup was refused"),
                |b| blocker_error(b, destination),
            ));
        }
        let cancelled = matches!(out.end, End::Cancelled);
        let game_started = cancelled && game_opened.get();
        if out.folder.is_some() {
            self.record_backup(RecordInput {
                v,
                label,
                destination,
                out: &out,
                files_total: plan.files,
                id: &backup_id,
                reason,
                set_id,
                game_started,
            });
        }
        let result = BackupResult {
            path: out
                .folder
                .as_ref()
                .map(|f| f.to_string_lossy().into_owned()),
            bytes: out.bytes_copied,
            files: Some(out.files_copied),
            files_not_copied: (out.files_not_copied > 0).then_some(out.files_not_copied),
            links_recorded: (out.links_recorded > 0).then_some(out.links_recorded),
            unfinished: (!out.complete()).then_some(true),
            cancelled: (cancelled && !game_started).then_some(true),
            game_started: game_started.then_some(true),
            backup_id: out.folder.is_some().then(|| backup_id.clone()),
        };
        let stopped = match &out.end {
            End::Stopped { what } => {
                let mut e = UiError::unknown(format!("the backup stopped: {what}"));
                // The backup folder is outside the game: its last two names only.
                e.detail = Some(format!(
                    "the backup stopped: {what}; the unfinished folder is {}",
                    out.folder
                        .as_deref()
                        .map_or_else(|| "not made".to_string(), short_path)
                ));
                Some(e)
            }
            _ => None,
        };
        Ok(OneRun { result, stopped })
    }

    /// Writes the ledger, then the record. A ledger that cannot be written leaves the
    /// record marked as having none (such a backup can never be removed).
    fn record_backup(&self, r: RecordInput<'_>) {
        let Some(folder) = &r.out.folder else {
            return;
        };
        let has_ledger = !self.prefs_locked
            && backups::write_ledger(
                &self.prefs_fs,
                &self.app_dir,
                &LedgerFile {
                    schema: 1,
                    backup_id: r.id.to_string(),
                    version_id: r.v.id.0.clone(),
                    ledger: r.out.ledger.clone(),
                },
            )
            .map_err(|e| log::warn!("a backup's ledger could not be written: {e}"))
            .is_ok();
        let root_identity = self.platform.identity.identity(r.destination).ok();
        let when = self.now().to_string();
        let mut st = lock(&self.state);
        let first = r.out.complete() && !st.backups.has_complete(&r.v.id.0);
        st.backups.records.push(Record {
            id: r.id.to_string(),
            version_id: r.v.id.0.clone(),
            folder: EncodedPath::from(folder.as_path()),
            when,
            files: r.out.files_copied,
            files_total: r.files_total,
            bytes: r.out.bytes_copied,
            complete: r.out.complete(),
            root: Some(EncodedPath::from(r.destination)),
            root_identity,
            folder_name: r.out.ledger.folder_name.clone(),
            folder_identity: r.out.ledger.folder_identity,
            manifest_sha256: r.out.manifest_sha256.clone(),
            reason: Some(r.reason),
            set_id: Some(r.set_id.to_string()),
            label: Some(r.label),
            first,
            has_ledger,
            migrated: false,
            game_started: r.game_started,
        });
        self.save_backups(&st.backups);
    }

    /// Writes `backups.json`; a failure is logged and the record kept in memory.
    pub(super) fn save_backups(&self, store: &backups::Store) {
        if self.prefs_locked || !store.writable {
            return;
        }
        if let Err(e) = backups::save(&self.prefs_fs, &self.app_dir, store) {
            log::error!("the record of backups could not be saved: {e}");
        }
    }

    /// "Cancel" on a running backup: it stops between files.
    pub fn cancel_backup(&self) {
        self.backup_cancel.store(true, Ordering::SeqCst);
    }

    /// The backups of one version as History entries, newest first. Each is checked: a
    /// folder that is gone reads `missing`, an unfinished one `partial`.
    pub(super) fn backup_entries(&self, version_id: &str) -> Vec<HistoryEntry> {
        let records: Vec<Record> = lock(&self.state)
            .backups
            .records
            .iter()
            .filter(|b| b.version_id == version_id)
            .cloned()
            .collect();
        let mut out: Vec<HistoryEntry> = records
            .into_iter()
            .map(|b| {
                let path = b.folder.to_path_buf();
                let exists = self
                    .real_fs
                    .file_info(&path)
                    .is_ok_and(|i| i.is_dir && !i.is_link);
                HistoryEntry {
                    reason: Some(b.reason().into()),
                    first: b.first.then_some(true),
                    id: b.id,
                    version_id: b.version_id,
                    when: b.when,
                    kind: HistoryKind::Backup,
                    account_ids: Vec::new(),
                    things: Vec::new(),
                    new_main: None,
                    undid: None,
                    undone_by: None,
                    undoable: false,
                    backup: if !exists {
                        BackupState::Missing
                    } else if !b.complete {
                        BackupState::Partial {
                            have: b.files,
                            total: b.files_total,
                        }
                    } else {
                        BackupState::Ok
                    },
                    restore_point_bytes: b.bytes,
                    saved_to: Some(b.folder.display_lossy()),
                    adopted: None,
                    moved_back: None,
                    not_undoable: None,
                    main_then: None,
                }
            })
            .collect();
        out.reverse();
        out
    }

    /// A backup's folder, for "Show in File Explorer": `None` when `history_id` is not a
    /// backup. R6-5: only a plain folder is ever handed to the opener; anything else at
    /// the recorded path (a file, a link, nothing) is refused as missing, so the opener
    /// never starts a file's default program.
    pub(super) fn backup_folder(&self, history_id: &str) -> Option<Result<PathBuf, UiError>> {
        let folder = lock(&self.state)
            .backups
            .find(history_id)
            .map(|b| b.folder.to_path_buf())?;
        Some(super::plain_folder(&self.platform, folder))
    }
}

struct RecordInput<'a> {
    v: &'a Version,
    label: String,
    destination: &'a Path,
    out: &'a backup::BackupOutcome,
    files_total: u64,
    id: &'a str,
    reason: Reason,
    set_id: &'a str,
    game_started: bool,
}
