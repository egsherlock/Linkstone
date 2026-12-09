//! The two files written beside the copied tree: the manifest and the plain-English note.

use std::ffi::OsStr;

use linkstone_core::model::EncodedPath;
use serde::{Deserialize, Serialize};

use crate::{BackupOutcome, BackupPlan, LinkRecord, LinkRole, Reason, SkipReason, Skipped, WTF};

pub const MANIFEST_FILE: &str = "Linkstone backup.json";
pub const HOW_TO_FILE: &str = "How to put this back.txt";
/// The manifest format written now. Version 2 added `backupId` and `reason`; a version 1
/// manifest (without them) still reads, with both absent.
pub const MANIFEST_FORMAT_VERSION: u32 = 2;

/// `Linkstone backup.json`. Every path in it is relative to the copied `WTF` folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub format: String,
    pub format_version: u32,
    /// Version 2: the app's id for this backup. Absent in version 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_id: Option<String>,
    /// Version 2: why it was made. Absent in version 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<Reason>,
    pub label: String,
    /// UTC, RFC 3339.
    pub made_at: String,
    pub source: ManifestSource,
    pub files: Vec<ManifestFile>,
    pub links: Vec<LinkRecord>,
    pub skipped: Vec<Skipped>,
    pub total_files: u64,
    pub total_bytes: u64,
}

/// Where the copy came from, by folder names only: no path above the game folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestSource {
    pub game_folder: Option<EncodedPath>,
    pub version_folder: Option<EncodedPath>,
    pub copied_folder: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFile {
    pub path: EncodedPath,
    pub bytes: u64,
    pub sha256: String,
    /// UTC, RFC 3339; carried over to the copy.
    pub modified: Option<String>,
}

pub(crate) fn manifest(plan: &BackupPlan, files: &[ManifestFile], skipped: &[Skipped]) -> Manifest {
    let v = &plan.request.version_folder;
    Manifest {
        format: "linkstone-backup".into(),
        format_version: MANIFEST_FORMAT_VERSION,
        backup_id: Some(plan.request.backup_id.clone()),
        reason: Some(plan.request.reason),
        label: plan.request.label.clone(),
        made_at: plan.planned_at.to_string(),
        source: ManifestSource {
            game_folder: v
                .parent()
                .and_then(|p| p.file_name())
                .map(EncodedPath::from),
            version_folder: v.file_name().map(EncodedPath::from),
            copied_folder: WTF.into(),
        },
        files: files.to_vec(),
        links: plan.links.clone(),
        skipped: skipped.to_vec(),
        total_files: files.len() as u64,
        total_bytes: files.iter().map(|f| f.bytes).sum(),
    }
}

fn account_name(plan: &BackupPlan, folder: &OsStr) -> String {
    plan.request
        .account_labels
        .iter()
        .find(|(f, _)| f == folder)
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| folder.to_string_lossy().into_owned())
}

fn link_line(plan: &BackupPlan, l: &LinkRecord) -> String {
    match &l.role {
        LinkRole::AccountSettings { account, target } => {
            let (a, t) = (
                account_name(plan, account.as_os_str()),
                account_name(plan, target.as_os_str()),
            );
            format!(
                "{a}'s addon settings were a link to {t}'s, so they are in {t}'s folder in this backup \
                 (WTF\\Account\\{}\\SavedVariables). {a}'s own SavedVariables folder is not in the backup.",
                target.display_lossy()
            )
        }
        LinkRole::AccountFolder { account, target } => {
            let (a, t) = (
                account_name(plan, account.as_os_str()),
                account_name(plan, target.as_os_str()),
            );
            format!(
                "{a}'s whole account folder was a link to {t}'s, so everything it used is in {t}'s folder in this backup."
            )
        }
        LinkRole::Other => {
            let place = l.path.display_lossy();
            match (&l.target_in_version, l.resolves) {
                (Some(t), true) => format!(
                    "WTF\\{place} was a link to {} in the same game folder; it was not copied separately.",
                    t.display_lossy()
                ),
                (_, false) => format!(
                    "WTF\\{place} was a link to a folder that no longer exists; there was nothing to copy."
                ),
                (None, true) => format!(
                    "WTF\\{place} was a link to a folder outside the game folder; that folder was not copied. \
                     Its place is listed in \"{}\".",
                    super::MANIFEST_FILE
                ),
            }
        }
    }
}

fn reason_words(r: &SkipReason) -> &'static str {
    match r {
        SkipReason::NotALink { .. } => {
            "a special item another program manages (for example a cloud placeholder)"
        }
        SkipReason::NotAPlainFile => "not a normal file",
        SkipReason::Unreadable { .. } => "it could not be read",
        SkipReason::Vanished => "it was gone by the time it was copied",
        SkipReason::NameNotAllowed => "the backup drive cannot hold its name",
        SkipReason::PathTooLong => "its path is too long for the backup drive",
        SkipReason::ChangedWhileCopying => "it kept changing while it was copied",
        SkipReason::InsideSkippedFolder => "its folder could not be copied",
        SkipReason::SystemLitter => "Finder's own view settings file, not a game setting",
    }
}

/// `How to put this back.txt`, in plain English.
pub(crate) fn how_to(plan: &BackupPlan, outcome: &BackupOutcome) -> String {
    let label = &plan.request.label;
    let version = plan
        .request
        .version_folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "game version".into());
    let game = plan
        .request
        .version_folder
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "World of Warcraft".into());
    let when = plan
        .planned_at
        .to_zoned_datetime(jiff::tz::TimeZone::system())
        .strftime("%-d %B %Y at %H:%M")
        .to_string();
    let mut t = String::new();
    t.push_str(&format!(
        "Linkstone backup of {label}, made on {when}.\r\n\r\n"
    ));
    t.push_str(&format!(
        "The WTF folder here is a complete copy of the game's settings for {label}: \
         keybinds, macros, addon settings and everything else the game keeps there. \
         It holds {} files ({:.1} MB). They are ordinary folders and files; nothing in them is linked to the game.\r\n\r\n",
        outcome.files_copied,
        outcome.bytes_copied as f64 / 1_048_576.0
    ));
    t.push_str("To put it back:\r\n");
    t.push_str("1. Close World of Warcraft and the Battle.net app.\r\n");
    t.push_str(&format!(
        "2. Open the game folder (\"{game}\"), then the \"{version}\" folder in it.\r\n"
    ));
    t.push_str(
        "3. Rename the WTF folder you find there to \"WTF old\". Keep it until you are sure.\r\n",
    );
    t.push_str(&format!(
        "4. Copy the WTF folder from this backup into the \"{version}\" folder.\r\n"
    ));
    t.push_str("5. Start the game.\r\n");
    if !plan.links.is_empty() {
        t.push_str("\r\nLinks: some folders in the game were links to other folders. A link is not copied; this is where their contents are:\r\n");
        for l in &plan.links {
            t.push_str(&format!("- {}\r\n", link_line(plan, l)));
        }
        t.push_str(
            "After putting the backup back, those accounts have no folder of their own there until \
             Linkstone links them again, or until you copy the folder they used into their place.\r\n",
        );
    }
    if !outcome.skipped.is_empty() {
        t.push_str(&format!(
            "\r\nNot in this backup ({}):\r\n",
            outcome.skipped.len()
        ));
        for s in &outcome.skipped {
            t.push_str(&format!(
                "- WTF\\{}: {}\r\n",
                s.path.display_lossy(),
                reason_words(&s.reason)
            ));
        }
    }
    t.push_str(&format!(
        "\r\nEvery file's size and fingerprint (SHA-256) is listed in \"{}\".\r\n",
        super::MANIFEST_FILE
    ));
    t
}
