//! Battle.net's `product.db`: a protobuf with no published schema. Only the fields
//! RESEARCH "Finding installs" lists are declared; prost skips every other field.
//!
//! Field map: 1 repeated product; per product 2 = product code, 3.1 = install root,
//! 3.13 = version subfolder, 4.1.7 = full version, 6 = family (`wow`).

use std::path::{Path, PathBuf};

use linkstone_core::platform::Fs;

use prost::Message;

/// Larger than any real `product.db` (a few KB); a bigger file is treated as damaged.
const MAX_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, PartialEq, Message)]
pub struct ProductDb {
    #[prost(message, repeated, tag = "1")]
    pub products: Vec<ProductInstall>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ProductInstall {
    #[prost(string, tag = "2")]
    pub product_code: String,
    #[prost(message, optional, tag = "3")]
    pub settings: Option<UserSettings>,
    #[prost(message, optional, tag = "4")]
    pub cached_state: Option<CachedProductState>,
    #[prost(string, tag = "6")]
    pub family: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct UserSettings {
    #[prost(string, tag = "1")]
    pub install_path: String,
    #[prost(string, tag = "13")]
    pub version_folder: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct CachedProductState {
    #[prost(message, optional, tag = "1")]
    pub base: Option<BaseProductState>,
}

#[derive(Clone, PartialEq, Message)]
pub struct BaseProductState {
    #[prost(string, tag = "7")]
    pub version: String,
}

/// One WoW product as listed by Battle.net.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProductEntry {
    pub product_code: String,
    pub install_root: PathBuf,
    /// The version subfolder, e.g. `_retail_`; empty when Battle.net did not record it.
    pub version_folder: String,
    /// The full build version, e.g. `12.1.7.71319`; empty when not recorded.
    pub version: String,
    pub family: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ProductDbError {
    #[error("could not read product.db: {0}")]
    Read(String),
    #[error("product.db is larger than expected")]
    TooLarge,
    #[error("product.db could not be decoded: {0}")]
    Decode(#[from] prost::DecodeError),
}

/// Decodes `product.db` bytes and returns every World of Warcraft entry with an install
/// root (family `wow`, or a product code starting with `wow`).
pub fn parse(bytes: &[u8]) -> Result<Vec<ProductEntry>, ProductDbError> {
    let db = ProductDb::decode(bytes)?;
    let mut out = Vec::new();
    for product in db.products {
        let is_wow = product.family.eq_ignore_ascii_case("wow")
            || product.product_code.to_ascii_lowercase().starts_with("wow");
        if !is_wow {
            continue;
        }
        let Some(settings) = product.settings else {
            continue;
        };
        if settings.install_path.trim().is_empty() {
            continue;
        }
        let version = product
            .cached_state
            .and_then(|c| c.base)
            .map(|b| b.version)
            .unwrap_or_default();
        out.push(ProductEntry {
            product_code: product.product_code,
            install_root: PathBuf::from(settings.install_path),
            version_folder: settings.version_folder,
            version,
            family: product.family,
        });
    }
    Ok(out)
}

/// Reads and decodes the file at `path` through the platform layer, with a size cap.
pub fn read(fs: &dyn Fs, path: &Path) -> Result<Vec<ProductEntry>, ProductDbError> {
    let info = fs
        .file_info(path)
        .map_err(|e| ProductDbError::Read(e.to_string()))?;
    if info.is_dir || info.is_link {
        return Err(ProductDbError::Read("not a plain file".into()));
    }
    if info.len > MAX_BYTES {
        return Err(ProductDbError::TooLarge);
    }
    let bytes = fs
        .read_file(path)
        .map_err(|e| ProductDbError::Read(e.to_string()))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(ProductDbError::TooLarge);
    }
    parse(&bytes)
}

/// Encodes entries in the same layout. Used by tests and fake install trees only.
pub fn write(entries: &[ProductEntry]) -> Vec<u8> {
    let db = ProductDb {
        products: entries
            .iter()
            .map(|e| ProductInstall {
                product_code: e.product_code.clone(),
                settings: Some(UserSettings {
                    install_path: e.install_root.to_string_lossy().into_owned(),
                    version_folder: e.version_folder.clone(),
                }),
                cached_state: Some(CachedProductState {
                    base: Some(BaseProductState {
                        version: e.version.clone(),
                    }),
                }),
                family: e.family.clone(),
            })
            .collect(),
    };
    db.encode_to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(code: &str, root: &str, folder: &str) -> ProductEntry {
        ProductEntry {
            product_code: code.into(),
            install_root: PathBuf::from(root),
            version_folder: folder.into(),
            version: "12.1.7.71319".into(),
            family: "wow".into(),
        }
    }

    #[test]
    fn round_trip() {
        let entries = vec![
            entry("wow", "C:/Games/World of Warcraft", "_retail_"),
            entry("wowf", "D:/WoW #2/World of Warcraft", "_forever_"),
        ];
        assert_eq!(parse(&write(&entries)).unwrap(), entries);
    }

    #[test]
    fn skips_other_games_and_unknown_fields() {
        // Another game's product, plus an unknown field 5 (product operations) on WoW.
        let mut db = ProductDb::decode(&*write(&[entry("wow", "C:/WoW", "_retail_")])).unwrap();
        db.products.push(ProductInstall {
            product_code: "pro".into(),
            settings: Some(UserSettings {
                install_path: "C:/Overwatch".into(),
                version_folder: String::new(),
            }),
            cached_state: None,
            family: "prometheus".into(),
        });
        let mut bytes = db.encode_to_vec();
        // Append an unknown top-level field 9 (varint 7).
        bytes.extend_from_slice(&[0x48, 0x07]);
        let parsed = parse(&bytes).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].product_code, "wow");
    }

    #[test]
    fn damaged_bytes_are_an_error_not_a_panic() {
        assert!(parse(&[0x0a, 0xff, 0xff, 0xff, 0xff, 0x0f, 0x01]).is_err());
        assert!(parse(&[0xff; 64]).is_err());
    }

    proptest::proptest! {
        #[test]
        fn never_panics_on_random_bytes(bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..512)) {
            let _ = parse(&bytes);
        }
    }
}
