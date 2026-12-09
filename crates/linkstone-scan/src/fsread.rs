//! Read-only folder listing that never follows a link. Any reparse point (junction,
//! symbolic link, cloud placeholder, mount point) or symlink is reported as `Link` and
//! never descended into (ARCHITECTURE 5 "Walking folders"; FAILURE-MODES EX-12, I-2).
//! Phase B replaces this with the core's platform layer, which reads the reparse tag.
//! Names stay `OsString` and paths are joined from names as enumerated.

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};

use jiff::Timestamp;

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

fn kind_of(meta: &std::fs::Metadata) -> Kind {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Kind::Link;
        }
    }
    let ft = meta.file_type();
    if ft.is_symlink() {
        Kind::Link
    } else if ft.is_dir() {
        Kind::Dir
    } else if ft.is_file() {
        Kind::File
    } else {
        Kind::Other
    }
}

/// What is at `path`, without following a link. `None` if it does not exist or cannot be read.
pub fn kind(path: &Path) -> Option<Kind> {
    std::fs::symlink_metadata(path).ok().map(|m| kind_of(&m))
}

/// The entries of a real folder. Errors (missing, unreadable) give an empty list.
pub fn list(dir: &Path) -> Vec<Entry> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in read.flatten() {
        let name = item.file_name();
        let path = dir.join(&name);
        let kind = std::fs::symlink_metadata(&path)
            .map(|m| kind_of(&m))
            .unwrap_or(Kind::Other);
        out.push(Entry { name, path, kind });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Last-write time of a plain file, never through a link.
pub fn file_mtime(path: &Path) -> Option<Timestamp> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if kind_of(&meta) != Kind::File {
        return None;
    }
    Timestamp::try_from(meta.modified().ok()?).ok()
}

pub fn file_len(path: &Path) -> Option<u64> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    (kind_of(&meta) == Kind::File).then_some(meta.len())
}

/// Reads a small plain file, refusing links and anything larger than `cap` bytes.
pub fn read_small(path: &Path, cap: u64) -> Option<Vec<u8>> {
    if kind(path)? != Kind::File {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(cap + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= cap).then_some(bytes)
}

/// As [`read_small`], decoded as text. Invalid UTF-8 is replaced; these are game text files
/// read for their content, never for a path.
pub fn read_text(path: &Path, cap: u64) -> Option<String> {
    let bytes = read_small(path, cap)?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Case-insensitive lookup of an entry by name.
pub fn find<'a>(entries: &'a [Entry], name: &str) -> Option<&'a Entry> {
    entries.iter().find(|e| {
        e.name
            .to_str()
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    })
}
