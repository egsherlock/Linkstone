//! The Tauri commands: thin wrappers that run the [`AppCore`] handlers on a blocking
//! thread (never on the UI thread) and return `Result<T, UiError>`. Names, argument names
//! and shapes are `src/api/CONTRACT.md`'s; Tauri maps `version_id` to `versionId`.
//!
//! The commands that change game files are real only in the `changes` build; the
//! look-only build answers `notAvailableYet` from them, and `recover_pending` reports
//! nothing to do. `backup_everything`, `back_up_now`, `cancel_backup` and the Backups
//! page's commands work in every build (a backup never writes under a game folder). `set_update_notice` is not offered yet: it answers
//! `notAvailableYet` in every build.

use std::sync::Arc;

use linkstone_scan::view::{
    BlockerView, CharacterView, MainProposalView, ScanResult, VersionDetail,
};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::core::{AppCore, BringBackAnswers};
use crate::wire::PartialCounts;
use crate::wire::{
    AppInfo, ApplyResult, BackUpNowResult, BackupFolderChange, BackupResult, BackupSettingsChange,
    BackupsOverview, BuildPlanRequest, HistoryResult, PickFolderResult, PickOutcome, Plan,
    PlatformName, ProgressEvent, RecoveryReport, Settings, SystemPage, UiError, UndoPreview,
};

type Res<T> = Result<T, UiError>;

/// One value or a list of them (`acceptPartial`: the counts of the one `backupPartial`
/// shown, or of each when restore points of several accounts are partly missing).
#[derive(serde::Deserialize)]
#[serde(untagged)]
pub enum OneOrMany<T> {
    One(T),
    Many(Vec<T>),
}

impl<T> OneOrMany<T> {
    pub fn into_vec(self) -> Vec<T> {
        match self {
            OneOrMany::One(x) => vec![x],
            OneOrMany::Many(v) => v,
        }
    }
}
type Core<'a> = State<'a, Arc<AppCore>>;

/// Runs `f` on a blocking thread with the core.
async fn blocking<T, F>(core: Core<'_>, f: F) -> Res<T>
where
    T: Send + 'static,
    F: FnOnce(&AppCore) -> Res<T> + Send + 'static,
{
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || f(&core))
        .await
        .map_err(|e| UiError::unknown(format!("background task failed: {e}")))?
}

// ---------------------------------------------------------------------------------------
// Reading

#[tauri::command]
pub async fn app_info(core: Core<'_>) -> Res<AppInfo> {
    blocking(core, |c| Ok(c.app_info())).await
}

#[tauri::command]
pub async fn recover_pending(core: Core<'_>) -> Res<RecoveryReport> {
    blocking(core, |c| Ok(c.recover_pending())).await
}

#[tauri::command]
pub async fn scan(core: Core<'_>, force: bool) -> Res<ScanResult> {
    blocking(core, move |c| Ok(c.scan(force))).await
}

#[tauri::command]
pub async fn version_detail(core: Core<'_>, version_id: String) -> Res<VersionDetail> {
    blocking(core, move |c| c.version_detail(&version_id)).await
}

#[tauri::command]
pub async fn list_characters(
    core: Core<'_>,
    version_id: String,
    account_id: String,
) -> Res<Vec<CharacterView>> {
    blocking(core, move |c| c.list_characters(&version_id, &account_id)).await
}

#[tauri::command]
pub async fn propose_main(core: Core<'_>, version_id: String) -> Res<MainProposalView> {
    blocking(core, move |c| c.propose_main(&version_id)).await
}

#[tauri::command]
pub async fn blockers(core: Core<'_>, version_id: String) -> Res<Vec<BlockerView>> {
    blocking(core, move |c| c.blockers(&version_id)).await
}

#[tauri::command]
pub async fn history(core: Core<'_>, version_id: Option<String>) -> Res<HistoryResult> {
    blocking(core, move |c| c.history(version_id.as_deref())).await
}

#[tauri::command]
pub async fn get_settings(core: Core<'_>) -> Res<Settings> {
    blocking(core, |c| Ok(c.get_settings())).await
}

#[tauri::command]
pub async fn copy_report(core: Core<'_>) -> Res<String> {
    blocking(core, |c| Ok(c.copy_report())).await
}

// ---------------------------------------------------------------------------------------
// Linkstone's own preferences

#[tauri::command]
pub async fn set_settings(core: Core<'_>, settings: Settings) -> Res<Settings> {
    blocking(core, move |c| Ok(c.set_settings(settings))).await
}

/// `nickname`: absent leaves it, blank clears it (the interface sends `""` for null).
#[tauri::command]
pub async fn set_account_prefs(
    core: Core<'_>,
    version_id: String,
    account_id: String,
    nickname: Option<String>,
    include: Option<bool>,
) -> Res<()> {
    blocking(core, move |c| {
        c.set_account_prefs(&version_id, &account_id, nickname, include)
    })
    .await
}

#[tauri::command]
pub async fn put_off_first_run(core: Core<'_>, version_id: String) -> Res<()> {
    blocking(core, move |c| c.put_off_first_run(&version_id)).await
}

#[tauri::command]
pub async fn set_main(
    core: Core<'_>,
    version_id: String,
    account_id: String,
    accept_warning: bool,
) -> Res<()> {
    blocking(core, move |c| {
        c.set_main(&version_id, &account_id, accept_warning)
    })
    .await
}

#[tauri::command]
pub async fn dismiss_question(core: Core<'_>, version_id: String) -> Res<()> {
    blocking(core, move |c| c.dismiss_question(&version_id)).await
}

#[tauri::command]
pub async fn dismiss_found_linked(core: Core<'_>, version_id: String) -> Res<()> {
    blocking(core, move |c| c.dismiss_found_linked(&version_id)).await
}

/// "Hide" or "Show" on a version in the list. Every build (only the app's own settings
/// file is written). The interface scans again afterwards to redraw the list.
#[tauri::command]
pub async fn set_version_hidden(core: Core<'_>, version_id: String, hidden: bool) -> Res<()> {
    blocking(core, move |c| c.set_version_hidden(&version_id, hidden)).await
}

/// "Remove from list" on an old install, and "Put back" in Settings. Every build (only
/// the app's own settings file is written). The interface scans again afterwards.
#[tauri::command]
pub async fn set_version_removed(core: Core<'_>, version_id: String, removed: bool) -> Res<()> {
    blocking(core, move |c| c.set_version_removed(&version_id, removed)).await
}

// ---------------------------------------------------------------------------------------
// Opening things (native dialog and the opener plugin, from Rust only)

/// "Find it myself": a folder picker opened from Rust. The folder is only ever read.
#[tauri::command]
pub async fn pick_folder(app: AppHandle, core: Core<'_>) -> Res<PickFolderResult> {
    blocking(core, move |c| {
        let picked = app.dialog().file().blocking_pick_folder();
        let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
            return Ok(PickFolderResult {
                path: None,
                result: PickOutcome::Cancelled,
            });
        };
        Ok(c.add_picked_folder(&path))
    })
    .await
}

/// The opener's error carries the full path, so it goes to the log only; the detail names
/// the folder by its last two names, with the account folder hidden (AP-06).
fn open_folder(app: &AppHandle, path: &std::path::Path) -> Res<()> {
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| {
            log::warn!("could not open a folder: {e}");
            UiError::unknown(format!(
                "could not open the folder {}",
                linkstone_core::model::short_path(path)
            ))
        })
}

#[tauri::command]
pub async fn reveal_version_folder(app: AppHandle, core: Core<'_>, version_id: String) -> Res<()> {
    blocking(core, move |c| {
        let path = c.version_folder(&version_id)?;
        open_folder(&app, &path)
    })
    .await
}

/// "Show in File Explorer" on an attention item (by its id, never a path).
#[tauri::command]
pub async fn reveal_attention(
    app: AppHandle,
    core: Core<'_>,
    version_id: String,
    attention_id: String,
) -> Res<()> {
    blocking(core, move |c| {
        let path = c.attention_folder(&version_id, &attention_id)?;
        open_folder(&app, &path)
    })
    .await
}

#[tauri::command]
pub async fn open_restore_point(app: AppHandle, core: Core<'_>, history_id: String) -> Res<()> {
    blocking(core, move |c| {
        let path = c.restore_point_folder(&history_id)?;
        open_folder(&app, &path)
    })
    .await
}

/// "Open Windows Security" at its ransomware protection page (Windows), or "Open System
/// Settings" at Privacy & Security, Files and Folders (macOS). A fixed address, given to
/// the opener as one argument; a page on the wrong system is refused.
#[tauri::command]
pub async fn open_system_settings(app: AppHandle, page: SystemPage) -> Res<()> {
    let url = page
        .url_on(PlatformName::current())
        .map_err(UiError::unknown)?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| UiError::unknown(format!("could not open the system settings: {e}")))
}

// ---------------------------------------------------------------------------------------
// Changing game files: real in the `changes` build, `notAvailableYet` otherwise (the core
// decides, from `crate::CHANGES`).

/// Sends progress through the channel; a closed window just stops receiving.
fn forward(channel: Channel<ProgressEvent>) -> impl Fn(ProgressEvent) + Send + Sync {
    move |e| {
        if let Err(err) = channel.send(e) {
            log::warn!("progress could not be sent: {err}");
        }
    }
}

#[tauri::command]
pub async fn build_plan(core: Core<'_>, req: BuildPlanRequest) -> Res<Plan> {
    blocking(core, move |c| c.build_plan(req)).await
}

#[tauri::command]
pub async fn apply_plan(
    core: Core<'_>,
    plan_id: String,
    on_progress: Channel<ProgressEvent>,
) -> Res<ApplyResult> {
    // The close guard is the core's: held only once an account starts (N3-11).
    blocking(core, move |c| c.apply_plan(&plan_id, &forward(on_progress))).await
}

#[tauri::command]
pub async fn cancel_waiting(core: Core<'_>, plan_id: String) -> Res<()> {
    blocking(core, move |c| c.cancel_waiting(&plan_id)).await
}

#[tauri::command]
/// `accounts`: only these accounts (absent: every account the entry changed).
/// `acceptPartial` (the counts of the `backupPartial` shown, or a list of each) and `acceptChangedLinks` (the accounts shown): the
/// answers given so far, each taken only if it matches what is asked now; the preview's
/// `questions` are those still open.
pub async fn preview_undo(
    core: Core<'_>,
    history_id: String,
    accounts: Option<Vec<String>>,
    accept_partial: Option<OneOrMany<PartialCounts>>,
    accept_changed_links: Option<Vec<String>>,
) -> Res<UndoPreview> {
    let answers = BringBackAnswers {
        accept_partial: accept_partial.map(OneOrMany::into_vec).unwrap_or_default(),
        accept_changed_links: accept_changed_links.unwrap_or_default(),
    };
    blocking(core, move |c| {
        c.preview_undo(&history_id, accounts.as_deref(), &answers)
    })
    .await
}

#[tauri::command]
/// `accounts`: only these accounts (absent: every account the entry changed).
/// `acceptPartial` answers `backupPartial` when it lists the counts of every one asked; `acceptChangedLinks`
/// answers `changedLinks` when it names every account asked about. Absent: unanswered.
/// While a blocking question is open (or was answered for something else), the bring
/// back is refused with `questionsUnanswered` and the questions asked now.
pub async fn undo(
    core: Core<'_>,
    history_id: String,
    accounts: Option<Vec<String>>,
    accept_partial: Option<OneOrMany<PartialCounts>>,
    accept_changed_links: Option<Vec<String>>,
    on_progress: Channel<ProgressEvent>,
) -> Res<ApplyResult> {
    let answers = BringBackAnswers {
        accept_partial: accept_partial.map(OneOrMany::into_vec).unwrap_or_default(),
        accept_changed_links: accept_changed_links.unwrap_or_default(),
    };
    blocking(core, move |c| {
        c.undo(
            &history_id,
            &answers,
            accounts.as_deref(),
            &forward(on_progress),
        )
    })
    .await
}

/// "Back up everything now": the native folder picker for the destination, then the
/// backup on a worker thread with progress. Works in both builds (it never writes under a
/// game folder). A cancelled picker answers with no `path`.
#[tauri::command]
pub async fn backup_everything(
    app: AppHandle,
    core: Core<'_>,
    version_id: String,
    on_progress: Channel<ProgressEvent>,
) -> Res<BackupResult> {
    blocking(core, move |c| {
        let picked = app
            .dialog()
            .file()
            .blocking_pick_folder()
            .and_then(|p| p.into_path().ok());
        c.backup_everything(&version_id, picked, &forward(on_progress))
    })
    .await
}

/// "Cancel" on a running backup: it stops between files and keeps its unfinished folder.
#[tauri::command]
pub async fn cancel_backup(core: Core<'_>) -> Res<()> {
    blocking(core, |c| {
        c.cancel_backup();
        Ok(())
    })
    .await
}

// ---------------------------------------------------------------------------------------
// The Backups page (every build)

#[tauri::command]
pub async fn backups_overview(core: Core<'_>) -> Res<BackupsOverview> {
    blocking(core, |c| Ok(c.backups_overview())).await
}

/// "Back up now": every version on the rail (or `versionIds`) into the backup folder, no
/// picker, one set. Progress as `backupProgress` with `versionId`; `cancel_backup` stops it.
#[tauri::command]
pub async fn back_up_now(
    core: Core<'_>,
    version_ids: Option<Vec<String>>,
    on_progress: Channel<ProgressEvent>,
) -> Res<BackUpNowResult> {
    blocking(core, move |c| {
        c.back_up_now(version_ids, &forward(on_progress))
    })
    .await
}

#[tauri::command]
pub async fn set_backup_settings(
    core: Core<'_>,
    settings: BackupSettingsChange,
) -> Res<BackupsOverview> {
    blocking(core, move |c| c.set_backup_settings(settings)).await
}

/// "Change folder": the native folder picker, opened from Rust, then the checks.
#[tauri::command]
pub async fn change_backup_folder(app: AppHandle, core: Core<'_>) -> Res<BackupFolderChange> {
    blocking(core, move |c| {
        let picked = app
            .dialog()
            .file()
            .blocking_pick_folder()
            .and_then(|p| p.into_path().ok());
        c.change_backup_folder(picked)
    })
    .await
}

/// "Show in File Explorer" for the backup folder. One backup's folder is
/// `open_restore_point` with its id.
#[tauri::command]
pub async fn reveal_backup_folder(app: AppHandle, core: Core<'_>) -> Res<()> {
    blocking(core, move |c| {
        let path = c.backup_root_folder()?;
        open_folder(&app, &path)
    })
    .await
}

/// Not offered yet, in any build: it needs the sign-in check of ARCHITECTURE 6.8.
#[tauri::command]
pub async fn set_update_notice(on: bool) -> Res<()> {
    let _ = on;
    Err(UiError::not_available_yet("set_update_notice"))
}
