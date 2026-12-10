//! Checks before any change (DESIGN "Checks before any change"; FAILURE-MODES LK-01 to
//! LK-04, FS-01 to FS-06, FS-13, FS-14, PM-06, CR-05, EX-10, EX-21; A-14, A-17, A-19).
//! [`blockers`] gathers them for one version and is cheap enough to call every two seconds.
//! Everything here only reads.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use linkstone_core::journal::{self, LINKSTONE_DIR};
use linkstone_core::platform::session::{self, ProcessUser, UserId};
use linkstone_core::platform::{
    CloudProvider, Node, Platform, PlatformError, PlatformErrorKind, ProcessProbe, RunningProcess,
    VolumeInfo,
};
use linkstone_core::restore::RESTORE_POINTS_DIR;
use serde::Serialize;

use crate::detect::install_exe_name_matches as exe_name_matches;
use crate::detect::{SettingsTree, Version};

// ---------------------------------------------------------------------------------------
// Processes

/// The real process probe (ARCHITECTURE 5). Windows: over `sysinfo`, image names and full
/// paths. Linux and macOS: the core's `processes::NativeProcesses`, which on Linux also
/// gives each process's short name, its threads' short names and its command-line words
/// (what a Wine-run game leaves visible, DECISIONS 2026-12-10 night 6, L5-1), and on
/// macOS keeps a process whose image
/// path cannot be read, by name, where `sysinfo` drops it (so LK-03's fail-safe can fire
/// there). On both a list that cannot be read fails the whole call (counted as running).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemProcesses;

impl ProcessProbe for SystemProcesses {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn running_processes(&self) -> Result<Vec<RunningProcess>, PlatformError> {
        linkstone_core::platform::processes::NativeProcesses.running_processes()
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    fn running_processes(&self) -> Result<Vec<RunningProcess>, PlatformError> {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
        let mut system = System::new().map_err(|_| {
            PlatformError::new("running_processes", None, PlatformErrorKind::Other, None)
        })?;
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
        );
        Ok(system
            .processes()
            .values()
            .map(|p| RunningProcess {
                name: p.name().to_os_string(),
                exe: p.exe().map(Path::to_path_buf),
                ..RunningProcess::default()
            })
            .collect())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RunningBecause {
    /// A running image is this version's executable, by file identity (LK-01).
    SameFile,
    /// A process with this version's executable name whose path cannot be read (LK-03).
    UnreadablePath,
    /// The process list itself could not be read: fail safe.
    ProbeFailed,
    /// A process's short name, one of its threads' short names, or the last part of one
    /// of its command-line words is one of this version's program names, wherever it runs
    /// from: how a game run through Wine shows on Linux (DECISIONS 2026-12-10 night 6,
    /// L5-1).
    ProgramName,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameCheck {
    pub running: bool,
    pub because: Option<RunningBecause>,
}

/// The program names a version's game runs as: its code's Windows executables (with and
/// without `-arm64`) and the file names of the executables found in its folder (macOS
/// bundle executables among them). Matched without regard to ASCII case.
pub fn program_names(version: &Version) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for exe in version.code.exe_names() {
        names.push(exe.to_string());
        if let Some(stem) = exe.strip_suffix(".exe") {
            names.push(format!("{stem}-arm64.exe"));
        }
    }
    for p in &version.exe_paths {
        if let Some(n) = p.file_name().and_then(OsStr::to_str)
            && !names.iter().any(|x| x.eq_ignore_ascii_case(n))
        {
            names.push(n.to_string());
        }
    }
    names
}

/// Is this version's game running? The one rule every caller uses (plan, each re-check
/// during a run, undo, recovery, backups and the blockers), and fail safe throughout:
///
/// 1. The process list cannot be read: running (LK-03).
/// 2. A running image is one of the version's executables by file identity, so a `subst`
///    drive, 8.3 path or a linked game folder still matches (LK-01, I-1); on macOS also
///    any image inside one of the version's `.app` bundles, by the bundle's identity.
///    Retail and Forever share `Wow.exe`; only identity tells them apart.
/// 3. A process carrying one of the version's program names whose path cannot be read:
///    running (LK-03).
/// 4. A process whose short name, any of its threads' short names, or the last part of
///    any of its command-line words is one of the version's program names
///    ([`program_names`]), without regard to case and wherever it runs from: running.
///    This is how a game run through Wine shows on Linux, where the running image is the
///    Wine loader (DECISIONS 2026-12-10 night 6, L5-1). Only Linux's probe fills those
///    fields, so it never fires on Windows or macOS. It over-blocks on purpose: a second
///    copy of the same version in another folder, Retail and Forever (both `Wow.exe`),
///    the versions that share `WowClassic.exe`, and any process with an argument that is
///    exactly a path ending in the program's name.
pub fn game_running(platform: &Platform, version: &Version) -> GameCheck {
    let running = |because| GameCheck {
        running: true,
        because: Some(because),
    };
    let Ok(processes) = platform.processes.running_processes() else {
        return running(RunningBecause::ProbeFailed);
    };
    let identity = platform.identity.as_ref();
    let exe_ids: Vec<_> = version
        .exe_paths
        .iter()
        .filter_map(|p| identity.identity(p).ok())
        .collect();
    let names = program_names(version);
    let name_matches = |n: &OsStr| {
        n.to_str().is_some_and(|n| {
            names.iter().any(|exe| {
                n.eq_ignore_ascii_case(exe) || (exe.ends_with(".exe") && exe_name_matches(n, exe))
            })
        })
    };
    // macOS: the version's `.app` bundles that are there, by identity (MAC.md 7). None
    // elsewhere, so this costs nothing on Windows and Linux.
    let bundle_ids: Vec<_> = version
        .code
        .mac_bundles()
        .iter()
        .filter_map(|b| identity.identity(&version.path.join(b)).ok())
        .collect();
    let in_bundle = |exe: &Path| {
        !bundle_ids.is_empty()
            && exe.ancestors().skip(1).any(|dir| {
                // Only a folder named `*.app` can be a bundle: compared by identity, so a
                // symlink or firmlink spelling of the path still matches.
                dir.file_name().and_then(OsStr::to_str).is_some_and(|n| {
                    let b = n.as_bytes();
                    b.len() > 4 && b[b.len() - 4..].eq_ignore_ascii_case(b".app")
                }) && identity
                    .identity(dir)
                    .is_ok_and(|id| bundle_ids.contains(&id))
            })
    };
    for p in processes {
        if linkstone_core::platform::processes::process_is_program(&p, &names) {
            return running(RunningBecause::ProgramName);
        }
        if let Some(path) = &p.exe
            && in_bundle(path)
        {
            return running(RunningBecause::SameFile);
        }
        match &p.exe {
            Some(path) => match identity.identity(path) {
                Ok(id) if exe_ids.contains(&id) => return running(RunningBecause::SameFile),
                Ok(_) => {}
                Err(_) if name_matches(&p.name) => return running(RunningBecause::UnreadablePath),
                Err(_) => {}
            },
            None if name_matches(&p.name) => return running(RunningBecause::UnreadablePath),
            None => {}
        }
    }
    GameCheck {
        running: false,
        because: None,
    }
}

/// Whether Battle.net is installing, updating or repairing the version. The docs have no
/// reliable signal yet (LK-04, RESEARCH "Battle.net mid-update (lead, unverified)"), so
/// this is always unknown and never blocks; the check after every change catches an
/// update that removed links.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BattleNetState {
    Unknown,
}

// ---------------------------------------------------------------------------------------
// Session (PM-06)

/// Who Linkstone runs as, against the desktop's user and the owner of the game's settings
/// folder. `None` anywhere means "cannot tell", which looks only (fail safe).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    /// Started as administrator (an elevated token). Allowed when the user is the same.
    pub elevated: Option<bool>,
    /// Linkstone runs as the same user as the desktop.
    pub same_user_as_shell: Option<bool>,
    /// The game's settings folder belongs to a different Windows user account.
    pub owned_by_other_user: Option<bool>,
}

impl Session {
    /// The normal case: the desktop's own user, not elevated, owner of its game folder.
    pub fn normal() -> Session {
        Session {
            elevated: Some(false),
            same_user_as_shell: Some(true),
            owned_by_other_user: Some(false),
        }
    }

    /// Look only (PM-06): a different user from the desktop's, a folder owned by another
    /// user account, or anything that could not be read.
    pub fn look_only(&self) -> bool {
        self.same_user_as_shell != Some(true) || self.owned_by_other_user != Some(false)
    }
}

/// A user ID that is a person's account rather than a group or the system: on Windows a
/// SID in the local or domain account range (`S-1-5-21-...`); elsewhere any uid but 0.
/// Folders owned by Administrators, SYSTEM or TrustedInstaller (common under Program
/// Files) say nothing about which person plays.
pub fn is_person(id: &str) -> bool {
    if id.starts_with("S-") {
        id.starts_with("S-1-5-21-")
    } else {
        id != "0"
    }
}

/// The PM-06 decision from the core's probes, as a pure function. `current`: this
/// process's user and elevation; `desktop`: the desktop's user; `owner`: the owner of the
/// game's settings folder. An `Err` (passed as `None`) is "cannot tell".
///
/// Linkstone running as root on Linux or macOS (uid `0`, as under `sudo`) is never "the
/// desktop's user": under `sudo` on Linux both sides read as root, and a folder owned by
/// root says nothing about who plays (see [`is_person`]), so without this a root-run app
/// could change a game folder and leave files in it that its player cannot change. It
/// looks only, with the status for another user (PM-06).
pub fn decide_session(
    current: Option<&ProcessUser>,
    desktop: Option<&UserId>,
    owner: Option<&UserId>,
) -> Session {
    Session {
        elevated: current.map(|c| c.elevated),
        same_user_as_shell: match (current, desktop) {
            (Some(c), _) if c.user.as_str() == "0" => Some(false),
            (Some(c), Some(d)) => Some(c.user == *d),
            _ => None,
        },
        owned_by_other_user: match (current, owner) {
            (Some(c), Some(o)) => Some(is_person(o.as_str()) && *o != c.user),
            _ => None,
        },
    }
}

pub trait SessionProbe: Send + Sync {
    /// The session, judged for the game settings folder `folder`.
    fn session(&self, folder: &Path) -> Session;
}

/// The real session probe over the core's `platform::session` functions.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemSession;

impl SessionProbe for SystemSession {
    fn session(&self, folder: &Path) -> Session {
        let current = session::current_user().ok();
        let desktop = session::desktop_user().ok();
        let owner = session::owner(folder).ok();
        decide_session(current.as_ref(), desktop.as_ref(), owner.as_ref())
    }
}

/// The folder whose owner says who plays: `WTF` when the game has made it, else the
/// version folder.
pub fn settings_folder(platform: &Platform, version: &Version) -> PathBuf {
    let wtf = version.path.join("WTF");
    match platform.links.inspect(&wtf) {
        Ok(Node::Directory { .. }) => wtf,
        _ => version.path.clone(),
    }
}

/// A fixed answer, for tests and for callers that already know.
#[derive(Debug, Default, Clone, Copy)]
pub struct FixedSession(pub Session);

impl SessionProbe for FixedSession {
    fn session(&self, _folder: &Path) -> Session {
        self.0
    }
}

// ---------------------------------------------------------------------------------------
// Drives and cloud folders (FS-01 to FS-06, FS-14, A-14)

/// A known cloud sync folder (on top of the core's placeholder-attribute check).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncRoot {
    pub provider: CloudProvider,
    pub path: PathBuf,
}

/// The sync roots configured for this user on this machine: OneDrive (environment),
/// Dropbox (`info.json`), Google Drive and iCloud (their default folders). Reads only.
/// Never used by tests.
pub fn known_sync_roots() -> Vec<SyncRoot> {
    let mut out = Vec::new();
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    for key in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
        if let Some(p) = env(key) {
            out.push(SyncRoot {
                provider: CloudProvider::OneDrive,
                path: p,
            });
        }
    }
    for base in [
        env("APPDATA"),
        env("LOCALAPPDATA"),
        env("HOME").map(|h| h.join(".dropbox")),
    ]
    .into_iter()
    .flatten()
    {
        let info = if base.ends_with(".dropbox") {
            base.join("info.json")
        } else {
            base.join("Dropbox").join("info.json")
        };
        out.extend(dropbox_roots(&info));
    }
    let home = env("USERPROFILE").or_else(|| env("HOME"));
    if let Some(h) = home {
        for (provider, rel) in [
            (CloudProvider::GoogleDrive, "Google Drive"),
            (CloudProvider::GoogleDrive, "My Drive"),
            (CloudProvider::ICloud, "iCloudDrive"),
            (CloudProvider::ICloud, "Library/Mobile Documents"),
            (CloudProvider::Unknown, "Library/CloudStorage"),
        ] {
            let p = h.join(rel);
            if p.is_dir() {
                out.push(SyncRoot { provider, path: p });
            }
        }
    }
    out
}

/// Dropbox's `info.json`: `{"personal": {"path": "..."}, "business": {...}}`.
pub fn dropbox_roots(info_json: &Path) -> Vec<SyncRoot> {
    let Ok(bytes) = std::fs::read(info_json) else {
        return Vec::new();
    };
    let Ok(serde_json::Value::Object(map)) = serde_json::from_slice(&bytes) else {
        return Vec::new();
    };
    map.values()
        .filter_map(|v| v.get("path")?.as_str())
        .map(|p| SyncRoot {
            provider: CloudProvider::Dropbox,
            path: PathBuf::from(p),
        })
        .collect()
}

/// Lower-case comparison components without the `\\?\` prefix; for comparing only.
fn compare_parts(path: &Path) -> Vec<String> {
    let text = path.to_string_lossy().replace('/', "\\");
    let text = text
        .strip_prefix(r"\\?\UNC\")
        .map(|t| format!(r"\\{t}"))
        .unwrap_or_else(|| text.strip_prefix(r"\\?\").unwrap_or(&text).to_string());
    let sep: &[char] = if cfg!(windows) { &['\\'] } else { &['\\', '/'] };
    text.split(sep)
        .filter(|p| !p.is_empty())
        .map(|p| {
            if cfg!(any(windows, target_os = "macos")) {
                p.to_lowercase()
            } else {
                p.to_string()
            }
        })
        .collect()
}

/// `path` is `root` or inside it, compared component by component.
pub fn is_within(path: &Path, root: &Path) -> bool {
    let (p, r) = (compare_parts(path), compare_parts(root));
    !r.is_empty() && p.len() >= r.len() && p[..r.len()] == r[..]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveCheck {
    /// Where the version folder really is (FS-06, EX-10): links and `subst` followed.
    pub final_path: Option<PathBuf>,
    pub volume: Option<VolumeInfo>,
    /// The drive as players name it: `C:`; empty when there is no letter.
    pub drive: String,
    /// No link support (exFAT, FAT32), a network drive, or removable FAT (FS-01, FS-03,
    /// FS-04).
    pub unsupported: bool,
    pub cloud: Option<CloudProvider>,
}

fn drive_label(path: &Path) -> String {
    match path.components().next() {
        Some(Component::Prefix(p)) => match p.kind() {
            std::path::Prefix::Disk(l) | std::path::Prefix::VerbatimDisk(l) => {
                format!("{}:", l as char)
            }
            _ => String::new(),
        },
        _ => String::new(),
    }
}

/// A UNC path: `\\server\share` or `\\?\UNC\server\share` (FS-03). `\\?\C:\` is local.
pub fn is_network_path(path: &Path) -> bool {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return rest.len() >= 4 && rest[..4].eq_ignore_ascii_case(r"UNC\");
    }
    text.starts_with(r"\\") && !text.starts_with(r"\\.\")
}

pub fn drive_check(platform: &Platform, version: &Version, sync_roots: &[SyncRoot]) -> DriveCheck {
    let final_path = platform.identity.final_path(&version.path).ok();
    let judged = final_path.clone().unwrap_or_else(|| version.path.clone());
    let volume = platform.volumes.volume(&judged).ok();
    let remote_path = is_network_path(&judged);
    let unsupported = match &volume {
        Some(v) => {
            let fat = v.fs_name.to_ascii_lowercase().contains("fat");
            !v.supports_links || v.is_remote || remote_path || (v.is_removable && fat)
        }
        None => remote_path,
    };
    let cloud = platform
        .volumes
        .cloud_sync(&judged)
        .or_else(|| {
            sync_roots
                .iter()
                .find(|r| is_within(&judged, &r.path) || is_within(&version.path, &r.path))
                .map(|r| r.provider)
        })
        .or_else(|| {
            volume.as_ref().and_then(|v| {
                let fs = v.fs_name.to_ascii_lowercase();
                (fs.contains("googledrive") || fs.contains("drivefs"))
                    .then_some(CloudProvider::GoogleDrive)
            })
        });
    DriveCheck {
        drive: drive_label(&judged),
        final_path,
        volume,
        unsupported,
        cloud,
    }
}

pub fn provider_name(p: CloudProvider) -> Option<&'static str> {
    match p {
        CloudProvider::OneDrive => Some("OneDrive"),
        CloudProvider::Dropbox => Some("Dropbox"),
        CloudProvider::GoogleDrive => Some("Google Drive"),
        CloudProvider::ICloud => Some("iCloud"),
        CloudProvider::Unknown => None,
    }
}

// ---------------------------------------------------------------------------------------
// Folders moved by another tool, the lock

/// `WTF`, `Account` or the version folder is a link (EX-10, I-2); or, on Linux, `WTF` or
/// `Account` is spelled otherwise or has a twin that differs only in case (DECISIONS
/// 2026-12-10 night 6), shown the same way: the settings tree is not as the game made it.
pub fn moved_by_another_tool(platform: &Platform, version: &Version) -> bool {
    if matches!(
        version.settings,
        SettingsTree::Linked(_) | SettingsTree::NamesDifferOnlyInCase
    ) {
        return true;
    }
    if version.settings != SettingsTree::Present {
        return false;
    }
    match platform
        .identity
        .require_real_components(&version.accounts_dir(), &version.path)
    {
        Ok(()) => false,
        Err(e) => matches!(
            e.kind,
            PlatformErrorKind::ComponentIsLink { .. }
                | PlatformErrorKind::ComponentNotDirectory { .. }
        ),
    }
}

/// `<version>/Linkstone` or its `restore-points` is a link, not a folder, or on another
/// volume (EX-21). Absent is fine: nothing has been backed up yet.
pub fn restore_points_moved(platform: &Platform, version: &Version) -> bool {
    let dir = version.path.join(LINKSTONE_DIR);
    let root = dir.join(RESTORE_POINTS_DIR);
    for p in [&dir, &root] {
        match platform.links.inspect(p) {
            Ok(Node::Absent) => return false,
            Ok(Node::Directory { .. }) => {}
            _ => return true,
        }
    }
    let id = platform.identity.as_ref();
    match (id.identity(&version.path), id.identity(&root)) {
        (Ok(a), Ok(b)) => a.volume != b.volume,
        _ => true,
    }
}

/// Another Linkstone window holds this version's lock (CR-05, I-6), asked without taking
/// it or creating the lock file. "Cannot tell" counts as held (fail safe). If the app
/// itself is running an operation on this version, the caller already knows.
pub fn lock_held_elsewhere(platform: &Platform, version: &Version) -> bool {
    journal::lock_held(platform.fs.as_ref(), &version.path.join(LINKSTONE_DIR)).unwrap_or(true)
}

// ---------------------------------------------------------------------------------------
// Blockers

/// What stops a change now, in the interface's `Blocker` shape.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Blocker {
    GameRunning,
    BattleNetUpdating,
    UnsupportedDrive,
    CloudFolder {
        #[serde(skip_serializing_if = "Option::is_none")]
        service: Option<String>,
    },
    MovedByAnotherTool,
    RestorePointsMoved,
    OtherWindowsUser,
    OtherWindow,
    #[serde(rename_all = "camelCase")]
    NotEnoughSpace {
        drive: String,
        needed_bytes: u64,
        free_bytes: u64,
    },
}

pub struct CheckOptions<'a> {
    pub sync_roots: &'a [SyncRoot],
    pub session: &'a dyn SessionProbe,
    /// Bytes the next change needs on the version's drive, when known (FS-13, UN-03).
    pub need_bytes: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checks {
    pub blockers: Vec<Blocker>,
    pub game: GameCheck,
    pub battle_net: BattleNetState,
    pub drive: DriveCheck,
    pub session: Session,
    pub moved_by_another_tool: bool,
    pub restore_points_moved: bool,
    pub other_window: bool,
    pub free_bytes: Option<u64>,
}

impl Checks {
    /// Different Windows user, or a settings folder owned by one, or cannot tell: look
    /// only (PM-06). Started as administrator by the same user is allowed.
    pub fn other_windows_user(&self) -> bool {
        self.session.look_only()
    }
}

/// Every check for one version, read fresh.
pub fn blockers(platform: &Platform, version: &Version, options: &CheckOptions<'_>) -> Checks {
    let game = game_running(platform, version);
    let drive = drive_check(platform, version, options.sync_roots);
    let session = options.session.session(&settings_folder(platform, version));
    let moved = moved_by_another_tool(platform, version);
    let rp_moved = restore_points_moved(platform, version);
    let other_window = lock_held_elsewhere(platform, version);
    let free_bytes = platform.volumes.free_space(&version.path).ok();

    let mut list = Vec::new();
    if game.running {
        list.push(Blocker::GameRunning);
    }
    if drive.unsupported {
        list.push(Blocker::UnsupportedDrive);
    }
    if let Some(p) = drive.cloud {
        list.push(Blocker::CloudFolder {
            service: provider_name(p).map(str::to_string),
        });
    }
    if moved {
        list.push(Blocker::MovedByAnotherTool);
    }
    if rp_moved {
        list.push(Blocker::RestorePointsMoved);
    }
    if session.look_only() {
        list.push(Blocker::OtherWindowsUser);
    }
    if other_window {
        list.push(Blocker::OtherWindow);
    }
    if let (Some(need), Some(free)) = (options.need_bytes, free_bytes)
        && free < need
    {
        list.push(Blocker::NotEnoughSpace {
            drive: drive.drive.clone(),
            needed_bytes: need,
            free_bytes: free,
        });
    }
    Checks {
        blockers: list,
        game,
        battle_net: BattleNetState::Unknown,
        drive,
        session,
        moved_by_another_tool: moved,
        restore_points_moved: rp_moved,
        other_window,
        free_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn within_compares_components() {
        if cfg!(windows) {
            assert!(is_within(
                Path::new(r"\\?\C:\Users\X\OneDrive\Games\WoW"),
                Path::new(r"c:\users\x\onedrive")
            ));
            assert!(!is_within(
                Path::new(r"C:\Users\X\OneDriveBackup\WoW"),
                Path::new(r"C:\Users\X\OneDrive")
            ));
        }
        assert!(!is_within(Path::new("/a/b"), Path::new("")));
    }

    fn user(id: &str, elevated: bool) -> ProcessUser {
        ProcessUser {
            user: serde_json::from_value(serde_json::json!(id)).unwrap(),
            elevated,
        }
    }

    fn id(s: &str) -> UserId {
        serde_json::from_value(serde_json::json!(s)).unwrap()
    }

    #[test]
    fn session_decision() {
        let me = "S-1-5-21-1-2-3-1001";
        let other = "S-1-5-21-1-2-3-1002";
        let admins = "S-1-5-32-544";
        // The normal case, elevated or not, and a Program Files folder owned by a group.
        for elevated in [false, true] {
            let s = decide_session(Some(&user(me, elevated)), Some(&id(me)), Some(&id(me)));
            assert!(!s.look_only(), "{s:?}");
            assert_eq!(s.elevated, Some(elevated));
        }
        let s = decide_session(Some(&user(me, false)), Some(&id(me)), Some(&id(admins)));
        assert!(!s.look_only());
        // "Run as administrator" on a standard account runs as another user.
        let s = decide_session(Some(&user(other, true)), Some(&id(me)), Some(&id(me)));
        assert_eq!(s.same_user_as_shell, Some(false));
        assert!(s.look_only());
        // The settings belong to another person on this PC.
        let s = decide_session(Some(&user(me, false)), Some(&id(me)), Some(&id(other)));
        assert_eq!(s.owned_by_other_user, Some(true));
        assert!(s.look_only());
        // Anything unreadable fails safe.
        assert!(decide_session(None, Some(&id(me)), Some(&id(me))).look_only());
        assert!(decide_session(Some(&user(me, false)), None, Some(&id(me))).look_only());
        assert!(decide_session(Some(&user(me, false)), Some(&id(me)), None).look_only());
        assert!(!Session::normal().look_only());
        // Unix ids: root owns nothing that tells who plays.
        assert!(is_person("501") && !is_person("0"));
    }

    #[test]
    fn root_on_linux_or_macos_looks_only() {
        // `sudo` on Linux: current, desktop (the real uid) and a root-owned folder all
        // read as root. Without the rule nothing would stop it.
        let root = user("0", true);
        for owner in ["0", "1000"] {
            let s = decide_session(Some(&root), Some(&id("0")), Some(&id(owner)));
            assert_eq!(s.same_user_as_shell, Some(false), "{owner}");
            assert!(s.look_only());
        }
        // macOS: the console's owner is the person.
        let s = decide_session(Some(&root), Some(&id("501")), Some(&id("501")));
        assert!(s.look_only());
        // An ordinary user on Linux is unchanged.
        let s = decide_session(
            Some(&user("1000", false)),
            Some(&id("1000")),
            Some(&id("1000")),
        );
        assert!(!s.look_only());
        // A root-owned game folder, run by its person: allowed as before.
        let s = decide_session(
            Some(&user("1000", false)),
            Some(&id("1000")),
            Some(&id("0")),
        );
        assert!(!s.look_only());
    }

    #[test]
    fn network_paths() {
        assert!(is_network_path(Path::new(r"\\server\share\WoW")));
        assert!(is_network_path(Path::new(r"\\?\UNC\server\share")));
        assert!(!is_network_path(Path::new(r"\\?\C:\Games\WoW")));
        assert!(!is_network_path(Path::new(r"C:\Games\WoW")));
        assert!(!is_network_path(Path::new(
            "/Applications/World of Warcraft"
        )));
    }

    #[test]
    fn dropbox_info_json() {
        let dir = tempfile::tempdir().unwrap();
        let info = dir.path().join("info.json");
        std::fs::write(
            &info,
            br#"{"personal":{"path":"C:\\Users\\X\\Dropbox","host":1},"business":{"path":"D:\\Work Dropbox"}}"#,
        )
        .unwrap();
        let roots = dropbox_roots(&info);
        assert_eq!(roots.len(), 2);
        assert!(roots.iter().all(|r| r.provider == CloudProvider::Dropbox));
        assert!(dropbox_roots(&dir.path().join("missing.json")).is_empty());
    }
}
