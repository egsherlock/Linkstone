//! Linkstone's app crate: the window, the commands and their state. Thin by design: the
//! work is in `linkstone-scan` (detection, statuses, preferences, report),
//! `linkstone-engine` (changes, recovery, history; changes only in the `changes` build)
//! and `linkstone-backup` ("Back up everything now", in every build).
//!
//! Built without the `changes` feature (Cargo's default, and what `npm run app:dev`
//! runs) the app only reads game folders: see [`guard`] and [`CHANGES`]. The exe people
//! use, from `npm run app:build`, is built with it.

#![deny(unsafe_code)]

/// Whether this build may change game files. The one switch: without the `changes`
/// feature the core holds no writable platform for game folders at all, and every
/// command that would change them answers `notAvailableYet`.
pub const CHANGES: bool = cfg!(feature = "changes");

pub mod app_prefs;
pub mod backups;
pub mod bindings;
pub mod close_guard;
pub mod command_names;
pub mod commands;
pub mod core;
pub mod engine_map;
pub mod guard;
pub mod history;
pub mod probes;
mod webview;
pub mod wire;

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use linkstone_core::platform::Platform;
use linkstone_scan::checks;
use linkstone_scan::detect::default_product_db_paths;
use tauri::{Emitter, Manager, WebviewWindowBuilder};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

use crate::core::{AppCore, CoreConfig};
use crate::probes::{CachedProcesses, CachedSession};

/// Explorer runs an exe opened inside a zip from a temporary copy in a folder named after
/// the zip (`Temp1_Linkstone.zip`).
pub fn run_from_zip(exe: &Path) -> bool {
    exe.components().any(|c| match c {
        Component::Normal(n) => n
            .to_str()
            .is_some_and(|s| s.to_ascii_lowercase().ends_with(".zip")),
        _ => false,
    })
}

/// Whether the app runs from a copy the person should not keep using, so it only says
/// where to put it first (`AppInfo.runFromZip`): on Windows an exe opened inside a zip
/// ([`run_from_zip`]); on macOS the same, or App Translocation (an app opened from the
/// Downloads folder runs from a random read-only place). Never on Linux: an AppImage runs
/// from its own temporary mount (`/tmp/.mount_...`) by design, and that is how it is meant
/// to run; file managers there extract an archive before running anything in it.
pub fn runs_from_temporary_copy(exe: &Path, platform: wire::PlatformName) -> bool {
    match platform {
        wire::PlatformName::Windows => run_from_zip(exe),
        wire::PlatformName::Macos => {
            run_from_zip(exe) || linkstone_core::platform::location::is_app_translocated(exe)
        }
        wire::PlatformName::Linux => false,
    }
}

/// The user's home folder: `USERPROFILE` on Windows, `HOME` elsewhere (macOS and Linux).
/// Only used to say where the default backup folder goes when there is no Documents folder,
/// and to replace the home part of paths in "Copy report".
pub fn user_profile_from(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    var(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn user_profile() -> Option<PathBuf> {
    user_profile_from(|k| std::env::var_os(k))
}

/// The real machine's core: real platform, real probes, the app data folder, and the
/// person's Documents folder as Tauri's path resolver gives it (`documents`).
fn real_core(
    app_dir: PathBuf,
    documents: Option<PathBuf>,
    version: String,
    webview_version: Option<String>,
) -> AppCore {
    let processes = Arc::new(CachedProcesses::new(Duration::from_millis(1500)));
    AppCore::new(CoreConfig {
        app_dir,
        product_dbs: default_product_db_paths(),
        platform: Platform::native(processes),
        session: Arc::new(CachedSession::new(Duration::from_secs(30))),
        sync_roots: checks::known_sync_roots(),
        user_profile: user_profile(),
        documents,
        app_version: version,
        webview_version,
        // macOS: an app run from the Downloads folder is moved to a random read-only place
        // (App Translocation): the same advice as running from a zip. Linux: never.
        run_from_zip: std::env::current_exe()
            .is_ok_and(|p| runs_from_temporary_copy(&p, wire::PlatformName::current())),
        game_wait: Duration::from_secs(2),
    })
}

/// R6-3: a close asked a running backup to stop. The backup's end closes the app
/// ([`close_guard::Signal::CloseNow`]); this makes sure it closes even if the backup does
/// not stop in time, so the person is never trapped.
fn close_after_backup_wait(handle: tauri::AppHandle) {
    log::info!("close asked: the running backup stops and is recorded first");
    std::thread::spawn(move || {
        std::thread::sleep(close_guard::BACKUP_STOP_WAIT);
        log::warn!("the backup did not stop in time; closing anyway");
        handle.exit(0);
    });
}

/// Starts the app. Returns when the window has closed.
pub fn run() {
    // `--check` is the sign-in check of the update notice (ARCHITECTURE 6.8). The
    // look-only build never registers it; if it is passed anyway, do nothing.
    if std::env::args().any(|a| a == "--check") {
        return;
    }

    let result = tauri::Builder::default()
        // First, so a second launch only focuses this window (ARCHITECTURE 5).
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if args.iter().any(|a| a == "--check") {
                return;
            }
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .clear_targets()
                .target(Target::new(TargetKind::LogDir {
                    file_name: Some("linkstone".into()),
                }))
                // Also to standard output (R8-9), for a smoke start that reads it. With no
                // console (a Windows window app, a desktop launch) the lines go nowhere.
                .target(Target::new(TargetKind::Stdout))
                .level(log::LevelFilter::Info)
                .max_file_size(512 * 1024)
                .rotation_strategy(RotationStrategy::KeepOne)
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            log::info!(
                "Linkstone {} starting on {}",
                app.package_info().version,
                webview::os_description()
            );
            // R8-9: the release's smoke start searches the log for this exact text.
            log::info!(
                "this build can change game files: {}",
                if CHANGES { "yes" } else { "no" }
            );
            // WebView2 first, before any window (ARCHITECTURE 3.2).
            let webview_version = match tauri::webview_version() {
                Ok(v) => v,
                Err(e) => {
                    webview::explain_missing(&e.to_string());
                    app.handle().exit(0);
                    return Ok(());
                }
            };
            let app_dir = app.path().app_local_data_dir()?;
            // Where the default backup folder goes. Windows: the Documents known folder,
            // wherever it was redirected (OneDrive, another drive); macOS: `~/Documents`;
            // Linux: the XDG documents folder from the user-dirs settings. Resolved once,
            // with no program run; not found, the backup folder goes in the user folder.
            let documents = app.path().document_dir().ok();
            let core = real_core(
                app_dir,
                documents,
                app.package_info().version.to_string(),
                Some(webview_version),
            );
            // The close guard's window side: the Windows shutdown reason while files are
            // being changed, and the held close when the work ends.
            let handle = app.handle().clone();
            core.close_guard()
                .set_notify(Box::new(move |signal| match signal {
                    close_guard::Signal::Holding(on) => close_guard::shutdown_block(&handle, on),
                    close_guard::Signal::CloseNow => {
                        log::info!("the change is done; closing as asked");
                        handle.exit(0);
                    }
                }));
            app.manage(Arc::new(core));

            // The window is hidden until the page has rendered and shows itself; this
            // only makes sure it appears if the page never gets that far.
            let config = app
                .config()
                .app
                .windows
                .iter()
                .find(|w| w.label == "main")
                .cloned()
                .ok_or("the main window is missing from tauri.conf.json")?;
            let window = WebviewWindowBuilder::from_config(app.handle(), &config)?.build()?;
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(5));
                if !window.is_visible().unwrap_or(true) {
                    log::warn!("the page did not show the window; showing it");
                    let _ = window.show();
                }
            });
            Ok(())
        })
        // CR-08: closing the window while a change runs is held until it ends.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && let Some(core) = window.try_state::<Arc<AppCore>>()
            {
                match core.close_guard().request_close() {
                    close_guard::Decision::Allow => {}
                    close_guard::Decision::Hold => {
                        api.prevent_close();
                        log::info!("close held: a change is running");
                        let _ = window.emit(
                            close_guard::CLOSE_HELD_EVENT,
                            close_guard::CloseHeld {
                                closes_when_done: true,
                            },
                        );
                    }
                    // R6-3: the backup stops between files and is recorded, then the app
                    // closes; whatever happens, it closes after a few seconds.
                    close_guard::Decision::StopBackup => {
                        api.prevent_close();
                        close_after_backup_wait(window.app_handle().clone());
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::recover_pending,
            commands::scan,
            commands::version_detail,
            commands::list_characters,
            commands::propose_main,
            commands::set_main,
            commands::put_off_first_run,
            commands::build_plan,
            commands::blockers,
            commands::apply_plan,
            commands::cancel_waiting,
            commands::history,
            commands::preview_undo,
            commands::undo,
            commands::backup_everything,
            commands::cancel_backup,
            commands::get_settings,
            commands::set_settings,
            commands::set_account_prefs,
            commands::pick_folder,
            commands::open_restore_point,
            commands::reveal_version_folder,
            commands::reveal_attention,
            commands::open_system_settings,
            commands::copy_report,
            commands::set_update_notice,
            commands::dismiss_question,
            commands::dismiss_found_linked,
            commands::set_version_hidden,
            commands::set_version_removed,
            commands::backups_overview,
            commands::back_up_now,
            commands::set_backup_settings,
            commands::change_backup_folder,
            commands::reveal_backup_folder,
        ])
        .build(tauri::generate_context!());
    match result {
        Ok(app) => app.run(|handle, event| {
            // Quitting the app (Cmd+Q on macOS, or the last window going) while a change
            // runs is held the same way.
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event
                && code.is_none()
                && let Some(core) = handle.try_state::<Arc<AppCore>>()
            {
                match core.close_guard().request_close() {
                    close_guard::Decision::Allow => {}
                    close_guard::Decision::Hold => {
                        api.prevent_exit();
                        let _ = handle.emit(
                            close_guard::CLOSE_HELD_EVENT,
                            close_guard::CloseHeld {
                                closes_when_done: true,
                            },
                        );
                    }
                    close_guard::Decision::StopBackup => {
                        api.prevent_exit();
                        close_after_backup_wait(handle.clone());
                    }
                }
            }
        }),
        Err(e) => log::error!("Linkstone stopped: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_detection() {
        // A backslash separates folders only on Windows; elsewhere such a path is one name.
        #[cfg(windows)]
        {
            assert!(run_from_zip(Path::new(
                r"C:\Users\X\AppData\Local\Temp\Temp1_Linkstone.zip\linkstone.exe"
            )));
            assert!(!run_from_zip(Path::new(
                r"C:\Games\Linkstone\linkstone.exe"
            )));
        }
        assert!(run_from_zip(Path::new("/tmp/Linkstone.ZIP/linkstone")));
        assert!(!run_from_zip(Path::new(
            "/Applications/Linkstone.app/Contents/MacOS/linkstone"
        )));
    }
}
