//! Where the app itself is running from (AP-03, MAC.md 5).

use std::path::{Component, Path};

/// macOS App Translocation: an app opened straight from a quarantined download runs from
/// a randomised read-only mount under `/private/var/folders/.../AppTranslocation/...`
/// (Apple, "Gatekeeper path randomization"). It works, but updates and its own files
/// behave oddly; the app should say "Move Linkstone to your Applications folder, then
/// open it from there". Judged from the executable's path (pass
/// `std::env::current_exe()`); no system call, so it answers the same on every
/// platform.
pub fn is_app_translocated(exe: &Path) -> bool {
    exe.components()
        .any(|c| matches!(c, Component::Normal(n) if n == "AppTranslocation"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translocated_paths_are_recognised() {
        assert!(is_app_translocated(Path::new(
            "/private/var/folders/xy/abc/T/AppTranslocation/1234-ABCD/d/Linkstone.app/Contents/MacOS/Linkstone"
        )));
        assert!(!is_app_translocated(Path::new(
            "/Applications/Linkstone.app/Contents/MacOS/Linkstone"
        )));
        assert!(!is_app_translocated(Path::new(
            "/Users/me/Downloads/NotAppTranslocation/Linkstone"
        )));
    }
}
