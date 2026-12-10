//! Test kit for Linkstone.
//!
//! - [`TestDir`] and [`Guard`]: a fresh `tempfile` folder per test; the kit panics before
//!   building or changing anything outside it (CLAUDE.md hard rules).
//! - [`FakeInstall`], [`Version`], [`Account`]: fake WoW install trees with the
//!   situations of FAILURE-MODES section 3 ready-made.
//! - [`FaultyPlatform`]: the real `Fs` and `LinkOps` with call counting, failure and
//!   crash injection; [`catch_crash`] turns a simulated crash into an `Err`.
//! - [`FakeClock`], [`FakeProcesses`]: fakes for the clock and the process probe.
//! - [`Snapshot`]: a tree's names, sizes, hashes and links, for "nothing was lost".
//! - `WinePrefix` (Unix only): a fake Wine prefix with drive letters and an install
//!   inside, for the Linux build, where the game runs through Wine.
//!
//! Runs on Windows, macOS and Linux, all three release targets. No real game folder,
//! Documents folder or user path is ever read or written.

pub mod fakes;
pub mod fault;
pub mod guard;
pub mod portable;
#[cfg(windows)]
pub mod raw;
pub mod snapshot;
pub mod tree;
#[cfg(unix)]
pub mod wine;

pub use fakes::{FakeClock, FakeProcesses};
pub use fault::{Call, Fault, FaultyPlatform, SimulatedCrash, Trigger, catch_crash, ops};
pub use guard::{Guard, TestDir};
pub use snapshot::{Entry, Snapshot, assert_nothing_lost, assert_same};
pub use tree::{ACCOUNT_FILES, ADDON_FILES, Account, FakeInstall, Version};
#[cfg(unix)]
pub use wine::{WinePrefix, WinePrefixBuilder};
