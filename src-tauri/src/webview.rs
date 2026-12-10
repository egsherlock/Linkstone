//! The WebView2 check (ARCHITECTURE 3.2): without the runtime there is no window to show
//! a message in, so the explanation is a native Windows message box. Only Windows has a
//! web view that may be missing: macOS's is part of the system, and on Linux WebKitGTK is
//! a library the app is linked against (bundled in the AppImage, a dependency of the
//! package), so without it the app does not start at all. If the check fails there anyway,
//! the reason goes to the log only: no Windows wording is ever shown.

/// "Windows 10 Pro 22H2 (19045)" or similar, for the log.
pub fn os_description() -> String {
    sysinfo::System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.to_string())
}

/// The system's web view, by name, for the log.
pub fn web_view_name(platform: crate::wire::PlatformName) -> &'static str {
    match platform {
        crate::wire::PlatformName::Windows => "WebView2",
        crate::wire::PlatformName::Macos => "WKWebView",
        crate::wire::PlatformName::Linux => "WebKitGTK",
    }
}

/// Microsoft's WebView2 download page (a fixed address).
#[cfg(windows)]
const WEBVIEW2_URL: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// Logs why the window cannot open and explains it to the user. On Windows: a message
/// box offering Microsoft's download page, opened in the user's browser.
pub fn explain_missing(error: &str) {
    log::error!(
        "{} is missing or broken ({error}) on {}",
        web_view_name(crate::wire::PlatformName::current()),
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

#[cfg(test)]
mod tests {
    use super::web_view_name;
    use crate::wire::PlatformName as P;

    /// Only Windows' web view is called WebView2, even in the log.
    #[test]
    fn each_system_names_its_own_web_view() {
        assert_eq!(web_view_name(P::Windows), "WebView2");
        for p in [P::Macos, P::Linux] {
            assert!(!web_view_name(p).contains("WebView2"), "{p:?}");
        }
    }
}
