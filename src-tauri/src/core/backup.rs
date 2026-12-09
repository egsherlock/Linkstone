//! "Back up everything now": a complete copy of one game version's settings folder in a
//! folder the user picks, through `linkstone-backup`. Works in both builds: it never
//! writes under a game folder. Its writes go through [`BackupFs`] and [`BackupTimes`],
//! which allow only the picked folder and never anything inside a game install; every
//! other part of the app keeps the read-only wrapper.

use std::path::{Component, Path, PathBuf};
use std::sync::TryLockError;
use std::sync::atomic::Ordering;

use linkstone_backup::{self as backup, Blocker, End, NativeTimes, Parts};
use linkstone_core::model::EncodedPath;
use linkstone_scan::checks;

use super::{AppCore, lock};
use crate::app_prefs::BackupRecord;
use crate::engine_map::version_name;
use crate::guard::{BackupFs, BackupScope, BackupTimes};
use crate::wire::{
    BackupResult, BackupState, ErrorCode, HistoryEntry, HistoryKind, ProgressEvent, UiError,
};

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
        #[allow(unreachable_patterns)]
        other => UiError::unknown(format!("{other:?}")),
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
    }
}

impl AppCore {
    /// One backup. `destination`: the folder the user picked; `None` when the picker was
    /// cancelled (nothing happens). Refusals come back as errors the interface can word;
    /// a backup that stops after its folder was made is recorded and listed in History.
    pub fn backup_everything(
        &self,
        version_id: &str,
        destination: Option<PathBuf>,
        on: &(dyn Fn(ProgressEvent) + Send + Sync),
    ) -> Result<BackupResult, UiError> {
        let v = self.with_version(version_id, |v| Ok(v.clone()))?;
        let Some(destination) = destination else {
            return Ok(empty());
        };
        let _one = match self.backing_up.try_lock() {
            Ok(g) => g,
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
            Err(TryLockError::WouldBlock) => {
                return Err(UiError::new(ErrorCode::Busy, "a backup is running"));
            }
        };
        self.backup_cancel.store(false, Ordering::SeqCst);

        let scan = self.current_scan();
        let mut games: Vec<PathBuf> = scan.roots.iter().map(|r| r.path.clone()).collect();
        games.extend(scan.versions().map(|x| x.path.clone()));
        let scope = BackupScope {
            destination: destination.clone(),
            games,
        };
        let fs = BackupFs {
            inner: self.real_fs.clone(),
            scope: scope.clone(),
        };
        let native = NativeTimes;
        let times = BackupTimes {
            inner: &native,
            scope,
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
        let request = backup::Request {
            version_folder: v.path.clone(),
            destination_parent: destination.clone(),
            label: version_name(v.code).to_string(),
            game_running: checks::game_running(&self.platform, &v).running,
            account_labels,
        };
        let plan = backup::plan(&parts, &request);
        if let Some(b) = plan.blockers.first() {
            return Err(blocker_error(b, &destination));
        }
        let mut progress = |p: &backup::Progress| {
            on(ProgressEvent::BackupProgress {
                files_done: p.files_done,
                files_total: p.files_total,
                bytes_done: p.bytes_done,
                bytes_total: p.bytes_total,
            });
        };
        let cancel = || self.backup_cancel.load(Ordering::SeqCst);
        let out = backup::run(&parts, &plan, &mut progress, &cancel);

        if let End::Refused { blockers } = &out.end {
            return Err(blockers.first().map_or_else(
                || UiError::unknown("the backup was refused"),
                |b| blocker_error(b, &destination),
            ));
        }
        if let Some(folder) = &out.folder {
            let record = BackupRecord {
                id: format!("backup-{}", uuid::Uuid::new_v4()),
                version_id: v.id.0.clone(),
                folder: EncodedPath::from(folder.as_path()),
                when: self.now().to_string(),
                files: out.files_copied,
                files_total: plan.files,
                bytes: out.bytes_copied,
                complete: out.complete(),
            };
            let _ = self.update_prefs(|_, app| app.backups.push(record));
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
            cancelled: matches!(out.end, End::Cancelled).then_some(true),
        };
        match &out.end {
            End::Stopped { what } => {
                let mut e = UiError::unknown(format!("the backup stopped: {what}"));
                e.detail = Some(format!(
                    "the backup stopped: {what}; the unfinished folder is {}",
                    result.path.as_deref().unwrap_or("not made")
                ));
                Err(e)
            }
            _ => Ok(result),
        }
    }

    /// "Cancel" on a running backup: it stops between files.
    pub fn cancel_backup(&self) {
        self.backup_cancel.store(true, Ordering::SeqCst);
    }

    /// The backups of one version as History entries, newest first. Each is checked: a
    /// folder that is gone reads `missing`, an unfinished one `partial`.
    pub(super) fn backup_entries(&self, version_id: &str) -> Vec<HistoryEntry> {
        let records: Vec<BackupRecord> = lock(&self.state)
            .app
            .backups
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

    /// A backup's folder, for "Show in File Explorer".
    pub(super) fn backup_folder(&self, history_id: &str) -> Option<PathBuf> {
        lock(&self.state)
            .app
            .backups
            .iter()
            .find(|b| b.id == history_id)
            .map(|b| b.folder.to_path_buf())
    }
}
