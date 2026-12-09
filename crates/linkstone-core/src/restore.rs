//! Restore points (FAILURE-MODES section 4 "Where things live", EX-19, EX-20, EX-21,
//! AP-04, UN-09).
//!
//! `<version>\Linkstone\restore-points\<yyyymmdd-hhmmss>-<random>\` holds
//! `manifest.json`, `How to put this back.txt` and a `files` folder that mirrors the
//! version folder: an account's settings folder moved in from
//! `WTF\Account\<account>\SavedVariables` sits at `files\WTF\Account\<account>\SavedVariables`.
//! Restore points never contain links; a link being replaced is removed and its target
//! written into the manifest. Nothing in this module deletes a restore point, ever.

use std::ffi::OsString;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::CoreError;
use crate::journal::LINKSTONE_DIR;
use crate::model::{EncodedPath, OpId};
use crate::platform::{
    EntryKind, FileIdentity, Fs, Identity, LinkKind, LinkOps, Node, PlatformErrorKind,
};
use crate::walk;

pub const RESTORE_POINTS_DIR: &str = "restore-points";
pub const MANIFEST_FILE: &str = "manifest.json";
pub const HOW_TO_FILE: &str = "How to put this back.txt";
pub const FILES_DIR: &str = "files";
pub const MANIFEST_VERSION: u32 = 1;

/// `<yyyymmdd-hhmmss>-<8 hex>`; the time is UTC and only for people: order comes from the
/// journal (CR-06), and the random part keeps names unique.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RestorePointId(String);

impl RestorePointId {
    pub fn new(at: jiff::Timestamp, random: u32) -> Self {
        let t = at.to_zoned_datetime(jiff::tz::TimeZone::UTC);
        Self(format!(
            "{:04}{:02}{:02}-{:02}{:02}{:02}-{:08x}",
            t.year(),
            t.month(),
            t.day(),
            t.hour(),
            t.minute(),
            t.second(),
            random
        ))
    }

    /// A fresh ID with a random suffix.
    pub fn generate(at: jiff::Timestamp) -> Self {
        let r = uuid::Uuid::new_v4().as_u128() as u32;
        Self::new(at, r)
    }

    /// Accepts only the exact format.
    pub fn parse(text: &str) -> Option<Self> {
        let b = text.as_bytes();
        let ok = b.len() == 24
            && b[..8].iter().all(u8::is_ascii_digit)
            && b[8] == b'-'
            && b[9..15].iter().all(u8::is_ascii_digit)
            && b[15] == b'-'
            && b[16..]
                .iter()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c));
        ok.then(|| Self(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RestorePointId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemKind {
    Folder,
    File,
}

/// One file inside an item, for the partial check (EX-20) and bring back's verify.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestEntry {
    /// Relative to the item (empty for a single-file item).
    pub path: EncodedPath,
    pub bytes: u64,
    pub sha256: String,
}

/// One thing kept in the restore point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestItem {
    /// Where it came from, relative to the version folder (UN-09), e.g.
    /// `WTF\Account\123#2\SavedVariables`. It is stored at `files\<original>` here.
    pub original: EncodedPath,
    pub kind: ItemKind,
    /// Player wording for the text file, e.g. "WoW2's addon settings".
    pub label: String,
    pub files: u64,
    pub bytes: u64,
    pub entries: Vec<ManifestEntry>,
}

/// A link that was removed rather than kept (restore points never hold links).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovedLinkNote {
    /// Where the link was, relative to the version folder.
    pub at: EncodedPath,
    /// Its target exactly as stored, so it can be re-created (section 4).
    pub stored_target: EncodedPath,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub v: u32,
    pub id: RestorePointId,
    pub op: OpId,
    /// UTC, RFC 3339.
    pub created: String,
    /// Player wording, e.g. "Addon settings WoW2 saved while sharing was off".
    pub label: String,
    /// How the version is named to players, e.g. "Retail".
    pub version_name: String,
    /// The version folder's own name, e.g. `_retail_`.
    pub version_folder: EncodedPath,
    /// Battle.net product code, e.g. `wow` (UN-09), when known.
    pub product: Option<String>,
    pub items: Vec<ManifestItem>,
    pub removed_links: Vec<RemovedLinkNote>,
}

impl Manifest {
    pub fn total_files(&self) -> u64 {
        self.items.iter().map(|i| i.files).sum()
    }
    pub fn total_bytes(&self) -> u64 {
        self.items.iter().map(|i| i.bytes).sum()
    }
}

/// Hash and count a folder or file that is about to be moved in, for its manifest item.
/// Links inside a folder are not followed and are refused: restore points never contain
/// links (section 4), so the engine must deal with them first.
pub fn describe(
    fs: &dyn Fs,
    path: &Path,
    original: EncodedPath,
    label: impl Into<String>,
) -> Result<ManifestItem, CoreError> {
    let info = fs.file_info(path)?;
    if info.is_link {
        return Err(CoreError::Unexpected {
            what: format!("a link cannot go into a restore point: {}", path.display()),
        });
    }
    let mut entries = Vec::new();
    let kind = if info.is_dir {
        for e in walk::walk(fs, path)?.into_iter().filter(|e| {
            !e.rel
                .file_name()
                .is_some_and(crate::platform::is_system_litter)
        }) {
            match e.kind {
                EntryKind::Directory => {}
                EntryKind::Link => {
                    return Err(CoreError::Unexpected {
                        what: format!(
                            "a link inside cannot go into a restore point: {}",
                            path.join(&e.rel).display()
                        ),
                    });
                }
                EntryKind::File => {
                    let bytes = fs.read_file(&path.join(&e.rel))?;
                    entries.push(ManifestEntry {
                        path: EncodedPath::from(e.rel),
                        bytes: bytes.len() as u64,
                        sha256: sha256_hex(&bytes),
                    });
                }
            }
        }
        ItemKind::Folder
    } else {
        let bytes = fs.read_file(path)?;
        entries.push(ManifestEntry {
            path: EncodedPath::new(""),
            bytes: bytes.len() as u64,
            sha256: sha256_hex(&bytes),
        });
        ItemKind::File
    };
    Ok(ManifestItem {
        original,
        kind,
        label: label.into(),
        files: entries.len() as u64,
        bytes: entries.iter().map(|e| e.bytes).sum(),
        entries,
    })
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut s = String::with_capacity(64);
    for b in digest.iter() {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// A restore point that exists on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestorePoint {
    pub id: RestorePointId,
    pub path: PathBuf,
    /// Identity of the restore point folder, for the journal.
    pub identity: FileIdentity,
}

impl RestorePoint {
    /// Where an item with this `original` path is stored.
    pub fn stored_path(&self, original: &Path) -> PathBuf {
        self.path.join(FILES_DIR).join(original)
    }
}

/// How hard [`Store::check_with`] looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckDepth {
    /// Every file present with its recorded size (the History list).
    Sizes,
    /// Every file's SHA-256 equal to the manifest's, every link's stored target exact.
    Content,
}

/// `links.json`: links found inside the items of a restore point. Kept as links (moved
/// with their folder, never followed, never counted or hashed) so a settings folder that
/// holds links can still be backed up.
pub const LINKS_FILE: &str = "links.json";

/// A link inside an item, recorded as it was stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InnerLink {
    /// The item it belongs to: its [`ManifestItem::original`].
    pub item: EncodedPath,
    /// Where it is inside the item.
    pub path: EncodedPath,
    pub kind: LinkKind,
    /// Exactly as stored, for [`LinkOps::recreate_dir_link`] and the exact check.
    pub stored_target: EncodedPath,
    pub print_name: Option<EncodedPath>,
}

/// The contents of `links.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkList {
    pub v: u32,
    pub id: RestorePointId,
    pub links: Vec<InnerLink>,
}

enum LinkListRead {
    Absent,
    Found(Vec<InnerLink>),
    Damaged(String),
}

fn read_link_list(
    fs: &dyn Fs,
    point_dir: &Path,
    id: &RestorePointId,
) -> Result<LinkListRead, CoreError> {
    let bytes = match fs.read_own_file(&point_dir.join(LINKS_FILE)) {
        Ok(b) => b,
        Err(e) if e.kind == PlatformErrorKind::NotFound => return Ok(LinkListRead::Absent),
        Err(e) => return Err(e.into()),
    };
    Ok(match serde_json::from_slice::<LinkList>(&bytes) {
        Ok(l) if &l.id == id => LinkListRead::Found(l.links),
        Ok(l) => LinkListRead::Damaged(format!("links.json names {}", l.id)),
        Err(e) => LinkListRead::Damaged(format!("links.json: {e}")),
    })
}

/// As [`describe`], but a link inside the folder is recorded as a link instead of being
/// refused: never followed, its contents never counted or hashed, its stored target
/// kept exactly. Anything else that is not a plain file or folder (a cloud placeholder,
/// another reparse point) is still refused. The item itself must not be a link.
pub fn describe_keeping_links(
    fs: &dyn Fs,
    links: &dyn LinkOps,
    path: &Path,
    original: EncodedPath,
    label: impl Into<String>,
) -> Result<(ManifestItem, Vec<InnerLink>), CoreError> {
    let info = fs.file_info(path)?;
    if info.is_link {
        return Err(CoreError::Unexpected {
            what: format!("a link cannot go into a restore point: {}", path.display()),
        });
    }
    if !info.is_dir {
        return Ok((describe(fs, path, original, label)?, Vec::new()));
    }
    let mut entries = Vec::new();
    let mut inner = Vec::new();
    for e in walk::walk(fs, path)?.into_iter().filter(|e| {
        !e.rel
            .file_name()
            .is_some_and(crate::platform::is_system_litter)
    }) {
        let at = path.join(&e.rel);
        match e.kind {
            EntryKind::Directory => {}
            EntryKind::File => {
                let bytes = fs.read_file(&at)?;
                entries.push(ManifestEntry {
                    path: EncodedPath::from(e.rel),
                    bytes: bytes.len() as u64,
                    sha256: sha256_hex(&bytes),
                });
            }
            EntryKind::Link => match links.inspect(&at)? {
                Node::DirLink(l) | Node::FileLink(l) => inner.push(InnerLink {
                    item: original.clone(),
                    path: EncodedPath::from(e.rel),
                    kind: l.kind,
                    stored_target: EncodedPath::new(&l.stored_target),
                    print_name: l.print_name.map(EncodedPath::from),
                }),
                other => {
                    return Err(CoreError::Unexpected {
                        what: format!(
                            "not a plain file, folder or link inside a restore item: {} ({other:?})",
                            at.display()
                        ),
                    });
                }
            },
        }
    }
    Ok((
        ManifestItem {
            original,
            kind: ItemKind::Folder,
            label: label.into(),
            files: entries.len() as u64,
            bytes: entries.iter().map(|e| e.bytes).sum(),
            entries,
        },
        inner,
    ))
}

/// [`how_to_text`] plus a paragraph naming the links kept inside the items.
pub fn how_to_text_with_links(m: &Manifest, inner: &[InnerLink]) -> String {
    let mut t = how_to_text(m);
    if !inner.is_empty() {
        t.push_str(
            "\r\nSome folders inside were shared from elsewhere. They were moved here as they\r\n",
        );
        t.push_str("were, still pointing at the same places, which were not changed:\r\n");
        for l in inner {
            t.push_str(&format!(
                "  - {}{}{} points at {}\r\n",
                l.item.display_lossy(),
                std::path::MAIN_SEPARATOR,
                l.path.display_lossy(),
                l.stored_target.display_lossy()
            ));
        }
    }
    t
}

/// What a lookup found (EX-19, EX-20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    /// Every entry present with its recorded size.
    Complete(Manifest),
    /// Some entries missing or a different size.
    Partial {
        manifest: Manifest,
        have: u64,
        total: u64,
    },
    /// No folder with that ID.
    Missing,
    /// The folder exists but its manifest is unreadable or names another ID. Never
    /// repaired (EX-19).
    ManifestDamaged { reason: String },
    /// A manifest written by a newer Linkstone (CR-07).
    Newer { found: u32 },
}

/// The restore points of one version folder.
#[derive(Debug, Clone)]
pub struct Store {
    version_dir: PathBuf,
    root: PathBuf,
}

impl Store {
    /// The store for `version_dir`; nothing is checked or created.
    pub fn new(version_dir: &Path) -> Self {
        Self {
            version_dir: version_dir.to_path_buf(),
            root: version_dir.join(LINKSTONE_DIR).join(RESTORE_POINTS_DIR),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn version_dir(&self) -> &Path {
        &self.version_dir
    }

    /// `<version>\Linkstone`.
    pub fn linkstone_dir(&self) -> PathBuf {
        self.version_dir.join(LINKSTONE_DIR)
    }

    /// Create `Linkstone` and `restore-points` if absent, then require that both are
    /// plain folders on the version folder's volume (EX-21). A link or another volume
    /// means [`CoreError::RestorePointsMoved`]; restore points already there stay
    /// readable through [`Store::check`].
    pub fn prepare(
        &self,
        fs: &dyn Fs,
        identity: &dyn Identity,
        links: &dyn LinkOps,
    ) -> Result<(), CoreError> {
        for dir in [self.linkstone_dir(), self.root.clone()] {
            match links.inspect(&dir)? {
                Node::Absent => {
                    fs.create_dir(&dir)?;
                }
                Node::Directory { .. } => {}
                _ => return Err(CoreError::RestorePointsMoved),
            }
        }
        identity
            .require_real_components(&self.root, &self.version_dir)
            .map_err(|e| match e.kind {
                PlatformErrorKind::ComponentIsLink { .. }
                | PlatformErrorKind::ComponentNotDirectory { .. } => CoreError::RestorePointsMoved,
                _ => e.into(),
            })?;
        let here = identity.identity(&self.version_dir)?;
        let there = identity.identity(&self.root)?;
        if here.volume != there.volume {
            return Err(CoreError::RestorePointsMoved);
        }
        Ok(())
    }

    /// Make the restore point folder, its `files` folder, `manifest.json` and
    /// `How to put this back.txt` (section 4 S1). The folder name must not exist.
    pub fn create(&self, fs: &dyn Fs, manifest: &Manifest) -> Result<RestorePoint, CoreError> {
        let path = self.root.join(manifest.id.as_str());
        let identity = fs.create_dir(&path)?;
        fs.create_dir(&path.join(FILES_DIR))?;
        fs.write_new_file(&path.join(MANIFEST_FILE), &manifest_bytes(manifest)?)?;
        fs.write_new_file(&path.join(HOW_TO_FILE), how_to_text(manifest).as_bytes())?;
        Ok(RestorePoint {
            id: manifest.id.clone(),
            path,
            identity,
        })
    }

    /// Create the folders under `files` that `original`'s parent needs, so the engine can
    /// then move the item to [`RestorePoint::stored_path`] with an exclusive move.
    /// Returns the stored path.
    pub fn prepare_item(
        &self,
        fs: &dyn Fs,
        links: &dyn LinkOps,
        point: &RestorePoint,
        original: &Path,
    ) -> Result<PathBuf, CoreError> {
        let mut dir = point.path.join(FILES_DIR);
        let parents: Vec<Component> = match original.parent() {
            Some(p) => p.components().collect(),
            None => Vec::new(),
        };
        for c in parents {
            let Component::Normal(name) = c else {
                return Err(CoreError::Unexpected {
                    what: format!("restore item path is not plain: {}", original.display()),
                });
            };
            dir.push(name);
            match links.inspect(&dir)? {
                Node::Absent => {
                    fs.create_dir(&dir)?;
                }
                Node::Directory { .. } => {}
                _ => {
                    return Err(CoreError::Unexpected {
                        what: format!("not a folder inside a restore point: {}", dir.display()),
                    });
                }
            }
        }
        Ok(point.stored_path(original))
    }

    /// Replace the manifest (temp file, then the one deliberate replace), for an
    /// operation that adds items after creating the restore point.
    pub fn update_manifest(
        &self,
        fs: &dyn Fs,
        point: &RestorePoint,
        manifest: &Manifest,
    ) -> Result<(), CoreError> {
        if manifest.id != point.id {
            return Err(CoreError::Unexpected {
                what: "manifest belongs to another restore point".into(),
            });
        }
        let mut temp_name = OsString::from(MANIFEST_FILE);
        temp_name.push(format!(".linkstone-{}.tmp", manifest.op));
        let temp = point.path.join(temp_name);
        fs.write_new_file(&temp, &manifest_bytes(manifest)?)?;
        fs.replace_file(&temp, &point.path.join(MANIFEST_FILE))?;
        Ok(())
    }

    /// Look a restore point up by ID and check it against its own manifest (EX-19,
    /// EX-20) by file sizes, and that every link recorded in `links.json` is still a
    /// link. Cheap enough for the History list. Never changes anything.
    pub fn check(&self, fs: &dyn Fs, id: &RestorePointId) -> Result<Check, CoreError> {
        self.check_inner(fs, None, id, CheckDepth::Sizes)
    }

    /// As [`Store::check`], with a choice of depth: [`CheckDepth::Content`] reads every
    /// file and compares its SHA-256 with the manifest, and checks each recorded link's
    /// stored target exactly (never following it). For bring back's verify and "Check my
    /// files". Never changes anything.
    pub fn check_with(
        &self,
        fs: &dyn Fs,
        links: &dyn LinkOps,
        id: &RestorePointId,
        depth: CheckDepth,
    ) -> Result<Check, CoreError> {
        self.check_inner(fs, Some(links), id, depth)
    }

    /// The links recorded inside this restore point's items (`links.json`); empty when
    /// there is none. Never followed, never counted as content.
    pub fn links(&self, fs: &dyn Fs, id: &RestorePointId) -> Result<Vec<InnerLink>, CoreError> {
        match read_link_list(fs, &self.root.join(id.as_str()), id)? {
            LinkListRead::Absent => Ok(Vec::new()),
            LinkListRead::Found(l) => Ok(l),
            LinkListRead::Damaged(reason) => Err(CoreError::Encoding {
                what: "links.json",
                detail: reason,
            }),
        }
    }

    /// As [`Store::create`], also writing `links.json` with the links found inside the
    /// items by [`describe_keeping_links`], and naming them in the text file.
    pub fn create_with_links(
        &self,
        fs: &dyn Fs,
        manifest: &Manifest,
        inner: &[InnerLink],
    ) -> Result<RestorePoint, CoreError> {
        let path = self.root.join(manifest.id.as_str());
        let identity = fs.create_dir(&path)?;
        fs.create_dir(&path.join(FILES_DIR))?;
        fs.write_new_file(&path.join(MANIFEST_FILE), &manifest_bytes(manifest)?)?;
        if !inner.is_empty() {
            let list = LinkList {
                v: MANIFEST_VERSION,
                id: manifest.id.clone(),
                links: inner.to_vec(),
            };
            let bytes = serde_json::to_vec_pretty(&list).map_err(|e| CoreError::Encoding {
                what: "links.json",
                detail: e.to_string(),
            })?;
            fs.write_new_file(&path.join(LINKS_FILE), &bytes)?;
        }
        fs.write_new_file(
            &path.join(HOW_TO_FILE),
            how_to_text_with_links(manifest, inner).as_bytes(),
        )?;
        Ok(RestorePoint {
            id: manifest.id.clone(),
            path,
            identity,
        })
    }

    fn check_inner(
        &self,
        fs: &dyn Fs,
        links: Option<&dyn LinkOps>,
        id: &RestorePointId,
        depth: CheckDepth,
    ) -> Result<Check, CoreError> {
        let path = self.root.join(id.as_str());
        match fs.file_info(&path) {
            Ok(info) if info.is_dir && !info.is_link => {}
            Ok(_) => {
                return Ok(Check::ManifestDamaged {
                    reason: "not a plain folder".into(),
                });
            }
            Err(e) if e.kind == PlatformErrorKind::NotFound => return Ok(Check::Missing),
            Err(e) => return Err(e.into()),
        }
        let bytes = match fs.read_own_file(&path.join(MANIFEST_FILE)) {
            Ok(b) => b,
            Err(e) if e.kind == PlatformErrorKind::NotFound => {
                return Ok(Check::ManifestDamaged {
                    reason: "manifest.json is missing".into(),
                });
            }
            Err(e) => return Err(e.into()),
        };
        let value: serde_json::Value = match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(e) => {
                return Ok(Check::ManifestDamaged {
                    reason: e.to_string(),
                });
            }
        };
        if let Some(v) = value.get("v").and_then(serde_json::Value::as_u64)
            && v > u64::from(MANIFEST_VERSION)
        {
            return Ok(Check::Newer {
                found: u32::try_from(v).unwrap_or(u32::MAX),
            });
        }
        let manifest: Manifest = match serde_json::from_value(value) {
            Ok(m) => m,
            Err(e) => {
                return Ok(Check::ManifestDamaged {
                    reason: e.to_string(),
                });
            }
        };
        if &manifest.id != id {
            return Ok(Check::ManifestDamaged {
                reason: format!("manifest names {}", manifest.id),
            });
        }
        let point = RestorePoint {
            id: id.clone(),
            path: path.clone(),
            identity: fs.file_info(&path)?.identity,
        };
        let mut have = 0u64;
        let mut total = 0u64;
        for item in &manifest.items {
            let stored = point.stored_path(item.original.as_path());
            for entry in &item.entries {
                total += 1;
                let p = if entry.path.as_os_str().is_empty() {
                    stored.clone()
                } else {
                    stored.join(entry.path.as_path())
                };
                let size_ok = matches!(
                    fs.file_info(&p),
                    Ok(info) if !info.is_dir && !info.is_link && info.len == entry.bytes
                );
                let ok = size_ok
                    && match depth {
                        CheckDepth::Sizes => true,
                        CheckDepth::Content => fs
                            .read_file(&p)
                            .is_ok_and(|b| sha256_hex(&b) == entry.sha256),
                    };
                if ok {
                    have += 1;
                }
            }
        }
        let inner = match read_link_list(fs, &path, id)? {
            LinkListRead::Absent => Vec::new(),
            LinkListRead::Found(l) => l,
            LinkListRead::Damaged(reason) => return Ok(Check::ManifestDamaged { reason }),
        };
        for l in &inner {
            total += 1;
            let at = point.stored_path(l.item.as_path()).join(l.path.as_path());
            let ok = match links {
                Some(ops) => matches!(
                    ops.inspect(&at),
                    Ok(Node::DirLink(info) | Node::FileLink(info))
                        if info.stored_target.as_os_str() == l.stored_target.as_os_str()
                ),
                None => fs.file_info(&at).is_ok_and(|i| i.is_link),
            };
            if ok {
                have += 1;
            }
        }
        Ok(if have == total {
            Check::Complete(manifest)
        } else {
            Check::Partial {
                manifest,
                have,
                total,
            }
        })
    }

    /// Every folder under `restore-points` whose name is a restore point ID, sorted by
    /// name. Other names are ignored.
    pub fn list(&self, fs: &dyn Fs) -> Result<Vec<RestorePointId>, CoreError> {
        let entries = match fs.read_dir(&self.root) {
            Ok(e) => e,
            Err(e) if e.kind == PlatformErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let mut ids: Vec<RestorePointId> = entries
            .into_iter()
            .filter(|e| e.kind == EntryKind::Directory)
            .filter_map(|e| e.name.to_str().and_then(RestorePointId::parse))
            .collect();
        ids.sort();
        Ok(ids)
    }
}

fn manifest_bytes(m: &Manifest) -> Result<Vec<u8>, CoreError> {
    serde_json::to_vec_pretty(m).map_err(|e| CoreError::Encoding {
        what: "manifest",
        detail: e.to_string(),
    })
}

/// The plain "How to put this back.txt" for when the app cannot be opened (AP-04).
/// Written for players: no app knowledge needed, nothing deleted.
pub fn how_to_text(m: &Manifest) -> String {
    let when = m
        .created
        .parse::<jiff::Timestamp>()
        .ok()
        .map(|t| {
            t.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime("%-d %B %Y at %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| m.created.clone());
    let folder = m.version_folder.display_lossy();
    let sep = std::path::MAIN_SEPARATOR;
    let mut t = String::new();
    t.push_str(&format!(
        "This is a backup Linkstone made on {when}, for {}.\r\n",
        m.version_name
    ));
    if !m.label.is_empty() {
        t.push_str(&format!("{}\r\n", m.label));
    }
    t.push_str(
        "\r\nWhat is in it, and where each thing came from inside your World of Warcraft\r\n",
    );
    t.push_str(&format!("\"{folder}\" folder:\r\n"));
    for item in &m.items {
        t.push_str(&format!(
            "  - {}: {}\r\n",
            item.label,
            item.original.display_lossy()
        ));
    }
    if m.items.is_empty() {
        t.push_str("  (nothing was moved in)\r\n");
    }
    if !m.removed_links.is_empty() {
        t.push_str(
            "\r\nBefore this change, these were shared from another folder. That sharing was\r\n",
        );
        t.push_str("removed; the folder they were shared from was not changed:\r\n");
        for l in &m.removed_links {
            t.push_str(&format!(
                "  - {}: {} was shared from {}\r\n",
                l.label,
                l.at.display_lossy(),
                l.stored_target.display_lossy()
            ));
        }
    }
    t.push_str("\r\nTo put something back by hand:\r\n");
    t.push_str("  1. Close World of Warcraft.\r\n");
    t.push_str(&format!(
        "  2. In the game's \"{folder}\" folder, go to the place listed above. If something is\r\n"
    ));
    t.push_str(
        "     there now, rename it (for example, add \" old\" to the end of its name) so\r\n",
    );
    t.push_str("     nothing is lost.\r\n");
    t.push_str(&format!(
        "  3. In this backup, open the \"{FILES_DIR}\" folder. Each item is at the same place\r\n"
    ));
    t.push_str(&format!(
        "     (for example {FILES_DIR}{sep}WTF{sep}Account{sep}...). Move it back to where it came from.\r\n"
    ));
    t.push_str(
        "\r\nLinkstone never deletes this backup. You can delete it yourself once you no\r\n",
    );
    t.push_str("longer need it.\r\n");
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_parsed_strictly() {
        let t: jiff::Timestamp = "2026-12-09T15:30:05Z".parse().unwrap();
        let id = RestorePointId::new(t, 0xa1b2_c3d4);
        assert_eq!(id.as_str(), "20261209-153005-a1b2c3d4");
        assert_eq!(RestorePointId::parse(id.as_str()), Some(id));
        assert_eq!(RestorePointId::parse("20261209-153005-A1B2C3D4"), None);
        assert_eq!(RestorePointId::parse("20261209-153005-a1b2c3d"), None);
        assert_eq!(RestorePointId::parse("backup"), None);
    }
}
