//! Install roots and version folders.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use linkstone_core::model::VersionId;
use linkstone_core::platform::{FileIdentity, Platform};
use linkstone_engine::case_names::{self, CASE_BLIND_GAME};

use super::{InstallRoot, LinkedPart, Locations, Scan, ScanProblem, SettingsTree, Version, wine};
use crate::codes::{Expansion, VersionCode};
use crate::disk::{self, Disk, Kind};
use crate::product_db::{self, ProductDbError, ProductEntry};

const SMALL_FILE: u64 = 1024 * 1024;

/// One row of `.build.info`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BuildInfoRow {
    pub product: String,
    pub active: bool,
    pub version: String,
}

/// Parses `.build.info`: a pipe-separated table whose header names columns as
/// `Name!TYPE:size`. `None` unless it has a `Product` column (RESEARCH "Finding installs").
pub(crate) fn parse_build_info(text: &str) -> Option<Vec<BuildInfoRow>> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header: Vec<String> = lines
        .next()?
        .split('|')
        .map(|h| {
            h.split('!')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase()
        })
        .collect();
    let col = |name: &str| header.iter().position(|h| h == name);
    let product = col("product")?;
    let active = col("active");
    let version = col("version");
    let mut rows = Vec::new();
    for line in lines {
        let cells: Vec<&str> = line.split('|').collect();
        let Some(p) = cells.get(product) else {
            continue;
        };
        rows.push(BuildInfoRow {
            product: p.trim().to_string(),
            active: active
                .and_then(|i| cells.get(i))
                .is_some_and(|v| v.trim() == "1"),
            version: version
                .and_then(|i| cells.get(i))
                .map(|v| v.trim().to_string())
                .unwrap_or_default(),
        });
    }
    Some(rows)
}

fn read_build_info(d: Disk<'_>, root: &Path) -> Option<Vec<BuildInfoRow>> {
    let text = d.read_text(&root.join(".build.info"), SMALL_FILE)?;
    parse_build_info(&text)
}

/// The product code on the second line of `<version>/.flavor.info`.
fn read_flavor(d: Disk<'_>, version: &Path) -> Option<String> {
    let text = d.read_text(&version.join(".flavor.info"), 64 * 1024)?;
    let code = text.lines().nth(1)?.trim();
    (!code.is_empty()).then(|| code.to_string())
}

fn is_version_folder_name(name: &OsStr) -> bool {
    name.to_str()
        .is_some_and(|n| n.len() > 2 && n.starts_with('_') && n.ends_with('_'))
}

/// A real root: `.build.info` with a `Product` column, plus `Data` or a `_*_` folder.
fn is_root(d: Disk<'_>, dir: &Path) -> bool {
    if read_build_info(d, dir).is_none() {
        return false;
    }
    d.list(dir).iter().any(|e| {
        matches!(e.kind, Kind::Dir | Kind::Link)
            && (e.name.eq_ignore_ascii_case("Data") || is_version_folder_name(&e.name))
    })
}

/// A folder holding a known version folder that has a `WTF` folder. On macOS `.build.info`
/// may be absent (MAC section 1), so a picked folder is accepted on this alone.
fn has_version_with_wtf(d: Disk<'_>, dir: &Path) -> bool {
    d.list(dir).iter().any(|e| {
        e.kind == Kind::Dir
            && e.name.to_str().and_then(VersionCode::from_folder).is_some()
            && disk::find(&d.list(&e.path), "WTF").is_some_and(|w| w.kind == Kind::Dir)
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickedFolder {
    Root(PathBuf),
    NotWow,
}

/// A hand-picked folder may be the root, a version folder, `WTF` or below; walk up at most
/// four levels to the root (RESEARCH "Finding installs"). Without `.build.info`, a folder
/// holding a known version folder with `WTF` is accepted too (macOS). On Linux a Wine
/// prefix, its `drive_c` or a `Program Files` folder is accepted too: the root is looked
/// for below it through the usual names only ([`wine::roots_below_picked`]).
pub fn resolve_picked_folder(platform: &Platform, path: &Path) -> PickedFolder {
    if !path.is_absolute() {
        return PickedFolder::NotWow;
    }
    let d = Disk::new(platform);
    let mut current = Some(path);
    for _ in 0..4 {
        let Some(dir) = current else { break };
        if is_root(d, dir) || has_version_with_wtf(d, dir) {
            return PickedFolder::Root(dir.to_path_buf());
        }
        current = dir.parent();
    }
    if wine::WINE_PREFIXES
        && let Some(root) = wine::roots_below_picked(platform, path)
            .into_iter()
            .find(|r| is_root(d, r) || has_version_with_wtf(d, r))
    {
        return PickedFolder::Root(root);
    }
    PickedFolder::NotWow
}

/// A stable text key for a root path, for version IDs and sorting; never used to open
/// anything. Duplicates are merged by file identity (FAILURE-MODES I-1), not by this.
fn root_key(path: &Path) -> String {
    let s = path.to_string_lossy();
    if cfg!(windows) {
        s.replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    } else {
        s.trim_end_matches('/').to_string()
    }
}

fn version_id(root: &Path, folder: &OsStr) -> VersionId {
    let mut h = Sha256::new();
    h.update(root_key(root).as_bytes());
    h.update(b"\n");
    h.update(folder.to_string_lossy().to_ascii_lowercase().as_bytes());
    let digest = h.finalize();
    VersionId(digest[..8].iter().map(|b| format!("{b:02x}")).collect())
}

/// The version's game executables: Windows exe files (with or without `-arm64`) and the
/// files in each macOS bundle's `Contents/MacOS`. The bundle itself also counts as "found".
fn exes(d: Disk<'_>, entries: &[disk::Entry], code: VersionCode) -> (bool, Vec<PathBuf>) {
    let mut found = false;
    let mut paths = Vec::new();
    for e in entries {
        let Some(name) = e.name.to_str() else {
            continue;
        };
        match e.kind {
            Kind::File
                if code
                    .exe_names()
                    .iter()
                    .any(|exe| exe_name_matches(name, exe)) =>
            {
                found = true;
                paths.push(e.path.clone());
            }
            Kind::Dir
                if code
                    .mac_bundles()
                    .iter()
                    .any(|b| name.eq_ignore_ascii_case(b)) =>
            {
                found = true;
                let macos = e.path.join("Contents").join("MacOS");
                paths.extend(
                    d.list(&macos)
                        .into_iter()
                        .filter(|x| x.kind == Kind::File)
                        .map(|x| x.path),
                );
            }
            _ => {}
        }
    }
    (found, paths)
}

/// `Wow.exe` matches `wow.exe` and `Wow-arm64.exe` (RESEARCH "Finding installs").
pub(crate) fn exe_name_matches(name: &str, exe: &str) -> bool {
    let stem = &exe[..exe.len() - 4];
    name.eq_ignore_ascii_case(exe) || name.eq_ignore_ascii_case(&format!("{stem}-arm64.exe"))
}

struct Candidate {
    path: PathBuf,
    key: String,
    identity: Option<FileIdentity>,
    entries: Vec<ProductEntry>,
    picked: bool,
    wine_prefix: Option<PathBuf>,
}

impl Candidate {
    fn same_as(&self, key: &str, identity: Option<FileIdentity>) -> bool {
        match (self.identity, identity) {
            (Some(a), Some(b)) => a == b,
            _ => self.key == key,
        }
    }
}

pub(super) fn find_roots(platform: &Platform, locations: &Locations) -> Scan {
    let d = Disk::new(platform);
    // Same folder by handle (I-1): an 8.3 path, other case or a `subst` drive is one root.
    let identity = |p: &Path| platform.identity.identity(p).ok();
    let mut problems = Vec::new();
    let mut candidates: Vec<Candidate> = Vec::new();
    // Linux: a prefix's usual install folders, looked at after everything else.
    let mut wine_defaults: Vec<(PathBuf, PathBuf)> = Vec::new();

    for db in &locations.product_dbs {
        // Linux: a `product.db` inside a Wine prefix lists Windows paths (DECISIONS
        // 2026-12-10 night 6); the prefix is known by the path's shape.
        let prefix = if wine::WINE_PREFIXES {
            wine::prefix_of_product_db(db)
        } else {
            None
        };
        if let Some(prefix) = &prefix {
            for root in wine::default_roots(platform, prefix) {
                wine_defaults.push((root, prefix.clone()));
            }
        }
        if d.kind(db).is_none() {
            continue;
        }
        let entries = match product_db::read(platform.fs.as_ref(), db) {
            Ok(e) => e,
            Err(ProductDbError::Read(_)) => {
                problems.push(ScanProblem::ProductDbUnreadable { path: db.clone() });
                continue;
            }
            Err(err) => {
                log::warn!("product.db could not be used: {err}");
                problems.push(ScanProblem::ProductDbDamaged { path: db.clone() });
                continue;
            }
        };
        for mut entry in entries {
            if let Some(prefix) = &prefix {
                let listed = entry.install_root.clone();
                let problem = match wine::translate(platform, prefix, &listed.to_string_lossy()) {
                    Ok(real) => {
                        entry.install_root = real;
                        None
                    }
                    Err(wine::Unusable::Missing) => {
                        Some(ScanProblem::ListedRootMissing { root: listed })
                    }
                    Err(wine::Unusable::Ambiguous) => {
                        Some(ScanProblem::ListedRootAmbiguous { root: listed })
                    }
                };
                if let Some(p) = problem {
                    if !problems.contains(&p) {
                        problems.push(p);
                    }
                    continue;
                }
            }
            let key = root_key(&entry.install_root);
            let id = identity(&entry.install_root);
            match candidates.iter_mut().find(|c| c.same_as(&key, id)) {
                Some(c) => c.entries.push(entry),
                None => candidates.push(Candidate {
                    path: entry.install_root.clone(),
                    key,
                    identity: id,
                    entries: vec![entry],
                    picked: false,
                    wine_prefix: prefix.clone(),
                }),
            }
        }
    }

    for picked in &locations.extra_roots {
        match resolve_picked_folder(platform, picked) {
            PickedFolder::Root(root) => {
                let key = root_key(&root);
                let id = identity(&root);
                match candidates.iter_mut().find(|c| c.same_as(&key, id)) {
                    Some(c) => c.picked = true,
                    None => candidates.push(Candidate {
                        path: root,
                        key,
                        identity: id,
                        entries: Vec::new(),
                        picked: true,
                        wine_prefix: None,
                    }),
                }
            }
            PickedFolder::NotWow => problems.push(ScanProblem::NotWow {
                path: picked.clone(),
            }),
        }
    }

    // Linux: a prefix's usual install folders, so a game is found without a readable
    // `product.db` (as macOS looks in `/Applications`). Found, not picked: a folder there
    // that is not a WoW install is passed over quietly.
    for (root, prefix) in wine_defaults {
        if !(is_root(d, &root) || has_version_with_wtf(d, &root)) {
            continue;
        }
        let key = root_key(&root);
        let id = identity(&root);
        match candidates.iter_mut().find(|c| c.same_as(&key, id)) {
            Some(c) => {
                c.wine_prefix.get_or_insert(prefix);
            }
            None => candidates.push(Candidate {
                path: root,
                key,
                identity: id,
                entries: Vec::new(),
                picked: false,
                wine_prefix: Some(prefix),
            }),
        }
    }

    let mut roots = Vec::new();
    for c in candidates {
        if !matches!(d.kind(&c.path), Some(Kind::Dir | Kind::Link)) {
            problems.push(ScanProblem::ListedRootMissing { root: c.path });
            continue;
        }
        let build_info = read_build_info(d, &c.path);
        let folder_only = c.picked && c.entries.is_empty() && build_info.is_none();
        let versions = read_versions(d, &c.path, &c.entries, build_info.as_deref(), folder_only);
        roots.push(InstallRoot {
            in_product_db: !c.entries.is_empty(),
            picked: c.picked,
            has_build_info: build_info.is_some(),
            wine_prefix: c.wine_prefix,
            path: c.path,
            versions,
        });
    }
    roots.sort_by_key(|r| root_key(&r.path));
    Scan {
        roots,
        problems,
        forever_servers: Default::default(),
    }
}

fn read_versions(
    d: Disk<'_>,
    root: &Path,
    db: &[ProductEntry],
    build_info: Option<&[BuildInfoRow]>,
    allow_folder_only: bool,
) -> Vec<Version> {
    let mut out: Vec<Version> = Vec::new();
    for entry in d.list(root) {
        if !is_version_folder_name(&entry.name) || !matches!(entry.kind, Kind::Dir | Kind::Link) {
            continue;
        }
        let folder_str = entry.name.to_str().unwrap_or_default();
        let is_link = entry.kind == Kind::Link;
        let inner = if is_link {
            Vec::new()
        } else {
            d.list(&entry.path)
        };
        let flavor = if is_link {
            None
        } else {
            read_flavor(d, &entry.path)
        };
        let flavor_code = flavor.as_deref().and_then(VersionCode::from_code);
        let db_for_folder = db
            .iter()
            .find(|e| e.version_folder.eq_ignore_ascii_case(folder_str));
        let code = flavor_code
            .or_else(|| db_for_folder.and_then(|e| VersionCode::from_code(&e.product_code)))
            .or_else(|| VersionCode::from_folder(folder_str));
        let Some(code) = code else {
            log::debug!("skipping unknown version folder");
            continue;
        };
        if out.iter().any(|v| v.code == code) {
            continue;
        }

        let db_entry = db.iter().find(|e| {
            VersionCode::from_code(&e.product_code) == Some(code)
                && (e.version_folder.is_empty()
                    || e.version_folder.eq_ignore_ascii_case(folder_str))
        });
        let in_product_db = db_entry.is_some();
        let bi_row = build_info.and_then(|rows| {
            rows.iter()
                .filter(|r| r.product.eq_ignore_ascii_case(code.code()))
                .max_by_key(|r| r.active)
        });
        let build_info_active = bi_row.is_some_and(|r| r.active);
        let flavor_matches = flavor_code == Some(code);
        let (exe, exe_paths) = exes(d, &inner, code);
        let installed = flavor_matches && exe;
        let found_by_folder_only = allow_folder_only
            && !(installed || in_product_db || build_info_active)
            && disk::find(&inner, "WTF").is_some_and(|w| w.kind == Kind::Dir);
        if !(installed || in_product_db || build_info_active || found_by_folder_only) {
            continue;
        }
        let live = in_product_db || build_info_active;

        let build_version = db_entry
            .map(|e| e.version.clone())
            .filter(|v| !v.is_empty())
            .or_else(|| bi_row.map(|r| r.version.clone()).filter(|v| !v.is_empty()));
        let expansion = if code.named_by_expansion() {
            build_version.as_deref().and_then(Expansion::from_build)
        } else {
            None
        };

        // L5-4, Linux: the version folder, the install folder or a folder between it and the
        // prefix's `drive_c` has a twin that differs only in case (`_retail_` and
        // `_Retail_`): Wine could use either, so neither is worked on. Checked before
        // anything else, as one of the pair may hold no settings at all.
        let (settings, licence_lists) =
            if CASE_BLIND_GAME && case_names::twin_on_path(d.fs, &entry.path) {
                (SettingsTree::NamesDifferOnlyInCase, Vec::new())
            } else if is_link {
                (SettingsTree::Linked(LinkedPart::VersionFolder), Vec::new())
            } else {
                settings_tree(d, &entry.path, &inner)
            };

        out.push(Version {
            id: version_id(root, &entry.name),
            code,
            folder_name: entry.name.clone(),
            path: entry.path.clone(),
            build_version,
            expansion,
            in_product_db,
            build_info_active,
            flavor_matches,
            exe_found: exe,
            exe_paths,
            live,
            // The user picked it; whether Battle.net manages it is not known.
            old_install: !live && !found_by_folder_only,
            settings,
            licence_list: super::accounts::union(&licence_lists),
            licence_lists,
            found_by_folder_only,
            accounts: Vec::new(),
            ignored_folders: Vec::new(),
        });
    }
    out.sort_by_key(|v| v.code.rail_order());
    out
}

fn settings_tree(
    d: Disk<'_>,
    version: &Path,
    entries: &[disk::Entry],
) -> (SettingsTree, Vec<Vec<String>>) {
    let Some(wtf) = disk::find(entries, "WTF") else {
        return (SettingsTree::NeverLaunched, Vec::new());
    };
    // Linux: only the usual spellings, with no twin (the engine's `case_names`). The joins
    // elsewhere (`Version::accounts_dir`, the engine's paths) use them exactly.
    if CASE_BLIND_GAME && case_names::settings_tree_clash(d.fs, version) {
        return (SettingsTree::NamesDifferOnlyInCase, Vec::new());
    }
    match wtf.kind {
        Kind::Link => return (SettingsTree::Linked(LinkedPart::Wtf), Vec::new()),
        Kind::Dir => {}
        _ => return (SettingsTree::NeverLaunched, Vec::new()),
    }
    let wtf_entries = d.list(&version.join(&wtf.name));
    let licences = super::accounts::licence_lists(d, &wtf_entries);
    let tree = match disk::find(&wtf_entries, "Account").map(|a| a.kind) {
        Some(Kind::Dir) => SettingsTree::Present,
        Some(Kind::Link) => SettingsTree::Linked(LinkedPart::Account),
        _ => SettingsTree::NoAccounts,
    };
    (tree, licences)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_info_columns_by_name() {
        let text = "Branch!STRING:0|Active!DEC:1|Build Key!HEX:16|Version!STRING:0|Product!STRING:0\n\
                    eu|1|abc|12.1.7.71319|wow\n\
                    eu|0|def|5.5.2.61234|wow_classic\n";
        let rows = parse_build_info(text).unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].active);
        assert_eq!(rows[1].version, "5.5.2.61234");
        assert!(parse_build_info("not a table").is_none());
        assert!(parse_build_info("").is_none());
    }
}
