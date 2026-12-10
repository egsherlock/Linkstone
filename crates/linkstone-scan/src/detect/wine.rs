//! Finding installs inside Wine prefixes (Linux; DECISIONS 2026-12-10 night 6: the game
//! runs on Linux only through Wine, and Linkstone works on the files inside the prefix).
//!
//! A prefix is a folder that directly holds `drive_c`. Battle.net's list inside one is
//! `drive_c/ProgramData/Battle.net/Agent/product.db`, and the install paths in it are
//! Windows paths (`C:\...` or `C:/...`). [`translate`] turns one into a real path: the
//! drive letter through the prefix's `dosdevices/<letter>:` link, then name by name, each
//! matched without regard to ASCII case against the folder's real entries, as Wine does.
//! Two entries that match one name (they differ only in case) make the path unusable:
//! never guessed. Links met on the way are followed as they are met, so the result holds
//! no link and the engine's rule against links on the path (I-2) accepts it; a root that
//! leads out of the prefix through another drive letter is fine.
//!
//! The usual places for prefixes ([`candidate_places`]) come from general knowledge of
//! Wine, Lutris, Heroic, Bottles (also as a Flatpak), Steam's Proton (also as a Flatpak),
//! winetricks and PlayOnLinux. They are NOT verified against real installs. The search is
//! bounded ([`MAX_LISTED_PER_FOLDER`], [`MAX_LOOKS_PER_PLACE`], [`MAX_LOOKS`],
//! [`MAX_PREFIXES`]), never recurses
//! beyond those patterns, only reads, skips what cannot be read and never fails.
//!
//! Compiled everywhere so its pure parts are tested everywhere; used only on Linux
//! ([`WINE_PREFIXES`]).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use linkstone_core::platform::Platform;

use crate::disk::{Disk, Kind};

/// Prefixes are looked for, and `product.db` paths inside them translated, on Linux only.
pub const WINE_PREFIXES: bool = cfg!(target_os = "linux");

/// At most this many entries of any one listed folder are looked at (Steam's
/// `compatdata` holds one folder per Proton game; `~/Games` can hold anything). Entries
/// are taken in name order.
pub const MAX_LISTED_PER_FOLDER: usize = 256;

/// At most this many folders are looked at for any one place (L5-7), so a huge `~/Games`
/// cannot use up the search before Bottles, Steam and the rest are looked at. `~/Games`
/// is the only place looked at two levels down; any other place needs at most
/// 1 + 2 x [`MAX_LISTED_PER_FOLDER`] looks.
pub const MAX_LOOKS_PER_PLACE: usize = 1024;

/// At most this many folders are looked at in all, over every place: a bound on the time
/// one scan can spend however full the home folder is. Above what the usual places can
/// use between them ([`MAX_LOOKS_PER_PLACE`] for `~/Games`, about 513 for each other
/// place that lists a folder), so in practice each place is cut only by its own budget.
pub const MAX_LOOKS: usize = 8192;

/// At most this many prefixes are returned.
pub const MAX_PREFIXES: usize = 64;

/// `drive_c`, as Wine names it.
pub const DRIVE_C: &str = "drive_c";

/// The names from `drive_c` down to Battle.net's list.
pub const PRODUCT_DB_NAMES: [&str; 4] = ["ProgramData", "Battle.net", "Agent", "product.db"];

/// The usual install folders inside `drive_c`, as Battle.net offers them.
pub const DEFAULT_ROOTS: [[&str; 2]; 2] = [
    ["Program Files (x86)", "World of Warcraft"],
    ["Program Files", "World of Warcraft"],
];

/// Where a prefix may be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// The folder itself may be a prefix.
    Prefix(PathBuf),
    /// Each folder directly inside `parent` may be one; with `then`, the folder of that
    /// name inside each (Steam: `compatdata/<id>/pfx`).
    Children {
        parent: PathBuf,
        then: Option<&'static str>,
    },
    /// Each folder one or two levels inside.
    ChildrenAndGrandchildren(PathBuf),
}

/// The usual places for Wine prefixes, as a pure function of the home folder and
/// `$WINEPREFIX` (UNVERIFIED against real installs; see the module notes). A relative or
/// empty `WINEPREFIX` is ignored.
pub fn candidate_places(home: Option<&Path>, wineprefix: Option<&OsStr>) -> Vec<Place> {
    let mut out = Vec::new();
    if let Some(w) = wineprefix.map(Path::new).filter(|p| p.is_absolute()) {
        out.push(Place::Prefix(w.to_path_buf()));
    }
    let Some(home) = home.filter(|h| h.is_absolute()) else {
        return out;
    };
    let children = |rel: &str| Place::Children {
        parent: home.join(rel),
        then: None,
    };
    // Plain Wine.
    out.push(Place::Prefix(home.join(".wine")));
    // Lutris and Heroic put a prefix per game under ~/Games, one or two levels down.
    out.push(Place::ChildrenAndGrandchildren(home.join("Games")));
    // Heroic's own prefixes folder.
    out.push(children("Games/Heroic/Prefixes"));
    out.push(children("Games/Heroic/Prefixes/default"));
    // Bottles, installed natively and as a Flatpak.
    out.push(children(".local/share/bottles/bottles"));
    out.push(children(
        ".var/app/com.usebottles.bottles/data/bottles/bottles",
    ));
    // Steam's Proton: one prefix per game, at compatdata/<id>/pfx.
    for steam in [
        ".steam/steam",
        ".steam/root",
        ".local/share/Steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ] {
        out.push(Place::Children {
            parent: home.join(steam).join("steamapps").join("compatdata"),
            then: Some("pfx"),
        });
    }
    // winetricks and PlayOnLinux.
    out.push(children(".local/share/wineprefixes"));
    out.push(children(".PlayOnLinux/wineprefix"));
    out
}

/// A bounded walk over the places.
struct Search<'a> {
    platform: &'a Platform,
    /// Looks over every place.
    looks: usize,
    /// Looks for the place being searched now (L5-7).
    place_looks: usize,
    found: Vec<PathBuf>,
}

impl Search<'_> {
    fn disk(&self) -> Disk<'_> {
        Disk::new(self.platform)
    }

    /// Every budget is spent: stop the whole search.
    fn all_spent(&self) -> bool {
        self.looks >= MAX_LOOKS || self.found.len() >= MAX_PREFIXES
    }

    /// This place's budget, or every budget, is spent: go on to the next place.
    fn spent(&self) -> bool {
        self.all_spent() || self.place_looks >= MAX_LOOKS_PER_PLACE
    }

    /// The real path of an existing folder (links followed), or `None`.
    fn real_dir(&mut self, path: &Path) -> Option<PathBuf> {
        self.looks += 1;
        self.place_looks += 1;
        let real = self.platform.identity.final_path(path).ok()?;
        (self.disk().kind(&real) == Some(Kind::Dir)).then_some(real)
    }

    /// The folders directly inside `dir` (folders or links to them), capped.
    fn child_dirs(&mut self, dir: &Path) -> Vec<PathBuf> {
        let Some(real) = self.real_dir(dir) else {
            return Vec::new();
        };
        self.disk()
            .list(&real)
            .into_iter()
            .filter(|e| matches!(e.kind, Kind::Dir | Kind::Link))
            .take(MAX_LISTED_PER_FOLDER)
            .map(|e| e.path)
            .collect()
    }

    fn consider(&mut self, path: &Path) {
        if self.spent() {
            return;
        }
        let Some(real) = self.real_dir(path) else {
            return;
        };
        let holds_drive_c = matches!(
            self.disk().kind(&real.join(DRIVE_C)),
            Some(Kind::Dir | Kind::Link)
        );
        if holds_drive_c && !self.found.contains(&real) {
            self.found.push(real);
        }
    }
}

/// The prefixes found at `places`, as real paths (links followed), each once, at most
/// [`MAX_PREFIXES`], within [`MAX_LOOKS_PER_PLACE`] for each place and [`MAX_LOOKS`] in
/// all. Reads only.
pub fn find_prefixes(platform: &Platform, places: &[Place]) -> Vec<PathBuf> {
    let mut s = Search {
        platform,
        looks: 0,
        place_looks: 0,
        found: Vec::new(),
    };
    for place in places {
        if s.all_spent() {
            break;
        }
        s.place_looks = 0;
        match place {
            Place::Prefix(p) => s.consider(p),
            Place::Children { parent, then } => {
                for child in s.child_dirs(parent) {
                    if s.spent() {
                        break;
                    }
                    match then {
                        Some(t) => s.consider(&child.join(t)),
                        None => s.consider(&child),
                    }
                }
            }
            Place::ChildrenAndGrandchildren(parent) => {
                for child in s.child_dirs(parent) {
                    s.consider(&child);
                    if s.spent() {
                        break;
                    }
                    for grandchild in s.child_dirs(&child) {
                        if s.spent() {
                            break;
                        }
                        s.consider(&grandchild);
                    }
                }
            }
        }
    }
    s.found
}

/// The prefix a `product.db` path belongs to, judged by its shape alone:
/// `<prefix>/drive_c/ProgramData/Battle.net/Agent/product.db`, names without regard to
/// ASCII case.
pub fn prefix_of_product_db(db: &Path) -> Option<PathBuf> {
    let mut p = db;
    for name in PRODUCT_DB_NAMES
        .iter()
        .rev()
        .chain(std::iter::once(&DRIVE_C))
    {
        let last = p.file_name()?.to_str()?;
        if !last.eq_ignore_ascii_case(name) {
            return None;
        }
        p = p.parent()?;
    }
    (!p.as_os_str().is_empty()).then(|| p.to_path_buf())
}

/// Battle.net's list in `prefix`, with each name as it is on disk where it is there (and
/// unambiguous), in the usual spelling from the first one that is not.
/// Names are only joined, never followed, so the result keeps the shape
/// [`prefix_of_product_db`] knows.
pub fn product_db_path(platform: &Platform, prefix: &Path) -> PathBuf {
    let d = Disk::new(platform);
    let mut path = prefix.join(DRIVE_C);
    let mut names = PRODUCT_DB_NAMES.iter();
    for name in names.by_ref() {
        let listed = d.list(&path);
        let alike: Vec<_> = listed
            .iter()
            .filter(|e| {
                e.name
                    .to_str()
                    .is_some_and(|n| n.eq_ignore_ascii_case(name))
            })
            .collect();
        match alike.as_slice() {
            [e] => path.push(&e.name),
            _ => {
                path.push(name);
                break;
            }
        }
    }
    path.extend(names);
    path
}

/// A Windows path as Battle.net writes it: drive letter (lower case) and names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowsPath {
    pub drive: char,
    pub names: Vec<String>,
}

/// `C:\Program Files (x86)\World of Warcraft`, `C:/...` or `\\?\C:\...`. `None` for
/// anything else, and for a path with `..` in it.
pub fn parse_windows_path(text: &str) -> Option<WindowsPath> {
    let text = text.trim();
    let text = text
        .strip_prefix(r"\\?\")
        .or_else(|| text.strip_prefix("//?/"))
        .unwrap_or(text);
    let mut chars = text.chars();
    let drive = chars.next().filter(char::is_ascii_alphabetic)?;
    if chars.next() != Some(':') {
        return None;
    }
    let rest = chars.as_str();
    if !(rest.is_empty() || rest.starts_with(['\\', '/'])) {
        return None;
    }
    let mut names = Vec::new();
    for n in rest.split(['\\', '/']) {
        match n {
            "" | "." => {}
            ".." => return None,
            n => names.push(n.to_string()),
        }
    }
    Some(WindowsPath {
        drive: drive.to_ascii_lowercase(),
        names,
    })
}

/// Why a listed path could not be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unusable {
    /// Not a Windows path, no such drive, or a name that is not there.
    Missing,
    /// A name matches two entries that differ only in case.
    Ambiguous,
}

/// The one folder of the real folder `dir` named `name` without regard to ASCII case (the
/// exact spelling is one of those), as a real path: a link is followed to the folder it
/// leads to. None: [`Unusable::Missing`]; two or more: [`Unusable::Ambiguous`].
fn step(platform: &Platform, dir: &Path, name: &str) -> Result<PathBuf, Unusable> {
    let d = Disk::new(platform);
    let entries = d.list(dir);
    let alike: Vec<_> = entries
        .iter()
        .filter(|e| {
            e.name
                .to_str()
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })
        .collect();
    let e = match alike.as_slice() {
        [] => return Err(Unusable::Missing),
        [e] => *e,
        _ => return Err(Unusable::Ambiguous),
    };
    match e.kind {
        Kind::Dir => Ok(e.path.clone()),
        Kind::Link => {
            let real = platform
                .identity
                .final_path(&e.path)
                .map_err(|_| Unusable::Missing)?;
            match d.kind(&real) {
                Some(Kind::Dir) => Ok(real),
                _ => Err(Unusable::Missing),
            }
        }
        _ => Err(Unusable::Missing),
    }
}

/// [`step`] through each folder name of `names` from the real folder `start`. Links on
/// the way are followed where met, so the result is a real path with no link in it.
pub fn walk_names<S: AsRef<str>>(
    platform: &Platform,
    start: &Path,
    names: &[S],
) -> Result<PathBuf, Unusable> {
    let mut cur = start.to_path_buf();
    for name in names {
        cur = step(platform, &cur, name.as_ref())?;
    }
    Ok(cur)
}

/// The real folder a drive letter of `prefix` leads to: `dosdevices/<letter>:`, followed.
/// `C:` falls back to `drive_c` when `dosdevices` has no entry for it.
pub fn drive_folder(platform: &Platform, prefix: &Path, drive: char) -> Option<PathBuf> {
    let d = Disk::new(platform);
    let letter = drive.to_ascii_lowercase();
    let link = prefix.join("dosdevices").join(format!("{letter}:"));
    let at = match d.kind(&link) {
        Some(Kind::Link | Kind::Dir) => link,
        _ if letter == 'c' => prefix.join(DRIVE_C),
        _ => return None,
    };
    let real = platform.identity.final_path(&at).ok()?;
    (d.kind(&real) == Some(Kind::Dir)).then_some(real)
}

/// A Windows path from `prefix`'s `product.db` as a real path (see the module notes).
pub fn translate(platform: &Platform, prefix: &Path, text: &str) -> Result<PathBuf, Unusable> {
    let w = parse_windows_path(text).ok_or(Unusable::Missing)?;
    let start = drive_folder(platform, prefix, w.drive).ok_or(Unusable::Missing)?;
    walk_names(platform, &start, &w.names)
}

/// The usual install folders of `prefix` that are there
/// (`drive_c/Program Files (x86)/World of Warcraft` and `drive_c/Program Files/...`,
/// names without regard to ASCII case), as real paths.
pub fn default_roots(platform: &Platform, prefix: &Path) -> Vec<PathBuf> {
    let Some(drive_c) = drive_folder(platform, prefix, 'c') else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for names in DEFAULT_ROOTS {
        if let Ok(p) = walk_names(platform, &drive_c, &names)
            && !out.contains(&p)
        {
            out.push(p);
        }
    }
    out
}

/// "Find it myself" on Linux: folders to try as a root below a picked folder that is a
/// prefix, its `drive_c`, or a `Program Files` folder. Bounded: only the known names.
pub fn roots_below_picked(platform: &Platform, picked: &Path) -> Vec<PathBuf> {
    let d = Disk::new(platform);
    if matches!(d.kind(&picked.join(DRIVE_C)), Some(Kind::Dir | Kind::Link)) {
        return default_roots(platform, picked);
    }
    let name = picked.file_name().and_then(OsStr::to_str).unwrap_or("");
    let Ok(real) = platform.identity.final_path(picked) else {
        return Vec::new();
    };
    if name.eq_ignore_ascii_case(DRIVE_C) {
        let mut out = Vec::new();
        for names in DEFAULT_ROOTS {
            if let Ok(p) = walk_names(platform, &real, &names)
                && !out.contains(&p)
            {
                out.push(p);
            }
        }
        return out;
    }
    if DEFAULT_ROOTS
        .iter()
        .any(|n| name.eq_ignore_ascii_case(n[0]))
    {
        return walk_names(platform, &real, &[DEFAULT_ROOTS[0][1]])
            .into_iter()
            .collect();
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_paths() {
        let w = parse_windows_path(r"C:\Program Files (x86)\World of Warcraft").unwrap();
        assert_eq!(w.drive, 'c');
        assert_eq!(w.names, ["Program Files (x86)", "World of Warcraft"]);
        assert_eq!(
            parse_windows_path("C:/Program Files (x86)/World of Warcraft/"),
            Some(w.clone())
        );
        assert_eq!(
            parse_windows_path(r"\\?\C:\Program Files (x86)\World of Warcraft"),
            Some(w)
        );
        assert_eq!(
            parse_windows_path("d:").unwrap().names,
            Vec::<String>::new()
        );
        assert_eq!(parse_windows_path(r"D:\.\Games").unwrap().names, ["Games"]);
        for bad in [
            "",
            "/home/me/Games",
            "Games",
            "1:/x",
            "CD:/x",
            r"C:..\x",
            r"C:\x\..\y",
            r"\\server\share",
        ] {
            assert_eq!(parse_windows_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn product_db_shape() {
        assert_eq!(
            prefix_of_product_db(Path::new(
                "/home/me/.wine/drive_c/ProgramData/Battle.net/Agent/product.db"
            )),
            Some(PathBuf::from("/home/me/.wine"))
        );
        assert_eq!(
            prefix_of_product_db(Path::new(
                "/p/DRIVE_C/programdata/battle.net/agent/Product.db"
            )),
            Some(PathBuf::from("/p"))
        );
        assert_eq!(
            prefix_of_product_db(Path::new("/x/ProgramData/Battle.net/Agent/product.db")),
            None
        );
        assert_eq!(
            prefix_of_product_db(Path::new("drive_c/ProgramData/Battle.net/Agent/product.db")),
            None
        );
    }

    #[test]
    fn places_are_a_pure_function_of_home_and_wineprefix() {
        // Absolute on the OS running the test.
        let base = if cfg!(windows) { r"C:\" } else { "/" };
        let home = PathBuf::from(base).join("home").join("me");
        let home = home.as_path();
        let wp = PathBuf::from(base).join("srv").join("wow prefix");
        let places = candidate_places(Some(home), Some(wp.as_os_str()));
        assert_eq!(places[0], Place::Prefix(wp.clone()));
        assert_eq!(places[1], Place::Prefix(home.join(".wine")));
        assert!(places.contains(&Place::ChildrenAndGrandchildren(home.join("Games"))));
        assert!(places.contains(&Place::Children {
            parent: home.join(".local/share/Steam/steamapps/compatdata"),
            then: Some("pfx"),
        }));
        assert!(places.contains(&Place::Children {
            parent: home.join(".var/app/com.usebottles.bottles/data/bottles/bottles"),
            then: None,
        }));
        assert_eq!(places, candidate_places(Some(home), Some(wp.as_os_str())));
        // A relative or empty WINEPREFIX, and no home.
        assert_eq!(
            candidate_places(Some(home), Some(OsStr::new("rel"))),
            candidate_places(Some(home), None)
        );
        assert_eq!(
            candidate_places(Some(home), Some(OsStr::new(""))).len(),
            places.len() - 1
        );
        assert!(candidate_places(None, None).is_empty());
        assert!(candidate_places(Some(Path::new("relative")), None).is_empty());
    }
}
