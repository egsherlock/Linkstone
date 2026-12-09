//! Describing what goes into a restore point, cheaply (first review L-4).
//!
//! Files are hashed with the core's streamed `Fs::hash_file`, and only when a run needs
//! the content (a manifest about to be written); a plan only needs names, sizes, times and
//! identities, which also make the fingerprint a stale plan is judged by. Links found
//! inside a folder are reported, never followed (second review N-1: they are taken out
//! before the folder moves, so a restore point never holds a link).

use std::path::Path;

use linkstone_core::CoreError;
use linkstone_core::model::EncodedPath;
use linkstone_core::platform::{EntryKind, Fs, LinkInfo, LinkOps, Node};
use linkstone_core::restore::{InnerLink, ItemKind, ManifestEntry, ManifestItem};
use linkstone_core::walk;

/// A link found inside an item.
#[derive(Debug, Clone)]
pub(crate) struct Inside {
    /// Relative to the item.
    pub rel: EncodedPath,
    pub info: LinkInfo,
    /// A directory link (removable through its own handle). A file symbolic link is not.
    pub dir_link: bool,
}

impl Inside {
    pub fn inner(&self, item: &EncodedPath) -> InnerLink {
        InnerLink {
            item: item.clone(),
            path: self.rel.clone(),
            kind: self.info.kind,
            stored_target: EncodedPath::new(&self.info.stored_target),
            print_name: self.info.print_name.as_ref().map(EncodedPath::new),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Described {
    pub item: ManifestItem,
    pub inside: Vec<Inside>,
    /// Names, sizes, times and identities: what a stale plan is judged by.
    pub fingerprint: Vec<String>,
}

/// Count, and with `hash` also hash, a folder or file. The item itself must not be a
/// link; anything inside that is neither a plain file, a folder nor a link is refused.
pub(crate) fn describe(
    fs: &dyn Fs,
    links: &dyn LinkOps,
    path: &Path,
    original: EncodedPath,
    label: String,
    hash: bool,
) -> Result<Described, CoreError> {
    let info = fs.file_info(path)?;
    if info.is_link {
        return Err(CoreError::Unexpected {
            what: format!("a link cannot go into a restore point: {}", path.display()),
        });
    }
    let mut entries = Vec::new();
    let mut inside = Vec::new();
    let mut fingerprint = Vec::new();
    let mut add_file = |rel: EncodedPath, at: &Path| -> Result<(), CoreError> {
        let fi = fs.file_info(at)?;
        let sha = if hash {
            fs.hash_file(at)?.sha256
        } else {
            String::new()
        };
        fingerprint.push(format!(
            "f {:?} {} {:?} {}",
            rel, fi.len, fi.modified, fi.identity
        ));
        entries.push(ManifestEntry {
            path: rel,
            bytes: fi.len,
            sha256: sha,
        });
        Ok(())
    };
    let kind = if info.is_dir {
        for e in walk::walk(fs, path)? {
            let at = path.join(&e.rel);
            match e.kind {
                EntryKind::Directory => {}
                // Finder's .DS_Store (macOS) is not settings: never counted or hashed,
                // so Finder opening a folder cannot make a backup look partly missing or
                // a plan look stale. It still moves with its folder.
                EntryKind::File
                    if e.rel
                        .file_name()
                        .is_some_and(linkstone_core::platform::is_system_litter) => {}
                EntryKind::File => add_file(EncodedPath::from(e.rel), &at)?,
                EntryKind::Link => match links.inspect(&at)? {
                    Node::DirLink(l) => inside.push(Inside {
                        rel: EncodedPath::from(e.rel),
                        info: l,
                        dir_link: true,
                    }),
                    Node::FileLink(l) => inside.push(Inside {
                        rel: EncodedPath::from(e.rel),
                        info: l,
                        dir_link: false,
                    }),
                    other => {
                        return Err(CoreError::Unexpected {
                            what: format!(
                                "not a plain file, folder or link inside: {} ({other:?})",
                                at.display()
                            ),
                        });
                    }
                },
            }
        }
        ItemKind::Folder
    } else {
        add_file(EncodedPath::new(""), path)?;
        ItemKind::File
    };
    for l in &inside {
        fingerprint.push(format!("l {:?} {:?}", l.rel, l.info.stored_target));
    }
    Ok(Described {
        item: ManifestItem {
            original,
            kind,
            label,
            files: entries.len() as u64,
            bytes: entries.iter().map(|e| e.bytes).sum(),
            entries,
        },
        inside,
        fingerprint,
    })
}
