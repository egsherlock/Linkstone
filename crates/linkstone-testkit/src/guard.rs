//! The safety fence for every test (CLAUDE.md hard rules): everything the test kit
//! builds or changes must lie inside one `tempfile` folder under the system temp folder.
//! Anything else panics before touching the disk.

use std::path::{Component, Path, PathBuf};

/// A fresh, empty folder for one test, named `linkstone-test-*` under the system temp
/// folder, removed by `tempfile` when dropped. Never pointed anywhere else: no
/// environment variable or argument chooses it.
pub struct TestDir {
    dir: tempfile::TempDir,
    guard: Guard,
}

impl TestDir {
    pub fn new() -> Self {
        let temp_root = canonical(&std::env::temp_dir());
        refuse_if_inside_a_game(&temp_root);
        let dir = tempfile::Builder::new()
            .prefix("linkstone-test-")
            .tempdir()
            .expect("create a temp folder for the test");
        let canonical_dir = canonical(dir.path());
        assert!(
            canonical_dir.starts_with(&temp_root),
            "test folder {canonical_dir:?} is not under the system temp folder {temp_root:?}"
        );
        let guard = Guard {
            root: dir.path().to_path_buf(),
            canonical_root: canonical_dir,
        };
        Self { dir, guard }
    }

    /// The folder itself.
    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// The guard for this folder, to hand to builders.
    pub fn guard(&self) -> &Guard {
        &self.guard
    }

    /// `self.path().join(rel)` after checking it stays inside.
    pub fn join(&self, rel: impl AsRef<Path>) -> PathBuf {
        self.guard.check(&self.dir.path().join(rel))
    }
}

impl Default for TestDir {
    fn default() -> Self {
        Self::new()
    }
}

/// Checks paths against one test folder. Cheap to clone.
#[derive(Debug, Clone)]
pub struct Guard {
    root: PathBuf,
    canonical_root: PathBuf,
}

impl Guard {
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Panic unless `path` is inside this test folder, both as written (no `..`) and
    /// after following every link on its nearest existing ancestor. Returns it unchanged.
    pub fn check(&self, path: &Path) -> PathBuf {
        assert!(
            path.starts_with(&self.root),
            "test kit refused {path:?}: not inside the test folder {:?}",
            self.root
        );
        assert!(
            !path
                .components()
                .any(|c| matches!(c, Component::ParentDir | Component::CurDir)),
            "test kit refused {path:?}: contains . or .."
        );
        let mut probe = path.to_path_buf();
        loop {
            if exists_no_follow(&probe) {
                break;
            }
            if !probe.pop() {
                panic!("test kit refused {path:?}: no existing ancestor");
            }
        }
        // Following links on the way is the point: a fixture link must not lead out.
        let resolved = canonical_or_self(&probe);
        assert!(
            resolved.starts_with(&self.canonical_root),
            "test kit refused {path:?}: it leads to {resolved:?}, outside the test folder"
        );
        path.to_path_buf()
    }
}

fn exists_no_follow(p: &Path) -> bool {
    #[cfg(windows)]
    {
        match linkstone_core::platform::windows::verbatim_path(p) {
            Ok(v) => std::fs::symlink_metadata(v).is_ok(),
            Err(_) => false,
        }
    }
    #[cfg(not(windows))]
    {
        std::fs::symlink_metadata(p).is_ok()
    }
}

fn canonical(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|e| panic!("cannot resolve {p:?}: {e}"))
}

/// A broken fixture link cannot be canonicalised; its own folder must then be inside.
fn canonical_or_self(p: &Path) -> PathBuf {
    #[cfg(windows)]
    let v = linkstone_core::platform::windows::verbatim_path(p).unwrap_or_else(|_| p.to_path_buf());
    #[cfg(not(windows))]
    let v = p.to_path_buf();
    match std::fs::canonicalize(&v) {
        Ok(c) => c,
        Err(_) => match p.parent() {
            Some(parent) => canonical_or_self(parent),
            None => panic!("cannot resolve {p:?}"),
        },
    }
}

/// Refuse to run if the temp folder sits inside something that looks like a game
/// install (a `.build.info` or `Wow.exe` in it or any ancestor).
fn refuse_if_inside_a_game(temp_root: &Path) {
    let mut p = Some(temp_root);
    while let Some(dir) = p {
        for marker in [".build.info", "Wow.exe", "WowClassic.exe"] {
            assert!(
                !dir.join(marker).exists(),
                "test kit refused: the temp folder {temp_root:?} is inside a game install"
            );
        }
        p = dir.parent();
    }
}
