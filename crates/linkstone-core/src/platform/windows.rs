//! Windows implementation over `windows-sys` and `junction` (ARCHITECTURE 5, 6.3).
//!
//! Every path handed to a Win32 call carries the `\\?\` prefix and is built from the
//! caller's names without trimming or normalising them (I-10, FS-07, FS-09, FS-11).

#![allow(unsafe_code)]

use std::ffi::{OsStr, OsString, c_void};
use std::fs::OpenOptions;
use std::io::Write;
use std::mem::size_of;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CreateDirectoryW, CreateFileW, FILE_BASIC_INFO,
    FILE_DISPOSITION_INFO, FILE_ID_INFO, FILE_STANDARD_INFO, GetDiskFreeSpaceExW, GetDriveTypeW,
    GetFileAttributesW, GetFileInformationByHandle, GetFileInformationByHandleEx,
    GetFinalPathNameByHandleW, GetVolumeInformationByHandleW, GetVolumePathNameW, MoveFileExW,
    SetFileInformationByHandle,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

use super::{
    Attributes, CloudProvider, CreatedLink, DirEntry, EntryKind, FileIdentity, FileInfo, FileLock,
    Fs, Identity, LinkInfo, LinkKind, LinkOps, Node, PlatformError, PlatformErrorKind,
    RecreatedLink, RemovedLink, VolumeInfo, VolumeProbe,
};
use super::{CopiedFile, FileDigest};

// Numeric constants are spelled out here rather than imported so the meaning of each
// call is visible at the call site; values from the Windows SDK headers.
pub const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
pub const IO_REPARSE_TAG_SYMLINK: u32 = 0xA000_000C;
const FSCTL_GET_REPARSE_POINT: u32 = 0x0009_00A8;
const MAXIMUM_REPARSE_DATA_BUFFER_SIZE: usize = 16 * 1024;
const SYMLINK_FLAG_RELATIVE: u32 = 1;

const DELETE: u32 = 0x0001_0000;
const FILE_READ_ATTRIBUTES: u32 = 0x0080;
const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
const FILE_SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
const OPEN_EXISTING: u32 = 3;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

pub const FILE_ATTRIBUTE_READONLY: u32 = 0x1;
pub const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
pub const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
pub const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
pub const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
pub const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
const FILE_ATTRIBUTE_PINNED: u32 = 0x0008_0000;
const FILE_ATTRIBUTE_UNPINNED: u32 = 0x0010_0000;
const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
const INVALID_FILE_ATTRIBUTES: u32 = u32::MAX;

const FILE_BASIC_INFO_CLASS: i32 = 0;
const FILE_STANDARD_INFO_CLASS: i32 = 1;
const FILE_DISPOSITION_INFO_CLASS: i32 = 4;
const FILE_ID_INFO_CLASS: i32 = 18;

const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
const VOLUME_NAME_DOS: u32 = 0;
const FILE_SUPPORTS_REPARSE_POINTS: u32 = 0x80;
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_REMOTE: u32 = 4;

/// Cloud files reparse tags are `0x9000_X01A` (FS-14).
fn is_cloud_tag(tag: u32) -> bool {
    tag & 0xFFFF_0FFF == 0x9000_001A
}

/// The real Windows platform.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsPlatform;

// ---------------------------------------------------------------------------------------
// Paths

const BACKSLASH: u16 = b'\\' as u16;
const SLASH: u16 = b'/' as u16;
const DOT: u16 = b'.' as u16;
const COLON: u16 = b':' as u16;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `path` with the `\\?\` prefix, as a `PathBuf` (no terminating NUL). Absolute drive
/// paths become `\\?\C:\...`, UNC paths `\\?\UNC\server\share\...`; paths that already
/// carry `\\?\` are kept. `/` becomes `\` (it cannot be part of a name). Relative paths,
/// `\\.\` device paths, empty components, `.` and `..` are refused rather than resolved
/// (I-10). Names are otherwise kept exactly, trailing dots and spaces included (FS-09).
pub fn verbatim_path(path: &Path) -> Result<PathBuf, PlatformError> {
    let units = verbatim_units(path)?;
    Ok(PathBuf::from(OsString::from_wide(&units)))
}

fn verbatim_units(path: &Path) -> Result<Vec<u16>, PlatformError> {
    let bad = || PlatformError::new("path", Some(path), PlatformErrorKind::BadPath, None);
    let mut p: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .map(|u| if u == SLASH { BACKSLASH } else { u })
        .collect();
    let verbatim_prefix = wide(r"\\?\");
    let (prefix, body): (Vec<u16>, Vec<u16>) = if p.starts_with(&verbatim_prefix) {
        (verbatim_prefix.clone(), p.split_off(4))
    } else if p.starts_with(&wide(r"\\.\")) {
        return Err(bad());
    } else if p.starts_with(&[BACKSLASH, BACKSLASH]) {
        let mut pre = verbatim_prefix.clone();
        pre.extend(wide(r"UNC\"));
        (pre, p.split_off(2))
    } else if p.len() >= 3
        && p[1] == COLON
        && p[2] == BACKSLASH
        && char::from_u32(u32::from(p[0])).is_some_and(|c| c.is_ascii_alphabetic())
    {
        (verbatim_prefix.clone(), p)
    } else {
        return Err(bad());
    };
    if body.is_empty() || body.contains(&0) {
        return Err(bad());
    }
    let mut segments: Vec<&[u16]> = body.split(|&u| u == BACKSLASH).collect();
    // One trailing separator ("C:\") is allowed; any other empty segment is not.
    if segments.len() > 1 && segments.last().is_some_and(|s| s.is_empty()) {
        segments.pop();
    }
    for (i, seg) in segments.iter().enumerate() {
        if seg.is_empty() && !(i == 1 && segments.len() == 2) {
            return Err(bad());
        }
        if *seg == [DOT] || *seg == [DOT, DOT] {
            return Err(bad());
        }
    }
    let mut out = prefix;
    for (i, seg) in segments.iter().enumerate() {
        if i > 0 {
            out.push(BACKSLASH);
        }
        out.extend_from_slice(seg);
    }
    // A bare drive ("C:") needs its root separator.
    if segments.len() == 1 && segments[0].len() == 2 && segments[0][1] == COLON {
        out.push(BACKSLASH);
    }
    Ok(out)
}

pub(crate) fn verbatim_z(op: &'static str, path: &Path) -> Result<Vec<u16>, PlatformError> {
    let mut v = verbatim_units(path).map_err(|mut e| {
        e.op = op;
        e
    })?;
    v.push(0);
    Ok(v)
}

/// Strip `\\?\` (and turn `\\?\UNC\` into `\\`) for a DOS-form path. Display and the
/// few calls that do not take verbatim paths only.
fn strip_verbatim(units: &[u16]) -> Vec<u16> {
    let unc = wide(r"\\?\UNC\");
    let pre = wide(r"\\?\");
    if units.starts_with(&unc) {
        let mut out = wide(r"\\");
        out.extend_from_slice(&units[unc.len()..]);
        out
    } else if units.starts_with(&pre) {
        units[pre.len()..].to_vec()
    } else {
        units.to_vec()
    }
}

/// A stored link target turned into an openable path: `\??\X` becomes `\\?\X`; a
/// relative target is resolved lexically against the link's own folder (section 2).
fn stored_target_to_path(link: &Path, stored: &[u16], relative: bool) -> Option<PathBuf> {
    let nt = wide(r"\??\");
    if stored.starts_with(&nt) {
        let mut out = wide(r"\\?\");
        out.extend_from_slice(&stored[nt.len()..]);
        return Some(PathBuf::from(OsString::from_wide(&out)));
    }
    if !relative {
        return None;
    }
    let mut base: Vec<OsString> = Vec::new();
    let parent = verbatim_path(link.parent()?).ok()?;
    let parent_units: Vec<u16> = parent.as_os_str().encode_wide().collect();
    let pre = wide(r"\\?\");
    let body = parent_units.strip_prefix(pre.as_slice())?;
    for seg in body.split(|&u| u == BACKSLASH) {
        if !seg.is_empty() {
            base.push(OsString::from_wide(seg));
        }
    }
    let root_len = 1;
    for seg in stored.split(|&u| u == BACKSLASH || u == SLASH) {
        if seg.is_empty() || seg == [DOT] {
            continue;
        }
        if seg == [DOT, DOT] {
            if base.len() > root_len {
                base.pop();
            }
            continue;
        }
        base.push(OsString::from_wide(seg));
    }
    let mut out = OsString::from(r"\\?\");
    for (i, seg) in base.iter().enumerate() {
        if i > 0 {
            out.push("\\");
        }
        out.push(seg);
    }
    Some(PathBuf::from(out))
}

/// `\??\Volume{...}\` or `\??\C:\`: a whole volume (K8).
fn is_volume_root_target(stored: &[u16]) -> bool {
    let nt = wide(r"\??\");
    let Some(rest) = stored.strip_prefix(nt.as_slice()) else {
        return false;
    };
    let rest = rest.strip_suffix(&[BACKSLASH]).unwrap_or(rest);
    let text = String::from_utf16_lossy(rest);
    let is_drive = rest.len() == 2 && rest[1] == COLON;
    let is_volume = text.len() > 8
        && text[..7].eq_ignore_ascii_case("Volume{")
        && text.ends_with('}')
        && !text.contains('\\');
    is_drive || is_volume
}

// ---------------------------------------------------------------------------------------
// Handles

pub(crate) struct Handle(pub(crate) HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful CreateFileW and is closed only here.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub(crate) fn last_error() -> i32 {
    // SAFETY: GetLastError has no preconditions.
    unsafe { GetLastError() as i32 }
}

pub(crate) fn open_raw(wide_z: &[u16], access: u32, flags: u32) -> Result<Handle, i32> {
    debug_assert_eq!(wide_z.last(), Some(&0));
    // SAFETY: `wide_z` is NUL-terminated; null security attributes and template are
    // allowed.
    let h = unsafe {
        CreateFileW(
            wide_z.as_ptr(),
            access,
            FILE_SHARE_ALL,
            null(),
            OPEN_EXISTING,
            flags,
            null_mut(),
        )
    };
    if h == INVALID_HANDLE_VALUE {
        Err(last_error())
    } else {
        Ok(Handle(h))
    }
}

pub(crate) const NO_FOLLOW: u32 = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
pub(crate) const FOLLOW: u32 = FILE_FLAG_BACKUP_SEMANTICS;

fn handle_identity(h: &Handle) -> Result<FileIdentity, i32> {
    raw_identity(h.0)
}

fn raw_identity(h: HANDLE) -> Result<FileIdentity, i32> {
    let mut info: FILE_ID_INFO = FILE_ID_INFO {
        VolumeSerialNumber: 0,
        FileId: Default::default(),
    };
    // SAFETY: `info` is a correctly sized FILE_ID_INFO for class FileIdInfo.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            h,
            FILE_ID_INFO_CLASS,
            (&raw mut info).cast::<c_void>(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    };
    if ok != 0 {
        return Ok(FileIdentity {
            volume: info.VolumeSerialNumber,
            file: u128::from_le_bytes(info.FileId.Identifier),
        });
    }
    // FAT volumes do not support FileIdInfo; fall back to the 64-bit index.
    // SAFETY: zeroed BY_HANDLE_FILE_INFORMATION is a valid out buffer.
    let mut bh: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: valid handle and out pointer.
    let ok = unsafe { GetFileInformationByHandle(h, &mut bh) };
    if ok == 0 {
        return Err(last_error());
    }
    Ok(FileIdentity {
        volume: u64::from(bh.dwVolumeSerialNumber),
        file: (u128::from(bh.nFileIndexHigh) << 32) | u128::from(bh.nFileIndexLow),
    })
}

fn basic_info(h: &Handle) -> Result<FILE_BASIC_INFO, i32> {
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
    if ok == 0 { Err(last_error()) } else { Ok(info) }
}

fn standard_info(h: &Handle) -> Result<FILE_STANDARD_INFO, i32> {
    // SAFETY: zeroed FILE_STANDARD_INFO is a valid out buffer.
    let mut info: FILE_STANDARD_INFO = unsafe { std::mem::zeroed() };
    // SAFETY: correctly sized buffer for FileStandardInfo.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            h.0,
            FILE_STANDARD_INFO_CLASS,
            (&raw mut info).cast::<c_void>(),
            size_of::<FILE_STANDARD_INFO>() as u32,
        )
    };
    if ok == 0 { Err(last_error()) } else { Ok(info) }
}

fn set_attributes(h: &Handle, attributes: u32) -> Result<(), i32> {
    // Zero times mean "leave unchanged".
    let info = FILE_BASIC_INFO {
        CreationTime: 0,
        LastAccessTime: 0,
        LastWriteTime: 0,
        ChangeTime: 0,
        FileAttributes: if attributes == 0 {
            FILE_ATTRIBUTE_NORMAL
        } else {
            attributes
        },
    };
    // SAFETY: correctly sized FILE_BASIC_INFO for FileBasicInfo.
    let ok = unsafe {
        SetFileInformationByHandle(
            h.0,
            FILE_BASIC_INFO_CLASS,
            (&raw const info).cast::<c_void>(),
            size_of::<FILE_BASIC_INFO>() as u32,
        )
    };
    if ok == 0 { Err(last_error()) } else { Ok(()) }
}

/// Mark the item open on `h` for deletion; it goes when the handle closes. Removes only
/// the object the handle is on, so for a link opened with OPEN_REPARSE_POINT only the
/// link (I-7, TESTED E12).
fn delete_by_handle(h: &Handle) -> Result<(), i32> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    // SAFETY: correctly sized FILE_DISPOSITION_INFO for FileDispositionInfo.
    let ok = unsafe {
        SetFileInformationByHandle(
            h.0,
            FILE_DISPOSITION_INFO_CLASS,
            (&raw const info).cast::<c_void>(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    };
    if ok == 0 { Err(last_error()) } else { Ok(()) }
}

struct Reparse {
    tag: u32,
    substitute: Vec<u16>,
    print: Vec<u16>,
    flags: u32,
}

fn read_reparse(h: &Handle) -> Result<Reparse, i32> {
    // u32 storage keeps the buffer aligned for the header fields.
    let mut buf = vec![0u32; MAXIMUM_REPARSE_DATA_BUFFER_SIZE / 4];
    let mut returned = 0u32;
    // SAFETY: the output buffer is MAXIMUM_REPARSE_DATA_BUFFER_SIZE bytes; no overlapped.
    let ok = unsafe {
        DeviceIoControl(
            h.0,
            FSCTL_GET_REPARSE_POINT,
            null(),
            0,
            buf.as_mut_ptr().cast::<c_void>(),
            MAXIMUM_REPARSE_DATA_BUFFER_SIZE as u32,
            &mut returned,
            null_mut(),
        )
    };
    if ok == 0 {
        return Err(last_error());
    }
    let bytes: Vec<u8> = buf.iter().flat_map(|w| w.to_le_bytes()).collect();
    let bytes = &bytes[..(returned as usize).min(bytes.len())];
    parse_reparse(bytes).ok_or(1392) // ERROR_FILE_CORRUPT
}

fn parse_reparse(b: &[u8]) -> Option<Reparse> {
    let u16_at =
        |o: usize| -> Option<u16> { Some(u16::from_le_bytes([*b.get(o)?, *b.get(o + 1)?])) };
    let u32_at = |o: usize| -> Option<u32> {
        Some(u32::from_le_bytes([
            *b.get(o)?,
            *b.get(o + 1)?,
            *b.get(o + 2)?,
            *b.get(o + 3)?,
        ]))
    };
    let tag = u32_at(0)?;
    let (path_start, flags) = match tag {
        IO_REPARSE_TAG_MOUNT_POINT => (16usize, 0u32),
        IO_REPARSE_TAG_SYMLINK => (20usize, u32_at(16)?),
        _ => {
            return Some(Reparse {
                tag,
                substitute: Vec::new(),
                print: Vec::new(),
                flags: 0,
            });
        }
    };
    let name = |off: u16, len: u16| -> Option<Vec<u16>> {
        let start = path_start + usize::from(off);
        let end = start + usize::from(len);
        let raw = b.get(start..end)?;
        Some(
            raw.as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect(),
        )
    };
    Some(Reparse {
        tag,
        substitute: name(u16_at(8)?, u16_at(10)?)?,
        print: name(u16_at(12)?, u16_at(14)?)?,
        flags,
    })
}

fn attrs_of(raw: u32) -> Attributes {
    Attributes {
        read_only: raw & FILE_ATTRIBUTE_READONLY != 0,
        hidden: raw & FILE_ATTRIBUTE_HIDDEN != 0,
        system: raw & FILE_ATTRIBUTE_SYSTEM != 0,
        raw,
        lock_flags: 0,
    }
}

fn filetime_to_timestamp(t: i64) -> Option<jiff::Timestamp> {
    // 100 ns ticks since 1601-01-01.
    const EPOCH_DIFF: i64 = 116_444_736_000_000_000;
    if t == 0 {
        return None;
    }
    let ns = i128::from(t - EPOCH_DIFF) * 100;
    jiff::Timestamp::from_nanosecond(ns).ok()
}

pub(crate) fn err(op: &'static str, path: &Path, code: i32) -> PlatformError {
    PlatformError::from_code(op, path, code)
}

fn get_attributes(wz: &[u16]) -> Result<u32, i32> {
    // SAFETY: NUL-terminated wide string.
    let a = unsafe { GetFileAttributesW(wz.as_ptr()) };
    if a == INVALID_FILE_ATTRIBUTES {
        Err(last_error())
    } else {
        Ok(a)
    }
}

fn final_path_of(h: &Handle) -> Result<Vec<u16>, i32> {
    let mut cap = 512u32;
    loop {
        let mut buf = vec![0u16; cap as usize];
        // SAFETY: `buf` holds `cap` u16s.
        let n = unsafe { GetFinalPathNameByHandleW(h.0, buf.as_mut_ptr(), cap, VOLUME_NAME_DOS) };
        if n == 0 {
            return Err(last_error());
        }
        if n < cap {
            buf.truncate(n as usize);
            return Ok(buf);
        }
        cap = n + 1;
    }
}

// ---------------------------------------------------------------------------------------
// LinkOps

const GENERIC_WRITE: u32 = 0x4000_0000;
const FSCTL_SET_REPARSE_POINT: u32 = 0x0009_00A4;

/// Substitute (`\??\C:\...` or `\??\UNC\server\...`) and print (`C:\...`, `\\server\...`)
/// names for a junction to `final_units`, a `\\?\` final path. Names are copied as they
/// are, never normalised.
fn mount_point_names(final_units: &[u16]) -> (Vec<u16>, Vec<u16>) {
    let pre = wide(r"\\?\");
    let body = final_units
        .strip_prefix(pre.as_slice())
        .unwrap_or(final_units);
    let mut substitute = wide(r"\??\");
    substitute.extend_from_slice(body);
    (substitute, strip_verbatim(final_units))
}

/// Create the folder `temp` (failing if the name exists, A-04) and set mount-point
/// reparse data on it through one handle. If setting the data fails, the folder just made
/// is deleted through the same handle, so nothing half-made is left (I-5).
fn make_mount_point(temp: &Path, substitute: &[u16], print: &[u16]) -> Result<(), PlatformError> {
    const OP: &str = "create_dir_link";
    let sub_bytes = substitute.len() * 2;
    let print_bytes = print.len() * 2;
    // Header (8) + four name fields (8) + both names with their terminators.
    let data_len = 8 + sub_bytes + 2 + print_bytes + 2;
    if 8 + data_len > MAXIMUM_REPARSE_DATA_BUFFER_SIZE {
        return Err(PlatformError::new(
            OP,
            Some(temp),
            PlatformErrorKind::BadPath,
            None,
        ));
    }
    let mut buf: Vec<u8> = Vec::with_capacity(8 + data_len);
    buf.extend_from_slice(&IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
    buf.extend_from_slice(&(data_len as u16).to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&(sub_bytes as u16).to_le_bytes());
    buf.extend_from_slice(&((sub_bytes + 2) as u16).to_le_bytes());
    buf.extend_from_slice(&(print_bytes as u16).to_le_bytes());
    for u in substitute.iter().chain(&[0u16]).chain(print).chain(&[0u16]) {
        buf.extend_from_slice(&u.to_le_bytes());
    }

    let wz = verbatim_z(OP, temp)?;
    // SAFETY: NUL-terminated; null security attributes are allowed.
    if unsafe { CreateDirectoryW(wz.as_ptr(), null()) } == 0 {
        return Err(err(OP, temp, last_error()));
    }
    let h = open_raw(
        &wz,
        GENERIC_WRITE | DELETE | FILE_READ_ATTRIBUTES,
        NO_FOLLOW,
    )
    .map_err(|c| err(OP, temp, c))?;
    let mut returned = 0u32;
    // SAFETY: `buf` is a complete REPARSE_DATA_BUFFER of the stated length.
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
        let code = last_error();
        // The folder was made by this call a moment ago and is still empty; a delete on
        // a non-empty folder fails anyway.
        let _ = delete_by_handle(&h);
        return Err(err(OP, temp, code));
    }
    Ok(())
}

impl WindowsPlatform {
    fn link_info(&self, path: &Path, wz: &[u16], raw_attrs: u32) -> Result<Node, PlatformError> {
        let h = match open_raw(wz, FILE_READ_ATTRIBUTES, NO_FOLLOW) {
            Ok(h) => h,
            Err(c @ (5 | 32)) => return Ok(Node::Unreadable { code: c }),
            Err(c) => return Err(err("inspect", path, c)),
        };
        let identity = handle_identity(&h).map_err(|c| err("inspect", path, c))?;
        let rp = match read_reparse(&h) {
            Ok(r) => r,
            Err(c @ (5 | 32)) => return Ok(Node::Unreadable { code: c }),
            Err(c) => return Err(err("inspect", path, c)),
        };
        drop(h);
        let directory = raw_attrs & FILE_ATTRIBUTE_DIRECTORY != 0;
        let kind = match rp.tag {
            IO_REPARSE_TAG_MOUNT_POINT => LinkKind::Junction,
            IO_REPARSE_TAG_SYMLINK => LinkKind::Symlink {
                relative: rp.flags & SYMLINK_FLAG_RELATIVE != 0,
            },
            tag => return Ok(Node::OtherReparse { tag, directory }),
        };
        let relative = matches!(kind, LinkKind::Symlink { relative: true });
        let (resolves_to, target_is_dir) = match open_raw(wz, FILE_READ_ATTRIBUTES, FOLLOW) {
            Ok(fh) => {
                let id = handle_identity(&fh).map_err(|c| err("inspect", path, c))?;
                let is_dir = standard_info(&fh).ok().map(|s| s.Directory != 0);
                (Ok(id), is_dir)
            }
            Err(c) => (Err(c), None),
        };
        let info = LinkInfo {
            kind,
            tag: rp.tag,
            stored_target: OsString::from_wide(&rp.substitute),
            print_name: Some(OsString::from_wide(&rp.print)),
            target_path: stored_target_to_path(path, &rp.substitute, relative),
            resolves_to,
            target_is_dir,
            volume_root_target: kind == LinkKind::Junction && is_volume_root_target(&rp.substitute),
            attributes: attrs_of(raw_attrs),
            identity,
        };
        // A junction is a directory link even when its target is a file (TESTED E18:
        // the follow-open then fails with 267, which classifies as broken).
        if kind == LinkKind::Junction || directory {
            Ok(Node::DirLink(info))
        } else {
            Ok(Node::FileLink(info))
        }
    }
}

impl LinkOps for WindowsPlatform {
    fn create_dir_link(&self, temp: &Path, target: &Path) -> Result<CreatedLink, PlatformError> {
        const OP: &str = "create_dir_link";
        super::require_plain_absolute(OP, temp)?;
        super::require_plain_absolute(OP, target)?;
        // The stored target is the final path of the target folder, never a subst letter
        // or a path through another link (FS-06).
        let twz = verbatim_z(OP, target)?;
        let th = open_raw(&twz, FILE_READ_ATTRIBUTES, FOLLOW).map_err(|c| err(OP, target, c))?;
        let target_id = handle_identity(&th).map_err(|c| err(OP, target, c))?;
        let final_units = final_path_of(&th).map_err(|c| err(OP, target, c))?;
        drop(th);
        // Not `junction::create`: it passes the target through GetFullPathNameW, which
        // trims trailing dots and spaces from names (I-10, FS-09), so the link would
        // point at a different name.
        let (substitute, print) = mount_point_names(&final_units);
        make_mount_point(temp, &substitute, &print)?;
        match self.inspect(temp)? {
            Node::DirLink(info)
                if info.kind == LinkKind::Junction && info.resolves_to == Ok(target_id) =>
            {
                Ok(CreatedLink {
                    stored_target: info.stored_target,
                    link_identity: info.identity,
                    resolves_to: target_id,
                })
            }
            _ => Err(PlatformError::new(
                OP,
                Some(temp),
                PlatformErrorKind::LinkVerifyFailed,
                None,
            )),
        }
    }

    fn inspect(&self, path: &Path) -> Result<Node, PlatformError> {
        let wz = verbatim_z("inspect", path)?;
        let raw = match get_attributes(&wz) {
            Ok(a) => a,
            Err(2 | 3) => return Ok(Node::Absent),
            Err(c @ (5 | 32)) => return Ok(Node::Unreadable { code: c }),
            Err(c) => return Err(err("inspect", path, c)),
        };
        if raw & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return self.link_info(path, &wz, raw);
        }
        let h = match open_raw(&wz, FILE_READ_ATTRIBUTES, NO_FOLLOW) {
            Ok(h) => h,
            Err(c @ (5 | 32)) => return Ok(Node::Unreadable { code: c }),
            Err(2 | 3) => return Ok(Node::Absent),
            Err(c) => return Err(err("inspect", path, c)),
        };
        let identity = handle_identity(&h).map_err(|c| err("inspect", path, c))?;
        if raw & FILE_ATTRIBUTE_DIRECTORY != 0 {
            Ok(Node::Directory {
                identity,
                attributes: attrs_of(raw),
            })
        } else {
            let si = standard_info(&h).map_err(|c| err("inspect", path, c))?;
            Ok(Node::File {
                identity,
                len: u64::try_from(si.EndOfFile).unwrap_or(0),
                link_count: si.NumberOfLinks,
                attributes: attrs_of(raw),
            })
        }
    }

    fn remove_dir_link(
        &self,
        link: &Path,
        expected_stored_target: &OsStr,
    ) -> Result<RemovedLink, PlatformError> {
        const OP: &str = "remove_dir_link";
        let refuse = |kind| PlatformError::new(OP, Some(link), kind, None);
        let wz = verbatim_z(OP, link)?;
        // One handle for every check and the delete itself (I-7): nothing can swap the
        // link for a real folder between the check and the removal.
        let h = open_raw(
            &wz,
            DELETE | FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES,
            NO_FOLLOW,
        )
        .map_err(|c| err(OP, link, c))?;
        let basic = basic_info(&h).map_err(|c| err(OP, link, c))?;
        let attrs = basic.FileAttributes;
        if attrs & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
            return Err(refuse(PlatformErrorKind::NotALink));
        }
        let rp = read_reparse(&h).map_err(|c| err(OP, link, c))?;
        match rp.tag {
            IO_REPARSE_TAG_MOUNT_POINT => {
                if is_volume_root_target(&rp.substitute) {
                    return Err(refuse(PlatformErrorKind::VolumeRootTarget));
                }
            }
            IO_REPARSE_TAG_SYMLINK => {
                if attrs & FILE_ATTRIBUTE_DIRECTORY == 0 {
                    return Err(refuse(PlatformErrorKind::NotALink));
                }
            }
            tag => return Err(refuse(PlatformErrorKind::UnexpectedTag(tag))),
        }
        let expected: Vec<u16> = expected_stored_target.encode_wide().collect();
        if rp.substitute != expected {
            return Err(refuse(PlatformErrorKind::TargetMismatch {
                found: OsString::from_wide(&rp.substitute),
            }));
        }
        // A read-only link refuses removal (TESTED E7); clear it on the link object only,
        // through the same handle (PM-03).
        let cleared_read_only = attrs & FILE_ATTRIBUTE_READONLY != 0;
        if cleared_read_only {
            set_attributes(&h, attrs & !FILE_ATTRIBUTE_READONLY).map_err(|c| err(OP, link, c))?;
        }
        if let Err(c) = delete_by_handle(&h) {
            if cleared_read_only {
                let _ = set_attributes(&h, attrs);
            }
            return Err(err(OP, link, c));
        }
        drop(h);
        Ok(RemovedLink { cleared_read_only })
    }

    fn recreate_dir_link(
        &self,
        temp: &Path,
        kind: LinkKind,
        stored_target: &OsStr,
        print_name: Option<&OsStr>,
    ) -> Result<RecreatedLink, PlatformError> {
        const OP: &str = "recreate_dir_link";
        let refuse = |k| PlatformError::new(OP, Some(temp), k, None);
        super::require_plain_absolute(OP, temp)?;
        if kind != LinkKind::Junction {
            return Err(refuse(PlatformErrorKind::Unsupported));
        }
        let substitute: Vec<u16> = stored_target.encode_wide().collect();
        let print: Vec<u16> = print_name
            .map(|p| p.encode_wide().collect())
            .unwrap_or_default();
        if substitute.is_empty() || substitute.contains(&0) || print.contains(&0) {
            return Err(refuse(PlatformErrorKind::BadPath));
        }
        if is_volume_root_target(&substitute) {
            return Err(refuse(PlatformErrorKind::VolumeRootTarget));
        }
        make_mount_point(temp, &substitute, &print)?;
        match self.inspect(temp)? {
            Node::DirLink(info)
                if info.kind == LinkKind::Junction
                    && info.stored_target.as_os_str() == stored_target
                    && info.print_name.as_deref().unwrap_or_default()
                        == print_name.unwrap_or_default() =>
            {
                Ok(RecreatedLink {
                    link_identity: info.identity,
                    resolves_to: info.resolves_to,
                })
            }
            _ => Err(refuse(PlatformErrorKind::LinkVerifyFailed)),
        }
    }
}

// ---------------------------------------------------------------------------------------
// Identity

impl Identity for WindowsPlatform {
    fn identity(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        let wz = verbatim_z("identity", path)?;
        let h =
            open_raw(&wz, FILE_READ_ATTRIBUTES, FOLLOW).map_err(|c| err("identity", path, c))?;
        handle_identity(&h).map_err(|c| err("identity", path, c))
    }

    fn identity_no_follow(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        let wz = verbatim_z("identity_no_follow", path)?;
        let h = open_raw(&wz, FILE_READ_ATTRIBUTES, NO_FOLLOW)
            .map_err(|c| err("identity_no_follow", path, c))?;
        handle_identity(&h).map_err(|c| err("identity_no_follow", path, c))
    }

    fn require_real_components(&self, path: &Path, from: &Path) -> Result<(), PlatformError> {
        const OP: &str = "require_real_components";
        let rest = path
            .strip_prefix(from)
            .map_err(|_| PlatformError::new(OP, Some(path), PlatformErrorKind::BadPath, None))?;
        let mut current = from.to_path_buf();
        let check = |p: &Path| -> Result<(), PlatformError> {
            let wz = verbatim_z(OP, p)?;
            let a = get_attributes(&wz).map_err(|c| err(OP, p, c))?;
            if a & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(PlatformError::new(
                    OP,
                    Some(path),
                    PlatformErrorKind::ComponentIsLink {
                        at: p.to_path_buf(),
                    },
                    None,
                ));
            }
            if a & FILE_ATTRIBUTE_DIRECTORY == 0 {
                return Err(PlatformError::new(
                    OP,
                    Some(path),
                    PlatformErrorKind::ComponentNotDirectory {
                        at: p.to_path_buf(),
                    },
                    None,
                ));
            }
            Ok(())
        };
        check(&current)?;
        for c in rest.components() {
            current.push(c);
            check(&current)?;
        }
        Ok(())
    }

    fn final_path(&self, path: &Path) -> Result<PathBuf, PlatformError> {
        let wz = verbatim_z("final_path", path)?;
        let h =
            open_raw(&wz, FILE_READ_ATTRIBUTES, FOLLOW).map_err(|c| err("final_path", path, c))?;
        let units = final_path_of(&h).map_err(|c| err("final_path", path, c))?;
        Ok(PathBuf::from(OsString::from_wide(&units)))
    }
}

// ---------------------------------------------------------------------------------------
// VolumeProbe

impl VolumeProbe for WindowsPlatform {
    fn volume(&self, path: &Path) -> Result<VolumeInfo, PlatformError> {
        const OP: &str = "volume";
        let wz = verbatim_z(OP, path)?;
        let h = open_raw(&wz, FILE_READ_ATTRIBUTES, FOLLOW).map_err(|c| err(OP, path, c))?;
        let mut serial = 0u32;
        let mut max_component = 0u32;
        let mut flags = 0u32;
        let mut fs_name = vec![0u16; 64];
        // SAFETY: out buffers are valid; the volume name buffer is not requested.
        let ok = unsafe {
            GetVolumeInformationByHandleW(
                h.0,
                null_mut(),
                0,
                &mut serial,
                &mut max_component,
                &mut flags,
                fs_name.as_mut_ptr(),
                fs_name.len() as u32,
            )
        };
        if ok == 0 {
            return Err(err(OP, path, last_error()));
        }
        let fs_end = fs_name
            .iter()
            .position(|&u| u == 0)
            .unwrap_or(fs_name.len());
        // Drive type is judged on the final path (EX-10, FS-06).
        let final_units = final_path_of(&h).map_err(|c| err(OP, path, c))?;
        drop(h);
        let dos = strip_verbatim(&final_units);
        let is_unc = dos.starts_with(&wide(r"\\"));
        let drive_type = if is_unc {
            DRIVE_REMOTE
        } else {
            let mut dz = dos.clone();
            dz.push(0);
            let mut root = vec![0u16; 1024];
            // SAFETY: NUL-terminated input; `root` holds 1024 u16s.
            let ok =
                unsafe { GetVolumePathNameW(dz.as_ptr(), root.as_mut_ptr(), root.len() as u32) };
            if ok == 0 {
                root = dos.iter().take(3).copied().collect();
                root.push(0);
            }
            // SAFETY: `root` is NUL-terminated.
            unsafe { GetDriveTypeW(root.as_ptr()) }
        };
        Ok(VolumeInfo {
            serial: u64::from(serial),
            fs_name: String::from_utf16_lossy(&fs_name[..fs_end]),
            supports_links: flags & FILE_SUPPORTS_REPARSE_POINTS != 0,
            is_remote: drive_type == DRIVE_REMOTE,
            is_removable: drive_type == DRIVE_REMOVABLE,
        })
    }

    fn free_space(&self, path: &Path) -> Result<u64, PlatformError> {
        let mut wz = verbatim_units(path)?;
        if wz.last() != Some(&BACKSLASH) {
            wz.push(BACKSLASH);
        }
        wz.push(0);
        let mut free = 0u64;
        // SAFETY: NUL-terminated input; the other outputs may be null.
        let ok = unsafe { GetDiskFreeSpaceExW(wz.as_ptr(), &mut free, null_mut(), null_mut()) };
        if ok == 0 {
            Err(err("free_space", path, last_error()))
        } else {
            Ok(free)
        }
    }

    fn cloud_sync(&self, path: &Path) -> Option<CloudProvider> {
        let cloud_attrs = FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_PINNED
            | FILE_ATTRIBUTE_UNPINNED
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
        let mut p = Some(path);
        while let Some(cur) = p {
            if let Ok(wz) = verbatim_z("cloud_sync", cur)
                && let Ok(a) = get_attributes(&wz)
            {
                if a & cloud_attrs != 0 {
                    return Some(CloudProvider::Unknown);
                }
                if a & FILE_ATTRIBUTE_REPARSE_POINT != 0
                    && let Ok(Node::OtherReparse { tag, .. }) = self.inspect(cur)
                    && is_cloud_tag(tag)
                {
                    return Some(CloudProvider::Unknown);
                }
            }
            p = cur.parent();
        }
        None
    }

    fn case_sensitive_dir(&self, path: &Path) -> Result<bool, PlatformError> {
        const OP: &str = "case_sensitive_dir";
        const FILE_CASE_SENSITIVE_INFO_CLASS: i32 = 23;
        const FILE_CS_FLAG_CASE_SENSITIVE_DIR: u32 = 0x1;
        let wz = verbatim_z(OP, path)?;
        let h = open_raw(&wz, FILE_READ_ATTRIBUTES, FOLLOW).map_err(|c| err(OP, path, c))?;
        let mut flags = 0u32; // FILE_CASE_SENSITIVE_INFO is one ULONG
        // SAFETY: a 4-byte buffer for FileCaseSensitiveInfo.
        let ok = unsafe {
            GetFileInformationByHandleEx(
                h.0,
                FILE_CASE_SENSITIVE_INFO_CLASS,
                (&raw mut flags).cast::<c_void>(),
                size_of::<u32>() as u32,
            )
        };
        if ok == 0 {
            return match last_error() {
                // The volume or Windows build has no per-folder flag at all, so the
                // folder cannot have it switched on.
                1 | 50 | 87 => Ok(false),
                c => Err(err(OP, path, c)),
            };
        }
        Ok(flags & FILE_CS_FLAG_CASE_SENSITIVE_DIR != 0)
    }
}

// ---------------------------------------------------------------------------------------
// Fs

/// N3-8: one of Linkstone's own files (lock, journal, manifests) is a link.
fn own_file_is_link(op: &'static str, path: &Path) -> PlatformError {
    PlatformError::new(
        op,
        Some(path),
        PlatformErrorKind::ComponentIsLink {
            at: path.to_path_buf(),
        },
        None,
    )
}

/// Open one of Linkstone's own files on the name itself (OPEN_REPARSE_POINT), refusing a
/// link or other reparse point there (N3-8): std's open would follow a file symbolic link
/// and read, append to or create the file it points at.
fn open_own(
    op: &'static str,
    path: &Path,
    opts: &mut OpenOptions,
) -> Result<std::fs::File, PlatformError> {
    let v = verbatim_path(path)?;
    let f = opts
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&v)
        .map_err(|e| PlatformError::from_io(op, path, &e))?;
    let md = f
        .metadata()
        .map_err(|e| PlatformError::from_io(op, path, &e))?;
    if md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(own_file_is_link(op, path));
    }
    Ok(f)
}

/// Open a plain file for reading without following a link at its last component; a
/// link, other reparse point or folder is refused.
fn open_plain_file(op: &'static str, path: &Path) -> Result<std::fs::File, PlatformError> {
    let v = verbatim_path(path)?;
    let f = OpenOptions::new()
        .read(true)
        // Backup semantics so a folder opens and is refused below, not as access denied.
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(&v)
        .map_err(|e| PlatformError::from_io(op, path, &e))?;
    let md = f
        .metadata()
        .map_err(|e| PlatformError::from_io(op, path, &e))?;
    if md.file_attributes() & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY) != 0 {
        return Err(PlatformError::new(
            op,
            Some(path),
            PlatformErrorKind::BadPath,
            None,
        ));
    }
    Ok(f)
}

fn move_file(op: &'static str, from: &Path, to: &Path, flags: u32) -> Result<(), PlatformError> {
    let fz = verbatim_z(op, from)?;
    let tz = verbatim_z(op, to)?;
    // SAFETY: both strings are NUL-terminated.
    let ok = unsafe { MoveFileExW(fz.as_ptr(), tz.as_ptr(), flags) };
    if ok == 0 {
        Err(err(op, from, last_error()))
    } else {
        Ok(())
    }
}

fn open_checked(
    op: &'static str,
    path: &Path,
    access: u32,
    expected: FileIdentity,
) -> Result<(Handle, FILE_BASIC_INFO), PlatformError> {
    let wz = verbatim_z(op, path)?;
    let h = open_raw(&wz, access, NO_FOLLOW).map_err(|c| err(op, path, c))?;
    let found = handle_identity(&h).map_err(|c| err(op, path, c))?;
    if found != expected {
        return Err(PlatformError::new(
            op,
            Some(path),
            PlatformErrorKind::IdentityMismatch { found },
            None,
        ));
    }
    let basic = basic_info(&h).map_err(|c| err(op, path, c))?;
    Ok((h, basic))
}

impl Fs for WindowsPlatform {
    fn move_exclusive(&self, from: &Path, to: &Path) -> Result<(), PlatformError> {
        // No MOVEFILE_REPLACE_EXISTING: a name clash fails with 183 (TESTED E15). No
        // MOVEFILE_COPY_ALLOWED: a cross-volume move fails with 17 (FS-05, MC-07).
        move_file("move_exclusive", from, to, MOVEFILE_WRITE_THROUGH)
    }

    fn replace_file(&self, temp: &Path, target: &Path) -> Result<(), PlatformError> {
        let info = self.file_info(temp)?;
        if info.is_dir || info.is_link {
            return Err(PlatformError::new(
                "replace_file",
                Some(temp),
                PlatformErrorKind::BadPath,
                None,
            ));
        }
        move_file(
            "replace_file",
            temp,
            target,
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    }

    fn write_new_file(&self, path: &Path, bytes: &[u8]) -> Result<FileIdentity, PlatformError> {
        const OP: &str = "write_new_file";
        let v = verbatim_path(path)?;
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&v)
            .map_err(|e| PlatformError::from_io(OP, path, &e))?;
        f.write_all(bytes)
            .map_err(|e| PlatformError::from_io(OP, path, &e))?;
        f.sync_all()
            .map_err(|e| PlatformError::from_io(OP, path, &e))?;
        // The File keeps ownership of its handle; it is only borrowed here.
        raw_identity(f.as_raw_handle() as HANDLE).map_err(|c| err(OP, path, c))
    }

    fn append_sync(&self, path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
        const OP: &str = "append_sync";
        // N3-8: a journal that is a link is refused, never appended through.
        let mut f = open_own(OP, path, OpenOptions::new().append(true).create(true))?;
        f.write_all(bytes)
            .map_err(|e| PlatformError::from_io(OP, path, &e))?;
        // FlushFileBuffers before the action the record describes (I-4).
        f.sync_all()
            .map_err(|e| PlatformError::from_io(OP, path, &e))
    }

    fn create_dir(&self, path: &Path) -> Result<FileIdentity, PlatformError> {
        let wz = verbatim_z("create_dir", path)?;
        // SAFETY: NUL-terminated; null security attributes are allowed.
        let ok = unsafe { CreateDirectoryW(wz.as_ptr(), null()) };
        if ok == 0 {
            return Err(err("create_dir", path, last_error()));
        }
        self.identity_no_follow(path)
    }

    fn read_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        let v = verbatim_path(path)?;
        std::fs::read(&v).map_err(|e| PlatformError::from_io("read_file", path, &e))
    }

    fn read_own_file(&self, path: &Path) -> Result<Vec<u8>, PlatformError> {
        use std::io::Read;
        const OP: &str = "read_own_file";
        let mut f = open_own(OP, path, OpenOptions::new().read(true))?;
        let mut out = Vec::new();
        f.read_to_end(&mut out)
            .map_err(|e| PlatformError::from_io(OP, path, &e))?;
        Ok(out)
    }

    fn read_dir(&self, path: &Path) -> Result<Vec<DirEntry>, PlatformError> {
        const OP: &str = "read_dir";
        let v = verbatim_path(path)?;
        let mut out = Vec::new();
        for entry in std::fs::read_dir(&v).map_err(|e| PlatformError::from_io(OP, path, &e))? {
            let entry = entry.map_err(|e| PlatformError::from_io(OP, path, &e))?;
            // On Windows a DirEntry's metadata comes from the directory listing itself
            // and does not follow links.
            let md = entry
                .metadata()
                .map_err(|e| PlatformError::from_io(OP, path, &e))?;
            let raw = md.file_attributes();
            let kind = if raw & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                EntryKind::Link
            } else if raw & FILE_ATTRIBUTE_DIRECTORY != 0 {
                EntryKind::Directory
            } else {
                EntryKind::File
            };
            out.push(DirEntry {
                name: entry.file_name(),
                kind,
                len: if kind == EntryKind::File { md.len() } else { 0 },
                attributes: attrs_of(raw),
            });
        }
        Ok(out)
    }

    fn file_info(&self, path: &Path) -> Result<FileInfo, PlatformError> {
        const OP: &str = "file_info";
        let wz = verbatim_z(OP, path)?;
        let h = open_raw(&wz, FILE_READ_ATTRIBUTES, NO_FOLLOW).map_err(|c| err(OP, path, c))?;
        let identity = handle_identity(&h).map_err(|c| err(OP, path, c))?;
        let basic = basic_info(&h).map_err(|c| err(OP, path, c))?;
        let si = standard_info(&h).map_err(|c| err(OP, path, c))?;
        let raw = basic.FileAttributes;
        Ok(FileInfo {
            identity,
            is_dir: raw & FILE_ATTRIBUTE_DIRECTORY != 0,
            is_link: raw & FILE_ATTRIBUTE_REPARSE_POINT != 0,
            len: u64::try_from(si.EndOfFile).unwrap_or(0),
            modified: filetime_to_timestamp(basic.LastWriteTime),
            link_count: si.NumberOfLinks,
            attributes: attrs_of(raw),
        })
    }

    fn sync_dir(&self, _dir: &Path) -> Result<(), PlatformError> {
        // Moves are MOVEFILE_WRITE_THROUGH; NTFS has no directory fsync.
        Ok(())
    }

    fn clear_read_only(&self, path: &Path, expected: FileIdentity) -> Result<bool, PlatformError> {
        const OP: &str = "clear_read_only";
        let (h, basic) = open_checked(
            OP,
            path,
            FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES,
            expected,
        )?;
        let attrs = basic.FileAttributes;
        if attrs & FILE_ATTRIBUTE_READONLY == 0 {
            return Ok(false);
        }
        set_attributes(&h, attrs & !FILE_ATTRIBUTE_READONLY).map_err(|c| err(OP, path, c))?;
        Ok(true)
    }

    fn restore_read_only(
        &self,
        path: &Path,
        expected: FileIdentity,
        before: &Attributes,
    ) -> Result<(), PlatformError> {
        const OP: &str = "restore_read_only";
        if !before.read_only {
            return Ok(());
        }
        let (h, basic) = open_checked(
            OP,
            path,
            FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES,
            expected,
        )?;
        let attrs = basic.FileAttributes;
        if attrs & FILE_ATTRIBUTE_READONLY != 0 {
            return Ok(());
        }
        set_attributes(&h, attrs | FILE_ATTRIBUTE_READONLY).map_err(|c| err(OP, path, c))
    }

    fn is_system_litter(&self, name: &OsStr) -> bool {
        super::is_system_litter(name)
    }

    fn remove_own_file(&self, path: &Path, expected: FileIdentity) -> Result<(), PlatformError> {
        const OP: &str = "remove_own_file";
        let (h, basic) = open_checked(OP, path, DELETE | FILE_READ_ATTRIBUTES, expected)?;
        if basic.FileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return Err(PlatformError::new(
                OP,
                Some(path),
                PlatformErrorKind::BadPath,
                None,
            ));
        }
        delete_by_handle(&h).map_err(|c| err(OP, path, c))
    }

    fn remove_own_empty_dir(
        &self,
        path: &Path,
        expected: FileIdentity,
    ) -> Result<(), PlatformError> {
        const OP: &str = "remove_own_empty_dir";
        let (h, basic) = open_checked(OP, path, DELETE | FILE_READ_ATTRIBUTES, expected)?;
        let a = basic.FileAttributes;
        if a & FILE_ATTRIBUTE_DIRECTORY == 0 || a & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(PlatformError::new(
                OP,
                Some(path),
                PlatformErrorKind::BadPath,
                None,
            ));
        }
        // Fails with 145 when not empty: this can never remove content.
        delete_by_handle(&h).map_err(|c| err(OP, path, c))
    }

    fn try_lock(&self, path: &Path) -> Result<FileLock, PlatformError> {
        const OP: &str = "try_lock";
        // N3-8: a lock file that is a link is refused, never followed or created through.
        let f = open_own(
            OP,
            path,
            OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .share_mode(0),
        )?;
        match f.try_lock() {
            Ok(()) => Ok(FileLock::from_file(f)),
            Err(std::fs::TryLockError::WouldBlock) => Err(PlatformError::new(
                OP,
                Some(path),
                PlatformErrorKind::Locked,
                None,
            )),
            Err(std::fs::TryLockError::Error(e)) => Err(PlatformError::from_io(OP, path, &e)),
        }
    }

    fn hash_file(&self, path: &Path) -> Result<FileDigest, PlatformError> {
        let f = open_plain_file("hash_file", path)?;
        super::stream("hash_file", path, f, None)
    }

    fn copy_file_fresh(&self, from: &Path, to: &Path) -> Result<CopiedFile, PlatformError> {
        const OP: &str = "copy_file_fresh";
        let src = open_plain_file(OP, from)?;
        let v = verbatim_path(to)?;
        // std creates with FILE_ATTRIBUTE_NORMAL: nothing is carried over (CP-09).
        let mut dst = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&v)
            .map_err(|e| PlatformError::from_io(OP, to, &e))?;
        let digest = super::stream(OP, from, src, Some(&mut dst))?;
        dst.sync_all()
            .map_err(|e| PlatformError::from_io(OP, to, &e))?;
        let identity = raw_identity(dst.as_raw_handle() as HANDLE).map_err(|c| err(OP, to, c))?;
        Ok(CopiedFile { identity, digest })
    }

    fn lock_held(&self, path: &Path) -> Result<bool, PlatformError> {
        const OP: &str = "lock_held";
        const GENERIC_READ: u32 = 0x8000_0000;
        let wz = verbatim_z(OP, path)?;
        // OPEN_EXISTING: an absent lock file is never created here. The name itself is
        // opened (OPEN_REPARSE_POINT): a link there is refused, never followed (N3-8).
        match open_raw(&wz, GENERIC_READ, FILE_FLAG_OPEN_REPARSE_POINT) {
            Ok(h) => {
                let attrs = basic_info(&h).map_err(|c| err(OP, path, c))?.FileAttributes;
                if attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                    return Err(own_file_is_link(OP, path));
                }
                Ok(false)
            }
            Err(2 | 3) => Ok(false),
            Err(32 | 33) => Ok(true),
            Err(c) => Err(err(OP, path, c)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Result<String, PlatformError> {
        verbatim_path(Path::new(s)).map(|p| p.to_string_lossy().into_owned())
    }

    #[test]
    fn verbatim_paths() {
        assert_eq!(v(r"C:\a\b").unwrap(), r"\\?\C:\a\b");
        assert_eq!(v(r"C:/a/b").unwrap(), r"\\?\C:\a\b");
        assert_eq!(v(r"C:\a\b.\").unwrap(), r"\\?\C:\a\b.");
        assert_eq!(v(r"C:\a\b ").unwrap(), r"\\?\C:\a\b ");
        assert_eq!(v(r"C:\").unwrap(), r"\\?\C:\");
        assert_eq!(v(r"\\?\C:\x\CON").unwrap(), r"\\?\C:\x\CON");
        assert_eq!(v(r"\\server\share\x").unwrap(), r"\\?\UNC\server\share\x");
        assert!(v(r"a\b").is_err());
        assert!(v(r"C:a").is_err());
        assert!(v(r"C:\a\..\b").is_err());
        assert!(v(r"C:\a\.\b").is_err());
        assert!(v(r"C:\a\\b").is_err());
        assert!(v(r"\\.\C:\a").is_err());
    }

    #[test]
    fn volume_root_targets() {
        assert!(is_volume_root_target(&wide(r"\??\C:\")));
        assert!(is_volume_root_target(&wide(r"\??\C:")));
        assert!(is_volume_root_target(&wide(
            r"\??\Volume{12345678-1234-1234-1234-123456789abc}\"
        )));
        assert!(!is_volume_root_target(&wide(
            r"\??\Volume{12345678-1234-1234-1234-123456789abc}\Games\WTF"
        )));
        assert!(!is_volume_root_target(&wide(r"\??\C:\Games")));
        assert!(!is_volume_root_target(&wide(r"..\other")));
    }

    #[test]
    fn relative_targets_resolve_against_the_link_folder() {
        let p = stored_target_to_path(
            Path::new(r"C:\g\WTF\Account\B\SavedVariables"),
            &wide(r"..\A\SavedVariables"),
            true,
        )
        .unwrap();
        assert_eq!(p, PathBuf::from(r"\\?\C:\g\WTF\Account\A\SavedVariables"));
        assert_eq!(
            stored_target_to_path(Path::new(r"C:\x\l"), &wide(r"\??\D:\t"), false).unwrap(),
            PathBuf::from(r"\\?\D:\t")
        );
        assert_eq!(
            stored_target_to_path(Path::new(r"C:\x\l"), &wide(r"..\t"), false),
            None
        );
    }
}
