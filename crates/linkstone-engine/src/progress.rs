//! Progress for the interface (ARCHITECTURE 4.5). Counts accounts, never files.

use linkstone_core::ErrorCode;
use linkstone_core::model::AccountId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProgressEvent {
    Started {
        total_accounts: u32,
    },
    Account {
        account: AccountId,
        step: AccountStep,
    },
    /// The game is running; the run waits and carries on by itself when it closes.
    WaitingForGame,
    GameClosed,
    Finished {
        done: u32,
        failed: u32,
        not_started: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "camelCase")]
pub enum AccountStep {
    Waiting,
    SavingBackup,
    Linking,
    Checking,
    Done,
    Failed { code: ErrorCode, rolled_back: bool },
    PuttingBack,
}

pub trait ProgressSink: Send + Sync {
    fn event(&self, event: ProgressEvent);
}

/// A sink that drops everything.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullSink;

impl ProgressSink for NullSink {
    fn event(&self, _event: ProgressEvent) {}
}

/// A sink that keeps every event, for tests and reports.
#[derive(Debug, Default)]
pub struct VecSink {
    events: std::sync::Mutex<Vec<ProgressEvent>>,
}

impl VecSink {
    pub fn events(&self) -> Vec<ProgressEvent> {
        self.events
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
}

impl ProgressSink for VecSink {
    fn event(&self, event: ProgressEvent) {
        self.events
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(event);
    }
}
