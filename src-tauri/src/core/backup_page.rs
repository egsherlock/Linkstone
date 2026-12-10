//! The Backups page's reading side and its settings: the backup folder (where it is, the
//! checks that refuse one and the warnings that only say something), the sets of backups
//! made, and the full backups' settings block.
//!
//! The settings block is stored apart from `Settings` (`set_settings` never touches it).
//! In this build only `folder` is acted on: `beforeChange`, `scheduled`, `howOften`,
//! `keep` and `background` are stored and returned, and nothing reads them to do anything
//! (no backup before a change, no schedule, no removal, no start-up entry or tray yet).

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use linkstone_backup::{self as backup, MANIFEST_FILE, NativeTimes, Parts};
use linkstone_core::model::EncodedPath;
use linkstone_core::platform::{LinkOps, Node, digest_of};
use linkstone_scan::checks;

use super::{AppCore, lock};
use crate::backups::{Record, Store};
use crate::wire::{
    BackgroundState, BackupFolderChange, BackupFolderState, BackupFolderView, BackupFolderWarning,
    BackupSet, BackupSetState, BackupSetVersion, BackupSettings, BackupSettingsChange,
    BackupsOverview, ErrorCode, UiError,
};

/// The default backup folder's name, in the person's Documents folder (or, when that is
/// not there, their user folder).
pub const DEFAULT_FOLDER: &str = "Linkstone backups";

/// What the checks found about a folder for backups.
struct FolderCheck {
    state: BackupFolderState,
    /// `notUsable`: the refusal, with the code and detail the interface words.
    refused: Option<UiError>,
    /// The folder is there now (the default is made by the first backup).
    exists: bool,
    warnings: Vec<BackupFolderWarning>,
    free_bytes: Option<u64>,
}

fn refusal(code: ErrorCode, detail: &str) -> FolderCheck {
    FolderCheck {
        state: BackupFolderState::NotUsable,
        refused: Some(UiError::new(code, detail)),
        exists: true,
        warnings: Vec::new(),
        free_bytes: None,
    }
}

/// The same folder, compared component by component (without case where the system
/// ignores it).
fn same_folder(a: &Path, b: &Path) -> bool {
    checks::is_within(a, b) && checks::is_within(b, a)
}

/// Where the default backup folder goes: "Linkstone backups" in `documents` when that is
/// an absolute path to a plain folder now (inspected without following links: a link, a
/// file, nothing there or a failed look all count as not), otherwise in the user folder
/// `user`. `None` only when there is no user folder either. Reads only.
pub(crate) fn default_folder_in(
    links: &dyn LinkOps,
    documents: Option<&Path>,
    user: Option<&Path>,
) -> Option<PathBuf> {
    let documents = documents
        .filter(|d| d.is_absolute() && matches!(links.inspect(d), Ok(Node::Directory { .. })));
    documents.or(user).map(|base| base.join(DEFAULT_FOLDER))
}

impl AppCore {
    /// The default backup folder: "Linkstone backups" in the person's Documents folder,
    /// or in the user folder when Documents is not found or not a plain folder
    /// ([`default_folder_in`]). Worked out each time it is asked for, so it follows the
    /// disk; backups already made keep their own recorded place.
    fn default_backup_folder(&self) -> Option<PathBuf> {
        default_folder_in(
            self.platform.links.as_ref(),
            self.documents.as_deref(),
            self.user_profile.as_deref(),
        )
    }

    /// The backup folder now, and whether it is the default.
    fn backup_folder_now(&self) -> Option<(PathBuf, bool)> {
        let chosen = lock(&self.state).app.backup_settings.folder.clone();
        match chosen {
            Some(f) => Some((f.to_path_buf(), false)),
            None => self.default_backup_folder().map(|p| (p, true)),
        }
    }

    /// Checks a folder for backups. Refused (BK-02, BK-03): not a plain absolute folder,
    /// a link (BK-04), read-only (macOS and Linux only, R6-14), unreadable, the game or inside any game or version
    /// folder, or inside Linkstone's own data folder. A chosen folder that is not there is
    /// `missing` (BK-01); the default one, not there yet, is fine when its parent is a plain
    /// folder (the first backup makes it). Warned, never refused: cloud-synced, removable,
    /// network, on the same drive as a game. Reads only.
    fn check_backup_folder(&self, path: &Path, is_default: bool) -> FolderCheck {
        let plain = path.is_absolute()
            && !path
                .components()
                .any(|c| matches!(c, Component::CurDir | Component::ParentDir));
        if !plain {
            return refusal(ErrorCode::DestinationNotUsable, "notAPlainFolder");
        }
        let link = |n: &Node| {
            matches!(
                n,
                Node::DirLink(_) | Node::FileLink(_) | Node::OtherReparse { .. }
            )
        };
        let links = self.platform.links.as_ref();
        let exists = match links.inspect(path) {
            Ok(Node::Directory { attributes, .. }) => {
                // R6-14: only where read-only means not writable (macOS and Linux). On
                // Windows the attribute on a folder does not stop writes (Documents and
                // Desktop commonly carry it); a real failure is reported when it happens.
                if attributes.read_only && backup::READ_ONLY_FOLDER_REFUSES {
                    return refusal(ErrorCode::DestinationNotUsable, "readOnly");
                }
                true
            }
            Ok(Node::Absent) if is_default => match path.parent().map(|p| links.inspect(p)) {
                Some(Ok(Node::Directory { .. })) => false,
                Some(Ok(n)) if link(&n) => {
                    return refusal(ErrorCode::DestinationNotUsable, "isLink");
                }
                _ => return refusal(ErrorCode::DestinationNotUsable, "missing"),
            },
            Ok(Node::Absent) => {
                return FolderCheck {
                    state: BackupFolderState::Missing,
                    refused: Some(UiError::new(ErrorCode::DestinationNotUsable, "missing")),
                    exists: false,
                    warnings: Vec::new(),
                    free_bytes: None,
                };
            }
            Ok(n) if link(&n) => return refusal(ErrorCode::DestinationNotUsable, "isLink"),
            Ok(Node::File { .. }) => {
                return refusal(ErrorCode::DestinationNotUsable, "notAPlainFolder");
            }
            _ => return refusal(ErrorCode::DestinationNotUsable, "unreadable"),
        };
        // Where it is, or (the default, not made yet) where it will be made.
        let probe: &Path = if exists {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        let native = NativeTimes;
        let parts = Parts {
            fs: self.platform.fs.as_ref(),
            links,
            identity: self.platform.identity.as_ref(),
            volumes: self.platform.volumes.as_ref(),
            clock: self.platform.clock.as_ref(),
            times: &native,
        };
        let games = self.game_folders();
        let game_refs: Vec<&Path> = games.iter().map(PathBuf::as_path).collect();
        if backup::inside_any(&parts, probe, &game_refs) {
            return refusal(
                ErrorCode::DestinationInsideGame,
                "the chosen folder is the game folder or inside it",
            );
        }
        if backup::inside_any(&parts, probe, &[self.app_dir.as_path()]) {
            return refusal(ErrorCode::DestinationNotUsable, "insideAppData");
        }
        let volumes = self.platform.volumes.as_ref();
        let volume = volumes.volume(probe).ok();
        let mut warnings = Vec::new();
        let cloud = volumes
            .cloud_sync(probe)
            .or_else(|| {
                self.sync_roots
                    .iter()
                    .find(|r| checks::is_within(path, &r.path))
                    .map(|r| r.provider)
            })
            .or_else(|| {
                volume.as_ref().and_then(|v| {
                    let fs = v.fs_name.to_ascii_lowercase();
                    (fs.contains("googledrive") || fs.contains("drivefs"))
                        .then_some(linkstone_core::platform::CloudProvider::GoogleDrive)
                })
            });
        if let Some(p) = cloud {
            warnings.push(BackupFolderWarning::CloudSynced {
                service: checks::provider_name(p).map(str::to_string),
            });
        }
        if let Some(v) = &volume {
            if v.is_removable {
                warnings.push(BackupFolderWarning::Removable);
            }
            if v.is_remote || checks::is_network_path(path) {
                warnings.push(BackupFolderWarning::Network);
            }
            let scan = self.current_scan();
            let same_drive = scan
                .versions()
                .filter_map(|g| volumes.volume(&g.path).ok())
                .any(|g| g.serial == v.serial);
            if same_drive {
                warnings.push(BackupFolderWarning::SameDriveAsGame);
            }
        } else if checks::is_network_path(path) {
            warnings.push(BackupFolderWarning::Network);
        }
        FolderCheck {
            state: BackupFolderState::Ok,
            refused: None,
            exists,
            warnings,
            free_bytes: volumes.free_space(probe).ok(),
        }
    }

    /// The backup folder for `back_up_now`: the path and whether it is there yet. Refused
    /// with the existing codes (`destinationNotUsable` with `notChosen`, `missing`,
    /// `isLink`, `insideAppData`..., or `destinationInsideGame`).
    pub(super) fn usable_backup_folder(&self) -> Result<(PathBuf, bool), UiError> {
        let Some((path, is_default)) = self.backup_folder_now() else {
            return Err(UiError::new(ErrorCode::DestinationNotUsable, "notChosen"));
        };
        let c = self.check_backup_folder(&path, is_default);
        match c.state {
            BackupFolderState::Ok => Ok((path, c.exists)),
            _ => Err(c
                .refused
                .unwrap_or_else(|| UiError::new(ErrorCode::DestinationNotUsable, "missing"))),
        }
    }

    fn folder_view(&self, records: &[Record]) -> BackupFolderView {
        let Some((path, is_default)) = self.backup_folder_now() else {
            return BackupFolderView {
                path: None,
                state: BackupFolderState::NotChosen,
                is_default: true,
                will_be_made: None,
                refused: None,
                bytes_used: None,
                free_bytes: None,
                warnings: Vec::new(),
            };
        };
        let c = self.check_backup_folder(&path, is_default);
        let used: u64 = records
            .iter()
            .filter(|r| {
                r.root
                    .as_ref()
                    .is_some_and(|x| same_folder(x.as_path(), &path))
            })
            .filter(|r| {
                self.real_fs
                    .file_info(r.folder.as_path())
                    .is_ok_and(|i| i.is_dir && !i.is_link)
            })
            .map(|r| r.bytes)
            .sum();
        BackupFolderView {
            path: Some(path.to_string_lossy().into_owned()),
            state: c.state,
            is_default,
            will_be_made: (c.state == BackupFolderState::Ok && !c.exists).then_some(true),
            refused: c.refused.and_then(|e| match e.code {
                ErrorCode::DestinationInsideGame => Some("insideGame".to_string()),
                _ if c.state == BackupFolderState::NotUsable => e.detail,
                _ => None,
            }),
            bytes_used: c.exists.then_some(used),
            free_bytes: c.free_bytes,
            warnings: c.warnings,
        }
    }

    /// One backup's state on the page: its folder gone (`missing`), stopped before the end
    /// (`unfinished`), its manifest missing or not the one written (`damaged`). Reads the
    /// manifest only, never through a link.
    fn set_state(&self, r: &Record) -> BackupSetState {
        let folder = r.folder.to_path_buf();
        let there = self
            .real_fs
            .file_info(&folder)
            .is_ok_and(|i| i.is_dir && !i.is_link);
        if !there {
            return BackupSetState::Missing;
        }
        if !r.complete {
            return BackupSetState::Unfinished {
                have: r.files,
                total: r.files_total,
            };
        }
        match self.real_fs.read_own_file(&folder.join(MANIFEST_FILE)) {
            Ok(bytes) => match &r.manifest_sha256 {
                Some(sha) if digest_of(&bytes).sha256 != *sha => BackupSetState::Damaged,
                _ => BackupSetState::Ok,
            },
            Err(_) => BackupSetState::Damaged,
        }
    }

    fn settings_view(&self) -> BackupSettings {
        let st = lock(&self.state);
        let s = &st.app.backup_settings;
        // Returned only: nothing in this build acts on beforeChange, scheduled, howOften,
        // keep or background.
        BackupSettings {
            before_change: s.before_change,
            scheduled: s.scheduled,
            how_often: s.how_often,
            keep: s.keep(),
            folder: s.folder.as_ref().map(EncodedPath::display_lossy),
            background: s.background,
        }
    }

    /// The Backups page: the settings, the folder, the sets in it and elsewhere.
    pub fn backups_overview(&self) -> BackupsOverview {
        let (records, record) = {
            let st = lock(&self.state);
            let store: &Store = &st.backups;
            (store.records.clone(), store.state())
        };
        let folder = self.folder_view(&records);
        let current = self.backup_folder_now().map(|(p, _)| p);
        // Sets in the order first seen, each with its versions in the order made.
        let mut order: Vec<String> = Vec::new();
        let mut by_set: HashMap<String, Vec<&Record>> = HashMap::new();
        for r in &records {
            let k = r.set().to_string();
            if !by_set.contains_key(&k) {
                order.push(k.clone());
            }
            by_set.entry(k).or_default().push(r);
        }
        let mut here = Vec::new();
        let mut elsewhere = Vec::new();
        for k in order {
            let rs = &by_set[&k];
            let in_current = current.as_ref().is_some_and(|c| {
                rs.iter()
                    .all(|r| r.root.as_ref().is_some_and(|x| same_folder(x.as_path(), c)))
            });
            let set = BackupSet {
                set_id: k.clone(),
                when: rs[0].when.clone(),
                reason: rs[0].reason().into(),
                versions: rs
                    .iter()
                    .map(|r| BackupSetVersion {
                        backup_id: r.id.clone(),
                        version_id: r.version_id.clone(),
                        label: r.label.clone(),
                        when: r.when.clone(),
                        bytes: r.bytes,
                        files: r.files,
                        state: self.set_state(r),
                        reason: r.reason().into(),
                        first: r.first.then_some(true),
                        game_started: r.game_started.then_some(true),
                    })
                    .collect(),
            };
            if in_current {
                here.push(set);
            } else {
                elsewhere.push(set);
            }
        }
        let newest_first = |v: &mut Vec<BackupSet>| {
            v.sort_by(|a, b| {
                let t = |s: &BackupSet| s.when.parse::<jiff::Timestamp>().ok();
                t(b).cmp(&t(a))
            });
        };
        newest_first(&mut here);
        newest_first(&mut elsewhere);
        let last_set = [here.first(), elsewhere.first()]
            .into_iter()
            .flatten()
            .max_by_key(|s| s.when.parse::<jiff::Timestamp>().ok())
            .cloned();
        BackupsOverview {
            settings: self.settings_view(),
            folder,
            record: record.into(),
            last_set,
            sets: here,
            elsewhere,
            // Never registered in this build: there is no background start yet.
            background: BackgroundState {
                on: false,
                registered: false,
            },
            next_due: None,
            overdue: None,
            running: None,
        }
    }

    /// Stores the four values and returns the page. `keep` must be 3, 5 or 10.
    pub fn set_backup_settings(
        &self,
        change: BackupSettingsChange,
    ) -> Result<BackupsOverview, UiError> {
        if !matches!(change.keep, 3 | 5 | 10) {
            return Err(UiError::unknown(format!(
                "keep must be 3, 5 or 10, not {}",
                change.keep
            )));
        }
        // CONFIRMATION GOES HERE. Lowering `keep` removes nothing in this build: no
        // backup is ever removed yet. When removal is built (`docs/DECISIONS.md`, "full
        // backups", item 5) a lower number must first ask, with the count and size of what
        // would go, and only an answered yes may store it.
        let _ = self.update_prefs(|_, app| {
            let s = &mut app.backup_settings;
            s.before_change = change.before_change;
            s.scheduled = change.scheduled;
            s.how_often = change.how_often;
            s.keep = change.keep;
        });
        Ok(self.backups_overview())
    }

    /// A folder picked in the native dialog becomes the backup folder, after the checks.
    /// `None`: the picker was cancelled, nothing changes. Refused with the existing codes;
    /// warnings come back in the folder view. Backups already made stay where they are.
    pub fn change_backup_folder(
        &self,
        picked: Option<PathBuf>,
    ) -> Result<BackupFolderChange, UiError> {
        let records = lock(&self.state).backups.records.clone();
        let Some(path) = picked else {
            return Ok(BackupFolderChange {
                changed: false,
                folder: self.folder_view(&records),
            });
        };
        let c = self.check_backup_folder(&path, false);
        if c.state != BackupFolderState::Ok {
            return Err(c
                .refused
                .unwrap_or_else(|| UiError::new(ErrorCode::DestinationNotUsable, "missing")));
        }
        let _ = self.update_prefs(|_, app| {
            app.backup_settings.folder = Some(EncodedPath::from(path.as_path()));
        });
        Ok(BackupFolderChange {
            changed: true,
            folder: self.folder_view(&records),
        })
    }

    /// The backup folder, for "Show in File Explorer". Only when it is there.
    pub fn backup_root_folder(&self) -> Result<PathBuf, UiError> {
        let Some((path, _)) = self.backup_folder_now() else {
            return Err(UiError::new(ErrorCode::DestinationNotUsable, "notChosen"));
        };
        match self.platform.links.inspect(&path) {
            Ok(Node::Directory { .. }) => Ok(path),
            _ => Err(UiError::new(ErrorCode::DestinationNotUsable, "missing")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use linkstone_core::platform::Native;
    use linkstone_testkit::TestDir;
    use linkstone_testkit::tree::{junction, mkdir, write};

    #[test]
    fn the_default_folder_goes_in_documents_else_the_user_folder() {
        let t = TestDir::new();
        let g = t.guard();
        let links = Native::default();
        let user = t.join("Users").join("Sam");
        mkdir(g, &t.join("Users"));
        mkdir(g, &user);
        let documents = user.join("OneDrive").join("Documents");
        mkdir(g, &user.join("OneDrive"));
        mkdir(g, &documents);
        let pick = |d: Option<&Path>, u: Option<&Path>| default_folder_in(&links, d, u);

        // Documents, wherever the system says it is.
        assert_eq!(
            pick(Some(&documents), Some(&user)),
            Some(documents.join(DEFAULT_FOLDER))
        );
        assert_eq!(
            pick(Some(&documents), None),
            Some(documents.join(DEFAULT_FOLDER))
        );
        // Not found, not there, relative, a file, a link: the user folder.
        let gone = user.join("Gone");
        let file = user.join("a file");
        write(g, &file, b"x");
        let link = user.join("Linked Documents");
        junction(g, &link, &documents);
        for d in [
            None,
            Some(gone.as_path()),
            Some(Path::new("Documents")),
            Some(&file),
            Some(&link),
        ] {
            assert_eq!(
                pick(d, Some(&user)),
                Some(user.join(DEFAULT_FOLDER)),
                "{d:?}"
            );
        }
        // Neither: no default.
        assert_eq!(pick(None, None), None);
        assert_eq!(pick(Some(&gone), None), None);
    }
}
