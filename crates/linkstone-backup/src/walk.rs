//! Reading the source: list, facts, inspect. Never follows a link, never opens a file
//! (sizes come from the listing's facts; contents are read only by the copy itself).

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use linkstone_core::model::EncodedPath;
use linkstone_core::platform::{LinkInfo, LinkKind, Node};

use crate::{
    BackupPlan, LinkKindName, LinkRecord, LinkRole, Parts, PlannedEntry, SkipReason, Skipped, WTF,
};

pub(crate) fn walk(parts: &Parts<'_>, version: &Path, plan: &mut BackupPlan) {
    let wtf = version.join(WTF);
    dir(parts, version, &wtf, PathBuf::new(), plan, 0);
}

fn skip(plan: &mut BackupPlan, rel: &Path, reason: SkipReason) {
    plan.skipped.push(Skipped {
        path: EncodedPath::from(rel),
        reason,
    });
}

fn dir(
    parts: &Parts<'_>,
    version: &Path,
    abs: &Path,
    rel: PathBuf,
    plan: &mut BackupPlan,
    depth: usize,
) {
    if depth > 128 {
        skip(plan, &rel, SkipReason::PathTooLong);
        return;
    }
    let mut entries = match parts.fs.read_dir(abs) {
        Ok(e) => e,
        Err(e) => {
            skip(plan, &rel, SkipReason::Unreadable { code: e.code });
            return;
        }
    };
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    for e in entries {
        let path = abs.join(&e.name);
        let r = rel.join(&e.name);
        match parts.links.inspect(&path) {
            Ok(Node::Directory { .. }) => {
                let modified = parts.fs.file_info(&path).ok().and_then(|i| i.modified);
                plan.entries.push(PlannedEntry::Folder {
                    rel: r.clone(),
                    modified,
                });
                plan.folders += 1;
                dir(parts, version, &path, r, plan, depth + 1);
            }
            Ok(Node::File { len, .. }) => {
                if linkstone_core::platform::is_system_litter(&e.name) {
                    skip(plan, &r, SkipReason::SystemLitter);
                    continue;
                }
                if !is_plain_file(&path) {
                    skip(plan, &r, SkipReason::NotAPlainFile);
                    continue;
                }
                plan.entries.push(PlannedEntry::File { rel: r, len });
                plan.files += 1;
                plan.bytes += len;
            }
            Ok(Node::DirLink(l)) => plan.links.push(record(version, &r, &l, false)),
            Ok(Node::FileLink(l)) => plan.links.push(record(version, &r, &l, true)),
            Ok(Node::OtherReparse { tag, .. }) => skip(plan, &r, SkipReason::NotALink { tag }),
            Ok(Node::Unreadable { code }) => {
                skip(plan, &r, SkipReason::Unreadable { code: Some(code) })
            }
            Ok(Node::Absent) => skip(plan, &r, SkipReason::Vanished),
            Err(e) => skip(plan, &r, SkipReason::Unreadable { code: e.code }),
        }
    }
}

/// On Unix a socket, pipe or device reads as a file; it is never opened.
#[cfg(unix)]
fn is_plain_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
}

#[cfg(not(unix))]
fn is_plain_file(_path: &Path) -> bool {
    true
}

fn record(version: &Path, rel: &Path, l: &LinkInfo, file: bool) -> LinkRecord {
    let kind = match (file, l.kind) {
        (true, _) => LinkKindName::FileSymlink,
        (false, LinkKind::Junction) => LinkKindName::Junction,
        (false, LinkKind::Symlink { .. }) => LinkKindName::Symlink,
    };
    let target_in_version = l.target_path.as_deref().and_then(|t| inside(t, version));
    let role = role(rel, target_in_version.as_deref());
    LinkRecord {
        path: EncodedPath::from(rel),
        kind,
        stored_target: EncodedPath::from(l.stored_target.clone()),
        target_in_version: target_in_version.map(EncodedPath::from),
        resolves: l.resolves_to.is_ok() && l.target_is_dir != Some(false),
        role,
    }
}

fn names(p: &Path) -> Vec<OsString> {
    p.components()
        .filter_map(|c| match c {
            Component::Normal(n) => Some(n.to_os_string()),
            _ => None,
        })
        .collect()
}

fn same(a: &OsString, b: &str) -> bool {
    if cfg!(windows) {
        a.to_string_lossy().eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

/// `Account/A/SavedVariables` to `WTF/Account/B/SavedVariables`, or `Account/A` to
/// `WTF/Account/B`.
fn role(rel: &Path, target: Option<&Path>) -> LinkRole {
    let Some(t) = target else {
        return LinkRole::Other;
    };
    let r = names(rel);
    let t = names(t);
    let account = |v: &[OsString], wtf_first: bool| -> Option<(OsString, bool)> {
        let v = if wtf_first {
            if v.first().is_some_and(|f| same(f, WTF)) {
                &v[1..]
            } else {
                return None;
            }
        } else {
            v
        };
        match v {
            [acc, name] if same(acc, "Account") => Some((name.clone(), false)),
            [acc, name, sv] if same(acc, "Account") && same(sv, "SavedVariables") => {
                Some((name.clone(), true))
            }
            _ => None,
        }
    };
    match (account(&r, false), account(&t, true)) {
        (Some((a, true)), Some((b, true))) => LinkRole::AccountSettings {
            account: EncodedPath::from(a),
            target: EncodedPath::from(b),
        },
        (Some((a, false)), Some((b, false))) => LinkRole::AccountFolder {
            account: EncodedPath::from(a),
            target: EncodedPath::from(b),
        },
        _ => LinkRole::Other,
    }
}

/// `p` without a `\\?\` prefix, with `.` dropped and `..` taken lexically (a Unix link
/// with relative text resolves to `<link folder>/../<main>/...`).
fn lexical(p: &Path) -> PathBuf {
    let s = p.as_os_str().to_string_lossy();
    let trimmed = PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string());
    let mut out = PathBuf::new();
    for c in trimmed.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Components for comparison: see [`lexical`]; letters folded on Windows.
fn comparable(p: &Path) -> Vec<String> {
    lexical(p)
        .components()
        .map(|c| {
            let s = c.as_os_str().to_string_lossy().into_owned();
            if cfg!(windows) {
                s.to_ascii_lowercase()
            } else {
                s
            }
        })
        .collect()
}

/// `target` relative to `base` when it lies inside it, keeping `target`'s own spelling.
pub(crate) fn inside(target: &Path, base: &Path) -> Option<PathBuf> {
    let t = comparable(target);
    let b = comparable(base);
    if t.len() <= b.len() || t[..b.len()] != b[..] {
        return None;
    }
    let mut rel = PathBuf::new();
    for c in lexical(target).components().skip(b.len()) {
        rel.push(c.as_os_str());
    }
    Some(rel)
}

/// The same path, compared as [`inside`] compares.
pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    comparable(a) == comparable(b)
}
