//! Fake install trees in temp folders. Every test builds what it reads; nothing here looks
//! at the real machine.

#![allow(dead_code)]

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use jiff::Timestamp;
use linkstone_core::platform::Platform;
use linkstone_scan::codes::{ForeverServers, VersionCode};
use linkstone_scan::detect::{Locations, Scan, ScanOptions, Version};
use linkstone_scan::product_db::{self, ProductEntry};
use linkstone_testkit::{FakeClock, FakeProcesses, TestDir};

/// The real file system with a fake clock and an empty fake process list.
pub fn platform() -> Platform {
    platform_with(Arc::new(FakeProcesses::new()))
}

pub fn platform_with(processes: Arc<FakeProcesses>) -> Platform {
    let mut p = Platform::native(processes);
    p.clock = Arc::new(FakeClock::default());
    p
}

pub fn now() -> Timestamp {
    "2026-12-09T12:00:00Z".parse().unwrap()
}

/// `days` days and `secs` seconds before [`now`].
pub fn ago(days: i64, secs: i64) -> Timestamp {
    Timestamp::from_second(now().as_second() - days * 86_400 - secs).unwrap()
}

/// Writes a file (creating folders) and sets its last-write time.
pub fn touch(path: &Path, at: Timestamp) {
    write(path, b"x", at);
}

pub fn write(path: &Path, content: &[u8], at: Timestamp) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut f = File::create(path).unwrap();
    f.write_all(content).unwrap();
    f.set_modified(SystemTime::try_from(at).unwrap()).unwrap();
}

pub struct Fake {
    pub dir: TestDir,
    base: PathBuf,
    pub platform: Platform,
}

impl Fake {
    pub fn new() -> Fake {
        let dir = TestDir::new();
        // Odd characters in every path above the install (FS-08, FS-10).
        let base = dir.join("linkstone scan #'é");
        fs::create_dir(&base).unwrap();
        Fake {
            dir,
            base,
            platform: platform(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.base
    }

    /// An install root with `.build.info` rows `(product, active, version)`.
    pub fn root(&self, name: &str, rows: &[(&str, bool, &str)]) -> Root {
        let path = self.path().join(name);
        fs::create_dir_all(path.join("Data")).unwrap();
        let mut text = String::from(
            "Branch!STRING:0|Active!DEC:1|Build Key!HEX:16|CDN Key!HEX:16|Version!STRING:0|Product!STRING:0\n",
        );
        for (product, active, version) in rows {
            text.push_str(&format!(
                "eu|{}|0123|4567|{version}|{product}\n",
                if *active { 1 } else { 0 }
            ));
        }
        fs::write(path.join(".build.info"), text).unwrap();
        Root { path }
    }

    pub fn product_db(&self, entries: &[ProductEntry]) -> PathBuf {
        let path = self.path().join("ProgramData/Battle.net/Agent/product.db");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, product_db::write(entries)).unwrap();
        path
    }

    pub fn scan(&self, product_dbs: Vec<PathBuf>, extra_roots: Vec<PathBuf>) -> Scan {
        self.scan_with(product_dbs, extra_roots, ForeverServers::new())
    }

    pub fn scan_with(
        &self,
        product_dbs: Vec<PathBuf>,
        extra_roots: Vec<PathBuf>,
        forever_servers: ForeverServers,
    ) -> Scan {
        linkstone_scan::scan(
            &self.platform,
            &Locations {
                product_dbs,
                extra_roots,
                preferences_dir: None,
            },
            &ScanOptions {
                now: now(),
                forever_servers,
            },
        )
    }
}

pub fn entry(code: VersionCode, root: &Path, version: &str) -> ProductEntry {
    ProductEntry {
        product_code: code.code().into(),
        install_root: root.to_path_buf(),
        version_folder: code.folder().into(),
        version: version.into(),
        family: "wow".into(),
    }
}

pub struct Root {
    pub path: PathBuf,
}

impl Root {
    /// A version folder with `.flavor.info` and its executable, and an empty
    /// `WTF/Account`.
    pub fn version(&self, code: VersionCode) -> Ver {
        self.version_with(code, Some(code.exe_names()[0]), true)
    }

    /// As [`Root::version`], with a chosen executable (a file, or a folder if it ends in
    /// `.app`) and with or without `WTF/Account`.
    pub fn version_with(&self, code: VersionCode, exe: Option<&str>, wtf: bool) -> Ver {
        let path = self.path.join(code.folder());
        fs::create_dir_all(&path).unwrap();
        if wtf {
            fs::create_dir_all(path.join("WTF").join("Account")).unwrap();
        }
        fs::write(
            path.join(".flavor.info"),
            format!("Product Flavor!STRING:0\n{}\n", code.code()),
        )
        .unwrap();
        match exe {
            Some(name) if name.ends_with(".app") => fs::create_dir_all(path.join(name)).unwrap(),
            Some(name) => fs::write(path.join(name), b"MZ").unwrap(),
            None => {}
        }
        Ver { path }
    }
}

pub struct Ver {
    pub path: PathBuf,
}

impl Ver {
    pub fn wtf(&self) -> PathBuf {
        self.path.join("WTF")
    }

    pub fn account_list(&self, file: &str, list: &str) {
        fs::write(
            self.wtf().join(file),
            format!(
                "SET gxApi \"D3D12\"\nSET accountList \"{list}\"\nSET lastCharacterIndex \"3\"\n"
            ),
        )
        .unwrap();
    }

    /// An account folder with an account-level settings file.
    pub fn account(&self, name: &str) -> Acc {
        let path = self.wtf().join("Account").join(name);
        write(&path.join("config-cache.wtf"), b"SET x 1", ago(400, 0));
        Acc { path }
    }
}

pub struct Acc {
    pub path: PathBuf,
}

impl Acc {
    /// `n` addon files in `SavedVariables`.
    pub fn addons(&self, n: usize) -> &Acc {
        for i in 0..n {
            write(
                &self
                    .path
                    .join("SavedVariables")
                    .join(format!("Addon{i}.lua")),
                b"AddonDB = { [\"a\"] = 1 }",
                ago(1, 0),
            );
        }
        self
    }

    /// `character-list-order.txt` with one line per entry of `rulesets`.
    pub fn list(&self, rulesets: &[u32]) -> &Acc {
        let mut text = String::from("Version: 2\n");
        for (i, r) in rulesets.iter().enumerate() {
            text.push_str(&format!("{r} 93-0A1B2C{i:04X} {}\n", i + 1));
        }
        fs::write(self.path.join("character-list-order.txt"), text).unwrap();
        self
    }

    pub fn character(&self, realm: &str, name: &str) -> Chr {
        let path = self.path.join(realm).join(name);
        fs::create_dir_all(&path).unwrap();
        Chr { path }
    }
}

pub struct Chr {
    pub path: PathBuf,
}

impl Chr {
    /// Logged out at `at`: the logout group, as the game writes it.
    pub fn played(&self, at: Timestamp) -> &Chr {
        for f in ["layout-local.txt", "cache.md5", "config-cache.wtf"] {
            touch(&self.path.join(f), at);
        }
        self
    }

    /// `AddOns.txt` only: never played on this PC.
    pub fn addons_txt(&self, at: Timestamp) -> &Chr {
        touch(&self.path.join("AddOns.txt"), at);
        self
    }

    pub fn file(&self, name: &str, at: Timestamp) -> &Chr {
        touch(&self.path.join(name), at);
        self
    }

    /// The character's `config-cache.wtf` with these exact bytes, logged out at `at`.
    pub fn config_cache(&self, content: &[u8], at: Timestamp) -> &Chr {
        write(&self.path.join("config-cache.wtf"), content, at);
        self
    }
}

pub fn only_version(scan: &Scan) -> &Version {
    let all: Vec<&Version> = scan.versions().collect();
    assert_eq!(all.len(), 1, "expected one version, got {}", all.len());
    all[0]
}

/// Makes a directory link at `link` to `target` through the test kit's fixture (a junction
/// with raw reparse data on Windows, a symlink elsewhere), inside `fake`'s test folder.
pub fn dir_link(fake: &Fake, target: &Path, link: &Path) {
    linkstone_testkit::tree::junction(fake.dir.guard(), link, target);
}
