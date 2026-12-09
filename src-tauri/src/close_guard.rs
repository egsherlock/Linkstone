//! Closing while files are being changed (FAILURE-MODES CR-08, review N3-11).
//!
//! Three states matter:
//! - **Waiting**: a run is waiting for the game to close and no account has started.
//!   Nothing is held: a close request cancels the wait (as `cancel_waiting` does) and the
//!   app closes at once. Nothing has changed, so nothing is lost.
//! - **Running**: from the moment the first account starts until the run ends.
//! - **Recovering**: start-up recovery is putting things back or finishing them.
//!
//! While running or recovering, a close request is held: the window stays, the interface
//! is told (event [`CLOSE_HELD_EVENT`]), and the app closes by itself when the work ends.
//! On Windows a shutdown block reason is registered for exactly that time. The state
//! machine is plain Rust (tested below); the window side is a [`Notify`] callback the app
//! sets once its window exists.
//!
//! A full backup (R6-3) is a run that changes nothing in the game. A close request while
//! one copies sets its cancel flag ([`Decision::StopBackup`]): it stops between files, its
//! ledger and record are written, and then the app closes ([`Signal::CloseNow`]). Nothing
//! is said to the interface (it is not a change, so never the "a change is running"
//! words) and no shutdown reason is registered. The wait is bounded: the window side
//! closes anyway after [`BACKUP_STOP_WAIT`], so a backup can never trap the person.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long a close waits for a running backup to stop and be recorded before the app
/// closes anyway (R6-3).
pub const BACKUP_STOP_WAIT: Duration = Duration::from_secs(4);

/// Emitted to the window when a close request is held. Payload: [`CloseHeld`].
pub const CLOSE_HELD_EVENT: &str = "linkstone://close-held";

/// The payload of [`CLOSE_HELD_EVENT`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloseHeld {
    /// Always true: the app closes by itself when the work is done.
    pub closes_when_done: bool,
}

/// The words shown by Windows while a restart or sign-out waits.
pub const SHUTDOWN_REASON: &str = "Linkstone is finishing a change to your game settings.";

/// What the window side must do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// Files are being changed now: register the shutdown block reason (`true`), or
    /// nothing is being changed any more: remove it (`false`).
    Holding(bool),
    /// A held close can happen now.
    CloseNow,
}

pub type Notify = Box<dyn Fn(Signal) + Send + Sync>;

/// What to do with a close request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    /// Hold it; the app closes when the work ends.
    Hold,
    /// A backup is copying: it has been asked to stop. Hold the close quietly (no event,
    /// no shutdown reason); the app closes when the backup has been recorded, or after
    /// [`BACKUP_STOP_WAIT`] whatever happens.
    StopBackup,
}

#[derive(Default)]
struct State {
    next: u64,
    /// Runs that have begun: their cancel flag, and whether an account has started.
    runs: Vec<(u64, Arc<AtomicBool>, bool)>,
    /// Backups copying now, with their cancel flag (R6-3).
    backups: Vec<(u64, Arc<AtomicBool>)>,
    recovering: u32,
    close_pending: bool,
}

impl State {
    fn holding(&self) -> bool {
        self.recovering > 0 || self.runs.iter().any(|(_, _, started)| *started)
    }
}

#[derive(Default)]
pub struct CloseGuard {
    state: Mutex<State>,
    notify: Mutex<Option<Notify>>,
}

impl std::fmt::Debug for CloseGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CloseGuard")
    }
}

/// A run, from begin to end. Ending it on drop keeps the guard right on every path.
pub struct Run<'a> {
    guard: &'a CloseGuard,
    id: u64,
}

impl Run<'_> {
    /// The first account starts changing: from now on a close is held.
    pub fn started(&self) {
        self.guard.change(|s| {
            if let Some(r) = s.runs.iter_mut().find(|r| r.0 == self.id) {
                r.2 = true;
            }
        });
    }
}

impl Drop for Run<'_> {
    fn drop(&mut self) {
        let id = self.id;
        self.guard.change(|s| s.runs.retain(|r| r.0 != id));
    }
}

/// A full backup, from begin to end (after its record is written). Ending it on drop
/// lets a close that waits for it go ahead.
pub struct BackingUp<'a> {
    guard: &'a CloseGuard,
    id: u64,
}

impl Drop for BackingUp<'_> {
    fn drop(&mut self) {
        let id = self.id;
        self.guard.change(|s| s.backups.retain(|b| b.0 != id));
    }
}

/// Start-up recovery, from begin to end.
pub struct Recovering<'a> {
    guard: &'a CloseGuard,
}

impl Drop for Recovering<'_> {
    fn drop(&mut self) {
        self.guard
            .change(|s| s.recovering = s.recovering.saturating_sub(1));
    }
}

impl CloseGuard {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The window side, set once the window exists.
    pub fn set_notify(&self, notify: Notify) {
        *self.notify.lock().unwrap_or_else(|e| e.into_inner()) = Some(notify);
    }

    fn signal(&self, s: Signal) {
        if let Some(n) = self
            .notify
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            n(s);
        }
    }

    /// Applies a change of state and tells the window side what follows from it.
    fn change(&self, f: impl FnOnce(&mut State)) {
        let (was, now, close) = {
            let mut s = self.lock();
            let was = s.holding();
            f(&mut s);
            let now = s.holding();
            let close = !now && s.backups.is_empty() && s.close_pending;
            if close {
                s.close_pending = false;
            }
            (was, now, close)
        };
        if was != now {
            self.signal(Signal::Holding(now));
        }
        if close {
            self.signal(Signal::CloseNow);
        }
    }

    /// A run begins, waiting for the game first: nothing is held yet. A close in this
    /// state sets `cancel`.
    pub fn run(&self, cancel: Arc<AtomicBool>) -> Run<'_> {
        let mut s = self.lock();
        s.next += 1;
        let id = s.next;
        s.runs.push((id, cancel, false));
        Run { guard: self, id }
    }

    /// Start-up recovery begins: held until it ends.
    pub fn recovering(&self) -> Recovering<'_> {
        self.change(|s| s.recovering += 1);
        Recovering { guard: self }
    }

    /// A full backup begins (R6-3): a close sets `cancel` and waits, bounded, for it to
    /// stop and be recorded. Never held the way a change is.
    pub fn backing_up(&self, cancel: Arc<AtomicBool>) -> BackingUp<'_> {
        let mut s = self.lock();
        s.next += 1;
        let id = s.next;
        s.backups.push((id, cancel));
        BackingUp { guard: self, id }
    }

    /// The window or the app was asked to close.
    pub fn request_close(&self) -> Decision {
        let mut s = self.lock();
        if s.holding() {
            s.close_pending = true;
            return Decision::Hold;
        }
        // Only waiting: cancel the wait; nothing has changed.
        for (_, cancel, _) in &s.runs {
            cancel.store(true, Ordering::SeqCst);
        }
        // A backup copying: ask it to stop, and close once it is recorded.
        if !s.backups.is_empty() {
            for (_, cancel) in &s.backups {
                cancel.store(true, Ordering::SeqCst);
            }
            s.close_pending = true;
            return Decision::StopBackup;
        }
        Decision::Allow
    }

    /// Files are being changed now.
    pub fn is_holding(&self) -> bool {
        self.lock().holding()
    }
}

/// Windows: `ShutdownBlockReasonCreate` / `Destroy` on the main window. macOS: nothing;
/// holding the window close and the app's quit request is the nearest the framework
/// allows, and logging out still asks the app to quit.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn shutdown_block(app: &tauri::AppHandle, on: bool) {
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
pub fn shutdown_block(_app: &tauri::AppHandle, _on: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn watched() -> (CloseGuard, Arc<Mutex<Vec<Signal>>>) {
        let g = CloseGuard::default();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        g.set_notify(Box::new(move |x| s.lock().unwrap().push(x)));
        (g, seen)
    }

    #[test]
    fn nothing_is_held_without_work() {
        let (g, seen) = watched();
        assert_eq!(g.request_close(), Decision::Allow);
        assert!(seen.lock().unwrap().is_empty());
    }

    #[test]
    fn waiting_for_the_game_is_not_held_and_a_close_cancels_the_wait() {
        let (g, seen) = watched();
        let cancel = Arc::new(AtomicBool::new(false));
        let run = g.run(cancel.clone());
        assert!(!g.is_holding());
        assert_eq!(g.request_close(), Decision::Allow);
        assert!(cancel.load(Ordering::SeqCst), "the wait is cancelled");
        drop(run);
        // No shutdown reason was ever registered, and no held close fires later.
        assert!(
            seen.lock().unwrap().is_empty(),
            "{:?}",
            seen.lock().unwrap()
        );
    }

    #[test]
    fn running_is_held_from_the_first_account_and_closes_after() {
        let (g, seen) = watched();
        let cancel = Arc::new(AtomicBool::new(false));
        let run = g.run(cancel.clone());
        run.started();
        assert!(g.is_holding());
        assert_eq!(g.request_close(), Decision::Hold);
        assert!(
            !cancel.load(Ordering::SeqCst),
            "a started run is never cancelled"
        );
        drop(run);
        assert_eq!(
            *seen.lock().unwrap(),
            [
                Signal::Holding(true),
                Signal::Holding(false),
                Signal::CloseNow
            ]
        );
        // Nothing lingers into the next run.
        let again = g.run(Arc::new(AtomicBool::new(false)));
        again.started();
        drop(again);
        assert_eq!(seen.lock().unwrap().len(), 5);
    }

    /// R6-3: a close while a backup copies asks it to stop, holds quietly (no shutdown
    /// reason), and closes once the backup has ended.
    #[test]
    fn a_backup_is_stopped_by_a_close_and_the_app_closes_when_it_ends() {
        let (g, seen) = watched();
        let cancel = Arc::new(AtomicBool::new(false));
        let b = g.backing_up(cancel.clone());
        assert!(!g.is_holding(), "a backup is not a change");
        assert_eq!(g.request_close(), Decision::StopBackup);
        assert!(cancel.load(Ordering::SeqCst), "the backup is asked to stop");
        assert!(seen.lock().unwrap().is_empty(), "no shutdown reason");
        drop(b);
        assert_eq!(*seen.lock().unwrap(), [Signal::CloseNow]);
        // Without a close request, a backup ending signals nothing.
        let b = g.backing_up(Arc::new(AtomicBool::new(false)));
        drop(b);
        assert_eq!(seen.lock().unwrap().len(), 1);
        assert_eq!(g.request_close(), Decision::Allow);
    }

    #[test]
    fn recovering_is_held() {
        let (g, seen) = watched();
        let r = g.recovering();
        assert!(g.is_holding());
        assert_eq!(g.request_close(), Decision::Hold);
        drop(r);
        assert!(!g.is_holding());
        assert_eq!(
            *seen.lock().unwrap(),
            [
                Signal::Holding(true),
                Signal::Holding(false),
                Signal::CloseNow
            ]
        );
    }
}
