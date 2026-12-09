//! Linkstone's base layer. Pure Rust, no Tauri.
//!
//! The engine (`linkstone-engine`) and detection (`linkstone-scan`) crates build on this.
//! The authority for every rule here is `docs/FAILURE-MODES.md`; comments cite its IDs.
//! Everything that touches the disk goes through [`platform`]: the [`platform::Fs`]
//! wrapper for moves, writes, reads and removals, and [`platform::LinkOps`] for links.

// `forbid` cannot be lifted for one module, so unsafe code is denied crate-wide and
// allowed only in the two platform implementations (ARCHITECTURE 6.5).
#![deny(unsafe_code)]

pub mod classify;
pub mod error;
pub mod journal;
pub mod model;
pub mod platform;
pub mod restore;
pub mod walk;

pub use error::{CoreError, ErrorCode};
