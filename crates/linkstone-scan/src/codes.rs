//! Fixed tables: product codes, version folders and executables (RESEARCH "Finding
//! installs"), the left-rail order (FLOW 3.2), Classic's expansion by major version
//! (DIRECTION ruling 12), and Forever's ruleset IDs (CHARACTERS 3.3).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A World of Warcraft product code. Serialised as the code itself (`"wow"`, `"wowf"`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub enum VersionCode {
    #[serde(rename = "wow")]
    Wow,
    #[serde(rename = "wowt")]
    Wowt,
    #[serde(rename = "wowxptr")]
    Wowxptr,
    #[serde(rename = "wow_beta")]
    WowBeta,
    #[serde(rename = "wowdev")]
    Wowdev,
    #[serde(rename = "wow_classic")]
    WowClassic,
    #[serde(rename = "wow_classic_ptr")]
    WowClassicPtr,
    #[serde(rename = "wow_classic_era")]
    WowClassicEra,
    #[serde(rename = "wow_classic_era_ptr")]
    WowClassicEraPtr,
    #[serde(rename = "wow_anniversary")]
    WowAnniversary,
    #[serde(rename = "wowf")]
    Wowf,
    #[serde(rename = "wow_classic_beta")]
    WowClassicBeta,
    #[serde(rename = "wow_classic_titan")]
    WowClassicTitan,
}

impl VersionCode {
    /// Every code, in the left rail's order (FLOW 3.2).
    pub const ALL: [VersionCode; 13] = [
        VersionCode::Wow,
        VersionCode::Wowt,
        VersionCode::Wowxptr,
        VersionCode::WowBeta,
        VersionCode::Wowdev,
        VersionCode::WowClassic,
        VersionCode::WowClassicPtr,
        VersionCode::WowClassicEra,
        VersionCode::WowClassicEraPtr,
        VersionCode::WowAnniversary,
        VersionCode::Wowf,
        VersionCode::WowClassicBeta,
        VersionCode::WowClassicTitan,
    ];

    pub fn code(self) -> &'static str {
        match self {
            VersionCode::Wow => "wow",
            VersionCode::Wowt => "wowt",
            VersionCode::Wowxptr => "wowxptr",
            VersionCode::WowBeta => "wow_beta",
            VersionCode::Wowdev => "wowdev",
            VersionCode::WowClassic => "wow_classic",
            VersionCode::WowClassicPtr => "wow_classic_ptr",
            VersionCode::WowClassicEra => "wow_classic_era",
            VersionCode::WowClassicEraPtr => "wow_classic_era_ptr",
            VersionCode::WowAnniversary => "wow_anniversary",
            VersionCode::Wowf => "wowf",
            VersionCode::WowClassicBeta => "wow_classic_beta",
            VersionCode::WowClassicTitan => "wow_classic_titan",
        }
    }

    pub fn folder(self) -> &'static str {
        match self {
            VersionCode::Wow => "_retail_",
            VersionCode::Wowt => "_ptr_",
            VersionCode::Wowxptr => "_xptr_",
            VersionCode::WowBeta => "_beta_",
            VersionCode::Wowdev => "_alpha_",
            VersionCode::WowClassic => "_classic_",
            VersionCode::WowClassicPtr => "_classic_ptr_",
            VersionCode::WowClassicEra => "_classic_era_",
            VersionCode::WowClassicEraPtr => "_classic_era_ptr_",
            VersionCode::WowAnniversary => "_anniversary_",
            VersionCode::Wowf => "_forever_",
            VersionCode::WowClassicBeta => "_classic_beta_",
            VersionCode::WowClassicTitan => "_classic_titan_",
        }
    }

    /// Windows executable names, matched case-insensitively, with or without `-arm64`.
    /// `wowdev` and `wow_classic_beta` are unverified in RESEARCH, so several are accepted.
    pub fn exe_names(self) -> &'static [&'static str] {
        match self {
            VersionCode::Wow | VersionCode::Wowf => &["Wow.exe"],
            VersionCode::Wowt | VersionCode::Wowxptr => &["WowT.exe"],
            VersionCode::WowBeta => &["WowB.exe"],
            VersionCode::Wowdev => &["Wow.exe", "WowT.exe", "WowB.exe"],
            VersionCode::WowClassic
            | VersionCode::WowClassicEra
            | VersionCode::WowAnniversary
            | VersionCode::WowClassicTitan => &["WowClassic.exe"],
            VersionCode::WowClassicPtr | VersionCode::WowClassicEraPtr => &["WowClassicT.exe"],
            VersionCode::WowClassicBeta => &["WowB.exe", "WowClassicB.exe"],
        }
    }

    /// macOS app bundles (MAC section 1).
    pub fn mac_bundles(self) -> &'static [&'static str] {
        match self {
            VersionCode::Wow | VersionCode::Wowf | VersionCode::Wowdev => {
                &["World of Warcraft.app"]
            }
            VersionCode::Wowt | VersionCode::Wowxptr => &["World of Warcraft Test.app"],
            VersionCode::WowBeta => &["World of Warcraft Beta.app"],
            VersionCode::WowClassic
            | VersionCode::WowClassicEra
            | VersionCode::WowAnniversary
            | VersionCode::WowClassicTitan => &["World of Warcraft Classic.app"],
            VersionCode::WowClassicPtr | VersionCode::WowClassicEraPtr => {
                &["World of Warcraft Classic Test.app"]
            }
            VersionCode::WowClassicBeta => &[
                "World of Warcraft Classic Beta.app",
                "World of Warcraft Beta.app",
            ],
        }
    }

    pub fn from_code(code: &str) -> Option<VersionCode> {
        let code = code.trim();
        VersionCode::ALL
            .into_iter()
            .find(|c| c.code().eq_ignore_ascii_case(code))
    }

    pub fn from_folder(folder: &str) -> Option<VersionCode> {
        VersionCode::ALL
            .into_iter()
            .find(|c| c.folder().eq_ignore_ascii_case(folder))
    }

    /// Position in the left rail (FLOW 3.2).
    pub fn rail_order(self) -> usize {
        VersionCode::ALL
            .iter()
            .position(|c| *c == self)
            .unwrap_or(usize::MAX)
    }

    pub fn is_test(self) -> bool {
        matches!(
            self,
            VersionCode::Wowt
                | VersionCode::Wowxptr
                | VersionCode::WowBeta
                | VersionCode::Wowdev
                | VersionCode::WowClassicPtr
                | VersionCode::WowClassicEraPtr
                | VersionCode::WowClassicBeta
        )
    }

    /// Forever and its test client: realm folders are numbers, names are `First-Surname`.
    pub fn is_forever(self) -> bool {
        matches!(self, VersionCode::Wowf | VersionCode::WowClassicBeta)
    }

    /// Only Classic (and its test realm) is named by its expansion (DIRECTION ruling 12).
    pub fn named_by_expansion(self) -> bool {
        matches!(self, VersionCode::WowClassic | VersionCode::WowClassicPtr)
    }
}

/// The expansion a Classic build belongs to, from the build's major version; serialised
/// as the interface's `ClassicExpansion` key (the wording lives in `src/text/en.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "ClassicExpansion")]
pub enum Expansion {
    Classic,
    BurningCrusade,
    Wrath,
    Cataclysm,
    MistsOfPandaria,
    WarlordsOfDraenor,
    Legion,
}

impl Expansion {
    /// `5.5.2.61234` gives Mists of Pandaria. A major version outside the table gives none,
    /// and the interface falls back to "Classic".
    pub fn from_build(build: &str) -> Option<Expansion> {
        let major: u32 = build.trim().split('.').next()?.parse().ok()?;
        Some(match major {
            1 => Expansion::Classic,
            2 => Expansion::BurningCrusade,
            3 => Expansion::Wrath,
            4 => Expansion::Cataclysm,
            5 => Expansion::MistsOfPandaria,
            6 => Expansion::WarlordsOfDraenor,
            7 => Expansion::Legion,
            _ => return None,
        })
    }
}

/// A Forever ruleset, as FLOW section 9 serialises it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Playstyle {
    Pve,
    Pvp,
    Rp,
    Rppvp,
    Hardcore,
}

/// A Forever folder number's playstyle as learned on this PC, saved in preferences.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LearnedPlaystyle {
    Known(Playstyle),
    /// Two findings disagreed: unknown from now on (never overwritten).
    Conflict,
}

/// Product code, then folder number, to the learned playstyle.
pub type ForeverServers =
    std::collections::BTreeMap<String, std::collections::BTreeMap<String, LearnedPlaystyle>>;

/// What the first column of a Forever line in `character-list-order.txt` means.
/// Table from CHARACTERS 3.3 (wago.tools DB2 for 1.60.1.71309, `Cfg_SuperDistrict`
/// `ContentSetID` to `AvailableSuperDistrict.DisplayName`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ruleset {
    Known(Playstyle),
    /// `156` CN Beta Event: ignored when deciding a playstyle.
    Ignored,
    Unknown(u32),
}

impl Ruleset {
    pub fn from_content_set(id: u32) -> Ruleset {
        match id {
            136 => Ruleset::Known(Playstyle::Pvp),
            137 => Ruleset::Known(Playstyle::Pve),
            138 => Ruleset::Known(Playstyle::Rp),
            139 => Ruleset::Known(Playstyle::Rppvp),
            140 => Ruleset::Known(Playstyle::Hardcore),
            156 => Ruleset::Ignored,
            other => Ruleset::Unknown(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_folders_round_trip() {
        for code in VersionCode::ALL {
            assert_eq!(VersionCode::from_code(code.code()), Some(code));
            assert_eq!(VersionCode::from_folder(code.folder()), Some(code));
            let json = serde_json::to_string(&code).unwrap();
            assert_eq!(json, format!("\"{}\"", code.code()));
        }
    }

    #[test]
    fn classic_expansions() {
        assert_eq!(
            Expansion::from_build("5.5.2.61234"),
            Some(Expansion::MistsOfPandaria)
        );
        assert_eq!(Expansion::from_build("garbage"), None);
        assert_eq!(Expansion::from_build("1.15.8.1"), Some(Expansion::Classic));
        assert_eq!(Expansion::from_build("12.1.7.1"), None);
    }
}
