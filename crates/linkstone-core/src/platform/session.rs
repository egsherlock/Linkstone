//! Who this process runs as, and who owns a folder (FAILURE-MODES PM-06).
//!
//! Plain functions, not a trait: the decision built on them ("same user: allowed;
//! elevated as a different user: look only") is a pure function of these values and is
//! tested with values, so nothing needs faking.

use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::PlatformError;

/// A user, opaque: a SID string such as `S-1-5-21-...` on Windows, the decimal uid on
/// Unix. Compare for equality only.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UserId(String);

impl UserId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[cfg(unix)]
    pub(crate) fn from_uid(uid: u32) -> Self {
        UserId(uid.to_string())
    }
}

impl fmt::Display for UserId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The user this process runs as, and whether it is elevated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessUser {
    pub user: UserId,
    /// Windows: the token is elevated (`TokenElevation`). Unix: the effective uid is 0.
    pub elevated: bool,
}

/// The user and elevation of this process's own token.
pub fn current_user() -> Result<ProcessUser, PlatformError> {
    imp::current_user()
}

/// The user signed in at the desktop. Windows: the token user of the shell's process
/// (`GetShellWindow`), which is who PM-06 compares against; an error when there is no
/// shell (a service, or no one signed in) or its token cannot be read. macOS: the owner
/// of `/dev/console`. Other Unix: the real uid.
pub fn desktop_user() -> Result<UserId, PlatformError> {
    imp::desktop_user()
}

/// The owner of `path` (following links, so the real folder's owner).
pub fn owner(path: &Path) -> Result<UserId, PlatformError> {
    imp::owner(path)
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use std::ffi::c_void;
    use std::path::Path;
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
    use windows_sys::Win32::Security::Authorization::{ConvertSidToStringSidW, GetSecurityInfo};
    use windows_sys::Win32::Security::{
        GetTokenInformation, PSECURITY_DESCRIPTOR, PSID, TOKEN_ELEVATION, TOKEN_USER,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcess, OpenProcessToken};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};

    use super::{ProcessUser, UserId};
    use crate::platform::windows::{FOLLOW, err, last_error, open_raw, verbatim_z};
    use crate::platform::{PlatformError, PlatformErrorKind};

    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_USER_CLASS: i32 = 1;
    const TOKEN_ELEVATION_CLASS: i32 = 20;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const READ_CONTROL: u32 = 0x0002_0000;
    const SE_FILE_OBJECT: i32 = 1;
    const OWNER_SECURITY_INFORMATION: u32 = 0x1;

    struct Owned(HANDLE);
    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: a handle this module opened; closed once.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    fn fail(op: &'static str, code: i32) -> PlatformError {
        PlatformError::new(op, None, crate::platform::kind_from_code(code), Some(code))
    }

    fn sid_string(op: &'static str, sid: PSID) -> Result<UserId, PlatformError> {
        let mut text: *mut u16 = null_mut();
        // SAFETY: `sid` is a valid SID from the caller; the output is LocalAlloc'd.
        if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
            return Err(fail(op, last_error()));
        }
        // SAFETY: `text` is a NUL-terminated wide string from the call above.
        let s = unsafe {
            let mut len = 0usize;
            while *text.add(len) != 0 {
                len += 1;
            }
            String::from_utf16_lossy(std::slice::from_raw_parts(text, len))
        };
        // SAFETY: allocated by ConvertSidToStringSidW with LocalAlloc.
        unsafe {
            LocalFree(text.cast::<c_void>());
        }
        Ok(UserId(s))
    }

    fn token_info(op: &'static str, token: &Owned, class: i32) -> Result<Vec<u64>, PlatformError> {
        let mut needed = 0u32;
        // SAFETY: a size query with no buffer.
        unsafe {
            GetTokenInformation(token.0, class, null_mut(), 0, &mut needed);
        }
        if needed == 0 {
            return Err(fail(op, last_error()));
        }
        // u64 storage keeps the buffer aligned for the pointer inside TOKEN_USER.
        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        // SAFETY: `buf` holds at least `needed` bytes.
        let ok = unsafe {
            GetTokenInformation(
                token.0,
                class,
                buf.as_mut_ptr().cast::<c_void>(),
                needed,
                &mut needed,
            )
        };
        if ok == 0 {
            return Err(fail(op, last_error()));
        }
        Ok(buf)
    }

    fn token_user(op: &'static str, token: &Owned) -> Result<UserId, PlatformError> {
        let buf = token_info(op, token, TOKEN_USER_CLASS)?;
        // SAFETY: GetTokenInformation filled `buf` with a TOKEN_USER (aligned: u64
        // storage); the SID it points to lives inside `buf`, which outlives this use.
        let sid = unsafe { (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid };
        sid_string(op, sid)
    }

    fn open_token(op: &'static str, process: HANDLE) -> Result<Owned, PlatformError> {
        let mut token: HANDLE = null_mut();
        // SAFETY: `process` is a valid process handle (or the current-process pseudo
        // handle); `token` receives a new handle.
        if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
            return Err(fail(op, last_error()));
        }
        Ok(Owned(token))
    }

    pub fn current_user() -> Result<ProcessUser, PlatformError> {
        const OP: &str = "current_user";
        // SAFETY: the pseudo handle needs no closing.
        let token = open_token(OP, unsafe { GetCurrentProcess() })?;
        let user = token_user(OP, &token)?;
        let elevation = token_info(OP, &token, TOKEN_ELEVATION_CLASS)?;
        // SAFETY: the buffer holds a TOKEN_ELEVATION.
        let elevated =
            unsafe { (*elevation.as_ptr().cast::<TOKEN_ELEVATION>()).TokenIsElevated } != 0;
        Ok(ProcessUser { user, elevated })
    }

    pub fn desktop_user() -> Result<UserId, PlatformError> {
        const OP: &str = "desktop_user";
        // SAFETY: no preconditions.
        let shell = unsafe { GetShellWindow() };
        if shell.is_null() {
            return Err(PlatformError::new(
                OP,
                None,
                PlatformErrorKind::NotFound,
                None,
            ));
        }
        let mut pid = 0u32;
        // SAFETY: `shell` is a window handle; `pid` receives the owning process id.
        unsafe {
            GetWindowThreadProcessId(shell, &mut pid);
        }
        if pid == 0 {
            return Err(PlatformError::new(
                OP,
                None,
                PlatformErrorKind::NotFound,
                None,
            ));
        }
        // SAFETY: plain call; a null result is checked.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if process.is_null() {
            return Err(fail(OP, last_error()));
        }
        let process = Owned(process);
        let token = open_token(OP, process.0)?;
        token_user(OP, &token)
    }

    pub fn owner(path: &Path) -> Result<UserId, PlatformError> {
        const OP: &str = "owner";
        let wz = verbatim_z(OP, path)?;
        let h = open_raw(&wz, READ_CONTROL, FOLLOW).map_err(|c| err(OP, path, c))?;
        let mut sid: PSID = null_mut();
        let mut sd: PSECURITY_DESCRIPTOR = null_mut();
        // SAFETY: valid handle; only the owner is requested; `sd` is LocalAlloc'd and
        // `sid` points inside it.
        let rc = unsafe {
            GetSecurityInfo(
                h.0,
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION,
                &mut sid,
                null_mut(),
                null_mut(),
                null_mut(),
                &mut sd,
            )
        };
        if rc != 0 {
            return Err(err(OP, path, rc as i32));
        }
        let result = sid_string(OP, sid);
        // SAFETY: allocated by GetSecurityInfo with LocalAlloc; `sid` is not used after.
        unsafe {
            LocalFree(sd);
        }
        result
    }
}

#[cfg(unix)]
mod imp {
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;

    use super::{ProcessUser, UserId};
    use crate::platform::PlatformError;

    #[allow(unsafe_code)]
    fn ids() -> (u32, u32) {
        // SAFETY: getuid and geteuid cannot fail.
        unsafe { (libc::getuid(), libc::geteuid()) }
    }

    pub fn current_user() -> Result<ProcessUser, PlatformError> {
        let (_, euid) = ids();
        Ok(ProcessUser {
            user: UserId(euid.to_string()),
            elevated: euid == 0,
        })
    }

    pub fn desktop_user() -> Result<UserId, PlatformError> {
        #[cfg(target_os = "macos")]
        {
            let console = Path::new("/dev/console");
            std::fs::metadata(console)
                .map(|m| UserId(m.uid().to_string()))
                .map_err(|e| PlatformError::from_io("desktop_user", console, &e))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let (uid, _) = ids();
            Ok(UserId(uid.to_string()))
        }
    }

    pub fn owner(path: &Path) -> Result<UserId, PlatformError> {
        std::fs::metadata(path)
            .map(|m| UserId(m.uid().to_string()))
            .map_err(|e| PlatformError::from_io("owner", path, &e))
    }
}
