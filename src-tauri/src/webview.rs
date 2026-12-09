//! The WebView2 check (ARCHITECTURE 3.2): without the runtime there is no window to show
//! a message in, so the explanation is a native Windows message box.

/// "Windows 10 Pro 22H2 (19045)" or similar, for the log.
pub fn os_description() -> String {
    sysinfo::System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.to_string())
}

/// Microsoft's WebView2 download page (a fixed address).
#[cfg(windows)]
const WEBVIEW2_URL: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// Logs why the window cannot open and explains it to the user. On Windows: a message
/// box offering Microsoft's download page, opened in the user's browser.
pub fn explain_missing(error: &str) {
    log::error!(
        "WebView2 is missing or broken ({error}) on {}",
        os_description()
    );
    #[cfg(windows)]
    if message_box_yes()
        && let Err(e) = tauri_plugin_opener::open_url(WEBVIEW2_URL, None::<&str>)
    {
        log::error!("could not open the WebView2 page: {e}");
    }
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Shows the message; true when the user chose to open the download page.
#[cfg(windows)]
#[allow(unsafe_code)]
fn message_box_yes() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_ICONINFORMATION, MB_SETFOREGROUND, MB_YESNO, MessageBoxW,
    };
    let text = wide(
        "Linkstone needs a free Microsoft component called WebView2 to show its window. \
         Most PCs already have it. Get it from Microsoft, then open Linkstone again.\n\n\
         Open Microsoft's download page now?",
    );
    let title = wide("Linkstone");
    // SAFETY: both strings are NUL-terminated UTF-16 buffers that outlive the call; a null
    // owner window is allowed.
    let answer = unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_ICONINFORMATION | MB_SETFOREGROUND,
        )
    };
    answer == IDYES
}
