//! The app's system-specific answers, checked on every system: which system it reports,
//! which settings page each system may open, the "run from a zip" check, the user folder
//! and the default backup folder, and the masking of Linux-shaped paths (a Wine prefix
//! under `/home/<user>` or `~/.var/app/...`) in error details. The pure parts take the
//! system as an argument, so a Windows build checks the macOS and Linux answers too.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use linkstone_app::wire::{
    ErrorCode, FILES_AND_FOLDERS_URL, PlatformName, RANSOMWARE_PROTECTION_URL, SystemPage,
};
use linkstone_app::{run_from_zip, runs_from_temporary_copy, user_profile_from};
use serde_json::json;

const ALL: [PlatformName; 3] = [
    PlatformName::Windows,
    PlatformName::Macos,
    PlatformName::Linux,
];

#[test]
fn the_platform_is_the_one_built_for() {
    let expected = if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "windows"
    };
    assert_eq!(
        serde_json::to_value(PlatformName::current()).unwrap(),
        json!(expected)
    );
    // The contract's three names.
    assert_eq!(
        ALL.map(|p| serde_json::to_value(p).unwrap()),
        [json!("windows"), json!("macos"), json!("linux")]
    );
}

#[test]
fn each_settings_page_opens_on_its_own_system_only() {
    assert_eq!(
        SystemPage::RansomwareProtection.url_on(PlatformName::Windows),
        Ok(RANSOMWARE_PROTECTION_URL)
    );
    assert_eq!(
        SystemPage::FilesAndFolders.url_on(PlatformName::Macos),
        Ok(FILES_AND_FOLDERS_URL)
    );
    for p in [PlatformName::Macos, PlatformName::Linux] {
        assert!(SystemPage::RansomwareProtection.url_on(p).is_err(), "{p:?}");
    }
    for p in [PlatformName::Windows, PlatformName::Linux] {
        assert!(SystemPage::FilesAndFolders.url_on(p).is_err(), "{p:?}");
    }
    // Fixed addresses with nothing a shell could read as a second argument.
    assert_eq!(
        RANSOMWARE_PROTECTION_URL,
        "windowsdefender://ransomwareprotection"
    );
    assert!(FILES_AND_FOLDERS_URL.starts_with("x-apple.systempreferences:"));
    for url in [RANSOMWARE_PROTECTION_URL, FILES_AND_FOLDERS_URL] {
        assert!(!url.contains([' ', '"', '\'', '&', ';', '|']), "{url}");
    }
}

#[test]
fn the_pages_arrive_by_their_contract_names() {
    let page = |s: &str| serde_json::from_value::<SystemPage>(json!(s));
    assert_eq!(
        page("ransomwareProtection").unwrap(),
        SystemPage::RansomwareProtection
    );
    assert_eq!(
        page("filesAndFolders").unwrap(),
        SystemPage::FilesAndFolders
    );
    assert!(page("privacy").is_err());
}

/// On this system: the page of another system is refused with `unknown`, before the
/// opener is reached (the refusal is the same error the command returns).
#[test]
fn a_page_of_another_system_is_refused_here() {
    let here = PlatformName::current();
    for page in [
        SystemPage::RansomwareProtection,
        SystemPage::FilesAndFolders,
    ] {
        let ok = matches!(
            (page, here),
            (SystemPage::RansomwareProtection, PlatformName::Windows)
                | (SystemPage::FilesAndFolders, PlatformName::Macos)
        );
        let got = page
            .url_on(here)
            .map_err(linkstone_app::wire::UiError::unknown);
        assert_eq!(got.is_ok(), ok, "{page:?} on {here:?}");
        if let Err(e) = got {
            assert_eq!(e.code, ErrorCode::Unknown);
        }
    }
}

#[test]
fn an_appimage_is_never_called_a_zip() {
    let appimage = [
        "/tmp/.mount_LinkstAbC123/usr/bin/linkstone",
        "/tmp/.mount_Linkstone-0.1.0-linux.AppImage/usr/bin/linkstone",
        "/home/sam/Applications/Linkstone-0.1.0-linux.AppImage",
        "/usr/bin/linkstone",
        // Even a folder whose name ends in `.zip`: Linux has no "run inside a zip".
        "/home/sam/Downloads/Linkstone.zip/linkstone",
    ];
    for p in appimage {
        assert!(
            !runs_from_temporary_copy(Path::new(p), PlatformName::Linux),
            "{p}"
        );
    }
    // The ordinary Linux places are not zips on any reading either.
    for p in &appimage[..4] {
        assert!(!run_from_zip(Path::new(p)), "{p}");
    }
}

#[test]
fn windows_and_macos_keep_their_checks() {
    let zip = Path::new("/tmp/Temp1_Linkstone.zip/linkstone");
    assert!(runs_from_temporary_copy(zip, PlatformName::Windows));
    assert!(runs_from_temporary_copy(zip, PlatformName::Macos));
    let translocated = Path::new(
        "/private/var/folders/xy/abc/T/AppTranslocation/1234-ABCD/d/Linkstone.app/Contents/MacOS/Linkstone",
    );
    assert!(runs_from_temporary_copy(translocated, PlatformName::Macos));
    assert!(!runs_from_temporary_copy(translocated, PlatformName::Linux));
    let installed = Path::new("/Applications/Linkstone.app/Contents/MacOS/linkstone");
    for p in ALL {
        assert!(!runs_from_temporary_copy(installed, p), "{p:?}");
    }
}

#[test]
fn the_user_folder_is_read_from_the_systems_variable() {
    let (wanted, other) = if cfg!(windows) {
        ("USERPROFILE", "HOME")
    } else {
        ("HOME", "USERPROFILE")
    };
    let env = |set: &'static str, value: &'static str| {
        move |k: &str| (k == set).then(|| OsString::from(value))
    };
    assert_eq!(
        user_profile_from(env(wanted, "/home/sam")),
        Some(PathBuf::from("/home/sam"))
    );
    // The other system's variable is not read.
    assert_eq!(user_profile_from(env(other, "/home/sam")), None);
    // Set but empty: no user folder (never a relative "Linkstone backups").
    assert_eq!(user_profile_from(env(wanted, "")), None);
}

/// Linux-shaped paths in an error detail: the name after `home` and the account folder
/// are hidden, and only the last two names are shown, whatever the prefix around them.
#[test]
fn linux_paths_in_error_details_are_masked() {
    let wine = [
        "/home/sam/.wine/drive_c/Program Files (x86)/World of Warcraft/_retail_/WTF/Account/123456789#1",
        "/home/sam/.var/app/com.usebottles.bottles/data/bottles/bottles/Sam's WoW/drive_c/Program Files (x86)/World of Warcraft/_retail_/WTF/Account/123456789#1",
        "/home/sam/Games/battlenet/drive_c/Program Files (x86)/World of Warcraft/_retail_/WTF/Account/123456789#1/SavedVariables",
        "/home/sam",
        "/home/sam/Linkstone backups",
    ];
    for p in wine {
        let e = linkstone_app::engine_map::engine_error(&linkstone_engine::EngineError::InUse {
            cause: linkstone_engine::InUseCause::ItemHeld,
            path: PathBuf::from(p),
        });
        let d = e.detail.clone().unwrap_or_default();
        for personal in ["sam", "Sam", "123456789", "bottles", "drive_c"] {
            assert!(!d.contains(personal), "{personal} in {d:?} (from {p})");
        }
        assert_eq!(e.code, ErrorCode::FileInUse, "{e:?}");
    }
    let short = |p: &str| linkstone_core::model::short_path(Path::new(p));
    let sep = std::path::MAIN_SEPARATOR_STR;
    assert_eq!(short("/home/sam"), ["home", "*"].join(sep));
    assert_eq!(
        short("/home/sam/Linkstone backups"),
        ["*", "Linkstone backups"].join(sep)
    );
}

/// The default backup folder with Linux-shaped places: a Documents folder that is not
/// there (XDG has none, or it was removed) falls back to the user folder, and the result
/// shows masked in a detail.
#[test]
fn the_default_backup_folder_falls_back_to_home() {
    let links = linkstone_core::platform::Native::default();
    let home = Path::new("/home/linkstone-test-nobody");
    let documents = home.join("Documents");
    let got = linkstone_app::core::default_backup_folder_in(&links, Some(&documents), Some(home));
    assert_eq!(got, Some(home.join("Linkstone backups")));
    assert_eq!(
        linkstone_app::core::default_backup_folder_in(&links, None, Some(home)),
        Some(home.join("Linkstone backups"))
    );
    assert_eq!(
        linkstone_app::core::default_backup_folder_in(&links, Some(&documents), None),
        None
    );
    let shown = linkstone_core::model::short_path(&home.join("Linkstone backups"));
    assert!(!shown.contains("nobody"), "{shown}");
}
