//! Carrying modified times over to the copy. The core's `Fs` has no call for this, so it
//! is a small trait of its own; it is only ever called on a path inside the new backup
//! folder, after that path's identity was checked.

use std::path::Path;

use jiff::Timestamp;
use linkstone_core::platform::PlatformError;

pub trait SetTimes: Send + Sync {
    /// Set the last write time of the object at `path` itself (a link is not followed).
    fn set_modified(&self, path: &Path, t: Timestamp) -> Result<(), PlatformError>;
}

/// The real implementation for this OS.
#[derive(Debug, Default, Clone, Copy)]
pub struct NativeTimes;

fn system_time(t: Timestamp) -> std::time::SystemTime {
    let ns = t.as_nanosecond();
    let d = std::time::Duration::from_nanos(u64::try_from(ns.unsigned_abs()).unwrap_or(u64::MAX));
    if ns >= 0 {
        std::time::UNIX_EPOCH + d
    } else {
        std::time::UNIX_EPOCH - d
    }
}

impl SetTimes for NativeTimes {
    #[cfg(windows)]
    fn set_modified(&self, path: &Path, t: Timestamp) -> Result<(), PlatformError> {
        use std::os::windows::fs::OpenOptionsExt;
        const OP: &str = "set_modified";
        const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        let v = linkstone_core::platform::windows::verbatim_path(path)?;
        let f = std::fs::OpenOptions::new()
            .access_mode(FILE_WRITE_ATTRIBUTES)
            .share_mode(0x7)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&v)
            .map_err(|e| PlatformError::from_io(OP, path, &e))?;
        f.set_modified(system_time(t))
            .map_err(|e| PlatformError::from_io(OP, path, &e))
    }

    #[cfg(unix)]
    fn set_modified(&self, path: &Path, t: Timestamp) -> Result<(), PlatformError> {
        use std::os::unix::fs::OpenOptionsExt;
        const OP: &str = "set_modified";
        // O_NOFOLLOW: a link at the last component is refused, never followed.
        let no_follow = if cfg!(any(target_os = "macos", target_os = "ios")) {
            0x100
        } else if cfg!(any(target_arch = "aarch64", target_arch = "arm")) {
            0o100_000
        } else {
            0o400_000
        };
        let f = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(no_follow)
            .open(path)
            .map_err(|e| PlatformError::from_io(OP, path, &e))?;
        f.set_modified(system_time(t))
            .map_err(|e| PlatformError::from_io(OP, path, &e))
    }

    #[cfg(not(any(windows, unix)))]
    fn set_modified(&self, path: &Path, _t: Timestamp) -> Result<(), PlatformError> {
        Err(PlatformError::new(
            "set_modified",
            Some(path),
            linkstone_core::platform::PlatformErrorKind::Unsupported,
            None,
        ))
    }
}
