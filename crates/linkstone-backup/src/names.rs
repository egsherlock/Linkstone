//! The backup folder's names: "Linkstone backup - <label> - <date and time>", made unique,
//! first with " (unfinished)" on the end.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use linkstone_core::platform::{FileIdentity, Node, PlatformError, PlatformErrorKind};

use crate::Parts;

const UNFINISHED: &str = " (unfinished)";
const TRIES: u32 = 1000;

/// A label safe in a folder name on every system: characters Windows refuses become
/// `-`, and no trailing dot or space.
fn clean_label(label: &str) -> String {
    let s: String = label
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let s = s.trim().trim_end_matches(['.', ' ']).to_string();
    if s.is_empty() {
        "World of Warcraft".into()
    } else {
        s
    }
}

/// "Linkstone backup - Retail - 2026-12-09 14.03.27", in the PC's own time zone.
pub(crate) fn base_name(label: &str, at: Timestamp) -> String {
    let local = at.to_zoned_datetime(jiff::tz::TimeZone::system());
    format!(
        "Linkstone backup - {} - {}",
        clean_label(label),
        local.strftime("%Y-%m-%d %H.%M.%S")
    )
}

fn numbered(base: &str, n: u32) -> String {
    if n == 1 {
        base.to_string()
    } else {
        format!("{base} ({n})")
    }
}

/// Make the new "(unfinished)" folder, under a name whose final form does not exist
/// either. Never reuses a folder: "already exists" moves on to the next number.
pub(crate) fn make_unfinished(
    parts: &Parts<'_>,
    parent: &Path,
    base: &str,
) -> Result<(PathBuf, OsString, FileIdentity), PlatformError> {
    for n in 1..=TRIES {
        let name = numbered(base, n);
        let fin = parent.join(&name);
        if !matches!(parts.links.inspect(&fin), Ok(Node::Absent)) {
            continue;
        }
        let unfinished = parent.join(format!("{name}{UNFINISHED}"));
        match parts.fs.create_dir(&unfinished) {
            Ok(id) => return Ok((unfinished, OsString::from(name), id)),
            Err(e) if e.kind == PlatformErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(PlatformError::new(
        "create_dir",
        Some(parent),
        PlatformErrorKind::AlreadyExists,
        None,
    ))
}

/// Rename to the final name, never replacing anything: if the name was taken meanwhile,
/// the next number.
pub(crate) fn finalise(
    parts: &Parts<'_>,
    parent: &Path,
    unfinished: &Path,
    name: &OsString,
) -> Result<PathBuf, PlatformError> {
    let base = name.to_string_lossy().into_owned();
    let mut last = None;
    for n in 1..=TRIES {
        let fin = if n == 1 {
            parent.join(name)
        } else {
            parent.join(numbered(&base, n))
        };
        match parts.fs.move_exclusive(unfinished, &fin) {
            Ok(()) => return Ok(fin),
            Err(e) if e.kind == PlatformErrorKind::AlreadyExists => last = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(last.unwrap_or_else(|| {
        PlatformError::new(
            "move_exclusive",
            Some(unfinished),
            PlatformErrorKind::Other,
            None,
        )
    }))
}

/// Over the limits of the destination: a name over 255 units, or the whole path over
/// what the OS accepts (32,000 UTF-16 units on Windows with `\\?\`, 4,096 bytes on Unix).
pub(crate) fn too_long(abs: &Path, rel: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        rel.iter().any(|c| c.encode_wide().count() > 255)
            || abs.as_os_str().encode_wide().count() > 32_000
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        rel.iter().any(|c| c.as_bytes().len() > 255) || abs.as_os_str().as_bytes().len() > 4_000
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (abs, rel);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_cleaned() {
        assert_eq!(clean_label("Retail"), "Retail");
        assert_eq!(clean_label("a:b/c?. "), "a-b-c-");
        assert_eq!(clean_label("  "), "World of Warcraft");
        assert_eq!(numbered("x", 1), "x");
        assert_eq!(numbered("x", 3), "x (3)");
    }
}
