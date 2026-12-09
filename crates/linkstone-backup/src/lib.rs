//! "Back up everything now": a complete copy of one game version's settings folder
//! (`<version>/WTF`) in a folder the user picks, as plain folders and files they can
//! browse, made before they trust Linkstone with anything.
//!
//! - [`plan`] reads the source and the destination and changes nothing: what would be
//!   copied, the links met, what would be skipped, and the blockers.
//! - [`run`] makes the copy in a new folder named "... (unfinished)", verifies every file
//!   by hash against what was read, writes the manifest and the "How to put this back"
//!   note, and only then renames the folder to its final name.
//!
//! **The source is read-only.** Under the game folder this crate only lists folders,
//! reads facts, inspects links (never following one) and opens files for reading through
//! [`Fs::copy_file_fresh`] and [`Fs::hash_file`]. It never writes, renames, locks or
//! changes a time there. A link met at any depth is not descended into and not copied:
//! it is recorded in the manifest and described in the note.
//!
//! **The destination is one new folder.** Every path written is built from enumerated
//! names below that folder (no `.`, `..` or absolute parts, no over-long result) and its
//! parent's identity is checked against the folder this run created before anything is
//! written there. Nothing is ever replaced, and nothing is deleted except a copy of a
//! file this run made itself, by identity, when the source changed while it was being
//! copied. On an error or a cancel the "(unfinished)" folder stays where it is and is
//! reported; a later run never reuses it.

mod describe;
mod ledger;
mod names;
mod times;
mod walk;

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use jiff::Timestamp;
use linkstone_core::model::EncodedPath;
use linkstone_core::platform::{
    Clock, FileDigest, FileIdentity, Fs, Identity, LinkOps, Node, Platform, PlatformError,
    PlatformErrorKind, VolumeProbe, digest_of,
};
use serde::{Deserialize, Serialize};

pub use describe::{
    HOW_TO_FILE, MANIFEST_FILE, MANIFEST_FORMAT_VERSION, Manifest, ManifestFile, ManifestSource,
};
pub use ledger::{Ledger, LedgerFile, LedgerFolder, LedgerPartial};
pub use times::{NativeTimes, SetTimes};

/// The platform calls a backup uses. Built from the app's [`Platform`] with
/// [`Parts::new`], or from any mix of fakes in tests.
#[derive(Clone, Copy)]
pub struct Parts<'a> {
    pub fs: &'a dyn Fs,
    pub links: &'a dyn LinkOps,
    pub identity: &'a dyn Identity,
    pub volumes: &'a dyn VolumeProbe,
    pub clock: &'a dyn Clock,
    /// Setting a copy's modified time (the core's `Fs` has no call for it yet).
    pub times: &'a dyn SetTimes,
}

impl<'a> Parts<'a> {
    pub fn new(platform: &'a Platform, times: &'a dyn SetTimes) -> Self {
        Self {
            fs: platform.fs.as_ref(),
            links: platform.links.as_ref(),
            identity: platform.identity.as_ref(),
            volumes: platform.volumes.as_ref(),
            clock: platform.clock.as_ref(),
            times,
        }
    }
}

/// What to back up and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The version folder, such as `<game>\_retail_`. Its `WTF` folder is copied.
    pub version_folder: PathBuf,
    /// The folder the user picked. The backup is a new folder inside it.
    pub destination_parent: PathBuf,
    /// How players name the version ("Retail"): used in the folder name and the note.
    pub label: String,
    /// The caller's answer to "is this version's game running?" (as the engine's
    /// `GameCheck`). Running is a blocker: files can be mid-write.
    pub game_running: bool,
    /// Account folder names and the names the interface uses for them ("WoW2"), for the
    /// note. Accounts not listed are named by their folder.
    pub account_labels: Vec<(OsString, String)>,
    /// The caller's id for this backup, written into the manifest (`backupId`).
    pub backup_id: String,
    /// Why it was made, written into the manifest.
    pub reason: Reason,
}

/// Why a backup was made. Only `ByHand` is made today; the others are for the backup
/// before a change and the schedule (`docs/DECISIONS.md`, "full backups").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    ByHand,
    BeforeChange,
    Scheduled,
}

/// Why a backup cannot start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Blocker {
    GameRunning,
    /// The version folder is missing or is not a plain folder.
    SourceMissing,
    /// The version folder has no `WTF` folder: nothing to back up.
    NoSettingsFolder,
    /// The version folder or its `WTF` is a link: not followed.
    SourceIsLink,
    DestinationMissing,
    /// A file, a link or anything but a plain folder.
    DestinationNotAPlainFolder,
    /// The destination is the version folder, the game folder, or inside either.
    DestinationInsideGame,
    /// The destination folder cannot be written to: read-only on macOS and Linux (never
    /// raised on Windows, where the attribute on a folder does not stop writes; see
    /// [`READ_ONLY_FOLDER_REFUSES`]).
    DestinationReadOnly,
    /// The destination could not be read.
    DestinationUnreadable,
    NotEnoughSpace {
        needed: u64,
        free: u64,
    },
}

/// One folder or file to copy, relative to `WTF`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlannedEntry {
    Folder {
        rel: PathBuf,
        modified: Option<Timestamp>,
    },
    File {
        rel: PathBuf,
        len: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LinkKindName {
    Junction,
    Symlink,
    FileSymlink,
}

/// What a link was, in terms of the game's accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LinkRole {
    /// `Account/<account>/SavedVariables` linked to `Account/<target>/SavedVariables`.
    AccountSettings {
        account: EncodedPath,
        target: EncodedPath,
    },
    /// `Account/<account>` linked to `Account/<target>`.
    AccountFolder {
        account: EncodedPath,
        target: EncodedPath,
    },
    Other,
}

/// A link met in the source: recorded, never followed, never copied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkRecord {
    /// Relative to `WTF`.
    pub path: EncodedPath,
    pub kind: LinkKindName,
    /// The target exactly as stored, to put the link back by hand. It can hold a full
    /// path (an outside target is wherever the user put it).
    pub stored_target: EncodedPath,
    /// Where it leads relative to the version folder, when that is inside it.
    pub target_in_version: Option<EncodedPath>,
    /// It could be followed to a folder when the backup was planned.
    pub resolves: bool,
    pub role: LinkRole,
}

/// Why something was not copied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SkipReason {
    /// A reparse point that is not a link (a cloud placeholder, dedup...).
    NotALink { tag: u32 },
    /// A socket, pipe or device.
    NotAPlainFile,
    /// Reading it was refused.
    Unreadable { code: Option<i32> },
    /// It was gone by the time it was copied.
    Vanished,
    /// The destination's file system cannot hold this name. Never renamed instead.
    NameNotAllowed,
    /// The path would be too long at the destination.
    PathTooLong,
    /// It changed while being copied, twice.
    ChangedWhileCopying,
    /// Inside a folder that was itself skipped.
    InsideSkippedFolder,
    /// A file the system leaves in folders a person browses, not a game setting: Finder's
    /// `.DS_Store` on macOS (the core's `is_system_litter`). Finder rewrites it whenever
    /// the folder is opened, so it is left out on purpose and not counted as "could not
    /// be copied".
    SystemLitter,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Skipped {
    /// Relative to `WTF`.
    pub path: EncodedPath,
    pub reason: SkipReason,
}

/// Everything [`run`] needs, read without changing anything.
#[derive(Debug, Clone)]
pub struct BackupPlan {
    pub request: Request,
    pub planned_at: Timestamp,
    /// The `WTF` folder's own modified time, carried over last.
    pub wtf_modified: Option<Timestamp>,
    /// Folders and files in walk order (a folder before what is in it).
    pub entries: Vec<PlannedEntry>,
    pub links: Vec<LinkRecord>,
    pub skipped: Vec<Skipped>,
    pub folders: u64,
    pub files: u64,
    pub bytes: u64,
    /// Bytes the destination must have free: the files plus a margin.
    pub needed_bytes: u64,
    pub free_bytes: Option<u64>,
    pub blockers: Vec<Blocker>,
}

impl BackupPlan {
    pub fn can_run(&self) -> bool {
        self.blockers.is_empty()
    }
}

/// Progress, after each file. Paths are relative to the version folder; never absolute.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub files_done: u64,
    pub files_total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub current: String,
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum End {
    /// Every file was copied and verified (except those in `skipped`), and the folder has
    /// its final name.
    Complete,
    /// Not started: the plan or a fresh check of the destination has blockers.
    Refused { blockers: Vec<Blocker> },
    /// Stopped on an error; the folder (if any was made) keeps its "(unfinished)" name.
    Stopped { what: String },
    /// Stopped between files because the caller asked.
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupOutcome {
    pub end: End,
    /// The folder made: its final name when complete, else its "(unfinished)" name.
    /// Never removed by this crate.
    pub folder: Option<PathBuf>,
    pub files_copied: u64,
    pub bytes_copied: u64,
    pub links_recorded: u64,
    pub skipped: Vec<Skipped>,
    /// Files that could not be copied (changed while copying, unreadable, a name the
    /// destination cannot hold...): "N files could not be copied".
    pub files_not_copied: u64,
    /// Copies this run removed again (a file that changed while it was copied, or a part
    /// copy of a file that could not be read), each checked by identity first.
    pub removed_own_files: u64,
    /// A part-written copy left in the unfinished folder by the error that stopped the
    /// run, relative to the version folder.
    pub partial_file: Option<EncodedPath>,
    /// Where the unfinished folder went when it was moved away during the run and a link
    /// at its old place says (N3-6). `folder` is then its old place.
    pub moved_to: Option<PathBuf>,
    /// Everything this run made inside the backup folder, however it ended.
    pub ledger: Ledger,
    /// The SHA-256 of the manifest file as written; `None` when none was written.
    pub manifest_sha256: Option<String>,
}

impl BackupOutcome {
    fn new(end: End) -> Self {
        Self {
            end,
            folder: None,
            files_copied: 0,
            bytes_copied: 0,
            links_recorded: 0,
            skipped: Vec::new(),
            files_not_copied: 0,
            removed_own_files: 0,
            partial_file: None,
            moved_to: None,
            ledger: Ledger::default(),
            manifest_sha256: None,
        }
    }
    pub fn complete(&self) -> bool {
        self.end == End::Complete
    }
}

/// Free space kept beyond the files themselves: 64 MiB or 5 %, whichever is more, plus
/// room for the manifest.
pub fn needed_bytes(bytes: u64, files: u64) -> u64 {
    bytes + (64 << 20).max(bytes / 20) + files * 512
}

const WTF: &str = "WTF";

// ---------------------------------------------------------------------------------------
// Plan

/// Read the source and the destination; change nothing.
pub fn plan(parts: &Parts<'_>, request: &Request) -> BackupPlan {
    let mut p = BackupPlan {
        request: request.clone(),
        planned_at: parts.clock.now(),
        wtf_modified: None,
        entries: Vec::new(),
        links: Vec::new(),
        skipped: Vec::new(),
        folders: 0,
        files: 0,
        bytes: 0,
        needed_bytes: 0,
        free_bytes: None,
        blockers: Vec::new(),
    };
    if request.game_running {
        p.blockers.push(Blocker::GameRunning);
    }
    let version = &request.version_folder;
    match parts.links.inspect(version) {
        Ok(Node::Directory { .. }) if plain_absolute(version) => {}
        Ok(Node::DirLink(_)) => p.blockers.push(Blocker::SourceIsLink),
        _ => p.blockers.push(Blocker::SourceMissing),
    }
    if p.blockers.iter().all(|b| *b == Blocker::GameRunning) {
        let wtf = version.join(WTF);
        match parts.links.inspect(&wtf) {
            Ok(Node::Directory { .. }) => {
                p.wtf_modified = parts.fs.file_info(&wtf).ok().and_then(|i| i.modified);
                walk::walk(parts, version, &mut p);
            }
            Ok(Node::DirLink(_)) | Ok(Node::FileLink(_)) | Ok(Node::OtherReparse { .. }) => {
                p.blockers.push(Blocker::SourceIsLink)
            }
            _ => p.blockers.push(Blocker::NoSettingsFolder),
        }
    }
    p.needed_bytes = needed_bytes(p.bytes, p.files);
    let (blockers, free) = destination_blockers(parts, request, p.needed_bytes);
    p.free_bytes = free;
    for b in blockers {
        if !p.blockers.contains(&b) {
            p.blockers.push(b);
        }
    }
    p
}

/// Whether a destination folder that reads as read-only is refused (R6-14).
///
/// - Windows: no. The read-only attribute on a folder does not stop files being written
///   into it (Explorer uses it to mark folders it customises: Documents, Desktop and
///   other shell folders commonly carry it). A folder that really cannot be written to
///   fails when the backup folder is made, and that is reported then.
/// - macOS and Linux: yes. There the platform's read-only means the folder's write bits
///   are cleared or it is Locked (`uchg`, `uappnd`): files cannot be made in it.
pub const READ_ONLY_FOLDER_REFUSES: bool = !cfg!(windows);

fn plain_absolute(p: &Path) -> bool {
    p.is_absolute()
        && p.components()
            .all(|c| !matches!(c, Component::CurDir | Component::ParentDir))
}

/// The destination must be an existing plain folder, writable, outside the game folder
/// (checked by identity on every ancestor, through links and without), with room.
fn destination_blockers(
    parts: &Parts<'_>,
    request: &Request,
    needed: u64,
) -> (Vec<Blocker>, Option<u64>) {
    let dest = &request.destination_parent;
    let mut out = Vec::new();
    if !plain_absolute(dest) {
        out.push(Blocker::DestinationNotAPlainFolder);
        return (out, None);
    }
    match parts.links.inspect(dest) {
        Ok(Node::Directory { attributes, .. }) => {
            if attributes.read_only && READ_ONLY_FOLDER_REFUSES {
                out.push(Blocker::DestinationReadOnly);
            }
        }
        Ok(Node::Absent) => {
            out.push(Blocker::DestinationMissing);
            return (out, None);
        }
        Ok(Node::Unreadable { .. }) | Err(_) => {
            out.push(Blocker::DestinationUnreadable);
            return (out, None);
        }
        Ok(_) => {
            out.push(Blocker::DestinationNotAPlainFolder);
            return (out, None);
        }
    }
    if inside_game(parts, request) {
        out.push(Blocker::DestinationInsideGame);
    }
    let free = parts.volumes.free_space(dest).ok();
    match free {
        Some(f) if f < needed => out.push(Blocker::NotEnoughSpace { needed, free: f }),
        _ => {}
    }
    (out, free)
}

/// The version folder and the game folder above it.
fn game_folders(request: &Request) -> Vec<&Path> {
    let version = request.version_folder.as_path();
    [Some(version), version.parent()]
        .into_iter()
        .flatten()
        .collect()
}

/// Is the destination the version folder, the game folder, or inside either (N3-5)?
///
/// 1. By identity: the destination and each of its own ancestors, from the destination
///    upward, against the identities of the version folder and the game folder. Identity
///    follows links, so a junction, an 8.3 name, a `\\?\` spelling or another drive letter
///    for the same folder all match. Only the destination's own ancestors are read, and
///    the walk stops at the first one that cannot be read (a fence, a share root): that
///    is taken as "not the game folder" only because the path forms below are checked
///    too.
/// 2. By path form: the destination as given and its final path (every link and short
///    name resolved by the OS), against the same two forms of the version and game
///    folders, compared component by component without case.
///
/// A destination on a volume the platform reports as remote passes only when neither
/// matches. Neither can see through a share that hands out other identities and spells
/// the path differently (a loopback share to the same disk), so [`run`] checks again from
/// the game's side once the new folder exists ([`made_inside_game`]).
fn inside_game(parts: &Parts<'_>, request: &Request) -> bool {
    inside_any(parts, &request.destination_parent, &game_folders(request))
}

/// Is `dest` one of `protected` or inside one, by identity and by path form, as
/// [`inside_game`] checks a destination against the game? For the app's own checks of a
/// backup folder (every install, every version, its own data folder). Reads only.
pub fn inside_any(parts: &Parts<'_>, dest: &Path, protected: &[&Path]) -> bool {
    let game = protected;
    let protected: Vec<FileIdentity> = game
        .iter()
        .filter_map(|g| parts.identity.identity(g).ok())
        .collect();
    for a in dest.ancestors() {
        match parts.identity.identity(a) {
            Ok(id) if protected.contains(&id) => return true,
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let dest_forms = [
        Some(dest.to_path_buf()),
        parts.identity.final_path(dest).ok(),
    ];
    game.iter().any(|g| {
        let g_forms = [Some(g.to_path_buf()), parts.identity.final_path(g).ok()];
        dest_forms.iter().flatten().any(|d| {
            g_forms
                .iter()
                .flatten()
                .any(|gf| walk::inside(d, gf).is_some() || walk::same_path(d, gf))
        })
    })
}

/// The second defence (N3-5), from the game's side, which no spelling of the destination
/// can fool: after the new folder is made, look for its name under the game folder. The
/// name is unique to this run ("Linkstone backup - ... (unfinished)"). The search reads
/// only plain folders under the game folder, descending only into a folder whose name is
/// one of the names on the destination's path (as given or final): the route the new
/// folder would have taken if it is in there. Bounded to 32 levels. Read-only.
fn made_inside_game(parts: &Parts<'_>, request: &Request, name: &std::ffi::OsStr) -> bool {
    let fold = |s: &std::ffi::OsStr| s.to_string_lossy().to_lowercase();
    let dest = &request.destination_parent;
    let mut route: Vec<String> = Vec::new();
    for form in [Some(dest.clone()), parts.identity.final_path(dest).ok()]
        .into_iter()
        .flatten()
    {
        route.extend(form.components().map(|c| fold(c.as_os_str())));
    }
    let wanted = fold(name);
    let Some(root) = request.version_folder.parent() else {
        return false;
    };
    fn descend(
        parts: &Parts<'_>,
        dir: &Path,
        route: &[String],
        wanted: &str,
        fold: &dyn Fn(&std::ffi::OsStr) -> String,
        depth: usize,
    ) -> bool {
        if depth > 32 {
            return false;
        }
        let Ok(entries) = parts.fs.read_dir(dir) else {
            return false;
        };
        for e in entries {
            if e.kind != linkstone_core::platform::EntryKind::Directory {
                continue;
            }
            let n = fold(&e.name);
            if n == wanted {
                return true;
            }
            if route.contains(&n)
                && descend(parts, &dir.join(&e.name), route, wanted, fold, depth + 1)
            {
                return true;
            }
        }
        false
    }
    descend(parts, root, &route, &wanted, &fold, 0)
}

// ---------------------------------------------------------------------------------------
// Run

/// What stops a run.
#[derive(Debug, thiserror::Error)]
enum Stop {
    #[error("{0}")]
    Platform(String),
    #[error("cancelled")]
    Cancelled,
    #[error("the backup folder changed while it was being written")]
    Moved,
    /// The unfinished folder is no longer the same plain folder at its path (N3-6).
    #[error("the backup folder was moved away while it was being written")]
    FolderMoved { to: Option<PathBuf> },
}

/// The error's display, never its fields' debug form: the display shortens every path in
/// it and hides the account folder, realm and character (error details reach "Copy
/// report", AP-06).
fn platform_stop(what: &str, e: &PlatformError) -> Stop {
    Stop::Platform(format!("{what}: {e}"))
}

struct Writer<'p, 'a> {
    parts: &'p Parts<'a>,
    /// The new folder (its "(unfinished)" name while the run lasts).
    folder: PathBuf,
    /// Identities of every folder this run made, by path relative to the new folder.
    made: HashMap<PathBuf, FileIdentity>,
    outcome: BackupOutcome,
    manifest_files: Vec<ManifestFile>,
}

impl Writer<'_, '_> {
    /// The destination path for `rel` (relative to the new folder): plain names only,
    /// not over-long, and its parent is a folder this run made, by identity.
    fn target(&self, rel: &Path) -> Result<Result<PathBuf, SkipReason>, Stop> {
        if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(Stop::Platform(
                "a path that is not plain was refused".into(),
            ));
        }
        let abs = self.folder.join(rel);
        if names::too_long(&abs, rel) {
            return Ok(Err(SkipReason::PathTooLong));
        }
        self.check_folder()?;
        let parent_rel = rel.parent().unwrap_or(Path::new(""));
        let Some(expected) = self.made.get(parent_rel) else {
            return Ok(Err(SkipReason::InsideSkippedFolder));
        };
        let parent_abs = abs.parent().ok_or(Stop::Moved)?;
        match self.parts.identity.identity_no_follow(parent_abs) {
            Ok(id) if id == *expected => Ok(Ok(abs)),
            _ => Err(Stop::Moved),
        }
    }

    /// N3-6: before anything is written, the unfinished folder must still be a plain
    /// folder (not a link left in its place) with this run's identity, at its path.
    fn check_folder(&self) -> Result<(), Stop> {
        let expected = self.made.get(Path::new("")).copied();
        match self.parts.links.inspect(&self.folder) {
            Ok(Node::Directory { identity, .. }) if Some(identity) == expected => Ok(()),
            Ok(Node::DirLink(l)) => Err(Stop::FolderMoved { to: l.target_path }),
            _ => Err(Stop::FolderMoved { to: None }),
        }
    }

    fn skip(&mut self, rel_wtf: &Path, reason: SkipReason, is_file: bool) {
        if is_file {
            self.outcome.files_not_copied += 1;
        }
        self.outcome.skipped.push(Skipped {
            path: EncodedPath::from(rel_wtf),
            reason,
        });
    }

    fn mkdir(&mut self, rel: &Path) -> Result<Option<FileIdentity>, Stop> {
        let abs = match self.target(rel)? {
            Ok(a) => a,
            Err(r) => {
                self.skip(strip_wtf(rel), r, false);
                return Ok(None);
            }
        };
        match self.parts.fs.create_dir(&abs) {
            Ok(id) => {
                self.made.insert(rel.to_path_buf(), id);
                self.outcome.ledger.folder(rel, id);
                Ok(Some(id))
            }
            Err(e) if e.kind == PlatformErrorKind::InvalidName => {
                self.skip(strip_wtf(rel), SkipReason::NameNotAllowed, false);
                Ok(None)
            }
            Err(e) => Err(platform_stop("a folder could not be made", &e)),
        }
    }

    /// Copy one file, verified; once more if the source changed meanwhile.
    fn copy(&mut self, src: &Path, rel: &Path) -> Result<(), Stop> {
        let dst = match self.target(rel)? {
            Ok(a) => a,
            Err(r) => {
                self.skip(strip_wtf(rel), r, true);
                return Ok(());
            }
        };
        let fs = self.parts.fs;
        for _attempt in 0..2 {
            self.check_folder()?;
            let before = match fs.file_info(src) {
                Ok(i) => i,
                Err(e) => {
                    self.skip(strip_wtf(rel), source_reason(&e), true);
                    return Ok(());
                }
            };
            let copied = match fs.copy_file_fresh(src, &dst) {
                Ok(c) => c,
                Err(e) => return self.copy_failed(src, &dst, rel, &e),
            };
            // In the ledger from the moment it exists, so a run that stops below still
            // describes it; taken out again only once removed.
            self.outcome.ledger.file(
                rel,
                copied.identity,
                copied.digest.len,
                &copied.digest.sha256,
            );
            let after = fs.file_info(src).ok();
            let again = fs.hash_file(src).ok();
            let written = fs
                .hash_file(&dst)
                .map_err(|e| platform_stop("a copy could not be read back", &e))?;
            let stable = after
                .as_ref()
                .is_some_and(|a| a.len == before.len && a.modified == before.modified)
                && again.as_ref() == Some(&copied.digest)
                && written == copied.digest;
            if stable {
                if let Some(t) = before.modified {
                    self.check_folder()?;
                    match self.parts.identity.identity_no_follow(&dst) {
                        Ok(id) if id == copied.identity => {}
                        _ => return Err(Stop::Moved),
                    }
                    self.parts
                        .times
                        .set_modified(&dst, t)
                        .map_err(|e| platform_stop("a time could not be set", &e))?;
                }
                self.record(rel, &copied.digest, before.modified);
                return Ok(());
            }
            fs.remove_own_file(&dst, copied.identity)
                .map_err(|e| platform_stop("a changed copy could not be removed", &e))?;
            self.outcome.ledger.forget_file(copied.identity);
            self.outcome.removed_own_files += 1;
        }
        self.skip(strip_wtf(rel), SkipReason::ChangedWhileCopying, true);
        Ok(())
    }

    /// A failed copy: a source that cannot be read or is gone, or a name the destination
    /// refuses, is skipped (a part copy removed by identity); anything else stops the run.
    fn copy_failed(
        &mut self,
        src: &Path,
        dst: &Path,
        rel: &Path,
        e: &PlatformError,
    ) -> Result<(), Stop> {
        // R6-6: a name already taken means the file there is not this run's (the copy
        // creates only a new file): never claimed in the ledger, never removed.
        let partial = match self.parts.links.inspect(dst) {
            Ok(Node::File { identity, .. }) if e.kind != PlatformErrorKind::AlreadyExists => {
                Some(identity)
            }
            _ => None,
        };
        let reason = match e.kind {
            PlatformErrorKind::InvalidName => Some(SkipReason::NameNotAllowed),
            PlatformErrorKind::NotFound
                if !matches!(self.parts.links.inspect(src), Ok(Node::File { .. })) =>
            {
                Some(SkipReason::Vanished)
            }
            PlatformErrorKind::AccessDenied | PlatformErrorKind::SharingViolation
                if e.path.as_deref() == Some(src) && partial.is_none() =>
            {
                Some(SkipReason::Unreadable { code: e.code })
            }
            _ => None,
        };
        match reason {
            Some(r) => {
                if let Some(id) = partial {
                    if let Err(e) = self.parts.fs.remove_own_file(dst, id) {
                        self.outcome.ledger.partial(rel, id);
                        return Err(platform_stop("a part copy could not be removed", &e));
                    }
                    self.outcome.removed_own_files += 1;
                }
                self.skip(strip_wtf(rel), r, true);
                Ok(())
            }
            None => {
                if let Some(id) = partial {
                    self.outcome.partial_file = Some(EncodedPath::from(rel));
                    self.outcome.ledger.partial(rel, id);
                }
                Err(platform_stop("a file could not be copied", e))
            }
        }
    }

    fn record(&mut self, rel: &Path, digest: &FileDigest, modified: Option<Timestamp>) {
        self.outcome.files_copied += 1;
        self.outcome.bytes_copied += digest.len;
        self.manifest_files.push(ManifestFile {
            path: EncodedPath::from(strip_wtf(rel)),
            bytes: digest.len,
            sha256: digest.sha256.clone(),
            modified: modified.map(|t| t.to_string()),
        });
    }
}

/// `WTF/a/b` to `a/b`.
fn strip_wtf(rel: &Path) -> &Path {
    rel.strip_prefix(WTF).unwrap_or(rel)
}

fn source_reason(e: &PlatformError) -> SkipReason {
    match e.kind {
        PlatformErrorKind::NotFound => SkipReason::Vanished,
        _ => SkipReason::Unreadable { code: e.code },
    }
}

/// Make the backup. `progress` is called after each file; `cancel` is asked between
/// files. Never panics on a disk error: the outcome says what happened.
pub fn run(
    parts: &Parts<'_>,
    plan: &BackupPlan,
    progress: &mut dyn FnMut(&Progress),
    cancel: &dyn Fn() -> bool,
) -> BackupOutcome {
    if !plan.can_run() {
        return BackupOutcome::new(End::Refused {
            blockers: plan.blockers.clone(),
        });
    }
    let req = &plan.request;
    let (fresh, _) = destination_blockers(parts, req, plan.needed_bytes);
    if !fresh.is_empty() || req.game_running {
        let mut blockers = fresh;
        if req.game_running {
            blockers.push(Blocker::GameRunning);
        }
        return BackupOutcome::new(End::Refused { blockers });
    }
    let base = names::base_name(&req.label, plan.planned_at);
    let (folder, final_name, root_id) =
        match names::make_unfinished(parts, &req.destination_parent, &base) {
            Ok(x) => x,
            Err(e) => {
                let mut o = BackupOutcome::new(End::Stopped {
                    what: format!("the backup folder could not be made: {e}"),
                });
                o.skipped = plan.skipped.clone();
                return o;
            }
        };
    // The second defence against a destination inside the game (N3-5): look for the new
    // folder from the game's side. Found: the empty folder this run just made is removed
    // by its identity, and nothing is copied.
    if let Some(name) = folder.file_name()
        && made_inside_game(parts, req, name)
    {
        let mut o = BackupOutcome::new(End::Refused {
            blockers: vec![Blocker::DestinationInsideGame],
        });
        if parts.fs.remove_own_empty_dir(&folder, root_id).is_err() {
            o.end = End::Stopped {
                what: "the backup folder turned out to be inside the game folder; it is empty"
                    .into(),
            };
            o.ledger.folder_identity = Some(root_id);
            o.ledger.folder_name = folder.file_name().map(EncodedPath::from);
            o.folder = Some(folder);
        }
        return o;
    }
    let mut w = Writer {
        parts,
        folder: folder.clone(),
        made: HashMap::from([(PathBuf::new(), root_id)]),
        outcome: BackupOutcome::new(End::Complete),
        manifest_files: Vec::new(),
    };
    w.outcome.folder = Some(folder.clone());
    w.outcome.ledger.folder_identity = Some(root_id);
    w.outcome.ledger.folder_name = folder.file_name().map(EncodedPath::from);
    w.outcome.skipped = plan.skipped.clone();
    w.outcome.files_not_copied = plan
        .skipped
        .iter()
        .filter(|s| {
            !matches!(
                s.reason,
                SkipReason::NotALink { .. } | SkipReason::SystemLitter
            )
        })
        .count() as u64;
    let result =
        copy_all(&mut w, plan, progress, cancel).and_then(|()| finish(&mut w, plan, &final_name));
    match result {
        Ok(final_path) => {
            w.outcome.ledger.folder_name = final_path.file_name().map(EncodedPath::from);
            w.outcome.folder = Some(final_path);
            w.outcome.links_recorded = plan.links.len() as u64;
        }
        Err(Stop::Cancelled) => w.outcome.end = End::Cancelled,
        Err(Stop::FolderMoved { to }) => {
            w.outcome.end = End::Stopped {
                what: Stop::FolderMoved { to: None }.to_string(),
            };
            w.outcome.moved_to = to;
        }
        Err(e) => {
            w.outcome.end = End::Stopped {
                what: e.to_string(),
            }
        }
    }
    w.outcome
}

fn copy_all(
    w: &mut Writer<'_, '_>,
    plan: &BackupPlan,
    progress: &mut dyn FnMut(&Progress),
    cancel: &dyn Fn() -> bool,
) -> Result<(), Stop> {
    let version = &plan.request.version_folder;
    if w.mkdir(Path::new(WTF))?.is_none() {
        return Err(Stop::Platform("the WTF folder could not be made".into()));
    }
    let mut p = Progress {
        files_done: 0,
        files_total: plan.files,
        bytes_done: 0,
        bytes_total: plan.bytes,
        current: String::new(),
    };
    let mut folders: Vec<(PathBuf, Timestamp)> = Vec::new();
    if let Some(t) = plan.wtf_modified {
        folders.push((PathBuf::from(WTF), t));
    }
    for e in &plan.entries {
        if cancel() {
            return Err(Stop::Cancelled);
        }
        match e {
            PlannedEntry::Folder { rel, modified } => {
                let r = Path::new(WTF).join(rel);
                if w.mkdir(&r)?.is_some()
                    && let Some(t) = modified
                {
                    folders.push((r, *t));
                }
            }
            PlannedEntry::File { rel, len } => {
                let r = Path::new(WTF).join(rel);
                w.copy(&version.join(&r), &r)?;
                p.files_done += 1;
                p.bytes_done += len;
                p.current = r.to_string_lossy().into_owned();
                progress(&p);
            }
        }
    }
    // Folder times last, deepest first, each folder checked by identity.
    folders.sort_by_key(|(r, _)| std::cmp::Reverse(r.components().count()));
    for (r, t) in folders {
        w.check_folder()?;
        let abs = w.folder.join(&r);
        let ok = matches!(
            (w.parts.identity.identity_no_follow(&abs), w.made.get(&r)),
            (Ok(a), Some(b)) if a == *b
        );
        if !ok {
            return Err(Stop::Moved);
        }
        w.parts
            .times
            .set_modified(&abs, t)
            .map_err(|e| platform_stop("a folder time could not be set", &e))?;
    }
    Ok(())
}

/// Manifest, note, then the final name.
fn finish(
    w: &mut Writer<'_, '_>,
    plan: &BackupPlan,
    final_name: &OsString,
) -> Result<PathBuf, Stop> {
    let manifest = describe::manifest(plan, &w.manifest_files, &w.outcome.skipped);
    let json = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| Stop::Platform(format!("the manifest could not be written: {e}")))?;
    let manifest_digest = digest_of(&json);
    for (name, bytes) in [
        (MANIFEST_FILE, json),
        (HOW_TO_FILE, describe::how_to(plan, &w.outcome).into_bytes()),
    ] {
        let rel = Path::new(name);
        let abs = match w.target(rel)? {
            Ok(a) => a,
            Err(_) => return Err(Stop::Platform("the manifest path was refused".into())),
        };
        match w.parts.fs.write_new_file(&abs, &bytes) {
            Ok(id) => {
                let d = digest_of(&bytes);
                w.outcome.ledger.file(rel, id, d.len, &d.sha256);
                if name == MANIFEST_FILE {
                    w.outcome.manifest_sha256 = Some(manifest_digest.sha256.clone());
                }
            }
            Err(e) => {
                // A write that failed part-way can leave the new file behind. Not when the
                // name was already taken (R6-6): then the file there is not this run's
                // (`write_new_file` creates only a new file), and the ledger must never
                // claim it, or removing the backup one day would remove it.
                if e.kind != PlatformErrorKind::AlreadyExists
                    && let Ok(Node::File { identity, .. }) = w.parts.links.inspect(&abs)
                {
                    w.outcome.ledger.partial(rel, identity);
                }
                return Err(platform_stop("the manifest could not be written", &e));
            }
        }
    }
    // Every folder this run made, deepest first, then the new folder itself: the names in
    // them reach the disk before the rename (a no-op on Windows, where creation is
    // write-through).
    let mut made: Vec<&PathBuf> = w.made.keys().collect();
    made.sort_by_key(|r| std::cmp::Reverse(r.components().count()));
    for r in made {
        let abs = if r.as_os_str().is_empty() {
            w.folder.clone()
        } else {
            w.folder.join(r)
        };
        w.parts
            .fs
            .sync_dir(&abs)
            .map_err(|e| platform_stop("a folder could not be flushed to disk", &e))?;
    }
    w.check_folder()?;
    names::finalise(
        w.parts,
        &plan.request.destination_parent,
        &w.folder,
        final_name,
    )
    .map_err(|e| platform_stop("the folder could not be given its final name", &e))
}
