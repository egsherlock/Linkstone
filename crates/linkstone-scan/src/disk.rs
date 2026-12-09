//! Read-only access to the disk through the core's platform layer: listings come from
//! [`Fs::read_dir`], which never follows a link, and "what is at this path" from
//! [`LinkOps::inspect`] (FAILURE-MODES section 2 raw facts). Any link or reparse point is
//! reported as [`Kind::Link`] and never descended into (EX-12, I-2). Names stay `OsString`
//! and paths are joined from names as enumerated (I-10).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use linkstone_core::platform::{EntryKind, Fs, LinkOps, Node, Platform};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Dir,
    File,
    Link,
    Other,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: OsString,
    pub path: PathBuf,
    pub kind: Kind,
}

/// The two platform services detection reads through.
#[derive(Clone, Copy)]
pub struct Disk<'a> {
    pub fs: &'a dyn Fs,
    pub links: &'a dyn LinkOps,
}

impl<'a> Disk<'a> {
    pub fn new(platform: &'a Platform) -> Self {
        Disk {
            fs: platform.fs.as_ref(),
            links: platform.links.as_ref(),
        }
    }

    /// What is at `path`, without following it. `None` if absent or unreadable.
    pub fn kind(&self, path: &Path) -> Option<Kind> {
        match self.links.inspect(path).ok()? {
            Node::Absent => None,
            Node::Directory { .. } => Some(Kind::Dir),
            Node::File { .. } => Some(Kind::File),
            Node::DirLink(_) | Node::FileLink(_) | Node::OtherReparse { .. } => Some(Kind::Link),
            Node::Unreadable { .. } => Some(Kind::Other),
        }
    }

    /// The entries of a folder, by name. Errors (missing, unreadable, a link) give none.
    pub fn list(&self, dir: &Path) -> Vec<Entry> {
        let Ok(entries) = self.fs.read_dir(dir) else {
            return Vec::new();
        };
        let mut out: Vec<Entry> = entries
            .into_iter()
            .map(|e| Entry {
                path: dir.join(&e.name),
                kind: match e.kind {
                    EntryKind::Directory => Kind::Dir,
                    EntryKind::File => Kind::File,
                    EntryKind::Link => Kind::Link,
                },
                name: e.name,
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// Last-write time of a plain file, never through a link.
    pub fn file_mtime(&self, path: &Path) -> Option<Timestamp> {
        let info = self.fs.file_info(path).ok()?;
        if info.is_dir || info.is_link {
            return None;
        }
        info.modified
    }

    pub fn file_len(&self, path: &Path) -> Option<u64> {
        let info = self.fs.file_info(path).ok()?;
        (!info.is_dir && !info.is_link).then_some(info.len)
    }

    /// Reads a plain file no larger than `cap` bytes; links and larger files give `None`.
    pub fn read_small(&self, path: &Path, cap: u64) -> Option<Vec<u8>> {
        if self.file_len(path)? > cap {
            return None;
        }
        let bytes = self.fs.read_file(path).ok()?;
        (bytes.len() as u64 <= cap).then_some(bytes)
    }

    /// As [`Disk::read_small`], decoded as text. Invalid UTF-8 is replaced; these are game
    /// text files read for their content, never for a path.
    pub fn read_text(&self, path: &Path, cap: u64) -> Option<String> {
        let bytes = self.read_small(path, cap)?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// Case-insensitive lookup of an entry by name.
pub fn find<'e>(entries: &'e [Entry], name: &str) -> Option<&'e Entry> {
    entries.iter().find(|e| {
        e.name
            .to_str()
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    })
}
