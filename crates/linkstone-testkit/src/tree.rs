//! Fake World of Warcraft install trees inside a [`TestDir`].
//!
//! ```no_run
//! use linkstone_testkit::FakeInstall;
//! let install = FakeInstall::new();
//! let retail = install.version("_retail_", "wow", "Wow.exe");
//! let main = retail.add_account("123456789#1");
//! let alt = retail.shared_account("123456789#2", &main);
//! ```
//!
//! Every file and folder is made through [`Guard::check`]; links are made with raw
//! reparse data so each fixture controls exactly what is stored.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::guard::{Guard, TestDir};

/// Files every account folder gets from [`Version::add_account`] (RESEARCH "The settings
/// folder").
pub const ACCOUNT_FILES: &[&str] = &[
    "bindings-cache.wtf",
    "macros-cache.txt",
    "edit-mode-cache-account.txt",
    "config-cache.wtf",
    "cache.md5",
];

/// Addon files every account's `SavedVariables` gets from [`Version::add_account`].
pub const ADDON_FILES: &[&str] = &["WeakAuras.lua", "Details.lua", "Details.lua.bak"];

/// A fake install: `<test dir>\World of Warcraft` (with a space, as on real PCs).
pub struct FakeInstall {
    dir: TestDir,
    root: PathBuf,
}

impl FakeInstall {
    pub fn new() -> Self {
        let dir = TestDir::new();
        let root = dir.join("World of Warcraft");
        Self::at(dir, root)
    }

    /// An install whose root folder is `root`, somewhere inside `dir` (its parent must
    /// exist; the root itself must not). For layouts such as a Wine prefix.
    pub(crate) fn at(dir: TestDir, root: PathBuf) -> Self {
        mkdir(dir.guard(), &root);
        write(
            dir.guard(),
            &root.join(".build.info"),
            b"Branch!STRING:0|Active!DEC:1|Build Key!HEX:16|Version!STRING:0|Product!STRING:0\n",
        );
        Self { dir, root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn test_dir(&self) -> &TestDir {
        &self.dir
    }

    pub fn guard(&self) -> &Guard {
        self.dir.guard()
    }

    /// A folder outside the game but inside the test folder (`<test dir>\Elsewhere`),
    /// for links that lead outside (K5, EX-16).
    pub fn elsewhere(&self) -> PathBuf {
        let p = self.dir.join("Elsewhere");
        if !p.exists() {
            mkdir(self.guard(), &p);
        }
        p
    }

    /// Create a version folder such as `_retail_` with its `.flavor.info`, an empty
    /// executable placeholder, `WTF\Account` and the `WTF\Account\SavedVariables` folder
    /// that is not an account (MA-04).
    pub fn version(&self, folder: &str, product: &str, exe: &str) -> Version {
        let g = self.guard().clone();
        let path = self.root.join(folder);
        mkdir(&g, &path);
        write(
            &g,
            &path.join(".flavor.info"),
            format!("Product Flavor!STRING:0\n{product}\n").as_bytes(),
        );
        write(&g, &path.join(exe), b"");
        mkdir(&g, &path.join("WTF"));
        write(
            &g,
            &path.join("WTF").join("Config.wtf"),
            b"SET portal \"EU\"\n",
        );
        mkdir(&g, &path.join("WTF").join("Account"));
        let not_an_account = path.join("WTF").join("Account").join("SavedVariables");
        mkdir(&g, &not_an_account);
        write(
            &g,
            &not_an_account.join("Blizzard_Console.lua"),
            b"-- client\n",
        );
        Version {
            guard: g,
            path,
            elsewhere: self.elsewhere(),
            gone: self.dir.path().join("Gone"),
        }
    }
}

impl Default for FakeInstall {
    fn default() -> Self {
        Self::new()
    }
}

/// One version folder of a [`FakeInstall`].
#[derive(Debug, Clone)]
pub struct Version {
    guard: Guard,
    path: PathBuf,
    elsewhere: PathBuf,
    gone: PathBuf,
}

/// One account folder.
#[derive(Debug, Clone)]
pub struct Account {
    guard: Guard,
    path: PathBuf,
    name: OsString,
}

impl Account {
    /// `<version>\WTF\Account\<name>`.
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn name(&self) -> &OsStr {
        &self.name
    }
    /// P: `<account>\SavedVariables`.
    pub fn settings(&self) -> PathBuf {
        self.path.join("SavedVariables")
    }
    /// Write a file inside the account folder (relative path; folders must exist).
    pub fn write(&self, rel: impl AsRef<Path>, bytes: &[u8]) -> PathBuf {
        let p = self.path.join(rel);
        write(&self.guard, &p, bytes);
        p
    }
    /// Write a file inside P.
    pub fn write_setting(&self, name: impl AsRef<Path>, bytes: &[u8]) -> PathBuf {
        let p = self.settings().join(name);
        write(&self.guard, &p, bytes);
        p
    }
    /// `<account>\<realm>\<character>` with that character's own files (CP-07).
    pub fn add_character(&self, realm: &str, character: &str) -> PathBuf {
        let realm_dir = self.path.join(realm);
        if !realm_dir.exists() {
            mkdir(&self.guard, &realm_dir);
        }
        let c = realm_dir.join(character);
        mkdir(&self.guard, &c);
        for f in [
            "bindings-cache.wtf",
            "macros-cache.txt",
            "config-cache.wtf",
            "AddOns.txt",
            "cache.md5",
        ] {
            write(
                &self.guard,
                &c.join(f),
                format!("{character} {f}\n").as_bytes(),
            );
        }
        mkdir(&self.guard, &c.join("SavedVariables"));
        write(
            &self.guard,
            &c.join("SavedVariables").join("Details.lua"),
            format!("-- {character}\n").as_bytes(),
        );
        c
    }
}

impl Version {
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// `<version>\WTF\Account`.
    pub fn accounts_dir(&self) -> PathBuf {
        self.path.join("WTF").join("Account")
    }
    /// `<version>\Linkstone`.
    pub fn linkstone_dir(&self) -> PathBuf {
        self.path.join("Linkstone")
    }
    pub fn guard(&self) -> &Guard {
        &self.guard
    }

    /// A handle on an account folder by name (nothing is created).
    pub fn account(&self, name: impl AsRef<OsStr>) -> Account {
        Account {
            guard: self.guard.clone(),
            path: self.accounts_dir().join(name.as_ref()),
            name: name.as_ref().to_os_string(),
        }
    }

    /// An account folder with nothing in it.
    pub fn add_empty_account(&self, name: impl AsRef<OsStr>) -> Account {
        let a = self.account(name);
        mkdir(&self.guard, &a.path);
        a
    }

    /// An account folder with its own files but no `SavedVariables` (K0 at P).
    pub fn add_account_without_settings(&self, name: impl AsRef<OsStr>) -> Account {
        let a = self.add_empty_account(name);
        let label = a.name.to_string_lossy().into_owned();
        for f in ACCOUNT_FILES {
            a.write(f, format!("{label} {f}\n").as_bytes());
        }
        a
    }

    /// A played account: its own files and a `SavedVariables` with addon files (K1).
    pub fn add_account(&self, name: impl AsRef<OsStr>) -> Account {
        let a = self.add_account_without_settings(name);
        let label = a.name.to_string_lossy().into_owned();
        mkdir(&self.guard, &a.settings());
        for f in ADDON_FILES {
            a.write_setting(f, format!("-- {label} {f}\n").as_bytes());
        }
        a
    }

    /// An account whose `SavedVariables` is an empty real folder (K2, EX-06).
    pub fn empty_settings_account(&self, name: impl AsRef<OsStr>) -> Account {
        let a = self.add_account_without_settings(name);
        mkdir(&self.guard, &a.settings());
        a
    }

    /// An account already shared with `main` the way the old script did it: a junction
    /// in place whose print name is the target (EX-01, K3 when `main` is the main).
    pub fn shared_account(&self, name: impl AsRef<OsStr>, main: &Account) -> Account {
        let a = self.add_account_without_settings(name);
        junction(&self.guard, &a.settings(), &main.settings());
        a
    }

    /// As [`Version::shared_account`], with the old tool's
    /// `SavedVariables_backup_<timestamp>` folder beside the link (EX-01, EX-02).
    pub fn old_tool_shared_account(
        &self,
        name: impl AsRef<OsStr>,
        main: &Account,
        timestamp: &str,
    ) -> Account {
        let a = self.shared_account(name, main);
        let backup = a.path.join(format!("SavedVariables_backup_{timestamp}"));
        mkdir(&self.guard, &backup);
        for f in ADDON_FILES {
            write(
                &self.guard,
                &backup.join(f),
                format!("-- old {f}\n").as_bytes(),
            );
        }
        a
    }

    /// Shared with `main`, and the link object itself is read-only (PM-03, TESTED E7).
    /// Windows only: elsewhere this is an ordinary link.
    pub fn read_only_shared_account(&self, name: impl AsRef<OsStr>, main: &Account) -> Account {
        let a = self.shared_account(name, main);
        #[cfg(windows)]
        crate::raw::set_read_only(&self.guard.check(&a.settings()), true)
            .expect("set read-only on the link");
        a
    }

    /// A link to a folder that does not exist, inside the test folder (K6, EX-05).
    pub fn broken_link_account(&self, name: impl AsRef<OsStr>) -> Account {
        let a = self.add_account_without_settings(name);
        let missing = self.gone.join(a.name.clone()).join("SavedVariables");
        junction(&self.guard, &a.settings(), &missing);
        a
    }

    /// A link to a folder with content outside the game folder (K5, EX-16). Returns the
    /// account and the outside folder.
    pub fn outside_shared_account(&self, name: impl AsRef<OsStr>) -> (Account, PathBuf) {
        let a = self.add_account_without_settings(name);
        let outside = self.elsewhere.join(&a.name);
        mkdir(&self.guard, &outside);
        let store = outside.join("SavedVariables");
        mkdir(&self.guard, &store);
        for f in ADDON_FILES {
            write(
                &self.guard,
                &store.join(f),
                format!("-- outside {f}\n").as_bytes(),
            );
        }
        junction(&self.guard, &a.settings(), &store);
        (a, store)
    }

    /// The whole account folder is a junction to `main`'s account folder (EX-09, the
    /// TESTED E20 trap: P *is* M through it).
    pub fn account_folder_link(&self, name: impl AsRef<OsStr>, main: &Account) -> Account {
        let a = self.account(name);
        junction(&self.guard, &a.path, &main.path);
        a
    }

    /// A plain file named `SavedVariables` (K7, EX-14).
    pub fn stray_file_account(&self, name: impl AsRef<OsStr>) -> Account {
        let a = self.add_account_without_settings(name);
        write(&self.guard, &a.settings(), b"not a folder\n");
        a
    }

    /// P is a junction to itself (K6 by 1921, EX-12, TESTED E6).
    pub fn self_link_account(&self, name: impl AsRef<OsStr>) -> Account {
        let a = self.add_account_without_settings(name);
        junction(&self.guard, &a.settings(), &a.settings());
        a
    }

    /// Two accounts whose P are junctions to each other (K6 by 1921, EX-12).
    pub fn loop_accounts(&self, a: impl AsRef<OsStr>, b: impl AsRef<OsStr>) -> (Account, Account) {
        let a = self.add_account_without_settings(a);
        let b = self.add_account_without_settings(b);
        #[cfg(windows)]
        {
            let pa = self.guard.check(&a.settings());
            let pb = self.guard.check(&b.settings());
            mkdir(&self.guard, &pa);
            mkdir(&self.guard, &pb);
            crate::raw::set_mount_point(
                &pa,
                &crate::raw::nt_target(&pb),
                &crate::raw::dos_form(&pb),
            )
            .expect("set loop link a");
            crate::raw::set_mount_point(
                &pb,
                &crate::raw::nt_target(&pa),
                &crate::raw::dos_form(&pa),
            )
            .expect("set loop link b");
        }
        #[cfg(unix)]
        {
            symlink(&self.guard, &a.settings(), &b.settings());
            symlink(&self.guard, &b.settings(), &a.settings());
        }
        (a, b)
    }

    /// P is a link whose target is a file: a junction on Windows (K6 by 267, TESTED E18),
    /// a symlink on Unix (K6: it leads to no folder).
    pub fn link_to_file_account(&self, name: impl AsRef<OsStr>) -> Account {
        let a = self.add_account_without_settings(name);
        let file = a.path.join("bindings-cache.wtf");
        junction(&self.guard, &a.settings(), &file);
        a
    }
}

#[cfg(windows)]
impl Version {
    /// A junction with exactly these stored names at a new account's P.
    pub fn raw_junction_account(
        &self,
        name: impl AsRef<OsStr>,
        substitute: &[u16],
        print: &[u16],
    ) -> Account {
        let a = self.add_account_without_settings(name);
        let p = self.guard.check(&a.settings());
        mkdir(&self.guard, &p);
        crate::raw::set_mount_point(&p, substitute, print).expect("set raw junction");
        a
    }

    /// Shared with `main` through a junction with an empty print name (EX-01, E5).
    pub fn empty_print_name_account(&self, name: impl AsRef<OsStr>, main: &Account) -> Account {
        let t = crate::raw::nt_target(&self.guard.check(&main.settings()));
        self.raw_junction_account(name, &t, &[])
    }

    /// Shared with `main` through an upper-case target with a trailing backslash (E5).
    pub fn upper_case_target_account(&self, name: impl AsRef<OsStr>, main: &Account) -> Account {
        let t = crate::raw::nt_target(&self.guard.check(&main.settings()));
        let mut upper: Vec<u16> = String::from_utf16_lossy(&t)
            .to_uppercase()
            .encode_utf16()
            .collect();
        upper.push(u16::from(b'\\'));
        self.raw_junction_account(name, &upper, &[])
    }

    /// Shared with `main` through its 8.3 path, if the volume makes 8.3 names (E14).
    pub fn short_name_target_account(
        &self,
        name: impl AsRef<OsStr>,
        main: &Account,
    ) -> Option<Account> {
        let short = crate::raw::short_path(&self.guard.check(&main.settings()))?;
        let t = crate::raw::nt_target(&short);
        Some(self.raw_junction_account(name, &t, &crate::raw::dos_form(&short)))
    }

    /// Shared with `main` through a `\??\Volume{GUID}\...` target (E11).
    pub fn volume_id_target_account(
        &self,
        name: impl AsRef<OsStr>,
        main: &Account,
    ) -> Option<Account> {
        let t = crate::raw::volume_guid_target(&self.guard.check(&main.settings()))?;
        Some(self.raw_junction_account(name, &t, &[]))
    }

    /// A relative junction target (set succeeds, open fails with 123: K6, E5).
    pub fn relative_junction_account(&self, name: impl AsRef<OsStr>, main: &Account) -> Account {
        let mut rel = OsString::from("..\\");
        rel.push(&main.name);
        rel.push("\\SavedVariables");
        let t = crate::raw::units(&rel);
        self.raw_junction_account(name, &t, &t)
    }

    /// A directory symbolic link to `main` (EX-13). `None` when this Windows does not
    /// allow unprivileged symbolic links (no Developer Mode: 1314).
    pub fn dir_symlink_account(&self, name: impl AsRef<OsStr>, main: &Account) -> Option<Account> {
        let a = self.add_account_without_settings(name);
        let p = self.guard.check(&a.settings());
        let target = linkstone_core::platform::windows::verbatim_path(&main.settings()).ok()?;
        let link = linkstone_core::platform::windows::verbatim_path(&p).ok()?;
        std::os::windows::fs::symlink_dir(&target, &link).ok()?;
        self.guard.check(&p);
        Some(a)
    }

    /// A file symbolic link named `SavedVariables` (K7, EX-14). `None` without
    /// Developer Mode.
    pub fn file_symlink_account(&self, name: impl AsRef<OsStr>) -> Option<Account> {
        let a = self.add_account_without_settings(name);
        let p = self.guard.check(&a.settings());
        let target =
            linkstone_core::platform::windows::verbatim_path(&a.path.join("cache.md5")).ok()?;
        let link = linkstone_core::platform::windows::verbatim_path(&p).ok()?;
        std::os::windows::fs::symlink_file(&target, &link).ok()?;
        Some(a)
    }
}

// ---------------------------------------------------------------------------------------
// Guarded primitives. Every one checks its path first.

/// Create one folder (parent must exist). Names are used exactly (`\\?\` on Windows).
pub fn mkdir(guard: &Guard, path: &Path) {
    let p = guard.check(path);
    std::fs::create_dir(os_path(&p)).unwrap_or_else(|e| panic!("mkdir {p:?}: {e}"));
}

/// Create or overwrite a file (parent must exist).
pub fn write(guard: &Guard, path: &Path, bytes: &[u8]) {
    let p = guard.check(path);
    std::fs::write(os_path(&p), bytes).unwrap_or_else(|e| panic!("write {p:?}: {e}"));
}

/// A link at `link` (which must not exist) to `target`, stored the way the old script
/// stored it: a junction with `\??\<target>` and the target as print name on Windows, an
/// absolute symlink on Unix. `target` must be inside the test folder; it need not exist.
pub fn junction(guard: &Guard, link: &Path, target: &Path) {
    let l = guard.check(link);
    let t = guard.check(target);
    #[cfg(windows)]
    {
        mkdir(guard, &l);
        crate::raw::set_mount_point(&l, &crate::raw::nt_target(&t), &crate::raw::dos_form(&t))
            .unwrap_or_else(|e| panic!("junction {l:?} -> {t:?}: {e}"));
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&t, &l).unwrap_or_else(|e| panic!("symlink {l:?}: {e}"));
    }
}

#[cfg(unix)]
fn symlink(guard: &Guard, link: &Path, target: &Path) {
    let l = guard.check(link);
    let t = guard.check(target);
    std::os::unix::fs::symlink(&t, &l).unwrap_or_else(|e| panic!("symlink {l:?}: {e}"));
}

/// The path as the OS should get it: `\\?\` on Windows so odd names survive (I-10).
pub fn os_path(p: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        linkstone_core::platform::windows::verbatim_path(p).unwrap_or_else(|_| p.to_path_buf())
    }
    #[cfg(not(windows))]
    {
        p.to_path_buf()
    }
}
