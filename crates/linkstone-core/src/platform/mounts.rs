//! Linux volume facts from `/proc/self/mountinfo` (FS-01, FS-03, FS-04; DECISIONS
//! 2026-12-10 night, 6). Pure functions over the file's text, so they are tested on every
//! platform; `platform::unix` reads the file and uses them on Linux only. macOS never
//! comes here: its `statfs` names the file system and the mount itself.
//!
//! On Linux the game runs through Wine and its folder may be on any file system the
//! player has. What Linkstone refuses there ([`refused`]): the FAT family (no links),
//! NTFS in every form (a game folder shared with Windows, whose links and records the
//! Linux build cannot read; `fuseblk` is nearly always NTFS through ntfs-3g), and any
//! other FUSE file system (`fuse.*`: network or stacked, not safe to reason about).
//! Network file systems ([`is_network`]) are refused as network folders are everywhere.

/// One line of `/proc/<pid>/mountinfo` (proc(5)), with its escapes undone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountEntry {
    /// `major:minor` of the mounted file system, if the field could be read.
    pub dev: Option<(u32, u32)>,
    /// The folder of the file system that is mounted here (`/` for a whole file system;
    /// a subfolder for a bind mount or a btrfs subvolume).
    pub root: Vec<u8>,
    /// Where it is mounted, as raw bytes.
    pub mount_point: Vec<u8>,
    /// The file system type exactly as the kernel names it: `ext4`, `btrfs`, `ntfs3`,
    /// `fuseblk`, `fuse.sshfs`, `nfs4`, `9p`...
    pub fs_type: String,
    /// The mount source (`/dev/sda1`, `server:/export`, `sshfs#...`), raw bytes.
    pub source: Vec<u8>,
}

/// Undo the kernel's octal escapes in a mountinfo field: `\040` space, `\011` tab,
/// `\012` newline, `\134` backslash (any `\` and three octal digits up to `\377`). A
/// backslash not followed by three octal digits is kept as it is.
pub fn unescape(field: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(field.len());
    let mut i = 0;
    while i < field.len() {
        if field[i] == b'\\'
            && let Some(d) = field.get(i + 1..i + 4)
            && d.iter().all(|c| (b'0'..=b'7').contains(c))
        {
            let v =
                u32::from(d[0] - b'0') * 64 + u32::from(d[1] - b'0') * 8 + u32::from(d[2] - b'0');
            if let Ok(b) = u8::try_from(v) {
                out.push(b);
                i += 4;
                continue;
            }
        }
        out.push(field[i]);
        i += 1;
    }
    out
}

fn parse_dev(field: &[u8]) -> Option<(u32, u32)> {
    let text = std::str::from_utf8(field).ok()?;
    let (major, minor) = text.split_once(':')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// One mountinfo line:
/// `id parent major:minor root mount-point options [optional fields...] - type source super-options`.
/// `None` for a line that does not have that shape (too few fields, no `-` separator
/// after the sixth field, no type, a mount point that is not absolute).
pub fn parse_line(line: &[u8]) -> Option<MountEntry> {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    let fields: Vec<&[u8]> = line
        .split(|&b| b == b' ')
        .filter(|f| !f.is_empty())
        .collect();
    if fields.len() < 9 {
        return None;
    }
    let sep = 6 + fields[6..].iter().position(|f| *f == b"-")?;
    let fs_type = fields.get(sep + 1)?;
    let source = fields.get(sep + 2).copied().unwrap_or(b"");
    let mount_point = unescape(fields[4]);
    if mount_point.first() != Some(&b'/') {
        return None;
    }
    Some(MountEntry {
        dev: parse_dev(fields[2]),
        root: unescape(fields[3]),
        mount_point,
        fs_type: String::from_utf8_lossy(&unescape(fs_type)).into_owned(),
        source: unescape(source),
    })
}

/// Every well-formed line of a mountinfo text, in order; malformed lines are skipped.
pub fn parse(text: &[u8]) -> Vec<MountEntry> {
    text.split(|&b| b == b'\n').filter_map(parse_line).collect()
}

/// Whether `mount_point` holds `path` (both absolute, raw bytes): equal, or `path` goes
/// on below it. Compared whole name by whole name: `/mnt/a` does not hold `/mnt/ab`.
pub fn holds(mount_point: &[u8], path: &[u8]) -> bool {
    if mount_point == b"/" {
        return path.first() == Some(&b'/');
    }
    let mp = mount_point.strip_suffix(b"/").unwrap_or(mount_point);
    match path.strip_prefix(mp) {
        Some(rest) => rest.is_empty() || rest[0] == b'/',
        None => false,
    }
}

/// The mount that holds `path` (absolute, with links already followed): the longest
/// mount point that holds it; of several at the same point, the last listed (mounted on
/// top). `None` only when nothing holds it (not absolute, or no `/` entry).
pub fn mount_for<'a>(entries: &'a [MountEntry], path: &[u8]) -> Option<&'a MountEntry> {
    let mut best: Option<&MountEntry> = None;
    for e in entries {
        if holds(&e.mount_point, path)
            && best.is_none_or(|b| e.mount_point.len() >= b.mount_point.len())
        {
            best = Some(e);
        }
    }
    best
}

/// The FAT family: no links at all.
fn is_fat(t: &str) -> bool {
    matches!(t, "msdos" | "vfat" | "fat" | "fat32" | "exfat" | "umsdos")
}

/// NTFS in every form: the kernel's `ntfs3` and old `ntfs`, ntfs-3g (`ntfs-3g`, or
/// `fuseblk`, the type every FUSE block-device file system shows, nearly always ntfs-3g).
fn is_ntfs(t: &str) -> bool {
    matches!(
        t,
        "ntfs" | "ntfs3" | "ntfs-3g" | "fuseblk" | "fuse.ntfs-3g" | "lowntfs-3g"
    )
}

/// Whether a Linux file system type is refused for a game folder: the FAT family, NTFS
/// in every form, and every FUSE type (`fuse`, `fuseblk`, `fuse.*`). Without regard to
/// ASCII case. Everything else (`ext4`, `btrfs`, `xfs`, `zfs`, `f2fs`, `overlay`,
/// `ecryptfs`, `tmpfs`...) is accepted; network types are refused separately
/// ([`is_network`]).
pub fn refused(fs_type: &str) -> bool {
    let t = fs_type.to_ascii_lowercase();
    is_fat(&t) || is_ntfs(&t) || t == "fuse" || t.starts_with("fuse.")
}

/// Whether a Linux file system type is a network one: `nfs*`, `cifs`, `smb*`, `9p` (and
/// `v9fs`, its `statfs` name), `fuse.sshfs`, `ceph` (and `fuse.ceph-fuse`), `glusterfs`
/// (and `fuse.glusterfs`), `afs`, `davfs` and `fuse.davfs2`. Without regard to ASCII
/// case. Other FUSE network mounts (rclone, gcsfuse...) are not named here but are
/// refused anyway as `fuse.*`.
pub fn is_network(fs_type: &str) -> bool {
    let t = fs_type.to_ascii_lowercase();
    t.starts_with("nfs")
        || t.starts_with("smb")
        || matches!(
            t.as_str(),
            "cifs"
                | "9p"
                | "v9fs"
                | "fuse.sshfs"
                | "ceph"
                | "fuse.ceph"
                | "fuse.ceph-fuse"
                | "glusterfs"
                | "fuse.glusterfs"
                | "afs"
                | "openafs"
                | "davfs"
                | "fuse.davfs2"
        )
}

/// Whether a mount point is where desktops mount removable disks: under `/media/` or
/// `/run/media/` (udisks2), not those folders themselves.
pub fn is_removable_mount(mount_point: &[u8]) -> bool {
    [&b"/media"[..], b"/run/media"]
        .iter()
        .any(|base| holds(base, mount_point) && mount_point.len() > base.len() + 1)
}

/// A Linux `statfs` `f_type` magic number's file system name (statfs(2),
/// <linux/magic.h>), for when mountinfo cannot be read or does not agree. `"other"` for
/// one not listed.
pub fn name_from_magic(magic: i64) -> &'static str {
    match magic {
        0xEF53 => "ext4",
        0x9123_683E => "btrfs",
        0x5846_5342 => "xfs",
        0x2FC1_2FC1 => "zfs",
        0xF2F5_2010 => "f2fs",
        0x794C_7630 => "overlay",
        0xF15F => "ecryptfs",
        0x0102_1994 => "tmpfs",
        0x0102_1997 => "v9fs",
        0x6573_5546 => "fuse",
        0x4d44 => "msdos",
        0x2011_BAB0 => "exfat",
        0x5346_544E => "ntfs",
        0x7366_746E => "ntfs3",
        0x6969 => "nfs",
        0x517B => "smb",
        0xFF53_4D42 => "cifs",
        0xFE53_4D42 => "smb2",
        0x00C3_6400 => "ceph",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shaped like a real desktop's mountinfo, with the odd cases.
    const SAMPLE: &[u8] = b"\
22 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw
23 22 0:21 / /proc rw,nosuid,nodev,noexec,relatime shared:12 - proc proc rw
24 22 0:22 / /sys rw,nosuid,nodev,noexec,relatime shared:2 - sysfs sysfs rw
40 22 259:3 / /home rw,relatime shared:30 - btrfs /dev/nvme0n1p3 rw,subvol=/@home
41 40 259:3 /@games /home/me/Games rw,relatime shared:31 - btrfs /dev/nvme0n1p3 rw,subvol=/@games
50 22 8:17 / /mnt/Shared\\040Drive rw,relatime shared:40 - ntfs3 /dev/sdb1 rw,uid=1000
51 22 8:33 / /media/me/USB\\040STICK rw,nosuid,nodev,relatime shared:41 - vfat /dev/sdc1 rw
52 22 8:49 / /run/media/me/Backup rw,nosuid,nodev,relatime shared:42 - ext4 /dev/sdd1 rw
53 22 0:50 / /mnt/nas rw,relatime shared:43 - nfs4 nas:/export rw,vers=4.2
54 22 0:51 / /mnt/box rw,nosuid,nodev,relatime shared:44 - fuse.sshfs me@box:/srv rw,user_id=1000
55 22 0:52 / /mnt/win rw,relatime shared:45 - fuseblk /dev/sde1 rw,user_id=0
56 40 259:3 /me/Games/Shared /home/me/bind rw,relatime shared:31 - btrfs /dev/nvme0n1p3 rw
57 22 0:60 / /mnt/stack rw shared:50 - ext4 /dev/sdf1 rw
58 22 0:61 / /mnt/stack rw shared:51 - xfs /dev/sdg1 rw
59 22 0:62 / /mnt/tab\\011and\\134slash rw - zfs pool/data rw
60 22 0:63 / /mnt/opt rw shared:60 master:2 propagate_from:3 unbindable - overlay overlay rw
this line is broken
61 22 0:64 / /mnt/nosep rw shared:1 ext4 /dev/x rw
62 22 0:65 / relative rw - ext4 /dev/y rw
";

    fn entries() -> Vec<MountEntry> {
        parse(SAMPLE)
    }

    fn fs_at(path: &str) -> String {
        let e = entries();
        mount_for(&e, path.as_bytes()).unwrap().fs_type.clone()
    }

    fn mp_at(path: &str) -> Vec<u8> {
        let e = entries();
        mount_for(&e, path.as_bytes()).unwrap().mount_point.clone()
    }

    #[test]
    fn escapes_are_undone() {
        assert_eq!(unescape(b"/mnt/Shared\\040Drive"), b"/mnt/Shared Drive");
        assert_eq!(unescape(b"a\\011b\\012c\\134d"), b"a\tb\nc\\d");
        assert_eq!(unescape(b"\\377"), b"\xff");
        // Not three octal digits: kept as written.
        assert_eq!(unescape(b"a\\08b"), b"a\\08b");
        assert_eq!(unescape(b"a\\04"), b"a\\04");
        assert_eq!(unescape(b"a\\"), b"a\\");
        // Above \377 does not fit a byte: kept as written.
        assert_eq!(unescape(b"\\400"), b"\\400");
        assert_eq!(unescape(b""), b"");
    }

    #[test]
    fn lines_are_parsed_and_broken_ones_skipped() {
        let e = entries();
        assert_eq!(e.len(), 16, "{e:#?}");
        assert_eq!(e[0].mount_point, b"/");
        assert_eq!(e[0].fs_type, "ext4");
        assert_eq!(e[0].dev, Some((259, 2)));
        assert_eq!(e[0].source, b"/dev/nvme0n1p2");
        let shared = e.iter().find(|m| m.fs_type == "ntfs3").unwrap();
        assert_eq!(shared.mount_point, b"/mnt/Shared Drive");
        let opt = e.iter().find(|m| m.fs_type == "overlay").unwrap();
        assert_eq!(opt.mount_point, b"/mnt/opt");
        assert!(parse_line(b"this line is broken").is_none());
        assert!(parse_line(b"61 22 0:64 / /mnt/nosep rw shared:1 ext4 /dev/x rw").is_none());
        assert!(parse_line(b"62 22 0:65 / relative rw - ext4 /dev/y rw").is_none());
        assert!(parse_line(b"").is_none());
        // The separator must come after the options, not be the mount point itself.
        assert!(parse_line(b"1 2 0:1 / - rw - ext4 /dev/z rw").is_none());
        // No super-options is still a mount.
        assert_eq!(
            parse_line(b"1 2 0:1 / /x rw - ext4 /dev/z").map(|m| m.fs_type),
            Some("ext4".to_string())
        );
        // A bad device field is kept as unknown.
        assert_eq!(
            parse_line(b"1 2 x / /x rw - ext4 /dev/z rw").map(|m| m.dev),
            Some(None)
        );
    }

    #[test]
    fn a_path_on_the_root_mount() {
        assert_eq!(fs_at("/"), "ext4");
        assert_eq!(fs_at("/opt/games/World of Warcraft"), "ext4");
        assert_eq!(mp_at("/usr"), b"/");
    }

    #[test]
    fn the_longest_mount_point_wins_for_nested_mounts() {
        assert_eq!(mp_at("/home/me/.wine/drive_c"), b"/home");
        assert_eq!(fs_at("/home/me/.wine/drive_c"), "btrfs");
        assert_eq!(mp_at("/home/me/Games/battlenet/drive_c"), b"/home/me/Games");
        assert_eq!(mp_at("/home/me/Games"), b"/home/me/Games");
        // Whole names only: /home/me/GamesOld is not under /home/me/Games.
        assert_eq!(mp_at("/home/me/GamesOld"), b"/home");
        assert_eq!(mp_at("/mnt/nas2"), b"/");
    }

    #[test]
    fn bind_mounts_report_the_file_system_beneath() {
        let e = entries();
        let m = mount_for(&e, b"/home/me/bind/World of Warcraft").unwrap();
        assert_eq!(m.mount_point, b"/home/me/bind");
        assert_eq!(m.fs_type, "btrfs");
        assert_eq!(m.root, b"/me/Games/Shared");
    }

    #[test]
    fn spaces_and_escapes_in_mount_points() {
        assert_eq!(fs_at("/mnt/Shared Drive/Games/World of Warcraft"), "ntfs3");
        assert_eq!(fs_at("/media/me/USB STICK/WoW"), "vfat");
        assert_eq!(fs_at("/mnt/tab\tand\\slash/x"), "zfs");
        // The escaped spelling is not a path anyone has.
        assert_eq!(mp_at("/mnt/Shared\\040Drive"), b"/");
    }

    #[test]
    fn the_mount_on_top_wins_at_the_same_point() {
        assert_eq!(fs_at("/mnt/stack/x"), "xfs");
    }

    #[test]
    fn nothing_holds_a_relative_path() {
        let e = entries();
        assert!(mount_for(&e, b"home/me").is_none());
        assert!(mount_for(&[], b"/home").is_none());
    }

    #[test]
    fn mount_points_hold_by_whole_names() {
        assert!(holds(b"/", b"/"));
        assert!(holds(b"/", b"/a"));
        assert!(!holds(b"/", b"a"));
        assert!(holds(b"/a", b"/a"));
        assert!(holds(b"/a", b"/a/b"));
        assert!(!holds(b"/a", b"/ab"));
        assert!(!holds(b"/a/b", b"/a"));
        assert!(holds(b"/a/", b"/a/b"));
    }

    #[test]
    fn types_come_through_as_the_kernel_names_them() {
        for t in [
            "ext4",
            "btrfs",
            "xfs",
            "zfs",
            "f2fs",
            "ntfs",
            "ntfs3",
            "fuseblk",
            "fuse.sshfs",
            "fuse.rclone",
            "overlay",
            "ecryptfs",
            "nfs4",
            "cifs",
            "9p",
        ] {
            let line = format!("1 2 0:1 / /x rw - {t} src rw");
            assert_eq!(parse_line(line.as_bytes()).unwrap().fs_type, t);
        }
    }

    #[test]
    fn the_refuse_list() {
        for t in [
            "msdos",
            "vfat",
            "fat",
            "exfat",
            "ntfs",
            "ntfs3",
            "ntfs-3g",
            "fuseblk",
            "fuse",
            "fuse.sshfs",
            "fuse.rclone",
            "fuse.gocryptfs",
            "fuse.portal",
            "VFAT",
            "NTFS3",
            "Fuse.SSHFS",
        ] {
            assert!(refused(t), "{t} must be refused");
        }
        for t in [
            "ext4", "ext3", "btrfs", "xfs", "zfs", "f2fs", "overlay", "ecryptfs", "tmpfs",
            "bcachefs", "jfs", "reiserfs", "other", "nfs4", "cifs", "9p", "fusefoo",
        ] {
            assert!(!refused(t), "{t} must not be refused by the type list");
        }
    }

    #[test]
    fn the_network_list() {
        for t in [
            "nfs",
            "nfs4",
            "cifs",
            "smb3",
            "smbfs",
            "smb",
            "smb2",
            "9p",
            "v9fs",
            "fuse.sshfs",
            "ceph",
            "glusterfs",
            "fuse.glusterfs",
            "afs",
            "davfs",
            "fuse.davfs2",
            "NFS4",
        ] {
            assert!(is_network(t), "{t} is network");
        }
        for t in [
            "ext4",
            "btrfs",
            "xfs",
            "zfs",
            "ntfs3",
            "fuseblk",
            "overlay",
            "tmpfs",
            "fuse",
            "fuse.rclone",
            "other",
        ] {
            assert!(!is_network(t), "{t} is not named network");
        }
    }

    #[test]
    fn removable_mounts() {
        assert!(is_removable_mount(b"/media/me/USB STICK"));
        assert!(is_removable_mount(b"/media/disk"));
        assert!(is_removable_mount(b"/run/media/me/Backup"));
        assert!(!is_removable_mount(b"/media"));
        assert!(!is_removable_mount(b"/media/"));
        assert!(!is_removable_mount(b"/run/media"));
        assert!(!is_removable_mount(b"/mediax/a"));
        assert!(!is_removable_mount(b"/run/mediax/a"));
        assert!(!is_removable_mount(b"/mnt/usb"));
        assert!(!is_removable_mount(b"/"));
        assert!(!is_removable_mount(b"/home/me/media/x"));
    }

    #[test]
    fn magic_numbers() {
        assert_eq!(name_from_magic(0xEF53), "ext4");
        assert_eq!(name_from_magic(0x6573_5546), "fuse");
        assert_eq!(name_from_magic(0x7366_746E), "ntfs3");
        assert_eq!(name_from_magic(0x0102_1997), "v9fs");
        assert_eq!(name_from_magic(1), "other");
        assert!(refused(name_from_magic(0x6573_5546)));
        assert!(refused(name_from_magic(0x7366_746E)));
        assert!(refused(name_from_magic(0x5346_544E)));
        assert!(is_network(name_from_magic(0x0102_1997)));
        assert!(is_network(name_from_magic(0x6969)));
        assert!(is_network(name_from_magic(0xFE53_4D42)));
    }
}
