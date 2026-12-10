//! Names that differ only in letter case (DECISIONS 2026-12-10 night 6; EX-25 as it
//! applies on Linux).
//!
//! On Linux the game runs through Wine, which looks names up without regard to case, while
//! the file system keeps `SavedVariables` and `savedvariables` apart. Two such names would
//! be one to the game, and a name Linkstone writes in its usual spelling (`WTF`, `Account`,
//! `SavedVariables`, `bindings-cache.wtf`...) beside the same name spelled otherwise would
//! make a second. So where [`CASE_BLIND_GAME`] holds:
//!
//! - a version whose `WTF` or `WTF/Account` is spelled otherwise, or has a twin that
//!   differs only in case, is refused as a whole ([`settings_tree_clash`]); so is one whose
//!   own folder, install folder or a folder between them and the prefix's `drive_c` has
//!   such a twin ([`twin_on_path`], L5-4: never guess which one Wine uses);
//! - an account is left alone ([`account_clash`]) when its folder name has such a twin
//!   among the account folders, when two names in its folder or in its real
//!   `SavedVariables` folder differ only in case, or when a name Linkstone uses there is
//!   spelled otherwise.
//!
//! Linkstone therefore only ever works with the usual spellings. These checks run when a
//! plan is made and when it is rebuilt at the start of a run; the engine checks them again
//! right before it changes each account (`exec`, L5-6), so a twin made by another tool
//! during a run is caught too. Elsewhere (Windows, macOS) the per-folder or per-volume
//! case setting decides instead (EX-25, review L-5).
//!
//! Everything here only lists folders, never follows a link, and answers "clash" when a
//! folder it needs cannot be listed (fail safe).

use std::ffi::OsStr;
use std::path::Path;

use linkstone_core::platform::{EntryKind, Fs};

use crate::input::{CopyFile, SETTINGS};

/// The game reads names without regard to case on a file system that keeps them apart:
/// Linux, where the game runs through Wine.
pub const CASE_BLIND_GAME: bool = cfg!(target_os = "linux");

/// `WTF` in the version folder.
pub const SETTINGS_ROOT: &str = "WTF";
/// `Account` in `WTF`.
pub const ACCOUNTS: &str = "Account";

/// Whether the game, reading names without case, takes `a` and `b` for one name. UTF-8
/// names are compared lower-cased (Unicode); others byte by byte, ASCII letters without
/// case. Leans to "the same" (refusing more), never the other way for ASCII.
pub fn same_without_case(a: &OsStr, b: &OsStr) -> bool {
    match (a.to_str(), b.to_str()) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase(),
        _ => a
            .as_encoded_bytes()
            .eq_ignore_ascii_case(b.as_encoded_bytes()),
    }
}

/// Whether, among `names` (one folder's entries), two differ only in case, or one of the
/// `usual` names appears spelled otherwise.
pub fn names_clash(names: &[&OsStr], usual: &[&str]) -> bool {
    for (i, a) in names.iter().enumerate() {
        if names[i + 1..].iter().any(|b| same_without_case(a, b)) {
            return true;
        }
        if usual
            .iter()
            .any(|u| *a != OsStr::new(u) && same_without_case(a, OsStr::new(u)))
        {
            return true;
        }
    }
    false
}

/// The names Linkstone reads or writes in an account folder in their usual spelling: the
/// addon settings folder and every copied account file.
pub fn account_names() -> Vec<&'static str> {
    let mut out = vec![SETTINGS];
    out.extend(CopyFile::ALL.iter().map(|f| f.file_name()));
    out
}

/// The version's `WTF` or `WTF/Account` is spelled otherwise or has a twin that differs
/// only in case. A folder that is not there is no clash (the callers' own checks say
/// "never launched" or "no accounts"); one that cannot be listed is.
/// `WTF` is listed only when it is a real folder (a link is never followed; the callers
/// refuse it on their own, EX-10).
///
/// Also a clash: the version folder, or a folder above it that Wine looks up by name, has
/// a twin ([`twin_on_path`], L5-4), so Linkstone never works on the one Wine does not use.
pub fn settings_tree_clash(fs: &dyn Fs, version_dir: &Path) -> bool {
    if twin_on_path(fs, version_dir) {
        return true;
    }
    let Some(wtf_is_dir) = one_name_clash(fs, version_dir, SETTINGS_ROOT) else {
        return true;
    };
    wtf_is_dir && one_name_clash(fs, &version_dir.join(SETTINGS_ROOT), ACCOUNTS).is_none()
}

/// `drive_c`, as Wine names a prefix's C: drive.
const DRIVE_C: &str = "drive_c";

/// Whether a folder on the way to `version_dir` that Wine looks up by name has a twin
/// that differs only in case in its own parent (L5-4): `_retail_` beside `_Retail_`, two
/// spellings of `World of Warcraft` or of `Program Files (x86)`. Looked at: every folder
/// below a `drive_c` above the version folder (inside a prefix, Wine finds each of those
/// by name); with no `drive_c` above (an install reached through another drive letter),
/// the version folder and the install folder only. Folders above `drive_c` are reached
/// through the prefix's drive link by the system itself, which keeps case, so a twin
/// there does not matter. A parent that cannot be listed hides no twin: Wine could not
/// list it either and would only find the exact name.
pub fn twin_on_path(fs: &dyn Fs, version_dir: &Path) -> bool {
    let chain: Vec<&Path> = version_dir.ancestors().collect();
    let looked_at = chain
        .iter()
        .position(|p| {
            p.file_name()
                .is_some_and(|n| same_without_case(n, OsStr::new(DRIVE_C)))
        })
        .unwrap_or(2);
    chain.iter().take(looked_at).any(|p| {
        let (Some(parent), Some(name)) = (p.parent(), p.file_name()) else {
            return false;
        };
        let Ok(entries) = fs.read_dir(parent) else {
            return false;
        };
        entries
            .iter()
            .any(|e| e.name != name && same_without_case(&e.name, name))
    })
}

/// In `dir`, the name `usual` spelled otherwise, or two entries that are that name in
/// different cases: `None`. Otherwise whether `usual` is there as a real folder. A `dir`
/// that is not there is no clash; one that cannot be listed is.
fn one_name_clash(fs: &dyn Fs, dir: &Path, usual: &str) -> Option<bool> {
    let entries = match fs.read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.is_not_found() => return Some(false),
        Err(_) => return None,
    };
    let u = OsStr::new(usual);
    let alike: Vec<_> = entries
        .iter()
        .filter(|e| same_without_case(&e.name, u))
        .collect();
    if alike.len() > 1 || alike.iter().any(|e| e.name != u) {
        return None;
    }
    Some(alike.iter().any(|e| e.kind == EntryKind::Directory))
}

/// Whether the account `folder` in `accounts_dir` (`<version>/WTF/Account`) must be left
/// alone because of names that differ only in case (see the module notes). Any folder that
/// cannot be listed answers `true`.
pub fn account_clash(fs: &dyn Fs, accounts_dir: &Path, folder: &OsStr) -> bool {
    let Ok(accounts) = fs.read_dir(accounts_dir) else {
        return true;
    };
    if accounts
        .iter()
        .any(|e| e.name != folder && same_without_case(&e.name, folder))
    {
        return true;
    }
    let dir = accounts_dir.join(folder);
    let Ok(entries) = fs.read_dir(&dir) else {
        return true;
    };
    let names: Vec<&OsStr> = entries.iter().map(|e| e.name.as_os_str()).collect();
    if names_clash(&names, &account_names()) {
        return true;
    }
    // Inside the account's own addon settings folder, when it is a real folder (a link is
    // never followed: the folder it leads to is judged as that account's own).
    if entries
        .iter()
        .any(|e| e.name == OsStr::new(SETTINGS) && e.kind == EntryKind::Directory)
    {
        let Ok(inside) = fs.read_dir(&dir.join(SETTINGS)) else {
            return true;
        };
        let names: Vec<&OsStr> = inside.iter().map(|e| e.name.as_os_str()).collect();
        if names_clash(&names, &[]) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(names: &[&'static str]) -> Vec<&'static OsStr> {
        names.iter().map(|n| OsStr::new(*n)).collect()
    }

    #[test]
    fn twins_and_odd_spellings() {
        assert!(same_without_case(
            OsStr::new("SavedVariables"),
            OsStr::new("savedvariables")
        ));
        assert!(same_without_case(OsStr::new("ÄDDON"), OsStr::new("äddon")));
        assert!(!same_without_case(OsStr::new("WoW1"), OsStr::new("WoW2")));

        let usual = account_names();
        assert!(!names_clash(
            &os(&["SavedVariables", "bindings-cache.wtf", "Realm", "cache.md5"]),
            &usual
        ));
        // A twin.
        assert!(names_clash(
            &os(&["SavedVariables", "savedvariables"]),
            &usual
        ));
        assert!(names_clash(&os(&["a.lua", "A.lua"]), &[]));
        // A name Linkstone uses, spelled otherwise.
        assert!(names_clash(&os(&["savedVariables"]), &usual));
        assert!(names_clash(&os(&["Bindings-Cache.wtf"]), &usual));
        // Other names are free to have any case.
        assert!(!names_clash(&os(&["Details.lua", "WeakAuras.lua"]), &[]));
        assert!(!names_clash(&os(&[]), &usual));
    }
}
