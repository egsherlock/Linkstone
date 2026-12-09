//! A small folder walker over [`Fs::read_dir`] that never descends into a link, caps
//! depth and keeps a visited set of identities (EX-12, ARCHITECTURE 5 "Walking folders").

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::platform::{EntryKind, FileIdentity, Fs, PlatformError, PlatformErrorKind};

/// Deeper than any real settings folder; deeper means something is wrong.
pub const MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalkEntry {
    /// Path relative to the walk's root, built from names as enumerated.
    pub rel: PathBuf,
    pub kind: EntryKind,
    /// File size; 0 for folders and links.
    pub len: u64,
}

/// Every entry under `root` (not `root` itself), parents before children, in listing
/// order. Links are listed but never followed. Fails on the first unreadable folder.
pub fn walk(fs: &dyn Fs, root: &Path) -> Result<Vec<WalkEntry>, PlatformError> {
    let mut out = Vec::new();
    let mut visited: HashSet<FileIdentity> = HashSet::new();
    visited.insert(fs.file_info(root)?.identity);
    walk_into(fs, root, PathBuf::new(), 0, &mut visited, &mut out)?;
    Ok(out)
}

fn walk_into(
    fs: &dyn Fs,
    dir: &Path,
    rel: PathBuf,
    depth: usize,
    visited: &mut HashSet<FileIdentity>,
    out: &mut Vec<WalkEntry>,
) -> Result<(), PlatformError> {
    if depth >= MAX_DEPTH {
        return Err(PlatformError::new(
            "walk",
            Some(dir),
            PlatformErrorKind::LinkLoop,
            None,
        ));
    }
    for entry in fs.read_dir(dir)? {
        let child_rel = rel.join(&entry.name);
        out.push(WalkEntry {
            rel: child_rel.clone(),
            kind: entry.kind,
            len: entry.len,
        });
        if entry.kind == EntryKind::Directory {
            let child = dir.join(&entry.name);
            let id = fs.file_info(&child)?.identity;
            if visited.insert(id) {
                walk_into(fs, &child, child_rel, depth + 1, visited, out)?;
            }
        }
    }
    Ok(())
}

/// Totals for a walk: files (links count as files: they are content), bytes, folders.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub files: u64,
    pub bytes: u64,
    pub folders: u64,
    pub links: u64,
}

pub fn totals(entries: &[WalkEntry]) -> Totals {
    let mut t = Totals::default();
    for e in entries {
        match e.kind {
            EntryKind::Directory => t.folders += 1,
            EntryKind::File => {
                t.files += 1;
                t.bytes += e.len;
            }
            EntryKind::Link => {
                t.files += 1;
                t.links += 1;
            }
        }
    }
    t
}

/// Whether `e` is a file the system leaves behind ([`Fs::is_system_litter`], Finder's
/// `.DS_Store` on macOS): never content.
pub fn is_litter(fs: &dyn Fs, e: &WalkEntry) -> bool {
    e.kind == EntryKind::File && e.rel.file_name().is_some_and(|n| fs.is_system_litter(n))
}

/// [`totals`] without the system's litter ([`is_litter`]): what a decision, a count shown
/// to the user or a plan's fingerprint may depend on, so that Finder opening a folder
/// changes none of them. [`totals`] stays the bytes really on disk.
pub fn content_totals(fs: &dyn Fs, entries: &[WalkEntry]) -> Totals {
    let kept: Vec<WalkEntry> = entries
        .iter()
        .filter(|e| !is_litter(fs, e))
        .cloned()
        .collect();
    totals(&kept)
}
