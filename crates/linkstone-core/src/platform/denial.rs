//! Why a move, removal or replace was refused (FAILURE-MODES PM-01, A-10, LK-05 to LK-07).
//!
//! Error 5 is not one error: it comes back for a file open inside, a subfolder held open,
//! a process whose working folder is inside, and a real permission problem; a handle on
//! the item itself without delete-sharing gives 32 (TESTED E1-E3, E9, E22). The engine
//! calls [`diagnose`] after such a failure (and after PM-01's retries) to choose one of
//! the three messages. Nothing here changes anything or starts a program.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::PlatformError;

/// What kind of program holds a file, as Restart Manager reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HolderKind {
    /// A program with a window.
    Application,
    Service,
    /// Explorer (a folder window or a preview, LK-06).
    Explorer,
    Console,
    Other,
}

/// A program holding a file open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holder {
    /// The name Restart Manager gives: the window title's application name, or the
    /// service's display name ("CurseForge", "Windows Explorer").
    pub name: String,
    pub pid: u32,
    pub kind: HolderKind,
}

/// The cause, mapped to the messages of DESIGN "Messages".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Denial {
    /// Named programs have files open inside (message "CurseForge has one of its files
    /// open").
    HeldBy { holders: Vec<Holder> },
    /// The item itself is open without delete-sharing (32), for example a folder window
    /// or a program sitting on it. Unnamed "in use" message.
    ItemHeld,
    /// The user has the rights, but something unnamed holds it: a file or subfolder open
    /// by a program Restart Manager cannot see, or a command window whose working folder
    /// is inside (LK-07). Unnamed "in use" message, with its folder-window hint.
    HeldUnnamed,
    /// Neither the item may be deleted nor its parent asked to delete it: a real
    /// permission problem ("Windows won't let Linkstone change WoW2's settings").
    NoPermission,
    /// Nothing cheap could tell (Unix, or a probe that itself failed).
    Unknown,
}

/// Find out why `path` (a file or folder that a move, removal or replace just failed
/// on) cannot be changed. Probes ask for access without using it; Restart Manager is
/// asked about the files under `path` (at most [`MAX_FILES`], never following links).
pub fn diagnose(path: &Path) -> Result<Denial, PlatformError> {
    imp::diagnose(path)
}

/// A fuller answer than [`Denial`], with the causes that only exist on macOS. New causes
/// may be added, so match with a wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[non_exhaustive]
pub enum DenialReason {
    /// What [`diagnose`] found; always this on Windows.
    Diagnosed { denial: Denial },
    /// The item or the folder it is in carries the user "Locked" flag (macOS `uchg`,
    /// `uappnd`): the Mac's read-only. Its owner can clear it, so ask first, as CP-08
    /// does for a read-only file.
    Locked { at: std::path::PathBuf },
    /// A flag only an administrator can clear (`schg`), or System Integrity Protection
    /// (`SF_RESTRICTED`). Linkstone never changes these.
    SystemProtected { at: std::path::PathBuf },
    /// macOS privacy protection (TCC) refused access: the folder is in Desktop, Documents,
    /// Downloads, iCloud Drive, or on a removable or network volume, and Linkstone has
    /// not been allowed there (System Settings, Privacy & Security, Files and Folders).
    PrivacyProtected,
    /// The folder it is in belongs to another user, or is sticky and the item is someone
    /// else's: the "may belong to another user on this computer" message.
    OtherOwner { owner: super::session::UserId },
}

/// Why `path` cannot be changed, with the macOS causes told apart (PM-01, PM-05, MAC.md
/// 4). Windows returns [`DenialReason::Diagnosed`]. On Unix, in order: flags on the item,
/// then on its folder; the folder's ownership and sticky bit; the folder's write
/// permission (EACCES: ownership, EPERM on macOS: privacy protection); else
/// [`Denial::Unknown`]. Nothing is changed or started.
pub fn explain(path: &Path) -> Result<DenialReason, PlatformError> {
    #[cfg(windows)]
    {
        Ok(DenialReason::Diagnosed {
            denial: diagnose(path)?,
        })
    }
    #[cfg(unix)]
    {
        imp::explain(path)
    }
}

/// How many files under a folder are put to Restart Manager.
pub const MAX_FILES: usize = 2000;

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::System::RestartManager::{
        RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources, RmStartSession,
    };

    use super::{Denial, Holder, HolderKind, MAX_FILES};
    use crate::platform::windows::{NO_FOLLOW, err, open_raw, verbatim_z};
    use crate::platform::{EntryKind, Fs, Native, PlatformError};

    const DELETE: u32 = 0x0001_0000;
    const FILE_READ_ATTRIBUTES: u32 = 0x0080;
    const FILE_DELETE_CHILD: u32 = 0x0040;
    const ERROR_MORE_DATA: u32 = 234;

    pub fn diagnose(path: &Path) -> Result<Denial, PlatformError> {
        const OP: &str = "diagnose";
        let wz = verbatim_z(OP, path)?;
        // Ask for DELETE on the item with full sharing: 32 means a handle on the item
        // itself without delete-sharing (TESTED E2); 5 means no right to delete it.
        let item_denied = match open_raw(&wz, DELETE | FILE_READ_ATTRIBUTES, NO_FOLLOW) {
            Ok(_) => false,
            Err(32 | 33) => return Ok(Denial::ItemHeld),
            Err(5) => true,
            Err(c) => return Err(err(OP, path, c)),
        };
        // A delete is also allowed through the parent's FILE_DELETE_CHILD.
        let parent_denied = match path.parent() {
            Some(parent) => {
                let pz = verbatim_z(OP, parent)?;
                match open_raw(&pz, FILE_DELETE_CHILD | FILE_READ_ATTRIBUTES, NO_FOLLOW) {
                    Ok(_) => false,
                    Err(5) => true,
                    Err(c) => return Err(err(OP, parent, c)),
                }
            }
            None => true,
        };
        if item_denied && parent_denied {
            return Ok(Denial::NoPermission);
        }
        // Restart Manager itself failing leaves the unnamed message, which is true.
        let holders = restart_manager(&files_under(path)).unwrap_or_default();
        Ok(if holders.is_empty() {
            Denial::HeldUnnamed
        } else {
            Denial::HeldBy { holders }
        })
    }

    /// `path` itself if it is a file, else the files under it (links never followed).
    fn files_under(path: &Path) -> Vec<PathBuf> {
        let n = Native::default();
        match n.file_info(path) {
            Ok(info) if !info.is_dir => return vec![path.to_path_buf()],
            Ok(_) => {}
            Err(_) => return Vec::new(),
        }
        let mut out = Vec::new();
        if let Ok(entries) = crate::walk::walk(&n, path) {
            for e in entries {
                if e.kind == EntryKind::File {
                    out.push(path.join(e.rel));
                    if out.len() >= MAX_FILES {
                        break;
                    }
                }
            }
        }
        out
    }

    /// Restart Manager session over `files`; returns the processes holding any of them.
    fn restart_manager(files: &[PathBuf]) -> Result<Vec<Holder>, u32> {
        if files.is_empty() {
            return Ok(Vec::new());
        }
        let mut session = 0u32;
        let mut key = [0u16; 33]; // CCH_RM_SESSION_KEY + 1
        // SAFETY: valid out pointers; `key` holds CCH_RM_SESSION_KEY + 1 units.
        let rc = unsafe { RmStartSession(&mut session, 0, key.as_mut_ptr()) };
        if rc != 0 {
            return Err(rc);
        }
        let result = (|| {
            // Restart Manager takes ordinary paths; the \\?\ form is used when a path is
            // too long for one.
            let wide: Vec<Vec<u16>> = files
                .iter()
                .map(|f| {
                    let mut w: Vec<u16> = if f.as_os_str().len() < 248 {
                        f.as_os_str().encode_wide().collect()
                    } else {
                        let mut v = verbatim_z("diagnose", f).unwrap_or_default();
                        v.pop();
                        v
                    };
                    w.push(0);
                    w
                })
                .collect();
            let ptrs: Vec<*const u16> = wide.iter().map(|w| w.as_ptr()).collect();
            // SAFETY: `ptrs` holds `ptrs.len()` NUL-terminated strings that outlive the call.
            let rc = unsafe {
                RmRegisterResources(
                    session,
                    ptrs.len() as u32,
                    ptrs.as_ptr(),
                    0,
                    null(),
                    0,
                    null(),
                )
            };
            if rc != 0 {
                return Err(rc);
            }
            let mut needed = 0u32;
            let mut reasons = 0u32;
            let mut infos: Vec<RM_PROCESS_INFO> = Vec::new();
            for _ in 0..3 {
                let mut count = infos.len() as u32;
                let ptr = if infos.is_empty() {
                    null_mut()
                } else {
                    infos.as_mut_ptr()
                };
                // SAFETY: `ptr` holds `count` RM_PROCESS_INFO (or is null with 0).
                let rc = unsafe { RmGetList(session, &mut needed, &mut count, ptr, &mut reasons) };
                if rc == 0 {
                    infos.truncate(count as usize);
                    return Ok(infos);
                }
                if rc != ERROR_MORE_DATA {
                    return Err(rc);
                }
                // SAFETY: an all-zero RM_PROCESS_INFO is valid plain data.
                infos = vec![unsafe { std::mem::zeroed() }; needed as usize + 1];
            }
            Err(ERROR_MORE_DATA)
        })();
        // SAFETY: the session started above.
        unsafe {
            RmEndSession(session);
        }
        let infos = result?;
        Ok(infos
            .iter()
            .map(|i| {
                let end = i
                    .strAppName
                    .iter()
                    .position(|&u| u == 0)
                    .unwrap_or(i.strAppName.len());
                Holder {
                    name: String::from_utf16_lossy(&i.strAppName[..end]),
                    pid: i.Process.dwProcessId,
                    kind: match i.ApplicationType {
                        1 | 2 => HolderKind::Application,
                        3 => HolderKind::Service,
                        4 => HolderKind::Explorer,
                        5 => HolderKind::Console,
                        _ => HolderKind::Other,
                    },
                }
            })
            .collect())
    }
}

#[cfg(unix)]
#[allow(unsafe_code)]
mod imp {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    use super::{Denial, DenialReason};
    use crate::platform::session::UserId;
    use crate::platform::{PlatformError, PlatformErrorKind};
    use std::os::unix::fs::MetadataExt;

    /// Unix renames and removals need write and search on the parent folder; that is
    /// the only cheap question. Open files do not block them, so a refusal with the
    /// rights in place is reported as unknown.
    pub fn diagnose(path: &Path) -> Result<Denial, PlatformError> {
        let Some(parent) = path.parent() else {
            return Ok(Denial::Unknown);
        };
        let c = CString::new(parent.as_os_str().as_bytes()).map_err(|_| {
            PlatformError::new("diagnose", Some(path), PlatformErrorKind::BadPath, None)
        })?;
        // SAFETY: `c` is NUL-terminated; access(2) only asks.
        let rc = unsafe { libc::access(c.as_ptr(), libc::W_OK | libc::X_OK) };
        Ok(if rc != 0 {
            Denial::NoPermission
        } else {
            Denial::Unknown
        })
    }

    #[cfg(target_os = "macos")]
    fn flags(md: &std::fs::Metadata) -> u32 {
        use std::os::macos::fs::MetadataExt as _;
        md.st_flags()
    }

    #[cfg(not(target_os = "macos"))]
    fn flags(_md: &std::fs::Metadata) -> u32 {
        0
    }

    fn flag_reason(md: &std::fs::Metadata, at: &Path) -> Option<DenialReason> {
        use crate::platform::unix::{
            SF_APPEND, SF_IMMUTABLE, SF_RESTRICTED, UF_APPEND, UF_IMMUTABLE,
        };
        let f = flags(md);
        if f & (SF_IMMUTABLE | SF_APPEND | SF_RESTRICTED) != 0 {
            Some(DenialReason::SystemProtected {
                at: at.to_path_buf(),
            })
        } else if f & (UF_IMMUTABLE | UF_APPEND) != 0 {
            Some(DenialReason::Locked {
                at: at.to_path_buf(),
            })
        } else {
            None
        }
    }

    pub fn explain(path: &Path) -> Result<DenialReason, PlatformError> {
        const OP: &str = "explain";
        let err = |e: &std::io::Error, p: &Path| PlatformError::from_io(OP, p, e);
        let Some(parent) = path.parent() else {
            return Ok(DenialReason::Diagnosed {
                denial: Denial::Unknown,
            });
        };
        // A name that does not exist yet (creating a new file was refused) is judged by
        // its folder alone.
        let item = match std::fs::symlink_metadata(path) {
            Ok(md) => Some(md),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(err(&e, path)),
        };
        if let Some(r) = item.as_ref().and_then(|md| flag_reason(md, path)) {
            return Ok(r);
        }
        let folder = std::fs::symlink_metadata(parent).map_err(|e| err(&e, parent))?;
        if let Some(r) = flag_reason(&folder, parent) {
            return Ok(r);
        }
        // SAFETY: geteuid cannot fail.
        let me = unsafe { libc::geteuid() };
        // S_ISVTX, the sticky bit (chmod(2)); its C type differs between Linux and macOS.
        let sticky = folder.mode() & 0o1000 != 0;
        if let Some(item) = &item
            && sticky
            && item.uid() != me
            && folder.uid() != me
            && me != 0
        {
            return Ok(DenialReason::OtherOwner {
                owner: UserId::from_uid(item.uid()),
            });
        }
        let c = CString::new(parent.as_os_str().as_bytes())
            .map_err(|_| PlatformError::new(OP, Some(path), PlatformErrorKind::BadPath, None))?;
        // SAFETY: NUL-terminated; access(2) only asks.
        if unsafe { libc::access(c.as_ptr(), libc::W_OK | libc::X_OK) } != 0 {
            let errno = std::io::Error::last_os_error().raw_os_error();
            return Ok(match errno {
                // macOS privacy protection answers EPERM where the mode bits would allow.
                Some(libc::EPERM) if cfg!(target_os = "macos") => DenialReason::PrivacyProtected,
                Some(libc::EACCES) if folder.uid() != me => DenialReason::OtherOwner {
                    owner: UserId::from_uid(folder.uid()),
                },
                _ => DenialReason::Diagnosed {
                    denial: Denial::NoPermission,
                },
            });
        }
        // Reading the folder can still be refused by privacy protection while access(2)
        // says yes (TCC is checked when the folder is opened).
        if cfg!(target_os = "macos")
            && let Err(e) = std::fs::read_dir(parent)
            && e.raw_os_error() == Some(libc::EPERM)
        {
            return Ok(DenialReason::PrivacyProtected);
        }
        Ok(DenialReason::Diagnosed {
            denial: Denial::Unknown,
        })
    }
}
