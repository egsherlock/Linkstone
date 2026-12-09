//! The version fence: the engine refuses to change anything that is not inside the
//! version folder it was given. Checked by walking up from the path's parent by handle,
//! without following links, until a folder with the version folder's identity is met;
//! every folder on the way must be a plain folder (I-1, I-2). String prefixes are never
//! trusted: a junction anywhere on the way stops the walk.

use std::path::{Component, Path, PathBuf};

use linkstone_core::platform::{FileIdentity, Fs, Identity};

use crate::error::EngineError;

#[derive(Debug, Clone)]
pub struct Fence {
    version: PathBuf,
    identity: FileIdentity,
}

impl Fence {
    /// The version folder must itself be a plain folder (EX-10).
    pub fn new(fs: &dyn Fs, identity: &dyn Identity, version: &Path) -> Result<Self, EngineError> {
        let info = fs.file_info(version)?;
        if !info.is_dir || info.is_link {
            return Err(EngineError::OutsideVersion {
                path: version.to_path_buf(),
            });
        }
        let id = identity.identity_no_follow(version)?;
        Ok(Self {
            version: version.to_path_buf(),
            identity: id,
        })
    }

    pub fn version(&self) -> &Path {
        &self.version
    }

    pub fn identity(&self) -> FileIdentity {
        self.identity
    }

    /// Refuse unless `path` lies strictly inside the version folder.
    pub fn check(&self, fs: &dyn Fs, path: &Path) -> Result<(), EngineError> {
        let refuse = || EngineError::OutsideVersion {
            path: path.to_path_buf(),
        };
        if !path.is_absolute()
            || path
                .components()
                .any(|c| matches!(c, Component::CurDir | Component::ParentDir))
        {
            return Err(refuse());
        }
        let mut current = path.parent();
        while let Some(dir) = current {
            let info = match fs.file_info(dir) {
                Ok(i) => i,
                Err(_) => return Err(refuse()),
            };
            if info.is_link || !info.is_dir {
                return Err(refuse());
            }
            if info.identity == self.identity {
                return Ok(());
            }
            current = dir.parent();
        }
        Err(refuse())
    }
}
