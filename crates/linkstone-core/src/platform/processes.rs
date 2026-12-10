//! Running processes, and matching a running image to a game version (LK-01, LK-03,
//! MAC.md 1, 2 and 7, DECISIONS 2026-12-10 night 6).
//!
//! The scan crate's `SystemProcesses` (over `sysinfo`) is the probe the app uses; this
//! module adds a direct Unix probe with no dependency, the bundle match that macOS
//! needs, where the running image is a file deep inside `<version>/<Name>.app`, and the
//! by-name match that Linux needs, where the game runs through Wine and the running image
//! is the Wine loader.
//!
//! # Matching a Wine-run game by name (Linux)
//!
//! Under Wine `/proc/<pid>/exe` is the loader (`wine64-preloader`, `wine-preloader`,
//! `wine`), so file identity cannot find `Wow.exe`. What Wine leaves visible is the
//! short name (`/proc/<pid>/comm`, which Wine 10 sets to the Windows program's file
//! name), the short names of the process's other threads (`/proc/<pid>/task/*/comm`), and
//! the command line (`/proc/<pid>/cmdline`). On GitHub's runner with Wine 10.0 the first
//! command word is the path the program was started with (a Unix path there); older
//! Wine, Proton or a launcher may leave the loader as the first word and the program as
//! a later one (`wine64\0C:\...\Wow.exe`, `wine64-preloader\0wine64\0Z:\...\Wow.exe`),
//! and a game that renames its main thread leaves the original name, if anywhere, only
//! on another thread (L5-1). [`process_is_program`] answers yes when any of them names
//! one of the version's programs: the main short name or any thread's short name, or the
//! last part of any command word after its last `\` or `/`. Any one kind of evidence is
//! enough on its own. They are raw bytes from the kernel and are never decoded: bytes are
//! compared one by one, ASCII letters without regard to case and every other byte
//! exactly, so a name that is not UTF-8 never matches by accident and never fails.
//! A short name of exactly [`SHORT_NAME_MAX`] bytes may be the kernel's cut of a longer
//! name, so it also matches a longer program name that starts with it.

use std::path::Path;

use super::{Identity, RunningProcess};
#[cfg(unix)]
use super::{PlatformError, ProcessProbe};

/// The Battle.net launcher's bundle in `/Applications`. UNVERIFIED (MAC.md 2): taken from
/// player reports, not checked on a Mac.
pub const MAC_BATTLE_NET_BUNDLE: &str = "Battle.net.app";

/// The most bytes the Linux kernel keeps of a process's short name (`TASK_COMM_LEN` 16,
/// less the closing NUL; proc(5)). A longer name is cut to this many bytes.
pub const SHORT_NAME_MAX: usize = 15;

/// The most bytes of a command line that are read (L5-1). Only the words that end inside
/// this many bytes are kept; a word cut by the cap is dropped (its last part cannot be
/// known), and so is everything after it. Linux paths are at most 4096 bytes with the
/// closing NUL.
pub const COMMAND_LINE_CAP: usize = 4096;

/// The most command-line words kept per process (L5-1): the loader, its own options and
/// the program come first, so 16 leaves room; empty words are not counted.
pub const COMMAND_WORDS_MAX: usize = 16;

/// The most threads (`/proc/<pid>/task/*`) looked at per process for their short names
/// (L5-1), the main thread included. Bounds the cost of a listing: a browser can have
/// hundreds of threads. The kernel lists them by thread id, roughly oldest first, and a
/// thread started before the program renamed itself is the one that keeps the old name,
/// so the cap keeps the threads most likely to carry it.
pub const THREADS_LOOKED_AT: usize = 64;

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

/// Bytes that may surround a command word without being part of the name: ASCII
/// spaces, tabs and line ends, double quotes and NUL.
fn is_padding(b: u8) -> bool {
    b.is_ascii_whitespace() || b == b'"' || b == 0
}

fn trim_padding(mut b: &[u8]) -> &[u8] {
    while let [first, rest @ ..] = b
        && is_padding(*first)
    {
        b = rest;
    }
    while let [rest @ .., last] = b
        && is_padding(*last)
    {
        b = rest;
    }
    b
}

/// The last part of a command word: what follows its last `\` or `/`, with spaces,
/// tabs, double quotes and NULs taken off both ends (before and after the cut). So
/// `C:\Program Files (x86)\World of Warcraft\_retail_\Wow.exe`, `Z:/x/Wow.exe`,
/// `/home/x/Wow.exe`, `"C:\x\Wow.exe"` and `Wow.exe` all give `Wow.exe`. A word that ends
/// in a separator gives an empty part, which matches nothing.
pub fn command_word_last_part(word: &[u8]) -> &[u8] {
    let w = trim_padding(word);
    let start = w
        .iter()
        .rposition(|&b| b == b'\\' || b == b'/')
        .map_or(0, |i| i + 1);
    trim_padding(&w[start..])
}

/// Whether `seen` (bytes the kernel reported) is the program name `program`, without
/// regard to ASCII case. Exact otherwise: no trimming, no partial match. An empty
/// `program` matches nothing.
pub fn names_match(seen: &[u8], program: &str) -> bool {
    !program.is_empty() && seen.eq_ignore_ascii_case(program.as_bytes())
}

/// Whether a short name (`/proc/<pid>/comm`) is the program `program`: [`names_match`],
/// or the short name is exactly [`SHORT_NAME_MAX`] bytes and `program` is longer and
/// starts with it (the kernel cut it), without regard to ASCII case.
pub fn short_name_matches(short: &[u8], program: &str) -> bool {
    if names_match(short, program) {
        return true;
    }
    let p = program.as_bytes();
    short.len() == SHORT_NAME_MAX
        && p.len() > SHORT_NAME_MAX
        && p[..SHORT_NAME_MAX].eq_ignore_ascii_case(short)
}

/// Whether a command word's last part ([`command_word_last_part`]) is the program
/// `program`: [`names_match`], or the part starts with the name and the next byte is an
/// ASCII space or tab (a command line rewritten into one string with its arguments after
/// the program, `...\Wow.exe -launcherlogin`). Arguments holding a `\` or `/` hide the
/// name; the short name still finds it.
pub fn command_word_matches(word: &[u8], program: &str) -> bool {
    let part = command_word_last_part(word);
    if names_match(part, program) {
        return true;
    }
    let p = program.as_bytes();
    !p.is_empty()
        && part.len() > p.len()
        && part[..p.len()].eq_ignore_ascii_case(p)
        && part[p.len()].is_ascii_whitespace()
}

/// Which piece of what Wine leaves visible named the program (L5-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramEvidence {
    /// The main thread's short name.
    ShortName,
    /// Another thread's short name: the index in [`RunningProcess::thread_names`].
    ThreadName(usize),
    /// A command word: the index in [`RunningProcess::command_words`] (0 is the first).
    CommandWord(usize),
}

/// The first piece of evidence that `process` is one of `programs`, looked at in the
/// order main short name, other threads' short names, command words. See
/// [`process_is_program`].
pub fn program_evidence<S: AsRef<str>>(
    process: &RunningProcess,
    programs: &[S],
) -> Option<ProgramEvidence> {
    let short = |s: &[u8]| programs.iter().any(|p| short_name_matches(s, p.as_ref()));
    if process.short_name.as_deref().is_some_and(short) {
        return Some(ProgramEvidence::ShortName);
    }
    if let Some(i) = process.thread_names.iter().position(|t| short(t)) {
        return Some(ProgramEvidence::ThreadName(i));
    }
    process
        .command_words
        .iter()
        .position(|w| programs.iter().any(|p| command_word_matches(w, p.as_ref())))
        .map(ProgramEvidence::CommandWord)
}

/// Whether `process` is one of `programs` (a version's program names, such as `Wow.exe`)
/// by name, from what Wine leaves visible on Linux: its main short name or any other
/// thread's short name ([`short_name_matches`]), or any of its command words
/// ([`command_word_matches`]) (L5-1). Each alone is enough. Any command word counts, not
/// only the first, so an editor or a shell whose argument is exactly a path ending in
/// `Wow.exe` blocks too, on purpose: over-blocking for as long as that process lives is
/// safe, missing the game is not. A document such as `notes about Wow.exe.txt` does not
/// match (its last part is not the name). Ignores `name` and `exe`, which callers judge
/// by file identity. Always `false` for a process with none of those fields, so on
/// Windows and macOS.
pub fn process_is_program<S: AsRef<str>>(process: &RunningProcess, programs: &[S]) -> bool {
    program_evidence(process, programs).is_some()
}

/// A process probe with no dependency: `/proc` on Linux, libproc on macOS. A process
/// whose image path cannot be read (another user's, or protected) is still listed, with
/// its name and no path, so a game-named one can count as running (LK-03). On Linux each
/// process also carries its short name, its other threads' short names and its command
/// words (see [`RunningProcess`]).
#[cfg(unix)]
#[derive(Debug, Default, Clone, Copy)]
pub struct NativeProcesses;

#[cfg(unix)]
impl ProcessProbe for NativeProcesses {
    fn running_processes(&self) -> Result<Vec<RunningProcess>, PlatformError> {
        imp::list()
    }
}

/// The words of a raw `/proc/<pid>/cmdline` read of at most [`COMMAND_LINE_CAP`] + 1
/// bytes (L5-1): split at every NUL, empty words left out, at most
/// [`COMMAND_WORDS_MAX`] kept, in order. When the read went past the cap, only the words
/// that end inside the cap are kept: the one the cap cuts is dropped (unless the byte
/// just past the cap is its closing NUL). A command line with no NUL at all (a process
/// that rewrote it into one string) is one word.
pub fn command_words(mut raw: Vec<u8>) -> Vec<Vec<u8>> {
    let mut cut = false;
    if raw.len() > COMMAND_LINE_CAP {
        cut = raw[COMMAND_LINE_CAP] != 0;
        raw.truncate(COMMAND_LINE_CAP);
    }
    let mut parts: Vec<&[u8]> = raw.split(|&b| b == 0).collect();
    if cut {
        // The last part runs into the cap: not a whole word.
        parts.pop();
    }
    parts
        .into_iter()
        .filter(|w| !w.is_empty())
        .take(COMMAND_WORDS_MAX)
        .map(<[u8]>::to_vec)
        .collect()
}

/// A raw `/proc/<pid>/comm` read: one trailing newline taken off. `None` when empty.
pub fn short_name_from_comm(mut raw: Vec<u8>) -> Option<Vec<u8>> {
    if raw.last() == Some(&b'\n') {
        raw.pop();
    }
    (!raw.is_empty()).then_some(raw)
}

#[cfg(target_os = "linux")]
mod imp {
    use std::ffi::OsString;
    use std::io::Read;
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};

    use super::{COMMAND_LINE_CAP, THREADS_LOOKED_AT, command_words, short_name_from_comm};
    use crate::platform::{PlatformError, RunningProcess};

    const OP: &str = "running_processes";

    /// The short names of the process's threads other than the main one, in the order
    /// the kernel lists them, each once and none equal to `main` (L5-1). At most
    /// [`THREADS_LOOKED_AT`] entries of `task/` are looked at, the main thread's included.
    /// A thread that cannot be read or has ended is skipped; a `task/` folder that cannot
    /// be listed gives none.
    fn thread_names(dir: &Path, pid: &[u8], main: Option<&[u8]>) -> Vec<Vec<u8>> {
        let mut out: Vec<Vec<u8>> = Vec::new();
        let Ok(tasks) = std::fs::read_dir(dir.join("task")) else {
            return out;
        };
        for t in tasks.take(THREADS_LOOKED_AT) {
            let Ok(t) = t else { continue };
            if t.file_name().as_bytes() == pid {
                continue;
            }
            let Ok(raw) = read_capped(&t.path().join("comm"), 64) else {
                continue;
            };
            if let Some(name) = short_name_from_comm(raw)
                && main != Some(&name[..])
                && !out.contains(&name)
            {
                out.push(name);
            }
        }
        out
    }

    /// At most `cap` bytes of a `/proc` file.
    fn read_capped(path: &Path, cap: usize) -> std::io::Result<Vec<u8>> {
        let f = std::fs::File::open(path)?;
        let mut out = Vec::new();
        f.take(cap as u64).read_to_end(&mut out)?;
        Ok(out)
    }

    /// The process ended while it was being read (proc(5): its folder is gone, ENOENT,
    /// or the task is being torn down, ESRCH).
    fn vanished(e: &std::io::Error) -> bool {
        e.kind() == std::io::ErrorKind::NotFound || e.raw_os_error() == Some(libc::ESRCH)
    }

    /// Every numeric folder of `/proc`. `exe` is a link to the image (unreadable for
    /// other users' processes, absent for kernel threads); `comm` is the short name
    /// (readable by everyone); `task/*/comm` the other threads' short names; `cmdline`
    /// the arguments, NUL-separated (readable by everyone unless `/proc` is mounted with
    /// `hidepid`, which then hides other users' processes, L5-3: see `docs/LINUX.md`
    /// section 4 for why that does not fail the listing). A process that vanishes
    /// mid-read is skipped; one whose folder can be listed but whose files cannot be read
    /// is kept with what could be read. If `/proc` cannot be listed, or the listing breaks
    /// off, the whole call fails (callers then count the game as running).
    ///
    /// Threads are walked only for a process with a command line (not a kernel thread,
    /// which is never the game): one more folder read per process and one short read per
    /// extra thread, bounded by [`THREADS_LOOKED_AT`].
    pub fn list() -> Result<Vec<RunningProcess>, PlatformError> {
        let proc_dir = Path::new("/proc");
        let entries =
            std::fs::read_dir(proc_dir).map_err(|e| PlatformError::from_io(OP, proc_dir, &e))?;
        let mut out = Vec::new();
        for e in entries {
            let e = e.map_err(|err| PlatformError::from_io(OP, proc_dir, &err))?;
            let pid = e.file_name();
            let pid = pid.as_bytes();
            if pid.is_empty() || !pid.iter().all(u8::is_ascii_digit) {
                continue;
            }
            let dir = e.path();
            let short_name = match read_capped(&dir.join("comm"), 64) {
                Ok(raw) => short_name_from_comm(raw),
                Err(err) if vanished(&err) => continue,
                Err(_) => None,
            };
            let exe: Option<PathBuf> = std::fs::read_link(dir.join("exe")).ok();
            let command_words = match read_capped(&dir.join("cmdline"), COMMAND_LINE_CAP + 1) {
                Ok(raw) => command_words(raw),
                Err(err) if vanished(&err) => continue,
                Err(_) => Vec::new(),
            };
            let thread_names = if command_words.is_empty() {
                Vec::new()
            } else {
                thread_names(&dir, pid, short_name.as_deref())
            };
            let name = match exe.as_deref().and_then(Path::file_name) {
                Some(n) => n.to_os_string(),
                None => OsString::from_vec(short_name.clone().unwrap_or_default()),
            };
            out.push(RunningProcess {
                name,
                exe,
                short_name,
                thread_names,
                command_words,
            });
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
            out.push(RunningProcess {
                name,
                exe,
                ..RunningProcess::default()
            });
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

#[cfg(test)]
mod tests {
    use super::*;

    const RETAIL: &str = "Wow.exe";
    const CLASSIC: &str = "WowClassic.exe";

    fn wine(short: Option<&[u8]>, word: Option<&[u8]>) -> RunningProcess {
        RunningProcess {
            name: "wine64-preloader".into(),
            exe: Some("/usr/lib/wine/wine64-preloader".into()),
            short_name: short.map(<[u8]>::to_vec),
            thread_names: Vec::new(),
            command_words: word.map(|w| vec![w.to_vec()]).unwrap_or_default(),
        }
    }

    fn words(ws: &[&[u8]]) -> Vec<Vec<u8>> {
        ws.iter().map(|w| w.to_vec()).collect()
    }

    /// L5-1: every shape of what Wine, Proton or a renamed main thread may leave.
    #[test]
    fn every_kind_of_evidence_alone_is_enough() {
        let win = &br"C:\Program Files (x86)\World of Warcraft\_retail_\Wow.exe"[..];
        // The loader first and the program second.
        let p = RunningProcess {
            short_name: Some(b"wine64".to_vec()),
            command_words: words(&[b"/usr/bin/wine64", win, b"-launcherlogin"]),
            ..wine(None, None)
        };
        assert!(process_is_program(&p, &[RETAIL]));
        assert_eq!(
            program_evidence(&p, &[RETAIL]),
            Some(ProgramEvidence::CommandWord(1))
        );
        // Preloader, loader, then the program as a Z: path.
        let p = RunningProcess {
            short_name: Some(b"wine64-preloade".to_vec()),
            command_words: words(&[
                b"wine64-preloader",
                b"wine64",
                br"Z:\home\me\Games\World of Warcraft\_retail_\Wow.exe",
            ]),
            ..wine(None, None)
        };
        assert_eq!(
            program_evidence(&p, &[RETAIL]),
            Some(ProgramEvidence::CommandWord(2))
        );
        // A renamed main thread; the program only in the command line.
        let p = wine(Some(b"MainThrd"), Some(win));
        assert_eq!(
            program_evidence(&p, &[RETAIL]),
            Some(ProgramEvidence::CommandWord(0))
        );
        // Main thread shows the loader, the command line has no program, another thread
        // is named after it.
        let p = RunningProcess {
            short_name: Some(b"wine64-preloade".to_vec()),
            thread_names: words(&[b"wineserver", b"Wow.exe", b"RenderThread"]),
            command_words: words(&[b"wine64-preloader", b"wine64"]),
            ..wine(None, None)
        };
        assert_eq!(
            program_evidence(&p, &[RETAIL]),
            Some(ProgramEvidence::ThreadName(1))
        );
        // The main short name alone.
        assert_eq!(
            program_evidence(&wine(Some(b"Wow.exe"), None), &[RETAIL]),
            Some(ProgramEvidence::ShortName)
        );
        // A cut thread name matches a longer program, as the main short name does.
        let p = RunningProcess {
            thread_names: words(&[b"WowClassicXY.ex"]),
            ..wine(None, None)
        };
        assert!(process_is_program(&p, &["WowClassicXY.exe"]));
    }

    #[test]
    fn a_document_named_after_the_program_is_not_the_program() {
        let editor = RunningProcess {
            name: "gedit".into(),
            exe: Some("/usr/bin/gedit".into()),
            short_name: Some(b"gedit".to_vec()),
            thread_names: words(&[b"gmain", b"dconf worker"]),
            command_words: words(&[b"/usr/bin/gedit", b"/home/x/notes about Wow.exe.txt"]),
        };
        assert!(!process_is_program(&editor, &[RETAIL, CLASSIC]));
        // A later argument that is exactly a path ending in the program's name does
        // match: over-blocking on purpose (`less .../Wow.exe`, a shell running it), safe
        // for as long as that process lives.
        let viewer = RunningProcess {
            command_words: words(&[b"/usr/bin/less", b"/home/x/World of Warcraft/Wow.exe"]),
            ..editor.clone()
        };
        assert_eq!(
            program_evidence(&viewer, &[RETAIL]),
            Some(ProgramEvidence::CommandWord(1))
        );
        // Retail and Classic never cross, on any word or thread.
        let classic = RunningProcess {
            thread_names: words(&[b"WowClassic.exe"]),
            command_words: words(&[b"wine64", br"C:\x\_classic_\WowClassic.exe"]),
            ..editor
        };
        assert!(!process_is_program(&classic, &[RETAIL]));
        assert!(process_is_program(&classic, &[CLASSIC]));
    }

    #[test]
    fn the_last_part_of_a_command_word() {
        let cases: &[(&[u8], &[u8])] = &[
            (
                br"C:\Program Files (x86)\World of Warcraft\_retail_\Wow.exe",
                b"Wow.exe",
            ),
            (b"Z:/x/Wow.exe", b"Wow.exe"),
            (
                br"Z:\home\me\Games\World of Warcraft\_retail_\Wow.exe",
                b"Wow.exe",
            ),
            (b"/home/x/Wow.exe", b"Wow.exe"),
            (b"Wow.exe", b"Wow.exe"),
            (br"C:\mixed/slashes\Wow.exe", b"Wow.exe"),
            (br"C:/mixed\slashes/Wow.exe", b"Wow.exe"),
            (
                br#""C:\Program Files (x86)\World of Warcraft\_retail_\Wow.exe""#,
                b"Wow.exe",
            ),
            (br"C:\x\Wow.exe  ", b"Wow.exe"),
            (b"  Wow.exe\t", b"Wow.exe"),
            (b"Wow.exe\0", b"Wow.exe"),
            (br#"C:\x\"Wow.exe""#, b"Wow.exe"),
            (br"\\?\C:\x\Wow.exe", b"Wow.exe"),
            (br"C:\x\", b""),
            (b"/", b""),
            (b"", b""),
            (b"\"\"", b""),
            (b"/a/b\xff\xfe.exe", b"b\xff\xfe.exe"),
        ];
        for (word, part) in cases {
            assert_eq!(
                command_word_last_part(word),
                *part,
                "{:?}",
                String::from_utf8_lossy(word)
            );
        }
    }

    #[test]
    fn names_match_without_regard_to_ascii_case_only() {
        assert!(names_match(b"Wow.exe", RETAIL));
        assert!(names_match(b"wow.exe", RETAIL));
        assert!(names_match(b"WOW.EXE", RETAIL));
        assert!(names_match(b"wOw.ExE", RETAIL));
        assert!(!names_match(b"Wow.exe ", RETAIL));
        assert!(!names_match(b" Wow.exe", RETAIL));
        assert!(!names_match(b"Wow", RETAIL));
        assert!(!names_match(b"Wow.ex", RETAIL));
        assert!(!names_match(b"", RETAIL));
        assert!(!names_match(b"", ""));
        assert!(!names_match(b"Wow.exe", ""));
        // A non-ASCII byte is compared exactly: never equal to an ASCII letter.
        assert!(!names_match(b"W\xf6w.exe", RETAIL));
        assert!(!names_match(b"Wow.exe\xff", RETAIL));
        // Only ASCII case is ignored: a Unicode case pair is two different names.
        assert!(!names_match("WÖW.exe".as_bytes(), "Wöw.exe"));
        assert!(names_match("Wöw.exe".as_bytes(), "Wöw.exe"));
    }

    #[test]
    fn a_name_inside_a_longer_word_does_not_match() {
        for seen in [
            &b"MyWow.exe"[..],
            b"xwow.exe",
            b"Wow.exe.bak",
            b"Wow.exe2",
            b"NotWow.exe",
            b"Wow.exe-old",
        ] {
            assert!(!names_match(seen, RETAIL), "{seen:?}");
            assert!(!short_name_matches(seen, RETAIL), "{seen:?}");
            assert!(!command_word_matches(seen, RETAIL), "{seen:?}");
            let mut path = br"C:\Games\".to_vec();
            path.extend_from_slice(seen);
            assert!(!command_word_matches(&path, RETAIL), "{seen:?}");
        }
        // The folder named after the program is not the program.
        assert!(!command_word_matches(br"C:\Wow.exe\Other.exe", RETAIL));
        assert!(!command_word_matches(b"/x/Wow.exe/", RETAIL));
    }

    #[test]
    fn retail_and_classic_names_never_cross() {
        assert!(!names_match(b"WowClassic.exe", RETAIL));
        assert!(!names_match(b"Wow.exe", CLASSIC));
        assert!(!short_name_matches(b"WowClassic.exe", RETAIL));
        assert!(!short_name_matches(b"Wow.exe", CLASSIC));
        assert!(!command_word_matches(
            br"C:\x\_classic_\WowClassic.exe",
            RETAIL
        ));
        assert!(!command_word_matches(br"C:\x\_retail_\Wow.exe", CLASSIC));
        assert!(command_word_matches(
            br"C:\x\_classic_\WowClassic.exe",
            CLASSIC
        ));
        // 14 bytes: kept whole by the kernel, so never taken for a cut name.
        assert_eq!(CLASSIC.len(), 14);
        assert!(!short_name_matches(b"WowClassic.ex", CLASSIC));
    }

    #[test]
    fn a_short_name_cut_at_15_bytes_matches_the_longer_program() {
        // 15 bytes exactly: the kernel keeps all of it.
        assert_eq!("WowClassicT.exe".len(), 15);
        assert!(short_name_matches(b"WowClassicT.exe", "WowClassicT.exe"));
        assert!(short_name_matches(b"wowclassict.exe", "WowClassicT.exe"));
        // 16 bytes: cut to 15.
        let long = "WowClassicXY.exe";
        assert_eq!(long.len(), 16);
        assert!(short_name_matches(b"WowClassicXY.ex", long));
        assert!(short_name_matches(b"WOWCLASSICXY.EX", long));
        // A cut name must be the start of the program name, and exactly 15 bytes.
        assert!(!short_name_matches(b"WowClassicXY.e", long));
        assert!(!short_name_matches(b"WowClassicXZ.ex", long));
        assert!(!short_name_matches(b"owClassicXY.exe", long));
        // A 15-byte name never matches a program of 15 bytes or fewer unless equal.
        assert!(!short_name_matches(b"WowClassicT.exe", "WowClassicB.exe"));
        assert!(!short_name_matches(b"WowClassicT.exe", RETAIL));
        // A very long program name, cut.
        let longer = "World of Warcraft Launcher.exe";
        assert!(short_name_matches(b"World of Warcra", longer));
        assert!(!short_name_matches(b"World of Warcr", longer));
        // The command word is never taken as cut: it is the whole word.
        assert!(!command_word_matches(br"C:\x\WowClassicXY.ex", long));
        // Non-UTF-8 bytes in a 15-byte short name: compared exactly.
        assert!(!short_name_matches(b"WowClassicXY.e\xff", long));
    }

    #[test]
    fn arguments_after_the_program_in_one_word() {
        assert!(command_word_matches(
            br"C:\Program Files (x86)\World of Warcraft\_retail_\Wow.exe -launcherlogin",
            RETAIL
        ));
        assert!(command_word_matches(b"Wow.exe\t-x", RETAIL));
        assert!(!command_word_matches(b"Wow.exe-x", RETAIL));
        assert!(!command_word_matches(b"Wow.exe.x -y", RETAIL));
        assert!(!command_word_matches(b"Wow -x", RETAIL));
    }

    #[test]
    fn a_wine_process_is_found_by_short_name_or_command_word() {
        let word = br"C:\Program Files (x86)\World of Warcraft\_retail_\Wow.exe";
        assert!(process_is_program(
            &wine(Some(b"Wow.exe"), Some(word)),
            &[RETAIL]
        ));
        assert!(process_is_program(&wine(Some(b"Wow.exe"), None), &[RETAIL]));
        assert!(process_is_program(&wine(None, Some(word)), &[RETAIL]));
        assert!(process_is_program(&wine(Some(b"wow.exe"), None), &[RETAIL]));
        assert!(process_is_program(
            &wine(Some(b"wine64-preloade"), Some(b"Z:/home/me/Wow.exe")),
            &[RETAIL]
        ));
        assert!(process_is_program(
            &wine(Some(b"something"), Some(b"/home/me/WOW.EXE")),
            &[RETAIL]
        ));
        // Any of the version's names.
        assert!(process_is_program(
            &wine(Some(b"WowClassic.exe"), None),
            &[RETAIL, CLASSIC]
        ));
        assert!(process_is_program(
            &wine(Some(b"WowClassic.exe"), None),
            &[String::from(CLASSIC)]
        ));
        // Not this version's program.
        assert!(!process_is_program(
            &wine(Some(b"WowClassic.exe"), Some(br"C:\x\WowClassic.exe")),
            &[RETAIL]
        ));
        assert!(!process_is_program(
            &wine(Some(b"Battle.net.exe"), Some(br"C:\x\Battle.net.exe")),
            &[RETAIL, CLASSIC]
        ));
        assert!(!process_is_program(&wine(None, None), &[RETAIL]));
        assert!(!process_is_program(&wine(Some(b""), Some(b"")), &[RETAIL]));
        assert!(!process_is_program(
            &wine(Some(b"Wow.exe"), None),
            &[] as &[&str]
        ));
        assert!(!process_is_program(&wine(Some(b"Wow.exe"), None), &[""]));
    }

    #[test]
    fn name_and_exe_are_not_looked_at() {
        // A Windows or macOS process: judged by identity elsewhere, never here.
        let p = RunningProcess {
            name: "Wow.exe".into(),
            exe: Some(r"C:\Games\World of Warcraft\_retail_\Wow.exe".into()),
            ..RunningProcess::default()
        };
        assert!(!process_is_program(&p, &[RETAIL]));
    }

    #[test]
    fn raw_proc_reads_are_split_into_words() {
        assert_eq!(
            command_words(b"C:\\x\\Wow.exe\0-launcherlogin\0".to_vec()),
            words(&[b"C:\\x\\Wow.exe", b"-launcherlogin"])
        );
        assert_eq!(
            command_words(b"/usr/bin/bash".to_vec()),
            words(&[b"/usr/bin/bash"])
        );
        // Loader first, program later (L5-1).
        assert_eq!(
            command_words(b"wine64-preloader\0wine64\0Z:\\g\\Wow.exe\0".to_vec()),
            words(&[b"wine64-preloader", b"wine64", b"Z:\\g\\Wow.exe"])
        );
        assert!(command_words(Vec::new()).is_empty());
        assert!(command_words(b"\0".to_vec()).is_empty());
        // Empty words are left out and not counted.
        assert_eq!(command_words(b"\0x\0\0y".to_vec()), words(&[b"x", b"y"]));
        // At most COMMAND_WORDS_MAX words.
        let many = b"w\0".repeat(COMMAND_WORDS_MAX + 5);
        assert_eq!(command_words(many).len(), COMMAND_WORDS_MAX);
        // Exactly the cap, with no NUL: the whole word was read.
        let at_cap = vec![b'a'; COMMAND_LINE_CAP];
        assert_eq!(command_words(at_cap.clone()), vec![at_cap]);
        // One more than the cap with no NUL: longer than the cap, not kept.
        assert!(command_words(vec![b'a'; COMMAND_LINE_CAP + 1]).is_empty());
        // A NUL just past the cap closes a word that fills it.
        let mut long = vec![b'a'; COMMAND_LINE_CAP];
        long.push(0);
        assert_eq!(command_words(long)[0].len(), COMMAND_LINE_CAP);
        // The cap cuts a later word: the words before it are kept, the cut one is not.
        let mut cut = b"wine64\0C:\\g\\Wow.exe\0".to_vec();
        cut.resize(COMMAND_LINE_CAP + 1, b'z');
        assert_eq!(command_words(cut), words(&[b"wine64", b"C:\\g\\Wow.exe"]));
        // Bytes that are not UTF-8 are kept as they are.
        assert_eq!(
            command_words(b"/x/\xff\xfe\0".to_vec()),
            words(&[b"/x/\xff\xfe"])
        );

        assert_eq!(
            short_name_from_comm(b"Wow.exe\n".to_vec()),
            Some(b"Wow.exe".to_vec())
        );
        assert_eq!(
            short_name_from_comm(b"Wow.exe".to_vec()),
            Some(b"Wow.exe".to_vec())
        );
        assert_eq!(short_name_from_comm(b"\n".to_vec()), None);
        assert_eq!(short_name_from_comm(Vec::new()), None);
        assert_eq!(
            short_name_from_comm(b"a b \n".to_vec()),
            Some(b"a b ".to_vec())
        );
    }
}
