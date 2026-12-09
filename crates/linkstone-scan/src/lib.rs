//! Linkstone's detection side. Reads game files only: it never writes, renames or deletes
//! anything under a game folder. Its only write is the preferences file ([`settings`]) in
//! the folder the caller gives it.
//!
//! - [`product_db`]: Battle.net's `product.db` (the known fields only).
//! - [`detect`]: install roots, versions, accounts, licence names, characters, last played.
//! - [`propose`]: the suggested main, its warnings, and each account's default Include.
//! - [`settings`]: the preferences file.
//! - [`report`]: the plain-text "Copy report".
//! - [`view`]: the serialisable types the interface reads.

#![forbid(unsafe_code)]

pub mod codes;
pub mod detect;
mod fsread;
pub mod product_db;
pub mod propose;
pub mod report;
pub mod settings;
pub mod view;

pub use codes::{Expansion, Playstyle, VersionCode};
pub use detect::{Locations, Scan, ScanOptions, scan};
