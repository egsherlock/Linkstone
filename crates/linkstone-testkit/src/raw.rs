//! Raw Windows calls the fixtures need and the core deliberately does not offer: setting a
//! junction's reparse data with any substitute and print name (to build the hostile links
//! of FAILURE-MODES section 2 and test 1), setting attributes on a link object, and
//! looking up 8.3 and volume-GUID forms of a path.
//!
//! Callers must pass paths already checked by [`crate::Guard`].

use std::ffi::{OsStr, OsString, c_void};
use std::mem::size_of;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use linkstone_core::platform::windows::verbatim_path;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_BASIC_INFO, GetFileInformationByHandleEx, GetShortPathNameW,
    GetVolumeNameForVolumeMountPointW, GetVolumePathNameW, SetFileInformationByHandle,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

const FSCTL_SET_REPARSE_POINT: u32 = 0x0009_00A4;
const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_READ_ATTRIBUTES: u32 = 0x0080;
const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
const OPEN_EXISTING: u32 = 3;
const FLAGS_NO_FOLLOW: u32 = 0x0200_0000 | 0x0020_0000;
const FILE_BASIC_INFO_CLASS: i32 = 0;
pub const FILE_ATTRIBUTE_READONLY: u32 = 0x1;

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened by CreateFileW below; closed once.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn z(path: &Path) -> Vec<u16> {
    let v = verbatim_path(path).expect("absolute plain path");
    let mut w: Vec<u16> = v.as_os_str().encode_wide().collect();
    w.push(0);
    w
}

fn open_no_follow(path: &Path, access: u32) -> std::io::Result<Handle> {
    let w = z(path);
    // SAFETY: NUL-terminated path; null security attributes and template allowed.
    let h = unsafe {
        CreateFileW(
            w.as_ptr(),
            access,
            7,
            null(),
            OPEN_EXISTING,
            FLAGS_NO_FOLLOW,
            null_mut(),
        )
    };
    if h == INVALID_HANDLE_VALUE {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(Handle(h))
    }
}

/// Set mount-point reparse data on the existing empty folder `dir` with exactly these
/// names (UTF-16, no terminators). This is how every fixture junction is made, so the
/// stored target is under the test's control (empty print name, relative target, upper
/// case with a trailing backslash, a volume GUID...).
pub fn set_mount_point(dir: &Path, substitute: &[u16], print: &[u16]) -> std::io::Result<()> {
    let h = open_no_follow(dir, GENERIC_WRITE)?;
    let sub_bytes = substitute.len() * 2;
    let print_bytes = print.len() * 2;
    let path_buffer = sub_bytes + 2 + print_bytes + 2;
    let data_len = 8 + path_buffer;
    let mut buf: Vec<u8> = Vec::with_capacity(8 + data_len);
    buf.extend_from_slice(&IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
    buf.extend_from_slice(&(data_len as u16).to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes()); // substitute offset
    buf.extend_from_slice(&(sub_bytes as u16).to_le_bytes());
    buf.extend_from_slice(&((sub_bytes + 2) as u16).to_le_bytes()); // print offset
    buf.extend_from_slice(&(print_bytes as u16).to_le_bytes());
    for u in substitute
        .iter()
        .chain([0u16].iter())
        .chain(print)
        .chain([0u16].iter())
    {
        buf.extend_from_slice(&u.to_le_bytes());
    }
    let mut returned = 0u32;
    // SAFETY: `buf` holds a complete REPARSE_DATA_BUFFER of the stated length.
    let ok = unsafe {
        DeviceIoControl(
            h.0,
            FSCTL_SET_REPARSE_POINT,
            buf.as_ptr().cast::<c_void>(),
            buf.len() as u32,
            null_mut(),
            0,
            &mut returned,
            null_mut(),
        )
    };
    if ok == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// The NT form `\??\C:\...` of an absolute path, without following anything.
pub fn nt_target(target: &Path) -> Vec<u16> {
    let v = verbatim_path(target).expect("absolute plain path");
    let units: Vec<u16> = v.as_os_str().encode_wide().collect();
    let mut out: Vec<u16> = r"\??\".encode_utf16().collect();
    out.extend_from_slice(&units[4..]); // after \\?\
    out
}

/// The DOS form `C:\...` of an absolute path, for print names.
pub fn dos_form(target: &Path) -> Vec<u16> {
    let v = verbatim_path(target).expect("absolute plain path");
    v.as_os_str().encode_wide().skip(4).collect()
}

/// Set or clear read-only on the object at `path` itself (a link is not followed).
pub fn set_read_only(path: &Path, on: bool) -> std::io::Result<()> {
    let h = open_no_follow(path, FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES)?;
    // SAFETY: zeroed FILE_BASIC_INFO is a valid out buffer.
    let mut info: FILE_BASIC_INFO = unsafe { std::mem::zeroed() };
    // SAFETY: correctly sized buffer for FileBasicInfo.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            h.0,
            FILE_BASIC_INFO_CLASS,
            (&raw mut info).cast::<c_void>(),
            size_of::<FILE_BASIC_INFO>() as u32,
        )
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error());
    }
    let attrs = if on {
        info.FileAttributes | FILE_ATTRIBUTE_READONLY
    } else {
        info.FileAttributes & !FILE_ATTRIBUTE_READONLY
    };
    let set = FILE_BASIC_INFO {
        CreationTime: 0,
        LastAccessTime: 0,
        LastWriteTime: 0,
        ChangeTime: 0,
        FileAttributes: if attrs == 0 { 0x80 } else { attrs },
    };
    // SAFETY: correctly sized FILE_BASIC_INFO.
    let ok = unsafe {
        SetFileInformationByHandle(
            h.0,
            FILE_BASIC_INFO_CLASS,
            (&raw const set).cast::<c_void>(),
            size_of::<FILE_BASIC_INFO>() as u32,
        )
    };
    if ok == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// The 8.3 form of an existing path, if the volume made one that differs.
pub fn short_path(path: &Path) -> Option<PathBuf> {
    let w = z(path);
    let mut buf = vec![0u16; 4096];
    // SAFETY: NUL-terminated input; `buf` holds 4096 u16s.
    let n = unsafe { GetShortPathNameW(w.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) };
    if n == 0 || n as usize >= buf.len() {
        return None;
    }
    buf.truncate(n as usize);
    let short = PathBuf::from(OsString::from_wide(&buf));
    let long = verbatim_path(path).ok()?;
    (short != long).then_some(short)
}

/// `\??\Volume{GUID}\rest` for an existing path on a lettered volume.
pub fn volume_guid_target(path: &Path) -> Option<Vec<u16>> {
    let dos = dos_form(path);
    let mut dz = dos.clone();
    dz.push(0);
    let mut root = vec![0u16; 1024];
    // SAFETY: NUL-terminated input, 1024-unit output.
    let ok = unsafe { GetVolumePathNameW(dz.as_ptr(), root.as_mut_ptr(), root.len() as u32) };
    if ok == 0 {
        return None;
    }
    let root_len = root.iter().position(|&u| u == 0)?;
    root.truncate(root_len + 1);
    let mut guid = vec![0u16; 64];
    // SAFETY: NUL-terminated mount point, 64-unit output (a GUID path is 49).
    let ok = unsafe {
        GetVolumeNameForVolumeMountPointW(root.as_ptr(), guid.as_mut_ptr(), guid.len() as u32)
    };
    if ok == 0 {
        return None;
    }
    let glen = guid.iter().position(|&u| u == 0)?;
    guid.truncate(glen); // \\?\Volume{...}\
    let mut out: Vec<u16> = r"\??\".encode_utf16().collect();
    out.extend_from_slice(&guid[4..]);
    out.extend_from_slice(&dos[root_len..]);
    Some(out)
}

/// The last Win32 error, for messages.
pub fn last_error() -> u32 {
    // SAFETY: no preconditions.
    unsafe { GetLastError() }
}

/// Wide units of an `OsStr`.
pub fn units(s: &OsStr) -> Vec<u16> {
    s.encode_wide().collect()
}

/// Try to switch on per-folder case sensitivity for the empty folder `dir` (EX-25). Fails
/// on Windows builds or volumes without the feature (it usually needs the Windows
/// Subsystem for Linux component).
pub fn set_case_sensitive(dir: &Path) -> std::io::Result<()> {
    const FILE_CASE_SENSITIVE_INFO_CLASS: i32 = 23;
    let h = open_no_follow(dir, FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES)?;
    let flags: u32 = 1;
    // SAFETY: FILE_CASE_SENSITIVE_INFO is one ULONG.
    let ok = unsafe {
        SetFileInformationByHandle(
            h.0,
            FILE_CASE_SENSITIVE_INFO_CLASS,
            (&raw const flags).cast::<c_void>(),
            size_of::<u32>() as u32,
        )
    };
    if ok == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Replace the access list of `path` with one written in SDDL (for example
/// `D:P(D;;SD;;;<sid>)(A;OICI;FA;;;<sid>)`), to build PM-01's deny-permission cases.
/// The owner can always put a full-access list back.
pub fn set_dacl_sddl(path: &Path, sddl: &str) -> std::io::Result<()> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW;
    use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SetFileSecurityW};
    const DACL_SECURITY_INFORMATION: u32 = 0x4;
    let mut text: Vec<u16> = sddl.encode_utf16().collect();
    text.push(0);
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: NUL-terminated SDDL; `sd` receives a LocalAlloc'd descriptor.
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(text.as_ptr(), 1, &mut sd, null_mut())
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error());
    }
    let w = z(path);
    // SAFETY: NUL-terminated path and a valid descriptor.
    let ok = unsafe { SetFileSecurityW(w.as_ptr(), DACL_SECURITY_INFORMATION, sd) };
    let result = if ok == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    };
    // SAFETY: allocated by the conversion above.
    unsafe {
        LocalFree(sd);
    }
    result
}
