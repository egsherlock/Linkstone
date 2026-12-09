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

    use super::Denial;
    use crate::platform::{PlatformError, PlatformErrorKind};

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
}
