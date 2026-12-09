//! When recovery or a run meets a state it cannot match (section 4 "Start-up recovery"
//! step 5), it changes nothing more and says exactly what it found: a machine-readable
//! kind, the place on disk, and a step a person can follow. Nothing in these states has
//! been deleted: every case here is "something is in two places, or in an unexpected
//! place", never "something is gone".

use std::path::{Component, Path};

use linkstone_core::model::EncodedPath;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AttentionKind {
    /// An account's addon settings should be in exactly one of two places (`path` or
    /// `other`, a backup) and are in both or in neither.
    SettingsInTwoPlaces,
    /// A copied file (keybinds, macros...) should be in exactly one of two places and is
    /// in both or neither (departure 4).
    CopiedFile { file: String },
    /// Something Linkstone did not make is at one of its own temporary names.
    UnexpectedTempItem,
    /// The account's old link was already removed, so it cannot be put back exactly
    /// (its target is written in the backup's text file).
    OldLinkGone,
    /// A link or folder is not what Linkstone recorded at that place.
    Changed,
}

/// One place that needs a person to look.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attention {
    pub kind: AttentionKind,
    /// The account folder concerned, if any.
    pub account: Option<EncodedPath>,
    /// Relative to the version folder.
    pub path: EncodedPath,
    /// The other place (a restore point slot), relative to the version folder.
    pub other: Option<EncodedPath>,
    /// Always true for the kinds above: Linkstone deleted nothing.
    pub nothing_lost: bool,
    /// A plain step to put things right by hand, for the Copy report and the look-only
    /// card. Paths are relative to the game version's folder.
    pub help: String,
}

fn account_of(p: &EncodedPath) -> Option<EncodedPath> {
    let mut c = p.as_path().components();
    match (c.next(), c.next(), c.next()) {
        (Some(Component::Normal(w)), Some(Component::Normal(a)), Some(Component::Normal(x)))
            if w == "WTF" && a == "Account" =>
        {
            Some(EncodedPath::new(x))
        }
        _ => None,
    }
}

/// The step a person can follow, with each path written by `shown`.
fn help_text(
    kind: &AttentionKind,
    path: &EncodedPath,
    other: Option<&EncodedPath>,
    shown: fn(&EncodedPath) -> String,
) -> String {
    match kind {
        AttentionKind::SettingsInTwoPlaces => format!(
            "Nothing was deleted. Close World of Warcraft. Look at \"{}\"{}. If the \
                 settings are only in the backup, move them back to \"{}\". If something is \
                 in both places, rename the one at \"{}\" (add \" old\" to its name). Then \
                 open Linkstone again.",
            shown(path),
            other
                .map(|o| format!(" and at the backup \"{}\"", shown(o)))
                .unwrap_or_default(),
            shown(path),
            shown(path)
        ),
        AttentionKind::CopiedFile { file } => format!(
            "Nothing was lost. The file {file} should be at \"{}\"{}. Close World of \
                 Warcraft. If it is only in the backup, move it back; if it is in both \
                 places, rename the one at \"{}\". Then open Linkstone again.",
            shown(path),
            other
                .map(|o| format!(" or in the backup at \"{}\"", shown(o)))
                .unwrap_or_default(),
            shown(path)
        ),
        AttentionKind::UnexpectedTempItem => format!(
            "Nothing was deleted. \"{}\" carries a Linkstone name but is not what Linkstone \
                 made. Close World of Warcraft, move it out of the game folder (for example \
                 to your Desktop), then open Linkstone again.",
            shown(path)
        ),
        AttentionKind::OldLinkGone => format!(
            "Nothing was lost: a link holds no settings. The account at \"{}\" used to \
                 be linked to another folder's addon settings; that link was already \
                 removed. Open Linkstone again and use Link or Fix for this account.",
            shown(path)
        ),
        AttentionKind::Changed => format!(
            "Nothing was deleted. \"{}\" changed while Linkstone was working. Close \
                 World of Warcraft and any program that manages your addons, then open \
                 Linkstone again.",
            shown(path)
        ),
    }
}

impl Attention {
    /// `help` is written with every path masked ([`EncodedPath::display_shown`]: the
    /// account folder, realm and character as `*`), because it is carried as an error
    /// detail and a recovery `needsAttention` line, both of which reach "Copy report"
    /// (R6-2). The card on screen uses [`Attention::help_on_screen`] instead.
    pub fn new(kind: AttentionKind, path: &EncodedPath, other: Option<&EncodedPath>) -> Self {
        let account = account_of(path);
        let help = help_text(&kind, path, other, EncodedPath::display_shown);
        Self {
            kind,
            account,
            path: path.clone(),
            other: other.cloned(),
            nothing_lost: true,
            help,
        }
    }

    /// The same step with the real folder names, so a person can find the place by hand.
    /// Only for the card shown on screen (R6-2); never for an error detail, a log, a
    /// `needsAttention` line or anything copied into "Copy report".
    pub fn help_on_screen(&self) -> String {
        help_text(
            &self.kind,
            &self.path,
            self.other.as_ref(),
            EncodedPath::display_lossy,
        )
    }

    pub fn at(kind: AttentionKind, path: &Path, other: Option<&Path>) -> Self {
        Self::new(
            kind,
            &EncodedPath::from(path),
            other.map(EncodedPath::from).as_ref(),
        )
    }
}
