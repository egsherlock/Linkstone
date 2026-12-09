//! Running processes, and matching a running image to a game version (LK-01, LK-03,
//! MAC.md 1, 2 and 7).
//!
//! The scan crate's `SystemProcesses` (over `sysinfo`) is the probe the app uses; this
//! module adds a direct Unix probe with no dependency, and the bundle match that macOS
//! needs, where the running image is a file deep inside `<version>/<Name>.app`.

use std::path::Path;

use super::Identity;
#[cfg(unix)]
use super::{PlatformError, ProcessProbe, RunningProcess};

/// The Battle.net launcher's bundle in `/Applications`. UNVERIFIED (MAC.md 2): taken from
/// player reports, not checked on a Mac.
pub const MAC_BATTLE_NET_BUNDLE: &str = "Battle.net.app";

/// Whether the running image `exe` lies inside `bundle` (a game's `.app` folder), judged
/// by file identity, never by string (I-1): each folder above `exe` is compared with the
/// bundle's identity, so a path reached through a symlink, a firmlink
/// (`/System/Volumes/Data/Applications`) or a different spelling still matches.
pub fn exe_in_bundle(exe: &Path, bundle: &Path, identity: &dyn Identity) -> bool {
    let Ok(target) = identity.identity(bundle) else {
        return false;
    };
    let mut p = exe.parent();
    while let Some(dir) = p {
        if identity.identity(dir).is_ok_and(|id| id == target) {
            return true;
        }
        p = dir.parent();
    }
    false
}

/// A process probe with no dependency: `/proc` on Linux, libproc on macOS. A process
/// whose image path cannot be read (another user's, or protected) is still listed, with
/// its name and no path, so a game-named one can count as running (LK-03).
#[cfg(unix)]
#[derive(Debug, Default, Clone, Copy)]
pub struct NativeProcesses;

#[cfg(unix)]
impl ProcessProbe for NativeProcesses {
    fn running_processes(&self) -> Result<Vec<RunningProcess>, PlatformError> {
        imp::list()
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    use crate::platform::{PlatformError, RunningProcess};

    /// `/proc/<pid>/exe` is a link to the image (unreadable for other users' processes);
    /// `/proc/<pid>/comm` holds the name, cut to 15 bytes by the kernel (proc(5)).
    pub fn list() -> Result<Vec<RunningProcess>, PlatformError> {
        let proc_dir = Path::new("/proc");
        let entries = std::fs::read_dir(proc_dir)
            .map_err(|e| PlatformError::from_io("running_processes", proc_dir, &e))?;
        let mut out = Vec::new();
        for e in entries.flatten() {
            let name = e.file_name();
            if !name.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let dir = e.path();
            let exe: Option<PathBuf> = std::fs::read_link(dir.join("exe")).ok();
            let pname = match exe.as_deref().and_then(Path::file_name) {
                Some(n) => n.to_os_string(),
                None => match std::fs::read(dir.join("comm")) {
                    Ok(mut b) => {
                        while b.last() == Some(&b'\n') {
                            b.pop();
                        }
                        OsString::from(String::from_utf8_lossy(&b).into_owned())
                    }
                    // The process ended while it was being read.
                    Err(_) => continue,
                },
            };
            out.push(RunningProcess { name: pname, exe });
        }
        Ok(out)
    }
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod imp {
    use std::ffi::{OsString, c_void};
    use std::os::unix::ffi::OsStringExt;
    use std::path::{Path, PathBuf};

    use crate::platform::{PlatformError, PlatformErrorKind, RunningProcess};

    /// libproc: `proc_listallpids` for every pid, `proc_pidpath` for each image path
    /// (fails for processes this user may not inspect), `proc_name` for the name then
    /// (<libproc.h>).
    pub fn list() -> Result<Vec<RunningProcess>, PlatformError> {
        // SAFETY: a null buffer asks for the number of pids.
        let n = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
        if n <= 0 {
            return Err(PlatformError::new(
                "running_processes",
                None,
                PlatformErrorKind::Other,
                None,
            ));
        }
        let mut pids = vec![0 as libc::c_int; n as usize + 64];
        let bytes = (pids.len() * std::mem::size_of::<libc::c_int>()) as libc::c_int;
        // SAFETY: `pids` holds `bytes` bytes.
        let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast::<c_void>(), bytes) };
        if n <= 0 {
            return Err(PlatformError::new(
                "running_processes",
                None,
                PlatformErrorKind::Other,
                None,
            ));
        }
        pids.truncate(n as usize);
        let mut out = Vec::new();
        for pid in pids.into_iter().filter(|&p| p > 0) {
            let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
            // SAFETY: `buf` holds PROC_PIDPATHINFO_MAXSIZE bytes.
            let len = unsafe {
                libc::proc_pidpath(pid, buf.as_mut_ptr().cast::<c_void>(), buf.len() as u32)
            };
            let exe = (len > 0).then(|| {
                buf.truncate(len as usize);
                PathBuf::from(OsString::from_vec(buf))
            });
            let name = match exe.as_deref().and_then(Path::file_name) {
                Some(n) => n.to_os_string(),
                None => {
                    let mut nb = vec![0u8; 256];
                    // SAFETY: `nb` holds 256 bytes.
                    let l = unsafe {
                        libc::proc_name(pid, nb.as_mut_ptr().cast::<c_void>(), nb.len() as u32)
                    };
                    if l <= 0 {
                        continue;
                    }
                    nb.truncate(l as usize);
                    OsString::from_vec(nb)
                }
            };
            out.push(RunningProcess { name, exe });
        }
        Ok(out)
    }
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
mod imp {
    use crate::platform::{PlatformError, PlatformErrorKind, RunningProcess};

    pub fn list() -> Result<Vec<RunningProcess>, PlatformError> {
        Err(PlatformError::new(
            "running_processes",
            None,
            PlatformErrorKind::Unsupported,
            None,
        ))
    }
}
