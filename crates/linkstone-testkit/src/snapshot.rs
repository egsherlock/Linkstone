//! Snapshots of a tree (names, sizes, hashes, which entries are links and to where) so a
//! test can assert "nothing was lost" and "the main was not modified".

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use linkstone_core::platform::{Fs, LinkOps, Native, Node};
use sha2::{Digest, Sha256};

/// One entry of a [`Snapshot`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Dir,
    File {
        len: u64,
        sha256: String,
    },
    /// A directory link (never followed), with its target as stored.
    Link {
        stored_target: OsString,
    },
    /// A Windows file symbolic link (on Unix every symlink is a [`Entry::Link`]).
    FileLink {
        stored_target: OsString,
    },
    /// Another reparse point.
    Other {
        tag: u32,
    },
}

/// Every entry under a root, keyed by path relative to it. Links are recorded, never
/// followed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snapshot {
    pub entries: BTreeMap<PathBuf, Entry>,
}

impl Snapshot {
    /// Take a snapshot of `root` (which must be a real folder) with the real platform.
    pub fn take(root: &Path) -> Self {
        let n = Native::default();
        let mut s = Snapshot::default();
        walk(&n, root, PathBuf::new(), &mut s, 0);
        s
    }

    /// Paths of entries that differ, appear or disappear between `self` and `after`.
    pub fn diff(&self, after: &Snapshot) -> Vec<String> {
        let mut out = Vec::new();
        for (p, e) in &self.entries {
            match after.entries.get(p) {
                None => out.push(format!("gone: {}", p.display())),
                Some(a) if a != e => out.push(format!("changed: {}", p.display())),
                _ => {}
            }
        }
        for p in after.entries.keys() {
            if !self.entries.contains_key(p) {
                out.push(format!("new: {}", p.display()));
            }
        }
        out
    }

    /// File contents as a multiset of (length, hash).
    pub fn contents(&self) -> HashMap<(u64, String), usize> {
        let mut m = HashMap::new();
        for e in self.entries.values() {
            if let Entry::File { len, sha256 } = e {
                *m.entry((*len, sha256.clone())).or_insert(0) += 1;
            }
        }
        m
    }

    /// File contents present in `self` but missing from `after` (counting duplicates).
    /// Empty means nothing was lost, wherever it was moved to.
    pub fn lost_in(&self, after: &Snapshot) -> Vec<(u64, String)> {
        let have = after.contents();
        let mut lost = Vec::new();
        for (k, n) in self.contents() {
            let m = have.get(&k).copied().unwrap_or(0);
            for _ in m..n {
                lost.push(k.clone());
            }
        }
        lost
    }

    /// Entries under `prefix`, re-keyed relative to it.
    pub fn subtree(&self, prefix: &Path) -> Snapshot {
        let entries = self
            .entries
            .iter()
            .filter_map(|(p, e)| {
                p.strip_prefix(prefix)
                    .ok()
                    .map(|r| (r.to_path_buf(), e.clone()))
            })
            .filter(|(p, _)| !p.as_os_str().is_empty())
            .collect();
        Snapshot { entries }
    }
}

/// Panic with a list if any file content of `before` is missing from `after`.
pub fn assert_nothing_lost(before: &Snapshot, after: &Snapshot) {
    let lost = before.lost_in(after);
    assert!(lost.is_empty(), "file contents lost: {lost:?}");
}

/// Panic with a list if the two snapshots differ.
pub fn assert_same(before: &Snapshot, after: &Snapshot) {
    let d = before.diff(after);
    assert!(d.is_empty(), "trees differ: {d:#?}");
}

fn walk(n: &Native, dir: &Path, rel: PathBuf, s: &mut Snapshot, depth: usize) {
    assert!(depth < 64, "snapshot too deep at {dir:?}");
    let entries = n
        .read_dir(dir)
        .unwrap_or_else(|e| panic!("snapshot read_dir {dir:?}: {e}"));
    for e in entries {
        let path = dir.join(&e.name);
        let r = rel.join(&e.name);
        let node = n
            .inspect(&path)
            .unwrap_or_else(|e| panic!("snapshot inspect {path:?}: {e}"));
        let entry = match node {
            Node::Directory { .. } => {
                s.entries.insert(r.clone(), Entry::Dir);
                walk(n, &path, r, s, depth + 1);
                continue;
            }
            Node::File { len, .. } => {
                let bytes = n
                    .read_file(&path)
                    .unwrap_or_else(|e| panic!("snapshot read {path:?}: {e}"));
                Entry::File {
                    len,
                    sha256: hex(&Sha256::digest(&bytes)),
                }
            }
            Node::DirLink(l) => Entry::Link {
                stored_target: l.stored_target,
            },
            Node::FileLink(l) => Entry::FileLink {
                stored_target: l.stored_target,
            },
            Node::OtherReparse { tag, .. } => Entry::Other { tag },
            Node::Absent | Node::Unreadable { .. } => {
                panic!("snapshot could not read {path:?}")
            }
        };
        s.entries.insert(r, entry);
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
