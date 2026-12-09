//! Linkstone's detection side. Reads game files only: it never writes, renames or deletes
//! anything under a game folder. Its only write is the preferences file ([`settings`]) in
//! the folder the caller gives it. Every disk access goes through `linkstone-core`'s
//! platform layer.
//!
//! - [`product_db`]: Battle.net's `product.db` (the known fields only).
//! - [`detect`]: install roots, versions, accounts, licence names, characters, last played.
//! - [`links`]: each account's addon settings folder, K0-K9, against the main.
//! - [`history`]: what the journal says, read without the lock.
//! - [`propose`]: the suggested main, its warnings, and each account's default Include.
//! - [`checks`]: game running, drives, cloud folders, session, lock: the blockers.
//! - [`watch`]: the main's copied files by hash; copies changed back.
//! - [`status`]: every account's status and the version's card, from one evaluation.
//! - [`settings`]: the preferences file.
//! - [`report`]: the plain-text "Copy report".
//! - [`view`]: the serialisable types the interface reads.

#![forbid(unsafe_code)]

pub mod checks;
pub mod codes;
pub mod detect;
pub mod disk;
pub mod history;
pub mod links;
pub mod product_db;
pub mod propose;
pub mod report;
pub mod settings;
pub mod status;
pub mod view;
pub mod watch;

pub use codes::{Expansion, Playstyle, VersionCode};
pub use detect::{Locations, Scan, ScanOptions, scan};
