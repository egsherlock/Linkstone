//! The Tauri commands: thin wrappers that run the [`AppCore`] handlers on a blocking
//! thread (never on the UI thread) and return `Result<T, UiError>`. Names, argument names
//! and shapes are `src/api/CONTRACT.md`'s; Tauri maps `version_id` to `versionId`.
//!
//! The commands that change game files are real only in the `changes` build; the
//! look-only build answers `notAvailableYet` from them, and `recover_pending` reports
//! nothing to do. `backup_everything` and `set_update_notice` are not in this phase.

use std::sync::Arc;

use linkstone_scan::view::{
    BlockerView, CharacterView, MainProposalView, ScanResult, VersionDetail,
};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::close_guard::{CloseGuard, Scope};
use crate::core::AppCore;
use crate::wire::{
    AppInfo, ApplyResult, BackupResult, BuildPlanRequest, HistoryResult, PickFolderResult,
    PickOutcome, Plan, ProgressEvent, RecoveryReport, Settings, SystemPage, UiError, UndoPreview,
};

type Res<T> = Result<T, UiError>;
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

fn open_folder(app: &AppHandle, path: &std::path::Path) -> Res<()> {
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| UiError::unknown(format!("could not open the folder: {e}")))
}

#[tauri::command]
pub async fn reveal_version_folder(app: AppHandle, core: Core<'_>, version_id: String) -> Res<()> {
    blocking(core, move |c| {
        let path = c.version_folder(&version_id)?;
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

/// "Open Windows Security" at its ransomware protection page. A fixed address.
#[tauri::command]
pub async fn open_system_settings(app: AppHandle, page: SystemPage) -> Res<()> {
    match page {
        SystemPage::RansomwareProtection if cfg!(windows) => app
            .opener()
            .open_url("windowsdefender://ransomwareprotection", None::<&str>)
            .map_err(|e| UiError::unknown(format!("could not open Windows Security: {e}"))),
        SystemPage::RansomwareProtection => {
            Err(UiError::unknown("Windows Security exists only on Windows"))
        }
    }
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

/// Held open for the whole run so a close request waits for it (CR-08).
type Guard<'a> = State<'a, Arc<CloseGuard>>;

#[tauri::command]
pub async fn apply_plan(
    app: AppHandle,
    guard: Guard<'_>,
    core: Core<'_>,
    plan_id: String,
    on_progress: Channel<ProgressEvent>,
) -> Res<ApplyResult> {
    let _held = crate::CHANGES.then(|| Scope::begin(&guard, &app));
    blocking(core, move |c| c.apply_plan(&plan_id, &forward(on_progress))).await
}

#[tauri::command]
pub async fn cancel_waiting(core: Core<'_>, plan_id: String) -> Res<()> {
    blocking(core, move |c| c.cancel_waiting(&plan_id)).await
}

#[tauri::command]
/// `accounts`: only these accounts (absent: every account the entry changed).
pub async fn preview_undo(
    core: Core<'_>,
    history_id: String,
    accounts: Option<Vec<String>>,
) -> Res<UndoPreview> {
    blocking(core, move |c| {
        c.preview_undo(&history_id, accounts.as_deref())
    })
    .await
}

#[tauri::command]
/// `accounts`: only these accounts (absent: every account the entry changed).
pub async fn undo(
    app: AppHandle,
    guard: Guard<'_>,
    core: Core<'_>,
    history_id: String,
    accept_partial: bool,
    accounts: Option<Vec<String>>,
    on_progress: Channel<ProgressEvent>,
) -> Res<ApplyResult> {
    let _held = crate::CHANGES.then(|| Scope::begin(&guard, &app));
    blocking(core, move |c| {
        c.undo(
            &history_id,
            accept_partial,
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

/// Not in this phase: the sign-in check of ARCHITECTURE 6.8.
#[tauri::command]
pub async fn set_update_notice(on: bool) -> Res<()> {
    let _ = on;
    Err(UiError::not_available_yet("set_update_notice"))
}
