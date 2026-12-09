//! The engine's error type: the core's errors plus refusals that belong to the engine.

use std::path::PathBuf;

use linkstone_core::model::{AccountId, short_path};
use linkstone_core::{CoreError, ErrorCode};
use serde::{Deserialize, Serialize};

use crate::attention::Attention;
use crate::plan::Plan;

/// Why something could not be moved or removed, after PM-01's retries, as the core's
/// `denial::diagnose` found it (A-10). Three messages: named programs, unnamed holder,
/// no permission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum InUseCause {
    /// Named programs have files open inside ("CurseForge has one of its files open").
    ProgramsHaveFilesOpen { programs: Vec<String> },
    /// The folder or file itself is held open (a folder window, a program sitting on it).
    ItemHeld,
    /// Something unnamed holds it: a program Restart Manager cannot see, or a command
    /// window whose working folder is inside (LK-07).
    HeldUnnamed,
    /// Windows refuses the change: a real permission problem (PM-01, PM-05).
    NoPermission,
    /// The cause could not be told.
    Unknown,
    /// macOS: the item or the folder it is in is Locked (Finder's Locked flag, `uchg`);
    /// its owner can unlock it.
    Locked,
    /// macOS: a flag only an administrator can clear (`schg`), or System Integrity
    /// Protection.
    SystemProtected,
    /// macOS privacy protection refused access (System Settings, Privacy & Security,
    /// Files and Folders).
    PrivacyProtected,
}

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error(transparent)]
    Core(#[from] CoreError),

    /// The disk changed since the plan was built (I-3). `fresh` is the plan rebuilt from
    /// the same request; show it to the user again.
    #[error("the plan is out of date")]
    StalePlan { fresh: Box<Plan> },

    /// The plan has blockers or unanswered questions that must be answered first.
    #[error("the plan cannot be applied: {reason}")]
    NotApplicable { reason: String },

    /// An earlier operation is unfinished: start-up recovery must run first (section 4).
    #[error("recovery has not run for this version")]
    RecoveryNeeded,

    /// A path the engine was about to touch is not inside the version folder, checked by
    /// an identity walk (I-1, I-2).
    /// Paths in these displays are shortened to their last two names: error details
    /// reach the player's "Copy report". The fields keep the full paths.
    #[error("refused a path outside the version folder: {:?}", short_path(.path))]
    OutsideVersion { path: PathBuf },

    /// The request does not fit this version (unknown account, no main...).
    #[error("bad request: {0}")]
    BadRequest(String),

    /// The caller gave up waiting for the game to close; nothing more was changed.
    #[error("cancelled while waiting for the game to close")]
    Cancelled,

    /// H-1: the caller's main is not the main the install's journal records. Re-read the
    /// main (`current_main`) and ask again. `main` is the journal's main, when it is one
    /// of the accounts given.
    /// The display names no account: an account's id is its folder name, the Battle.net
    /// account number (AP-06).
    #[error("the main has changed: the install records another one")]
    MainChanged {
        main: Option<AccountId>,
        folder: Option<String>,
    },

    /// H-2: the main's settings folder is no longer the folder the plan saw (it moved, was
    /// replaced, or became a link). The current account was put back and the run stopped.
    #[error("the main's settings folder changed during the run: {:?}", short_path(.path))]
    MainFolderChanged { path: PathBuf },

    /// PM-01 after retries, diagnosed (A-10).
    #[error("{:?} is in use or protected: {cause:?}", short_path(.path))]
    InUse { cause: InUseCause, path: PathBuf },

    /// CP-08 (R5-1): a file the plan saw unlocked was made read-only (or Locked) after
    /// the plan was shown. That account's change is refused and put back, the file left
    /// as it is; the interface offers to review again (`planChanged`). `file` is relative
    /// to the version folder.
    #[error("{file} was made read-only after the plan was shown; it is left as it is")]
    LockedSincePlan { file: String },

    /// A state that matches nothing expected: nothing more is changed and the version is
    /// look-only until a person has looked (section 4.5).
    #[error("needs attention: {}", attention.help)]
    NeedsAttention { attention: Box<Attention> },
}

impl EngineError {
    /// The interface's error code.
    pub fn code(&self) -> ErrorCode {
        match self {
            EngineError::Core(e) => e.code(),
            EngineError::OutsideVersion { .. } | EngineError::MainFolderChanged { .. } => {
                ErrorCode::MovedByAnotherTool
            }
            EngineError::InUse {
                cause: InUseCause::NoPermission | InUseCause::Locked | InUseCause::SystemProtected,
                ..
            } => ErrorCode::AccessDenied,
            EngineError::InUse {
                cause: InUseCause::PrivacyProtected,
                ..
            } => ErrorCode::RansomwareProtection,
            EngineError::InUse { .. } => ErrorCode::FileInUse,
            EngineError::LockedSincePlan { .. } => ErrorCode::PlanChanged,
            EngineError::StalePlan { .. }
            | EngineError::NotApplicable { .. }
            | EngineError::RecoveryNeeded
            | EngineError::BadRequest(_)
            | EngineError::Cancelled
            | EngineError::MainChanged { .. }
            | EngineError::NeedsAttention { .. } => ErrorCode::Unknown,
        }
    }

    /// The attention record, when this is one.
    pub fn attention(&self) -> Option<&Attention> {
        match self {
            EngineError::NeedsAttention { attention } => Some(attention),
            _ => None,
        }
    }
}

impl From<linkstone_core::platform::PlatformError> for EngineError {
    fn from(e: linkstone_core::platform::PlatformError) -> Self {
        EngineError::Core(e.into())
    }
}
