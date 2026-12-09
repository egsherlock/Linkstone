//! Closing while a change runs (FAILURE-MODES CR-08). While `apply_plan` or `undo` runs,
//! a close request is held: the window stays, the interface is told (event
//! [`CLOSE_HELD_EVENT`]) so it can say "Linkstone is finishing a change. It will close
//! when it is done.", and the app closes by itself when the change ends. On Windows a
//! shutdown block reason is registered for exactly that time, so a restart or sign-out
//! says why it waits. Nothing is ever held when no change runs.
//!
//! The state machine is plain Rust (tested below); the window side is in [`Scope`].

use std::sync::Mutex;

/// Emitted to the window when a close request is held. Payload: [`CloseHeld`].
pub const CLOSE_HELD_EVENT: &str = "linkstone://close-held";

/// The payload of [`CLOSE_HELD_EVENT`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloseHeld {
    /// Always true: the app closes by itself when the change is done.
    pub closes_when_done: bool,
}

/// The words shown by Windows while a restart or sign-out waits.
pub const SHUTDOWN_REASON: &str = "Linkstone is finishing a change to your game settings.";

#[derive(Debug, Default)]
struct State {
    /// Changes running now (one in practice; counted so overlapping calls stay correct).
    active: u32,
    /// A close was asked for while a change ran.
    close_pending: bool,
}

#[derive(Debug, Default)]
pub struct CloseGuard {
    state: Mutex<State>,
}

/// What to do with a close request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    /// Hold it; the app closes when the change ends.
    Hold,
}

/// What ending a change means for the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ended {
    /// No change runs any more: the shutdown block reason goes.
    pub last: bool,
    /// A close was held: close now.
    pub close_now: bool,
}

impl CloseGuard {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A change starts. True when it is the first one running (register the block).
    pub fn begin(&self) -> bool {
        let mut s = self.lock();
        s.active += 1;
        s.active == 1
    }

    /// A change ended.
    pub fn end(&self) -> Ended {
        let mut s = self.lock();
        s.active = s.active.saturating_sub(1);
        let last = s.active == 0;
        let close_now = last && s.close_pending;
        if close_now {
            s.close_pending = false;
        }
        Ended { last, close_now }
    }

    /// The window or the app was asked to close.
    pub fn request_close(&self) -> Decision {
        let mut s = self.lock();
        if s.active > 0 {
            s.close_pending = true;
            Decision::Hold
        } else {
            Decision::Allow
        }
    }

    pub fn is_active(&self) -> bool {
        self.lock().active > 0
    }
}

/// One change, from start to end: registers and removes the block reason and closes the
/// app afterwards when a close was held.
pub struct Scope<'a> {
    guard: &'a CloseGuard,
    app: tauri::AppHandle,
}

impl<'a> Scope<'a> {
    pub fn begin(guard: &'a CloseGuard, app: &tauri::AppHandle) -> Self {
        if guard.begin() {
            shutdown_block(app, true);
        }
        Scope {
            guard,
            app: app.clone(),
        }
    }
}

impl Drop for Scope<'_> {
    fn drop(&mut self) {
        let ended = self.guard.end();
        if ended.last {
            shutdown_block(&self.app, false);
        }
        if ended.close_now {
            log::info!("the change is done; closing as asked");
            self.app.exit(0);
        }
    }
}

/// Windows: `ShutdownBlockReasonCreate` / `Destroy` on the main window. macOS: nothing;
/// a held close (the window's close button, Cmd+Q through the app's exit request) is the
/// nearest the framework allows, and logging out still asks the app to quit.
#[cfg(windows)]
#[allow(unsafe_code)]
fn shutdown_block(app: &tauri::AppHandle, on: bool) {
    use tauri::Manager;
    use windows_sys::Win32::System::Shutdown::{
        ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy,
    };
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = hwnd.0 as windows_sys::Win32::Foundation::HWND;
    let ok = if on {
        let text: Vec<u16> = SHUTDOWN_REASON
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: a live window handle of this process and a NUL-terminated UTF-16
        // buffer that outlives the call.
        unsafe { ShutdownBlockReasonCreate(hwnd, text.as_ptr()) }
    } else {
        // SAFETY: a live window handle of this process.
        unsafe { ShutdownBlockReasonDestroy(hwnd) }
    };
    if ok == 0 {
        log::warn!(
            "shutdown block reason could not be {}",
            if on { "set" } else { "removed" }
        );
    }
}

#[cfg(not(windows))]
fn shutdown_block(_app: &tauri::AppHandle, _on: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_held_without_a_change() {
        let g = CloseGuard::default();
        assert!(!g.is_active());
        assert_eq!(g.request_close(), Decision::Allow);
        // A close allowed earlier does not linger into the next change.
        assert!(g.begin());
        assert_eq!(
            g.end(),
            Ended {
                last: true,
                close_now: false
            }
        );
    }

    #[test]
    fn a_close_during_a_change_waits_then_happens() {
        let g = CloseGuard::default();
        assert!(g.begin());
        assert!(g.is_active());
        assert_eq!(g.request_close(), Decision::Hold);
        assert_eq!(g.request_close(), Decision::Hold);
        assert_eq!(
            g.end(),
            Ended {
                last: true,
                close_now: true
            }
        );
        assert!(!g.is_active());
        // Once closed through, nothing is pending.
        assert!(g.begin());
        assert_eq!(
            g.end(),
            Ended {
                last: true,
                close_now: false
            }
        );
    }

    #[test]
    fn overlapping_changes_close_after_the_last() {
        let g = CloseGuard::default();
        assert!(g.begin());
        assert!(!g.begin());
        assert_eq!(g.request_close(), Decision::Hold);
        assert_eq!(
            g.end(),
            Ended {
                last: false,
                close_now: false
            }
        );
        assert_eq!(
            g.end(),
            Ended {
                last: true,
                close_now: true
            }
        );
        // An extra end never underflows.
        assert_eq!(
            g.end(),
            Ended {
                last: true,
                close_now: false
            }
        );
    }
}
