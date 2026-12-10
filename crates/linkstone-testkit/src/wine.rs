//! A fake Wine prefix with a World of Warcraft install inside, for the Linux build
//! (DECISIONS 2026-12-10 night, 6: on Linux the game runs through Wine and Linkstone works
//! on the files inside the prefix).
//!
//! ```text
//! <test dir>/prefix/
//!   system.reg  user.reg  userdef.reg
//!   dosdevices/
//!     c: -> ../drive_c          (relative, as Wine makes it)
//!     z: -> /                   (as Wine makes it; see below)
//!     d: -> <test dir>/Other drive   (only with a second drive)
//!   drive_c/
//!     windows/
//!     ProgramData/Battle.net/Agent/          (empty: a test writes product.db here)
//!     Program Files (x86)/World of Warcraft/ (a FakeInstall; names configurable)
//! ```
//!
//! ```no_run
//! # #[cfg(unix)] {
//! use linkstone_testkit::WinePrefix;
//! let wine = WinePrefix::builder()
//!     .program_files_name("Program files (x86)")
//!     .game_folder_name("world of warcraft")
//!     .build();
//! let retail = wine.install().version("_retail_", "wow", "Wow.exe");
//! # }
//! ```
//!
//! Everything is built inside the kit's temp folder through [`Guard::check`]. The one
//! link that leads out is `dosdevices/z:`, whose stored text is `/` because that is what
//! Wine makes and what path translation must cope with; it is a link only, nothing is
//! made through it, and [`Guard::check`] refuses any path through it that leads outside
//! the test folder. A test that wants a `Z:` path to the game can use the test folder's
//! own absolute path, which `z:` reaches. Pass [`WinePrefixBuilder::without_z_drive`] to
//! leave it out.

use std::path::{Path, PathBuf};

use crate::guard::{Guard, TestDir};
use crate::tree::{FakeInstall, mkdir, write};

/// How to build a [`WinePrefix`].
#[derive(Debug, Clone)]
pub struct WinePrefixBuilder {
    program_files: String,
    game_folder: String,
    second_drive: Option<char>,
    install_on_second_drive: bool,
    z_drive: bool,
}

impl Default for WinePrefixBuilder {
    fn default() -> Self {
        Self {
            program_files: "Program Files (x86)".to_string(),
            game_folder: "World of Warcraft".to_string(),
            second_drive: None,
            install_on_second_drive: false,
            z_drive: true,
        }
    }
}

impl WinePrefixBuilder {
    /// The name of the Program Files folder in `drive_c` (default
    /// `Program Files (x86)`), for odd letter case such as `Program files (x86)`.
    pub fn program_files_name(mut self, name: &str) -> Self {
        self.program_files = name.to_string();
        self
    }

    /// The game folder's name (default `World of Warcraft`), for odd letter case such as
    /// `world of warcraft`.
    pub fn game_folder_name(mut self, name: &str) -> Self {
        self.game_folder = name.to_string();
        self
    }

    /// A second drive letter (lower case, `d` to `y`), mapped by an absolute link in
    /// `dosdevices` to the folder `<test dir>/Other drive`, as Wine maps a drive the
    /// player added.
    pub fn second_drive(mut self, letter: char) -> Self {
        assert!(
            letter.is_ascii_lowercase() && !matches!(letter, 'a' | 'b' | 'c' | 'z'),
            "second drive letter must be d to y, got {letter:?}"
        );
        self.second_drive = Some(letter);
        self
    }

    /// Put the game on the second drive, at `<letter>:/Games/<game folder>`, instead of
    /// in Program Files. Needs [`WinePrefixBuilder::second_drive`].
    pub fn install_on_second_drive(mut self) -> Self {
        self.install_on_second_drive = true;
        self
    }

    /// Leave out `dosdevices/z:` (the link to `/`).
    pub fn without_z_drive(mut self) -> Self {
        self.z_drive = false;
        self
    }

    pub fn build(self) -> WinePrefix {
        assert!(
            !self.install_on_second_drive || self.second_drive.is_some(),
            "install_on_second_drive needs second_drive"
        );
        let dir = TestDir::new();
        let g = dir.guard().clone();
        let prefix = dir.join("prefix");
        mkdir(&g, &prefix);
        for reg in ["system.reg", "user.reg", "userdef.reg"] {
            write(
                &g,
                &prefix.join(reg),
                b"WINE REGISTRY Version 2\n;; All keys relative to \\\\Machine\n",
            );
        }
        let drive_c = prefix.join("drive_c");
        mkdir(&g, &drive_c);
        mkdir(&g, &drive_c.join("windows"));
        let agent = drive_c.join("ProgramData").join("Battle.net").join("Agent");
        mkdirs(&g, &drive_c, &agent);

        let dosdevices = prefix.join("dosdevices");
        mkdir(&g, &dosdevices);
        relative_link(&g, &dosdevices.join("c:"), "../drive_c", &drive_c);
        if self.z_drive {
            let z = g.check(&dosdevices.join("z:"));
            std::os::unix::fs::symlink("/", &z).unwrap_or_else(|e| panic!("symlink {z:?}: {e}"));
        }

        let second = self.second_drive.map(|letter| {
            let root = dir.join("Other drive");
            mkdir(&g, &root);
            let link = g.check(&dosdevices.join(format!("{letter}:")));
            // Wine stores the drive's folder as given, absolute.
            std::os::unix::fs::symlink(&root, &link)
                .unwrap_or_else(|e| panic!("symlink {link:?}: {e}"));
            g.check(&link);
            (letter, root)
        });

        let (install_parent, windows_parent) = match (&second, self.install_on_second_drive) {
            (Some((letter, root)), true) => {
                let games = root.join("Games");
                mkdir(&g, &games);
                (games, format!("{}:/Games", letter.to_ascii_uppercase()))
            }
            _ => {
                let pf = drive_c.join(&self.program_files);
                mkdir(&g, &pf);
                (pf, format!("C:/{}", self.program_files))
            }
        };
        let root = install_parent.join(&self.game_folder);
        let install_windows_path = format!("{windows_parent}/{}", self.game_folder);
        let install = FakeInstall::at(dir, root);
        WinePrefix {
            install,
            prefix,
            agent,
            second,
            install_windows_path,
        }
    }
}

/// A fake Wine prefix holding a fake install (see the module notes).
pub struct WinePrefix {
    install: FakeInstall,
    prefix: PathBuf,
    agent: PathBuf,
    second: Option<(char, PathBuf)>,
    install_windows_path: String,
}

impl WinePrefix {
    /// The default prefix: `Program Files (x86)/World of Warcraft` on `C:`, a `z:` link
    /// to `/`, no second drive.
    pub fn new() -> Self {
        Self::builder().build()
    }

    pub fn builder() -> WinePrefixBuilder {
        WinePrefixBuilder::default()
    }

    /// `<test dir>/prefix`: the folder holding `drive_c`.
    pub fn prefix(&self) -> &Path {
        &self.prefix
    }

    /// `<prefix>/drive_c`.
    pub fn drive_c(&self) -> PathBuf {
        self.prefix.join("drive_c")
    }

    /// `<prefix>/dosdevices`.
    pub fn dosdevices(&self) -> PathBuf {
        self.prefix.join("dosdevices")
    }

    /// The install inside the prefix; add versions and accounts through it.
    pub fn install(&self) -> &FakeInstall {
        &self.install
    }

    /// The game folder's real path.
    pub fn install_root(&self) -> &Path {
        self.install.root()
    }

    /// The game folder's Windows path as Battle.net would record it, with forward
    /// slashes and the drive letter in upper case: `C:/Program Files (x86)/World of
    /// Warcraft`, or `D:/Games/World of Warcraft` on a second drive. The configured
    /// letter case of the folder names is kept.
    pub fn install_windows_path(&self) -> &str {
        &self.install_windows_path
    }

    /// `<prefix>/drive_c/ProgramData/Battle.net/Agent`, empty until a test writes in it.
    pub fn agent_dir(&self) -> &Path {
        &self.agent
    }

    /// Write `bytes` as `product.db` in [`WinePrefix::agent_dir`]; returns its path.
    pub fn write_product_db(&self, bytes: &[u8]) -> PathBuf {
        let p = self.agent.join("product.db");
        write(self.guard(), &p, bytes);
        p
    }

    /// The second drive's letter and the folder it maps to, if there is one.
    pub fn second_drive(&self) -> Option<(char, &Path)> {
        self.second.as_ref().map(|(l, p)| (*l, p.as_path()))
    }

    pub fn test_dir(&self) -> &TestDir {
        self.install.test_dir()
    }

    pub fn guard(&self) -> &Guard {
        self.install.guard()
    }
}

impl Default for WinePrefix {
    fn default() -> Self {
        Self::new()
    }
}

/// Create every missing folder from below `base` down to `path` (`base` must exist).
fn mkdirs(guard: &Guard, base: &Path, path: &Path) {
    let rest = path
        .strip_prefix(base)
        .unwrap_or_else(|_| panic!("{path:?} is not under {base:?}"));
    let mut cur = base.to_path_buf();
    for c in rest.components() {
        cur.push(c);
        if std::fs::symlink_metadata(&cur).is_err() {
            mkdir(guard, &cur);
        }
    }
}

/// A symlink at `link` storing the relative text `text`, which must lead to `resolved`
/// (inside the test folder).
fn relative_link(guard: &Guard, link: &Path, text: &str, resolved: &Path) {
    let l = guard.check(link);
    guard.check(resolved);
    std::os::unix::fs::symlink(text, &l).unwrap_or_else(|e| panic!("symlink {l:?}: {e}"));
    guard.check(&l);
}
