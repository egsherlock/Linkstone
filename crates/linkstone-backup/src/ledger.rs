//! The ledger: every folder and file one run created inside its backup folder, with the
//! identity each had when it was made (and, for files, the length and SHA-256 written).
//! Returned on every way a run ends, so an unfinished folder is described too.
//!
//! It is the evidence a later removal of an automatic backup will need: only what the
//! ledger says this run made, with the same identity, size and fingerprint, may ever be
//! taken away (`docs/DECISIONS.md`, "full backups", item 5). Nothing in this crate removes
//! a backup; the ledger is only written down by the app.

use std::path::Path;

use linkstone_core::model::EncodedPath;
use linkstone_core::platform::FileIdentity;
use serde::{Deserialize, Serialize};

/// What one run made. Paths are relative to the backup folder (`WTF/...`, the manifest,
/// the note); the folder itself is described by `folder_identity` and `folder_name`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ledger {
    /// The backup folder's own identity. `None` when no folder was made, or when the one
    /// made was found inside the game and removed again, empty, by this run (N3-5).
    pub folder_identity: Option<FileIdentity>,
    /// The folder's name as the run left it: the final name when complete, else its
    /// "(unfinished)" name.
    pub folder_name: Option<EncodedPath>,
    /// Every folder made inside it, in the order made (a folder before what is in it).
    pub folders: Vec<LedgerFolder>,
    /// Every whole file written inside it and still there: the copies, the manifest and
    /// the note. A copy this run removed again (it changed while being copied) is not
    /// listed.
    pub files: Vec<LedgerFile>,
    /// A part-written file the run stopped on, if one was left.
    pub partial: Option<LedgerPartial>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerFolder {
    pub path: EncodedPath,
    pub identity: FileIdentity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerFile {
    pub path: EncodedPath,
    pub identity: FileIdentity,
    pub len: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerPartial {
    pub path: EncodedPath,
    pub identity: FileIdentity,
}

impl Ledger {
    pub(crate) fn folder(&mut self, rel: &Path, identity: FileIdentity) {
        self.folders.push(LedgerFolder {
            path: EncodedPath::from(rel),
            identity,
        });
    }

    pub(crate) fn file(&mut self, rel: &Path, identity: FileIdentity, len: u64, sha256: &str) {
        self.files.push(LedgerFile {
            path: EncodedPath::from(rel),
            identity,
            len,
            sha256: sha256.to_string(),
        });
    }

    /// A file this run removed again, by its identity.
    pub(crate) fn forget_file(&mut self, identity: FileIdentity) {
        self.files.retain(|f| f.identity != identity);
    }

    pub(crate) fn partial(&mut self, rel: &Path, identity: FileIdentity) {
        self.partial = Some(LedgerPartial {
            path: EncodedPath::from(rel),
            identity,
        });
    }

    /// Nothing at all was made.
    pub fn is_empty(&self) -> bool {
        self.folder_identity.is_none()
            && self.folders.is_empty()
            && self.files.is_empty()
            && self.partial.is_none()
    }
}
