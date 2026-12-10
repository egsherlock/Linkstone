//! Linkstone's engine: the planner, the executor, start-up recovery, "bring back" and
//! History, built on `linkstone-core`. Pure Rust, no Tauri.
//!
//! The authority for every rule here is `docs/FAILURE-MODES.md`; comments cite its IDs.
//! Every change to the disk goes through the core's `Fs` and `LinkOps`, passes the
//! version fence ([`fence`]), and is journalled before and after ([`runner`]).
//!
//! The app calls, per version:
//! 1. [`recover`] at start, before anything else.
//! 2. [`plan`] to show the review screen (it changes nothing).
//! 3. [`exec`] to apply a plan; a stale plan is refused with a fresh one to show.
//! 4. [`history`] for the History screen; "bring back" is a plan with
//!    [`RequestKind::BringBack`].

pub mod attention;
pub mod case_names;
pub(crate) mod content;
pub mod error;
pub mod exec;
pub mod fence;
pub mod game;
pub mod history;
pub mod input;
pub mod plan;
pub mod progress;
pub mod records;
pub mod recover;
pub mod runner;
pub mod settings;
pub mod steps;

pub use attention::{Attention, AttentionKind};
pub use error::{EngineError, InUseCause};
pub use exec::{AccountFailure, ExecOptions, ExecReport, exec};
pub use game::{GameCheck, NotRunning, ProcessGameCheck};
pub use history::{
    BackupState, BeforeLinking, BeforeLinkingReport, EntryState, History, HistoryEntry, MovedBack,
    NotOffered, NotOfferedAccount, NotUndoable, OlderBackup, before_linking, before_linking_report,
    history,
};
pub use input::{
    AccountInput, Answers, CopyFile, Loss, Request, RequestKind, SettingGroups, VersionInput,
    Winner,
};
pub use plan::{
    AccountPlan, Action, Blocker, Change, HeldBack, Note, OpKind, Plan, Question, SettingsChange,
    current_main, plan,
};
pub use progress::{AccountStep, NullSink, ProgressEvent, ProgressSink, VecSink};
pub use recover::{RecoveryReport, recover};
pub use settings::{GroupChanges, SettingsGroup, SkipReason};
pub use steps::SettingsRefusal;
