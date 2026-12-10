//! The plain-text "Copy report". No personal data (FAILURE-MODES AP-06): the user-profile
//! part of every path is replaced, Battle.net numbers and old login names become numbered
//! labels, and no realm, character or account folder name appears.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use jiff::Timestamp;

use crate::detect::{
    LinkedPart, LoginKey, PlayTime, Scan, ScanProblem, SettingsFolder, SettingsTree, Version,
};

pub struct ReportContext {
    pub now: Timestamp,
    pub app_version: String,
    /// The user's home folder, replaced by `%USERPROFILE%` (Windows) or `~` (macOS).
    pub user_profile: Option<PathBuf>,
}

/// Replaces personal parts of paths and folder names.
pub struct Scrubber {
    /// Longest first, so one number never matches inside another.
    numbers: Vec<(String, String)>,
    legacy: Vec<(String, String)>,
    user_profile: Option<PathBuf>,
}

impl Scrubber {
    pub fn new(scan: &Scan, user_profile: Option<PathBuf>) -> Scrubber {
        let mut numbers = BTreeSet::new();
        let mut legacy = BTreeSet::new();
        for v in scan.versions() {
            for a in &v.accounts {
                match &a.login {
                    LoginKey::Number(n) => {
                        numbers.insert(n.clone());
                    }
                    LoginKey::Legacy(n) => {
                        legacy.insert(n.clone());
                    }
                }
                if let Some(n) = &a.legacy_name {
                    legacy.insert(n.clone());
                }
            }
        }
        let label = |prefix: &str, set: BTreeSet<String>| {
            let mut v: Vec<(String, String)> = set
                .into_iter()
                .enumerate()
                .map(|(i, n)| (n, format!("<{prefix} {}>", i + 1)))
                .collect();
            v.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
            v
        };
        Scrubber {
            numbers: label("Battle.net login", numbers),
            legacy: label("older login", legacy),
            user_profile,
        }
    }

    pub fn login_label(&self, key: &LoginKey) -> String {
        let (list, n) = match key {
            LoginKey::Number(n) => (&self.numbers, n),
            LoginKey::Legacy(n) => (&self.legacy, n),
        };
        list.iter()
            .find(|(k, _)| k == n)
            .map(|(_, l)| l.trim_matches(['<', '>']).to_string())
            .unwrap_or_else(|| "unknown login".into())
    }

    /// Scrubs free text (folder names): known numbers and login names, and any other run
    /// of six or more digits.
    pub fn text(&self, s: &str) -> String {
        let mut out = s.to_string();
        for (k, l) in self.numbers.iter().chain(self.legacy.iter()) {
            out = out.replace(k.as_str(), l);
        }
        let mut result = String::new();
        let mut digits = String::new();
        for ch in out.chars().chain(std::iter::once('\0')) {
            if ch.is_ascii_digit() {
                digits.push(ch);
                continue;
            }
            if digits.len() >= 6 {
                result.push_str("<number>");
            } else {
                result.push_str(&digits);
            }
            digits.clear();
            if ch != '\0' {
                result.push(ch);
            }
        }
        result
    }

    /// A path for the report: the profile prefix replaced, the folder after any `Users`
    /// or `home` part replaced, the user and disk after a top-level `media`, `run/media`
    /// or `mnt` replaced ([`personal_parts_after`], L5-2), then [`Scrubber::text`].
    ///
    /// The path is cut at both kinds of slash on every system. On Linux a path Battle.net
    /// wrote inside a Wine prefix is a Windows one (drive `Z:`, then `home`, then the
    /// person's name), which the system's own path rules see as one long name; cutting it
    /// as text is what keeps the name after `home` out of the report. A game folder that
    /// happens to sit below a folder called `home` loses one more name than it needs to,
    /// which is harmless.
    pub fn path(&self, path: &Path) -> String {
        let (prefix, rest): (Option<&str>, &Path) = match &self.user_profile {
            Some(home) => match strip_prefix_ci(path, home) {
                Some(rest) => (
                    Some(if cfg!(windows) { "%USERPROFILE%" } else { "~" }),
                    rest,
                ),
                None => (None, path),
            },
            None => (None, path),
        };
        let sep = if cfg!(windows) { '\\' } else { '/' };
        let is_slash = |ch: char| ch == '\\' || ch == '/';
        let text = rest.to_string_lossy();
        let mut out = String::new();
        if let Some(p) = prefix {
            out.push_str(p);
            if !text.is_empty() && !text.starts_with(is_slash) {
                out.push(sep);
            }
        }
        // Placeholders for the parts still to hide, in order.
        let mut hide: std::collections::VecDeque<&'static str> = Default::default();
        let mut parts: Vec<String> = Vec::new();
        let mut part = String::new();
        for ch in text.chars().chain(std::iter::once('\0')) {
            if ch != '\0' && !is_slash(ch) {
                part.push(ch);
                continue;
            }
            if !part.is_empty() {
                if let Some(placeholder) = hide.pop_front() {
                    out.push_str(placeholder);
                } else {
                    hide.extend(personal_parts_after(prefix.is_none(), &parts, &part));
                    out.push_str(&self.text(&part));
                }
                parts.push(std::mem::take(&mut part));
            }
            if ch != '\0' {
                out.push(ch);
            }
        }
        out
    }
}

/// What the parts after `part` hide, given the parts before it (`before`) and whether
/// the path is absolute as written (`rooted`, no profile prefix taken off). `Users` and
/// `home` anywhere hide the next part (a person's name). At the top of the path, after
/// `/` or a drive such as `Z:` (a path Battle.net wrote inside a Wine prefix): `media`
/// and `run/media` hide the next two (udisks2's `/media/<user>/<disk>`; a disk's label is
/// often a person's name too) and `mnt` hides the next one (`/mnt/<name>`) (L5-2).
/// Everything from the game folder down, `drive_c` included, stays readable.
fn personal_parts_after(rooted: bool, before: &[String], part: &str) -> Vec<&'static str> {
    if part.eq_ignore_ascii_case("Users") || part.eq_ignore_ascii_case("home") {
        return vec!["<user>"];
    }
    if !rooted {
        return Vec::new();
    }
    let is_drive = |p: &str| p.len() == 2 && p.ends_with(':');
    // The parts above this one, with a leading drive left out.
    let above = match before.first() {
        Some(d) if is_drive(d) => &before[1..],
        _ => before,
    };
    let top = above.is_empty();
    let under_run = above.len() == 1 && above[0].eq_ignore_ascii_case("run");
    if part.eq_ignore_ascii_case("media") && (top || under_run) {
        vec!["<user>", "<disk>"]
    } else if part.eq_ignore_ascii_case("mnt") && top {
        vec!["<disk>"]
    } else {
        Vec::new()
    }
}

fn strip_prefix_ci<'a>(path: &'a Path, home: &Path) -> Option<&'a Path> {
    if cfg!(windows) {
        let mut pc = path.components();
        for hc in home.components() {
            let p = pc.next()?;
            if !p.as_os_str().eq_ignore_ascii_case(hc.as_os_str()) {
                return None;
            }
        }
        Some(pc.as_path())
    } else {
        path.strip_prefix(home).ok()
    }
}

fn settings_line(v: &Version) -> &'static str {
    match v.settings {
        SettingsTree::NeverLaunched => "never launched (no settings folder)",
        SettingsTree::NoAccounts => "settings folder has no accounts yet",
        SettingsTree::Present => "settings folder present",
        SettingsTree::Linked(LinkedPart::VersionFolder) => {
            "version folder is a link set up by another tool (not read)"
        }
        SettingsTree::Linked(LinkedPart::Wtf) => {
            "settings folder is a link set up by another tool (not read)"
        }
        SettingsTree::Linked(LinkedPart::Account) => {
            "accounts folder is a link set up by another tool (not read)"
        }
        SettingsTree::NamesDifferOnlyInCase => {
            "settings folder names differ from the game's only in letter case (not read)"
        }
    }
}

fn when(p: PlayTime, now: Timestamp) -> String {
    match p {
        PlayTime::Played(t) => {
            let days = (now.as_second() - t.as_second()).max(0) / 86_400;
            if days == 1 {
                "1 day ago".into()
            } else {
                format!("{days} days ago")
            }
        }
        PlayTime::NotPlayedHere => "not played on this PC".into(),
        PlayTime::Unknown(r) => format!("unknown ({r:?})"),
    }
}

/// The report text. Detection only; phase B adds checks, statuses and the journal.
pub fn copy_report(scan: &Scan, ctx: &ReportContext) -> String {
    let s = Scrubber::new(scan, ctx.user_profile.clone());
    let mut out = String::new();
    let _ = writeln!(out, "Linkstone report");
    let _ = writeln!(out, "App version: {}", ctx.app_version);
    let _ = writeln!(out, "Made: {}", ctx.now);
    let _ = writeln!(out, "System: {}", std::env::consts::OS);
    let _ = writeln!(out);

    if scan.roots.is_empty() {
        let _ = writeln!(out, "No World of Warcraft install found.");
    }
    for problem in &scan.problems {
        let line = match problem {
            ScanProblem::ProductDbUnreadable { path } => {
                format!(
                    "Battle.net's product list could not be read: {}",
                    s.path(path)
                )
            }
            ScanProblem::ProductDbDamaged { path } => {
                format!("Battle.net's product list is damaged: {}", s.path(path))
            }
            ScanProblem::ListedRootMissing { root } => {
                format!(
                    "Battle.net lists an install that is not there: {}",
                    s.path(root)
                )
            }
            ScanProblem::NotWow { path } => {
                format!("A chosen folder is not a WoW install: {}", s.path(path))
            }
            ScanProblem::ListedRootAmbiguous { root } => {
                format!(
                    "Battle.net lists an install whose folder names differ only in letter case: {}",
                    s.path(root)
                )
            }
        };
        let _ = writeln!(out, "Note: {line}");
    }

    for (i, root) in scan.roots.iter().enumerate() {
        let mut found = Vec::new();
        if root.in_product_db {
            found.push("Battle.net list");
        }
        if root.picked {
            found.push("chosen folder");
        }
        let _ = writeln!(out);
        let _ = writeln!(out, "Install {}: {}", i + 1, s.path(&root.path));
        let _ = writeln!(
            out,
            "  Found by: {}; build file: {}",
            found.join(", "),
            if root.has_build_info { "yes" } else { "no" }
        );
        for v in &root.versions {
            let _ = writeln!(
                out,
                "  {} ({}), build {}{}",
                v.code.code(),
                v.folder_name.to_string_lossy(),
                v.build_version.as_deref().unwrap_or("unknown"),
                if v.old_install {
                    ", old install (Battle.net no longer manages it)"
                } else {
                    ""
                }
            );
            let _ = writeln!(
                out,
                "    {}; in Battle.net list: {}; active in build file: {}; version file matches: {}; game program found: {}",
                settings_line(v),
                v.in_product_db,
                v.build_info_active,
                v.flavor_matches,
                v.exe_found
            );
            if !v.ignored_folders.is_empty() {
                let names: Vec<String> = v
                    .ignored_folders
                    .iter()
                    .map(|n| format!("\"{}\"", s.text(&n.to_string_lossy())))
                    .collect();
                let _ = writeln!(
                    out,
                    "    Folders that are not accounts, left alone: {}",
                    names.join(", ")
                );
            }
            for a in &v.accounts {
                // An old-style account's licence name is its login name: never printed.
                let label = match &a.legacy_name {
                    Some(n) => s.login_label(&LoginKey::Legacy(n.clone())),
                    None => a.licence_name.clone(),
                };
                let (count, source) = a.character_count();
                let b = a.play_buckets(ctx.now);
                let group = match &a.login {
                    LoginKey::Number(_) => s.login_label(&a.login),
                    LoginKey::Legacy(_) => "old-style account".into(),
                };
                let _ = writeln!(out, "    {label} ({group})");
                if a.folder_is_link {
                    let _ = writeln!(
                        out,
                        "      Account folder is a link set up by another tool (not read)"
                    );
                    continue;
                }
                let _ = writeln!(
                    out,
                    "      Characters: {count} ({}), {} folders on this PC",
                    match source {
                        crate::detect::CountSource::GameList => "from the game's list",
                        crate::detect::CountSource::Folders => "folders",
                    },
                    a.characters.len()
                );
                let _ = writeln!(
                    out,
                    "      Last played: {}; by character: {} last 30 days, {} last year, {} older, {} not played here, {} unknown{}",
                    when(a.last_played, ctx.now),
                    b.last_30_days,
                    b.last_year,
                    b.older,
                    b.not_played_here,
                    b.unknown,
                    if a.bulk_reset_suspected {
                        "; times look copied or restored in bulk"
                    } else {
                        ""
                    }
                );
                let folder = match a.addon_data.folder {
                    SettingsFolder::Absent => "none",
                    SettingsFolder::Real => "own folder",
                    SettingsFolder::Link => "link (not measured)",
                    SettingsFolder::File => "a stray file",
                };
                let _ = writeln!(
                    out,
                    "      Addon settings: {folder}, {} files, {} KB",
                    a.addon_data.files,
                    a.addon_data.bytes / 1024
                );
                if a.older_settings_backups > 0 {
                    let _ = writeln!(
                        out,
                        "      Older backups of addon settings made by another tool: {}",
                        a.older_settings_backups
                    );
                }
                if a.skipped_links > 0 {
                    let _ = writeln!(out, "      Links inside, not followed: {}", a.skipped_links);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrubs_text() {
        let s = Scrubber {
            numbers: vec![("123456789".into(), "<Battle.net login 1>".into())],
            legacy: vec![("OLDNAME".into(), "<older login 1>".into())],
            user_profile: None,
        };
        assert_eq!(
            s.text("123456789#2 - Copy"),
            "<Battle.net login 1>#2 - Copy"
        );
        assert_eq!(s.text("OLDNAME.old"), "<older login 1>.old");
        assert_eq!(s.text("987654321#3"), "<number>#3");
        assert_eq!(s.text("_retail_ 12"), "_retail_ 12");
    }

    #[cfg(windows)]
    #[test]
    fn scrubs_paths() {
        let s = Scrubber {
            numbers: vec![],
            legacy: vec![],
            user_profile: Some(PathBuf::from(r"C:\Users\Some Body")),
        };
        assert_eq!(
            s.path(Path::new(r"c:\users\some body\Games\World of Warcraft")),
            r"%USERPROFILE%\Games\World of Warcraft"
        );
        assert_eq!(
            s.path(Path::new(r"D:\Users\Other\WoW")),
            r"D:\Users\<user>\WoW"
        );
        assert_eq!(
            s.path(Path::new(r"C:\Program Files (x86)\World of Warcraft")),
            r"C:\Program Files (x86)\World of Warcraft"
        );
    }

    /// A path as Battle.net writes it inside a Wine prefix, and plain Linux and macOS
    /// paths under another person's home folder: the name never reaches the report, on
    /// any system, whichever way the slashes lean.
    #[test]
    fn hides_the_name_after_home_and_users_whichever_way_the_slashes_lean() {
        let s = Scrubber {
            numbers: vec![],
            legacy: vec![],
            user_profile: None,
        };
        for (given, want) in [
            (
                r"Z:\home\sam\Games\battlenet\drive_c\World of Warcraft",
                r"Z:\home\<user>\Games\battlenet\drive_c\World of Warcraft",
            ),
            (
                "Z:/home/sam/Games/World of Warcraft",
                "Z:/home/<user>/Games/World of Warcraft",
            ),
            (
                "/home/sam/.var/app/com.usebottles.bottles/data/bottles/bottles/WoW/drive_c",
                "/home/<user>/.var/app/com.usebottles.bottles/data/bottles/bottles/WoW/drive_c",
            ),
            ("/var/home/sam/Games", "/var/home/<user>/Games"),
            ("/Users/sam/Games", "/Users/<user>/Games"),
            (r"C:\users\sam\Games", r"C:\users\<user>\Games"),
            ("/home", "/home"),
            ("/home/", "/home/"),
        ] {
            let got = s.path(Path::new(given));
            assert_eq!(got, want, "for {given}");
            assert!(!got.contains("sam"), "the name is still in {got}");
        }
    }

    /// L5-2: removable disks and hand-made mounts carry a person's name, and so does a
    /// disk's label; Battle.net writes the same places as `Z:` paths. The game folder and
    /// everything under it stay readable.
    #[test]
    fn hides_the_names_in_media_and_mnt_paths() {
        let s = Scrubber {
            numbers: vec![],
            legacy: vec![],
            user_profile: None,
        };
        for (given, want) in [
            (
                "/media/sam/Sams Disk/Games/World of Warcraft/_retail_",
                "/media/<user>/<disk>/Games/World of Warcraft/_retail_",
            ),
            (
                "/run/media/sam/Sams Disk/battlenet/drive_c/Program Files (x86)/World of Warcraft",
                "/run/media/<user>/<disk>/battlenet/drive_c/Program Files (x86)/World of Warcraft",
            ),
            (
                "/mnt/sam/Games/World of Warcraft",
                "/mnt/<disk>/Games/World of Warcraft",
            ),
            (
                r"Z:\media\sam\Sams Disk\Games\World of Warcraft",
                r"Z:\media\<user>\<disk>\Games\World of Warcraft",
            ),
            (
                r"Z:\run\media\sam\Sams Disk\World of Warcraft",
                r"Z:\run\media\<user>\<disk>\World of Warcraft",
            ),
            (
                r"Z:\mnt\sam\World of Warcraft",
                r"Z:\mnt\<disk>\World of Warcraft",
            ),
            (
                "Z:/mnt/sam/World of Warcraft",
                "Z:/mnt/<disk>/World of Warcraft",
            ),
            ("/var/home/sam/Games", "/var/home/<user>/Games"),
            ("/media", "/media"),
            ("/media/sam", "/media/<user>"),
        ] {
            let got = s.path(Path::new(given));
            assert_eq!(got, want, "for {given}");
            assert!(!got.contains("sam"), "the name is still in {got}");
            assert!(!got.contains("Sams"), "the disk is still in {got}");
        }
        // Only at the top: a folder called `media` or `mnt` lower down is not hidden.
        for kept in [
            "/home2/games/media/World of Warcraft",
            "/opt/games/mnt/World of Warcraft",
            r"C:\Program Files (x86)\World of Warcraft\_retail_\Interface\media",
            "/srv/run/media/x",
        ] {
            assert_eq!(s.path(Path::new(kept)), kept);
        }
    }
}
