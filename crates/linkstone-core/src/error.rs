//! One error type for the core. Each variant maps to one message in `docs/DESIGN.md`
//! "Messages" (the UI holds the wording; [`CoreError::code`] gives the UI's error code).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::model::short_path;
use crate::platform::{PlatformError, PlatformErrorKind};

/// The UI's `ErrorCode` (`src/api/types.ts`). Variants after `Unknown` are reasons the
/// UI shows through other screens (look-only cards, History) rather than as a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    FileInUse,
    AccessDenied,
    ProgramFilesNoPermission,
    RansomwareProtection,
    NotEnoughSpace,
    GameRunning,
    OtherWindow,
    Busy,
    /// Something on disk changed since the plan was shown, so that account was refused
    /// and put back: show the review again (CP-08, a file made read-only during a run).
    PlanChanged,
    Unknown,
    HistoryDamaged,
    NewerHistory,
    MovedByAnotherTool,
    RestorePointsMoved,
    BackupMissing,
    BackupPartial,
    ManagedByAnotherProgram,
    SetUpByAnotherTool,
    UnsupportedDrive,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum CoreError {
    /// "Close World of Warcraft (Retail) to continue..." (LK-01, LK-02).
    #[error("the game is running")]
    GameRunning,

    /// "Couldn't change WoW2: CurseForge has one of its files open..." or the unnamed
    /// form (PM-01). Classifying error 5 into this or [`CoreError::AccessDenied`] needs
    /// the retry and probes of PM-01, which the engine does.
    #[error("a file is in use{}", program.as_ref().map(|p| format!(" by {p}")).unwrap_or_default())]
    FileInUse {
        program: Option<String>,
        #[source]
        cause: Option<Box<PlatformError>>,
    },

    /// "Windows won't let Linkstone change WoW2's settings..." (PM-01 permission, PM-05).
    #[error("access denied")]
    AccessDenied {
        #[source]
        cause: Option<Box<PlatformError>>,
    },

    /// "Not enough free space on drive C: to do this safely..." (FS-13, UN-03).
    #[error("not enough free space")]
    NotEnoughSpace {
        needed: Option<u64>,
        free: Option<u64>,
        #[source]
        cause: Option<Box<PlatformError>>,
    },

    /// "Linkstone is already working on Retail in another window." (CR-05, I-6).
    #[error("another Linkstone window holds this install's lock")]
    OtherWindow,

    /// "Linkstone's history file is damaged..." (CR-03): read-only safe mode.
    #[error("journal line {line} is damaged: {reason}")]
    HistoryDamaged { line: usize, reason: String },

    /// "This history was written by a newer Linkstone..." (CR-07): read-only.
    #[error("journal schema {found} is newer than this build understands")]
    NewerHistory { found: u32 },

    /// "Retail's settings have been moved to another place by another tool..." (EX-10),
    /// and the account-folder case of EX-09 ("This account's whole folder is shared with
    /// another account by another tool").
    /// Its display, like every one here, shortens a path to its last two names: error
    /// details reach the player's "Copy report".
    #[error("a folder on the path is a link: {:?}", short_path(.at))]
    MovedByAnotherTool { at: PathBuf },

    /// A folder on the path is a file or otherwise not a folder (I-2). Unknown: stop.
    #[error("a component on the path is not a folder: {:?}", short_path(.at))]
    NotAFolder { at: PathBuf },

    /// "Linkstone's backup folder for Retail has been moved..." (EX-21).
    #[error("the restore points folder has been moved or replaced by a link")]
    RestorePointsMoved,

    /// "This backup is missing..." (EX-19).
    #[error("restore point {id} is missing")]
    BackupMissing { id: String },

    /// "Part of this backup is missing (12 of 493 files)..." (EX-20).
    #[error("restore point {id} is partly missing: {have} of {total} files")]
    BackupPartial { id: String, have: u64, total: u64 },

    /// "WoW2's addon settings folder is managed by another program..." (EX-15, K8).
    #[error("managed by another program (reparse tag {tag:#x})")]
    ManagedByAnotherProgram { tag: u32 },

    /// A link no longer points where the journal says (UN-06): ask before acting.
    #[error("the link points somewhere other than recorded")]
    LinkChanged {
        #[source]
        cause: Box<PlatformError>,
    },

    /// "Can't share settings here: WoW is on a drive that doesn't allow it." (FS-01, FS-03).
    #[error("the drive does not support shared folders")]
    UnsupportedDrive,

    /// Something Linkstone does not recognise: stop, never guess (I-3).
    #[error("unexpected state: {what}")]
    Unexpected { what: String },

    /// A platform call failed in a way not mapped above.
    #[error(transparent)]
    Platform(Box<PlatformError>),

    /// A journal or manifest could not be encoded or decoded.
    #[error("could not encode or decode {what}: {detail}")]
    Encoding { what: &'static str, detail: String },
}

impl CoreError {
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::GameRunning => ErrorCode::GameRunning,
            Self::FileInUse { .. } => ErrorCode::FileInUse,
            Self::AccessDenied { .. } => ErrorCode::AccessDenied,
            Self::NotEnoughSpace { .. } => ErrorCode::NotEnoughSpace,
            Self::OtherWindow => ErrorCode::OtherWindow,
            Self::HistoryDamaged { .. } => ErrorCode::HistoryDamaged,
            Self::NewerHistory { .. } => ErrorCode::NewerHistory,
            Self::MovedByAnotherTool { .. } => ErrorCode::MovedByAnotherTool,
            Self::RestorePointsMoved => ErrorCode::RestorePointsMoved,
            Self::BackupMissing { .. } => ErrorCode::BackupMissing,
            Self::BackupPartial { .. } => ErrorCode::BackupPartial,
            Self::ManagedByAnotherProgram { .. } => ErrorCode::ManagedByAnotherProgram,
            Self::LinkChanged { .. } => ErrorCode::SetUpByAnotherTool,
            Self::UnsupportedDrive => ErrorCode::UnsupportedDrive,
            Self::NotAFolder { .. }
            | Self::Unexpected { .. }
            | Self::Platform(_)
            | Self::Encoding { .. } => ErrorCode::Unknown,
        }
    }

    /// Whether this error means the install must stay look-only until sorted out.
    pub fn is_look_only(&self) -> bool {
        matches!(
            self,
            Self::HistoryDamaged { .. }
                | Self::NewerHistory { .. }
                | Self::MovedByAnotherTool { .. }
                | Self::RestorePointsMoved
                | Self::UnsupportedDrive
        )
    }
}

impl From<PlatformError> for CoreError {
    /// The direct mappings only. Error 5 maps to [`CoreError::AccessDenied`] with the
    /// cause attached; the engine re-classifies it after PM-01's retry and probes.
    fn from(e: PlatformError) -> Self {
        match &e.kind {
            PlatformErrorKind::DiskFull => Self::NotEnoughSpace {
                needed: None,
                free: None,
                cause: Some(Box::new(e)),
            },
            PlatformErrorKind::AccessDenied => Self::AccessDenied {
                cause: Some(Box::new(e)),
            },
            PlatformErrorKind::SharingViolation => Self::FileInUse {
                program: None,
                cause: Some(Box::new(e)),
            },
            PlatformErrorKind::ComponentIsLink { at } => {
                Self::MovedByAnotherTool { at: at.clone() }
            }
            PlatformErrorKind::ComponentNotDirectory { at } => Self::NotAFolder { at: at.clone() },
            PlatformErrorKind::UnexpectedTag(tag) => Self::ManagedByAnotherProgram { tag: *tag },
            PlatformErrorKind::TargetMismatch { .. } => Self::LinkChanged { cause: Box::new(e) },
            _ => Self::Platform(Box::new(e)),
        }
    }
}
