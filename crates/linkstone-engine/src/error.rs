//! The engine's error type: the core's errors plus refusals that belong to the engine.

use std::path::PathBuf;

use linkstone_core::{CoreError, ErrorCode};

use crate::plan::Plan;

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
    #[error("refused a path outside the version folder: {path:?}")]
    OutsideVersion { path: PathBuf },

    /// The request does not fit this version (unknown account, no main...).
    #[error("bad request: {0}")]
    BadRequest(String),

    /// The caller gave up waiting for the game to close; nothing more was changed.
    #[error("cancelled while waiting for the game to close")]
    Cancelled,
}

impl EngineError {
    /// The interface's error code.
    pub fn code(&self) -> ErrorCode {
        match self {
            EngineError::Core(e) => e.code(),
            EngineError::OutsideVersion { .. } => ErrorCode::MovedByAnotherTool,
            EngineError::StalePlan { .. }
            | EngineError::NotApplicable { .. }
            | EngineError::RecoveryNeeded
            | EngineError::BadRequest(_)
            | EngineError::Cancelled => ErrorCode::Unknown,
        }
    }
}

impl From<linkstone_core::platform::PlatformError> for EngineError {
    fn from(e: linkstone_core::platform::PlatformError) -> Self {
        EngineError::Core(e.into())
    }
}
