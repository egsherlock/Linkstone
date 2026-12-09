//! Small types shared by every crate: IDs, the share toggles and lossless paths.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// One operation (a share, a fix, a bring back...). Time-ordered UUID v7; ordering of
/// records still comes from the journal's sequence number, never from this (CR-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OpId(uuid::Uuid);

impl OpId {
    pub fn new() -> Self {
        Self(uuid::Uuid::now_v7())
    }
    pub fn from_uuid(id: uuid::Uuid) -> Self {
        Self(id)
    }
    pub fn as_uuid(&self) -> uuid::Uuid {
        self.0
    }
    pub fn parse(text: &str) -> Option<Self> {
        uuid::Uuid::try_parse(text).ok().map(Self)
    }
}

impl Default for OpId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for OpId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.hyphenated().fmt(f)
    }
}

/// A game version as the UI names it (opaque; defined by detection).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VersionId(pub String);

/// An account as the UI names it (opaque; defined by detection). The folder name itself
/// is kept losslessly in an [`EncodedPath`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AccountId(pub String);

/// The six things that can be shared from the main (DESIGN "What gets shared").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareSet {
    pub addon_settings: bool,
    pub keybinds: bool,
    pub macros: bool,
    pub hud_layout: bool,
    pub game_settings: bool,
    pub chat_windows: bool,
}

impl Default for ShareSet {
    /// Game settings and chat windows are off unless turned on (DECISIONS 2026-12-08).
    fn default() -> Self {
        Self {
            addon_settings: true,
            keybinds: true,
            macros: true,
            hud_layout: true,
            game_settings: false,
            chat_windows: false,
        }
    }
}

/// A path or a single name kept losslessly (A-08, FS-10): Windows names may hold unpaired
/// surrogates that are not valid Unicode. Serialised as UTF-16 code units (`"w"`, Windows)
/// or raw bytes (`"b"`, Unix), plus a lossy `"s"` copy that is for display only and
/// ignored when read back.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EncodedPath(OsString);

impl EncodedPath {
    pub fn new(path: impl AsRef<OsStr>) -> Self {
        Self(path.as_ref().to_os_string())
    }
    pub fn as_os_str(&self) -> &OsStr {
        &self.0
    }
    pub fn as_path(&self) -> &Path {
        Path::new(&self.0)
    }
    pub fn to_path_buf(&self) -> PathBuf {
        PathBuf::from(&self.0)
    }
    pub fn into_os_string(self) -> OsString {
        self.0
    }
    /// For display and logs only; never for anything that touches the disk.
    pub fn display_lossy(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

/// A path as an error message may show it: its last two names only, lossy. Error details
/// reach the player's "Copy report", so they never carry a full path (a full path holds
/// the Windows user name). For a path inside the version folder, prefer the path relative
/// to it ([`EncodedPath::display_lossy`] of the relative path); this is for the rest.
/// Never for anything that touches the disk, the journal or a restore point's records.
pub fn short_path(p: &Path) -> String {
    let names: Vec<&OsStr> = p
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(n) => Some(n),
            _ => None,
        })
        .collect();
    names[names.len().saturating_sub(2)..]
        .iter()
        .collect::<PathBuf>()
        .to_string_lossy()
        .into_owned()
}

impl fmt::Debug for EncodedPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl From<&Path> for EncodedPath {
    fn from(p: &Path) -> Self {
        Self::new(p)
    }
}
impl From<&OsStr> for EncodedPath {
    fn from(p: &OsStr) -> Self {
        Self::new(p)
    }
}
impl From<OsString> for EncodedPath {
    fn from(p: OsString) -> Self {
        Self(p)
    }
}
impl From<PathBuf> for EncodedPath {
    fn from(p: PathBuf) -> Self {
        Self(p.into_os_string())
    }
}

#[derive(Serialize, Deserialize)]
struct EncodedRepr {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    w: Option<Vec<u16>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    b: Option<Vec<u8>>,
    #[serde(default)]
    s: Option<String>,
}

impl Serialize for EncodedPath {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut repr = EncodedRepr {
            w: None,
            b: None,
            s: Some(self.display_lossy()),
        };
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            repr.w = Some(self.0.encode_wide().collect());
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            repr.b = Some(self.0.as_bytes().to_vec());
        }
        repr.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for EncodedPath {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let repr = EncodedRepr::deserialize(deserializer)?;
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStringExt;
            match repr.w {
                Some(units) => Ok(Self(OsString::from_wide(&units))),
                None => Err(serde::de::Error::custom(
                    "path was not written on Windows (no \"w\" field)",
                )),
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            match repr.b {
                Some(bytes) => Ok(Self(OsString::from_vec(bytes))),
                None => Err(serde::de::Error::custom(
                    "path was not written on Unix (no \"b\" field)",
                )),
            }
        }
    }
}

/// Linkstone's temporary names beside the thing they stand in for (EX-18, I-11).
pub mod temp_names {
    use super::OpId;
    use std::ffi::{OsStr, OsString};

    const MARK: &str = ".linkstone-";
    const TMP: &str = ".tmp";

    /// `<base>.linkstone-<opId>`: the temporary link T beside P, or a copy folder (UN-04).
    pub fn for_folder(base: &OsStr, op: OpId) -> OsString {
        let mut name = base.to_os_string();
        name.push(MARK);
        name.push(op.to_string());
        name
    }

    /// `<name>.linkstone-<opId>.tmp`: a temporary copied file (CP rules).
    pub fn for_file(base: &OsStr, op: OpId) -> OsString {
        let mut name = for_folder(base, op);
        name.push(TMP);
        name
    }

    /// The base name and op ID of a Linkstone temp name, if `name` is one.
    /// Names that are not valid Unicode are never Linkstone's.
    pub fn parse(name: &OsStr) -> Option<(String, OpId, bool)> {
        let text = name.to_str()?;
        let (body, is_file) = match text.strip_suffix(TMP) {
            Some(b) => (b, true),
            None => (text, false),
        };
        let at = body.rfind(MARK)?;
        let base = &body[..at];
        let op = OpId::parse(&body[at + MARK.len()..])?;
        if base.is_empty() {
            return None;
        }
        Some((base.to_string(), op, is_file))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Error details never carry a full path: the last two names only, and the displays
    /// of the core's errors that hold paths use that form.
    #[test]
    fn short_paths_in_error_details() {
        use crate::CoreError;
        use crate::platform::{PlatformError, PlatformErrorKind};
        let root = std::env::temp_dir()
            .join("Some User")
            .join("World of Warcraft");
        let deep = root
            .join("_retail_")
            .join("WTF")
            .join("Account")
            .join("1#2");
        assert_eq!(
            short_path(&deep),
            Path::new("Account").join("1#2").to_string_lossy()
        );
        assert_eq!(short_path(Path::new("only")), "only");
        assert_eq!(short_path(Path::new("")), "");
        let full = deep.to_string_lossy().into_owned();
        let shown = [
            PlatformError::new(
                "move",
                Some(&deep),
                PlatformErrorKind::ComponentIsLink { at: deep.clone() },
                Some(5),
            )
            .to_string(),
            PlatformError::new(
                "remove",
                Some(&deep),
                PlatformErrorKind::TargetMismatch {
                    found: deep.clone().into_os_string(),
                },
                None,
            )
            .to_string(),
            CoreError::MovedByAnotherTool { at: deep.clone() }.to_string(),
            CoreError::NotAFolder { at: deep.clone() }.to_string(),
            CoreError::from(PlatformError::new(
                "read",
                Some(&deep),
                PlatformErrorKind::Other,
                Some(1),
            ))
            .to_string(),
        ];
        for s in shown {
            assert!(!s.contains("Some User"), "{s}");
            assert!(!s.contains(&full), "{s}");
            assert!(s.contains("1#2"), "{s}");
        }
    }

    #[test]
    fn encoded_path_round_trips() {
        let p = EncodedPath::new("C:\\World of Warcraft\\_retail_\\WTF\\Account\\1#1");
        let json = serde_json::to_string(&p).unwrap();
        let back: EncodedPath = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
    }

    #[cfg(windows)]
    #[test]
    fn encoded_path_keeps_unpaired_surrogate() {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let units = [0x0041u16, 0xD800, 0x0042];
        let p = EncodedPath::new(OsString::from_wide(&units));
        let json = serde_json::to_string(&p).unwrap();
        let back: EncodedPath = serde_json::from_str(&json).unwrap();
        assert_eq!(back.as_os_str().encode_wide().collect::<Vec<_>>(), units);
    }

    #[test]
    fn temp_names_parse_back() {
        let op = OpId::new();
        let folder = temp_names::for_folder(OsStr::new("SavedVariables"), op);
        assert_eq!(
            temp_names::parse(&folder),
            Some(("SavedVariables".to_string(), op, false))
        );
        let file = temp_names::for_file(OsStr::new("bindings-cache.wtf"), op);
        assert_eq!(
            temp_names::parse(&file),
            Some(("bindings-cache.wtf".to_string(), op, true))
        );
        assert_eq!(
            temp_names::parse(OsStr::new("SavedVariables_backup_1")),
            None
        );
        assert_eq!(
            temp_names::parse(OsStr::new("SavedVariables.linkstone-nonsense")),
            None
        );
    }

    #[test]
    fn share_set_defaults() {
        let s = ShareSet::default();
        assert!(s.addon_settings && s.keybinds && s.macros && s.hud_layout);
        assert!(!s.game_settings && !s.chat_windows);
    }
}
