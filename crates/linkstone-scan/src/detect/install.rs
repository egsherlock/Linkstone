//! Install roots and version folders.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::{InstallRoot, LinkedPart, Locations, Scan, ScanProblem, SettingsTree, Version};
use crate::codes::{Expansion, VersionCode};
use crate::fsread::{self, Kind};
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

fn read_build_info(root: &Path) -> Option<Vec<BuildInfoRow>> {
    let text = fsread::read_text(&root.join(".build.info"), SMALL_FILE)?;
    parse_build_info(&text)
}

/// The product code on the second line of `<version>/.flavor.info`.
fn read_flavor(version: &Path) -> Option<String> {
    let text = fsread::read_text(&version.join(".flavor.info"), 64 * 1024)?;
    let code = text.lines().nth(1)?.trim();
    (!code.is_empty()).then(|| code.to_string())
}

fn is_version_folder_name(name: &OsStr) -> bool {
    name.to_str()
        .is_some_and(|n| n.len() > 2 && n.starts_with('_') && n.ends_with('_'))
}

/// A real root: `.build.info` with a `Product` column, plus `Data` or a `_*_` folder.
fn is_root(dir: &Path) -> bool {
    if read_build_info(dir).is_none() {
        return false;
    }
    fsread::list(dir).iter().any(|e| {
        matches!(e.kind, Kind::Dir | Kind::Link)
            && (e.name.eq_ignore_ascii_case("Data") || is_version_folder_name(&e.name))
    })
}

/// A folder holding a known version folder that has a `WTF` folder. On macOS `.build.info`
/// may be absent (MAC section 1), so a picked folder is accepted on this alone.
fn has_version_with_wtf(dir: &Path) -> bool {
    fsread::list(dir).iter().any(|e| {
        e.kind == Kind::Dir
            && e.name.to_str().and_then(VersionCode::from_folder).is_some()
            && fsread::find(&fsread::list(&e.path), "WTF").is_some_and(|w| w.kind == Kind::Dir)
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickedFolder {
    Root(PathBuf),
    NotWow,
}

/// A hand-picked folder may be the root, a version folder, `WTF` or below; walk up at most
/// four levels to the root (RESEARCH "Finding installs"). Without `.build.info`, a folder
/// holding a known version folder with `WTF` is accepted too (macOS).
pub fn resolve_picked_folder(path: &Path) -> PickedFolder {
    let mut current = Some(path);
    for _ in 0..4 {
        let Some(dir) = current else { break };
        if is_root(dir) || has_version_with_wtf(dir) {
            return PickedFolder::Root(dir.to_path_buf());
        }
        current = dir.parent();
    }
    PickedFolder::NotWow
}

/// A comparison key for root paths, used only to merge duplicates within one scan; never
/// used to open anything. Identity by handle comes with the core (FAILURE-MODES I-1).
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

fn version_id(root: &Path, folder: &OsStr) -> String {
    let mut h = Sha256::new();
    h.update(root_key(root).as_bytes());
    h.update(b"\n");
    h.update(folder.to_string_lossy().to_ascii_lowercase().as_bytes());
    let digest = h.finalize();
    digest[..8].iter().map(|b| format!("{b:02x}")).collect()
}

fn exe_found(entries: &[fsread::Entry], code: VersionCode) -> bool {
    entries.iter().any(|e| {
        let Some(name) = e.name.to_str() else {
            return false;
        };
        match e.kind {
            Kind::File => code.exe_names().iter().any(|exe| {
                let stem = &exe[..exe.len() - 4];
                name.eq_ignore_ascii_case(exe)
                    || name.eq_ignore_ascii_case(&format!("{stem}-arm64.exe"))
            }),
            Kind::Dir => code
                .mac_bundles()
                .iter()
                .any(|b| name.eq_ignore_ascii_case(b)),
            _ => false,
        }
    })
}

struct Candidate {
    path: PathBuf,
    key: String,
    entries: Vec<ProductEntry>,
    picked: bool,
}

pub(super) fn find_roots(locations: &Locations) -> Scan {
    let mut problems = Vec::new();
    let mut candidates: Vec<Candidate> = Vec::new();

    for db in &locations.product_dbs {
        if fsread::kind(db).is_none() {
            continue;
        }
        let entries = match product_db::read(db) {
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
        for entry in entries {
            let key = root_key(&entry.install_root);
            match candidates.iter_mut().find(|c| c.key == key) {
                Some(c) => c.entries.push(entry),
                None => candidates.push(Candidate {
                    path: entry.install_root.clone(),
                    key,
                    entries: vec![entry],
                    picked: false,
                }),
            }
        }
    }

    for picked in &locations.extra_roots {
        match resolve_picked_folder(picked) {
            PickedFolder::Root(root) => {
                let key = root_key(&root);
                match candidates.iter_mut().find(|c| c.key == key) {
                    Some(c) => c.picked = true,
                    None => candidates.push(Candidate {
                        path: root,
                        key,
                        entries: Vec::new(),
                        picked: true,
                    }),
                }
            }
            PickedFolder::NotWow => problems.push(ScanProblem::NotWow {
                path: picked.clone(),
            }),
        }
    }

    let mut roots = Vec::new();
    for c in candidates {
        if !matches!(fsread::kind(&c.path), Some(Kind::Dir | Kind::Link)) {
            problems.push(ScanProblem::ListedRootMissing { root: c.path });
            continue;
        }
        let build_info = read_build_info(&c.path);
        let folder_only = c.picked && c.entries.is_empty() && build_info.is_none();
        let versions = read_versions(&c.path, &c.entries, build_info.as_deref(), folder_only);
        roots.push(InstallRoot {
            in_product_db: !c.entries.is_empty(),
            picked: c.picked,
            has_build_info: build_info.is_some(),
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
    root: &Path,
    db: &[ProductEntry],
    build_info: Option<&[BuildInfoRow]>,
    allow_folder_only: bool,
) -> Vec<Version> {
    let mut out: Vec<Version> = Vec::new();
    for entry in fsread::list(root) {
        if !is_version_folder_name(&entry.name) || !matches!(entry.kind, Kind::Dir | Kind::Link) {
            continue;
        }
        let folder_str = entry.name.to_str().unwrap_or_default();
        let is_link = entry.kind == Kind::Link;
        let inner = if is_link {
            Vec::new()
        } else {
            fsread::list(&entry.path)
        };
        let flavor = if is_link {
            None
        } else {
            read_flavor(&entry.path)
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
        let exe = exe_found(&inner, code);
        let installed = flavor_matches && exe;
        let found_by_folder_only = allow_folder_only
            && !(installed || in_product_db || build_info_active)
            && fsread::find(&inner, "WTF").is_some_and(|w| w.kind == Kind::Dir);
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

        let (settings, licence_lists) = if is_link {
            (SettingsTree::Linked(LinkedPart::VersionFolder), Vec::new())
        } else {
            settings_tree(&entry.path, &inner)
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

fn settings_tree(version: &Path, entries: &[fsread::Entry]) -> (SettingsTree, Vec<Vec<String>>) {
    let Some(wtf) = fsread::find(entries, "WTF") else {
        return (SettingsTree::NeverLaunched, Vec::new());
    };
    match wtf.kind {
        Kind::Link => return (SettingsTree::Linked(LinkedPart::Wtf), Vec::new()),
        Kind::Dir => {}
        _ => return (SettingsTree::NeverLaunched, Vec::new()),
    }
    let wtf_entries = fsread::list(&version.join(&wtf.name));
    let licences = super::accounts::licence_lists(&wtf_entries);
    let tree = match fsread::find(&wtf_entries, "Account").map(|a| a.kind) {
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
