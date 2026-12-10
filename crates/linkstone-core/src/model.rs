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
    /// For error details only: [`shown_path`] (the account folder, realm and character
    /// hidden).
    pub fn display_shown(&self) -> String {
        shown_path(self.as_path())
    }
}

/// What an error detail shows for a name that would identify the player: the account
/// folder's (the Battle.net account number), a realm's or a character's.
pub const HIDDEN_NAME: &str = "*";

/// The extensions of the files the game and Linkstone keep directly in an account folder
/// (`bindings-cache.wtf`, `macros-cache.txt`, `cache.md5`, a `.old` or `.bak` the game
/// leaves, Linkstone's own `.tmp` names). A last name under the account folder that ends
/// in one of these is a file and stays visible; any other is taken for a realm and hidden
/// (R6-13: a realm name may hold a dot).
const ACCOUNT_FILE_EXTENSIONS: [&str; 7] = ["wtf", "txt", "md5", "old", "bak", "tmp", "lua"];

fn is_account_file(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(base, ext)| {
        !base.is_empty()
            && ACCOUNT_FILE_EXTENSIONS
                .iter()
                .any(|e| ext.eq_ignore_ascii_case(e))
    })
}

/// The names of `p` as an error detail may show them, lossy, with these shown as
/// [`HIDDEN_NAME`], worked out on the whole path before anything shortens it:
/// - the user's own folder: the name directly after a `Users` component (Windows and
///   macOS, any case) or a `home` component (Linux), which is the user name (R6-1);
/// - on an absolute path, the two names after a top-level `media` or `run/media`
///   (`/media/<user>/<disk>`) and the one after a top-level `mnt`, also after a drive
///   (`Z:\media\...`) (L5-2);
/// - the account folder (the Battle.net account number): the name directly after an
///   `Account` component (any case) that directly follows a `WTF` component (any case),
///   or that starts a relative path (R6-13: a folder named `Account` anywhere else is
///   not the account root);
/// - when the path goes on into a realm and a character folder, those two as well
///   (AP-06). The account's own settings folder (`SavedVariables`, and Linkstone's names
///   beside it) is not a realm, nor is a last name that is a file Linkstone knows at
///   account level ([`ACCOUNT_FILE_EXTENSIONS`]).
///
/// Both `\` and `/` separate names on every platform. The one place [`short_path`] and
/// [`shown_path`] work out what to hide.
fn shown_names(p: &Path) -> Vec<String> {
    let starts_relative = matches!(p.components().next(), Some(std::path::Component::Normal(_)));
    let names: Vec<String> = p
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(n) => Some(n.to_string_lossy().into_owned()),
            _ => None,
        })
        .flat_map(|n| {
            n.split(['/', '\\'])
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect();
    // On a Unix build a Windows path is one name split above: its drive (`C:`) comes
    // first and makes it absolute.
    let starts_relative = starts_relative && !names.first().is_some_and(|n| n.ends_with(':'));
    let mut hide = vec![false; names.len()];
    // The index of the first name below the path's top: past a drive (`Z:`) that a
    // Windows path written by Battle.net inside a Wine prefix starts with.
    let top = usize::from(names.first().is_some_and(|n| n.ends_with(':')));
    for (i, name) in names.iter().enumerate() {
        if i + 1 >= names.len() {
            continue;
        }
        // R6-1: the user name.
        if name.eq_ignore_ascii_case("users") || name.eq_ignore_ascii_case("home") {
            hide[i + 1] = true;
            continue;
        }
        // L5-2: removable disks and hand-made mounts at the top of an absolute path:
        // `/media/<user>/<disk>`, `/run/media/<user>/<disk>` (a disk's label is often a
        // person's name) and `/mnt/<name>`.
        if !starts_relative {
            let at_top = i == top;
            let under_run = i == top + 1 && names[top].eq_ignore_ascii_case("run");
            if name.eq_ignore_ascii_case("media") && (at_top || under_run) {
                hide[i + 1] = true;
                if i + 2 < names.len() {
                    hide[i + 2] = true;
                }
                continue;
            }
            if name.eq_ignore_ascii_case("mnt") && at_top {
                hide[i + 1] = true;
                continue;
            }
        }
        let account_root = name.eq_ignore_ascii_case("account")
            && if i == 0 {
                starts_relative
            } else {
                names[i - 1].eq_ignore_ascii_case("wtf")
            };
        if !account_root {
            continue;
        }
        hide[i + 1] = true;
        let Some(next) = names.get(i + 2) else {
            continue;
        };
        let settings = next.to_ascii_lowercase().starts_with("savedvariables");
        let last = i + 2 == names.len() - 1;
        if !settings && !(last && is_account_file(next)) {
            hide[i + 2] = true;
            if i + 3 < names.len() {
                hide[i + 3] = true;
            }
        }
    }
    names
        .into_iter()
        .zip(hide)
        .map(|(n, h)| if h { HIDDEN_NAME.to_string() } else { n })
        .collect()
}

/// A path as an error message may show it: its last two names only, lossy, with the
/// account folder, realm and character hidden ([`shown_names`], worked out on the whole
/// path before it is shortened). Error details reach the player's "Copy report", so they
/// never carry a full path (a full path holds the Windows user name) or the account
/// number. For a path inside the version folder, prefer [`shown_path`] of the path
/// relative to it; this is for the rest. Never for anything that touches the disk, the
/// journal or a restore point's records.
pub fn short_path(p: &Path) -> String {
    let names = shown_names(p);
    names[names.len().saturating_sub(2)..].join(std::path::MAIN_SEPARATOR_STR)
}

/// A path relative to the version folder as an error message may show it: every name,
/// with the account folder, realm and character hidden ([`shown_names`]):
/// `WTF\Account\*\bindings-cache.wtf`. Only for error details; never for anything that
/// touches the disk, the journal or a restore point's records.
pub fn shown_path(p: &Path) -> String {
    shown_names(p).join(std::path::MAIN_SEPARATOR_STR)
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
            Path::new("Account").join("*").to_string_lossy()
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
        // The displays quote the path (`{:?}`), so a Windows separator shows doubled.
        let hidden = format!("{:?}", Path::new("Account").join("*").to_string_lossy());
        let hidden = hidden.trim_matches('"');
        for s in shown {
            assert!(!s.contains("Some User"), "{s}");
            assert!(!s.contains(&full), "{s}");
            assert!(!s.contains("1#2"), "{s}");
            assert!(s.contains(hidden), "{s}");
        }
    }

    /// L5-2: the user and disk names under `/media`, `/run/media` and `/mnt`, and the same
    /// places written as `Z:` paths, never reach an error detail.
    #[test]
    fn media_and_mnt_names_are_hidden() {
        let s = std::path::MAIN_SEPARATOR_STR;
        let h = HIDDEN_NAME;
        for (given, want) in [
            ("/media/sam/Sams Disk", vec!["media", h, h]),
            ("/media/sam", vec!["media", h]),
            (
                "/run/media/sam/Sams Disk/WoW",
                vec!["run", "media", h, h, "WoW"],
            ),
            ("/mnt/sam/WoW", vec!["mnt", h, "WoW"]),
            (
                r"Z:\media\sam\Sams Disk\WoW",
                vec!["Z:", "media", h, h, "WoW"],
            ),
            (r"Z:\mnt\sam\WoW", vec!["Z:", "mnt", h, "WoW"]),
            // Lower down, or in a relative path: kept.
            ("/opt/media/x", vec!["opt", "media", "x"]),
            ("/srv/run/media/x", vec!["srv", "run", "media", "x"]),
            ("media/x", vec!["media", "x"]),
        ] {
            let p = Path::new(given);
            // On Windows a `Z:` path keeps its drive as a prefix, not a name.
            let want: Vec<&str> = if cfg!(windows) && given.starts_with("Z:") {
                want[1..].to_vec()
            } else {
                want
            };
            assert_eq!(shown_path(p), want.join(s), "for {given}");
            assert!(!short_path(p).contains("sam"), "for {given}");
            assert!(!short_path(p).contains("Sams"), "for {given}");
        }
    }

    /// AP-06: the account folder, and a realm and character after it, are hidden in both
    /// forms, with either separator; a path with no `Account` in it is unchanged.
    #[test]
    fn account_realm_and_character_names_are_hidden() {
        let s = std::path::MAIN_SEPARATOR_STR;
        let j = |names: &[&str]| names.join(s);
        for sep in ["\\", "/"] {
            let p = |text: &str| PathBuf::from(text.replace('|', sep));
            assert_eq!(
                shown_path(&p("WTF|Account|123456789#2|bindings-cache.wtf")),
                j(&["WTF", "Account", "*", "bindings-cache.wtf"])
            );
            assert_eq!(
                shown_path(&p("WTF|Account|123456789#2|SavedVariables")),
                j(&["WTF", "Account", "*", "SavedVariables"])
            );
            assert_eq!(
                shown_path(&p("WTF|Account|123456789#2|SavedVariables|Addon.lua")),
                j(&["WTF", "Account", "*", "SavedVariables", "Addon.lua"])
            );
            assert_eq!(
                shown_path(&p(
                    "WTF|account|123456789#2|Silvermoon|Thunderhoof|macros-cache.txt"
                )),
                j(&["WTF", "account", "*", "*", "*", "macros-cache.txt"])
            );
            assert_eq!(
                shown_path(&p(
                    "WTF|ACCOUNT|123456789#2|Silvermoon|Thunderhoof|SavedVariables|A.lua"
                )),
                j(&["WTF", "ACCOUNT", "*", "*", "*", "SavedVariables", "A.lua"])
            );
            // A realm folder at the end of the path (no dot): hidden.
            assert_eq!(
                shown_path(&p("WTF|Account|123456789#2|Silvermoon")),
                j(&["WTF", "Account", "*", "*"])
            );
            assert_eq!(
                shown_path(&p("WTF|Account|123456789#2")),
                j(&["WTF", "Account", "*"])
            );
            // The short form works out the account folder from the whole path.
            assert_eq!(
                short_path(&p("C:|Games|WTF|Account|123456789#2|bindings-cache.wtf")),
                j(&["*", "bindings-cache.wtf"])
            );
            assert_eq!(
                short_path(&p(
                    "C:|Games|WTF|Account|123456789#2|Realm|Char|macros-cache.txt"
                )),
                j(&["*", "macros-cache.txt"])
            );
            assert_eq!(
                short_path(&p("C:|Games|WTF|Account|123456789#2|SavedVariables")),
                j(&["*", "SavedVariables"])
            );
            // No `Account`: unchanged.
            assert_eq!(
                shown_path(&p("Interface|AddOns|Thing|Thing.toc")),
                j(&["Interface", "AddOns", "Thing", "Thing.toc"])
            );
            assert_eq!(
                short_path(&p("C:|Users|Some User|Linkstone backups|Retail 2026")),
                j(&["Linkstone backups", "Retail 2026"])
            );
        }
        assert_eq!(shown_path(Path::new("")), "");
        assert_eq!(
            EncodedPath::new("WTF/Account/1#1/config-cache.wtf").display_shown(),
            j(&["WTF", "Account", "*", "config-cache.wtf"])
        );
    }

    /// R6-1: the user name (the name directly after `Users`, any case, or `home`) is
    /// hidden, worked out on the whole path before it is shortened.
    #[test]
    fn the_user_name_is_hidden() {
        let s = std::path::MAIN_SEPARATOR_STR;
        let j = |names: &[&str]| names.join(s);
        for sep in ["\\", "/"] {
            let p = |text: &str| PathBuf::from(text.replace('|', sep));
            // The default backup folder, and a folder picked in the user folder.
            assert_eq!(
                short_path(&p("C:|Users|Sam|Linkstone backups")),
                j(&["*", "Linkstone backups"])
            );
            assert_eq!(short_path(&p("C:|Users|Sam|Desktop")), j(&["*", "Desktop"]));
            assert_eq!(short_path(&p("C:|users|Some User")), j(&["users", "*"]));
            assert_eq!(short_path(&p("C:|USERS|Sam")), j(&["USERS", "*"]));
            // Deeper: the user name is not among the last two names anyway.
            assert_eq!(
                short_path(&p("C:|Users|Sam|Linkstone backups|Retail 2026")),
                j(&["Linkstone backups", "Retail 2026"])
            );
            assert_eq!(
                shown_path(&p("Users|Sam|Documents")),
                j(&["Users", "*", "Documents"])
            );
            // macOS and Linux.
            assert_eq!(short_path(&p("|Users|sam|Desktop")), j(&["*", "Desktop"]));
            assert_eq!(
                short_path(&p("|home|sam|Linkstone backups")),
                j(&["*", "Linkstone backups"])
            );
            assert_eq!(short_path(&p("|home|sam")), j(&["home", "*"]));
            // `Users` as the last name: nothing after it to hide.
            assert_eq!(short_path(&p("|Users")), "Users");
        }
        // The real temp folder of whoever runs this sits under their user folder on
        // Windows and macOS: its user name never shows.
        let tmp = std::env::temp_dir().join("Linkstone backups");
        if let Some(user) = std::env::var_os(if cfg!(windows) { "USERNAME" } else { "USER" })
            && tmp.components().any(|c| c.as_os_str() == user)
        {
            let user = user.to_string_lossy().into_owned();
            assert!(
                !shown_path(&tmp).split(['\\', '/']).any(|n| n == user),
                "{}",
                shown_path(&tmp)
            );
        }
    }

    /// R6-13: a realm name with a dot is hidden like any realm; only a known account-level
    /// file stays visible. `Account` is the account root only directly after `WTF` (any
    /// case) or at the start of a relative path.
    #[test]
    fn edge_shapes_of_account_paths() {
        let s = std::path::MAIN_SEPARATOR_STR;
        let j = |names: &[&str]| names.join(s);
        for sep in ["\\", "/"] {
            let p = |text: &str| PathBuf::from(text.replace('|', sep));
            // A realm with a dot, last: hidden.
            assert_eq!(
                shown_path(&p("WTF|Account|123456789#2|Realm.Name")),
                j(&["WTF", "Account", "*", "*"])
            );
            assert_eq!(
                shown_path(&p(
                    "WTF|Account|123456789#2|Realm.Name|Sam|macros-cache.txt"
                )),
                j(&["WTF", "Account", "*", "*", "*", "macros-cache.txt"])
            );
            // Known account-level files stay visible, any case.
            for file in [
                "bindings-cache.wtf",
                "macros-cache.TXT",
                "cache.md5",
                "config-cache.wtf.old",
                "bindings-cache.wtf.linkstone-0190c0de-0000-7000-8000-000000000000.tmp",
            ] {
                assert_eq!(
                    shown_path(&p(&format!("WTF|Account|123456789#2|{file}"))),
                    j(&["WTF", "Account", "*", file])
                );
            }
            // An unknown name with no extension Linkstone knows: hidden.
            assert_eq!(
                shown_path(&p("WTF|Account|123456789#2|Something.else")),
                j(&["WTF", "Account", "*", "*"])
            );
            // `Account` outside any `WTF`: nothing hidden.
            assert_eq!(
                shown_path(&p("Games|Account|Sam|World of Warcraft")),
                j(&["Games", "Account", "Sam", "World of Warcraft"])
            );
            assert_eq!(
                short_path(&p("D:|Stuff|Account|Games|Retail")),
                j(&["Games", "Retail"])
            );
            // After `wtf` in any case it is the root.
            assert_eq!(
                shown_path(&p("wtf|ACCOUNT|123456789#2")),
                j(&["wtf", "ACCOUNT", "*"])
            );
            // A relative path that starts with `Account` (relative to `WTF`).
            assert_eq!(
                shown_path(&p("Account|123456789#2|Realm|Char")),
                j(&["Account", "*", "*", "*"])
            );
        }
        // An absolute path that starts with `Account` is not one relative to `WTF`.
        #[cfg(unix)]
        assert_eq!(
            shown_path(Path::new("/Account/Games")),
            j(&["Account", "Games"])
        );
        #[cfg(windows)]
        assert_eq!(
            shown_path(Path::new("C:\\Account\\Games")),
            j(&["Account", "Games"])
        );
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
