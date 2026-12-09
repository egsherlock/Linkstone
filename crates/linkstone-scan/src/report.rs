//! The plain-text "Copy report". No personal data (FAILURE-MODES AP-06): the user-profile
//! part of every path is replaced, Battle.net numbers and old login names become numbered
//! labels, and no realm, character or account folder name appears.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::{Component, Path, PathBuf};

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
    /// component replaced, then [`Scrubber::text`].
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
        let sep = if cfg!(windows) { "\\" } else { "/" };
        let mut parts: Vec<String> = Vec::new();
        if let Some(p) = prefix {
            parts.push(p.to_string());
        }
        let mut after_users = false;
        let mut lead = String::new();
        for c in rest.components() {
            match c {
                Component::Prefix(p) => lead = p.as_os_str().to_string_lossy().into_owned(),
                Component::RootDir => {
                    if parts.is_empty() {
                        lead.push_str(sep);
                    }
                }
                Component::Normal(n) => {
                    let s = n.to_string_lossy();
                    if after_users {
                        parts.push("<user>".into());
                        after_users = false;
                    } else {
                        after_users = s.eq_ignore_ascii_case("Users");
                        parts.push(self.text(&s));
                    }
                }
                Component::CurDir => parts.push(".".into()),
                Component::ParentDir => parts.push("..".into()),
            }
        }
        format!("{lead}{}", parts.join(sep))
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
}
