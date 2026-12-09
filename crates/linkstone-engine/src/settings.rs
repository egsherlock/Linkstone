//! Chosen settings from the main's account `config-cache.wtf` (`docs/COPY-OPTIONS.md`
//! sections 2 and 6): the group lists, the parser and merge that follows the document's
//! eleven rules, and the per-group digest detection compares.
//!
//! The file is never decoded as text: lines are byte slices, only setting names (ASCII)
//! are compared, and values are kept exactly as they are.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The account settings file the groups live in.
pub const SETTINGS_FILE: &str = "config-cache.wtf";

/// Larger than this is not a settings file (a real one is a few KB): refused, left alone.
pub const MAX_SETTINGS_FILE: u64 = 4 * 1024 * 1024;

/// The four copy switches that replace the whole-file "Game settings" copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsGroup {
    Camera,
    Nameplates,
    ChatOptions,
    GameplayOptions,
}

impl SettingsGroup {
    pub const ALL: [SettingsGroup; 4] = [
        SettingsGroup::Camera,
        SettingsGroup::Nameplates,
        SettingsGroup::ChatOptions,
        SettingsGroup::GameplayOptions,
    ];

    /// The key used in journal records and by detection (`camera`, `nameplates`...).
    pub fn key(self) -> &'static str {
        match self {
            SettingsGroup::Camera => "camera",
            SettingsGroup::Nameplates => "nameplates",
            SettingsGroup::ChatOptions => "chatOptions",
            SettingsGroup::GameplayOptions => "gameplayOptions",
        }
    }

    pub fn from_key(key: &str) -> Option<SettingsGroup> {
        SettingsGroup::ALL.into_iter().find(|g| g.key() == key)
    }

    /// Player wording: "its own camera settings".
    pub fn label(self) -> &'static str {
        match self {
            SettingsGroup::Camera => "camera settings",
            SettingsGroup::Nameplates => "nameplate settings",
            SettingsGroup::ChatOptions => "chat options",
            SettingsGroup::GameplayOptions => "gameplay options",
        }
    }

    /// The setting names in this group (rule 11: data, reviewed each major patch).
    pub fn names(self) -> &'static [&'static str] {
        match self {
            SettingsGroup::Camera => CAMERA,
            SettingsGroup::Nameplates => NAMEPLATES,
            SettingsGroup::ChatOptions => CHAT_OPTIONS,
            SettingsGroup::GameplayOptions => GAMEPLAY_OPTIONS,
        }
    }
}

// The group lists: every name `docs/COPY-OPTIONS.md` section 2 names for a group, and the
// Forever-only names it sorts. The names the document only describes ("the three
// encounterTimeline* options", "the two toast options", "the two professions options", the
// "UnitName*" set) are spelled here from the measured Retail list (2026-12-09). A name
// missing from a list is never copied, the safe failure.

const CAMERA: &[&str] = &[
    "cameraDistanceMaxZoomFactor",
    "cameraSmoothStyle",
    "CameraKeepCharacterCentered",
    "cameraYawMoveSpeed",
    "cameraPitchMoveSpeed",
    "cameraDistanceA",
    "cameraDistanceE",
    "cameraPitchA",
    "cameraPitchE",
    "cameraYawA",
    // Forever.
    "cameraView",
];

const NAMEPLATES: &[&str] = &[
    "nameplateShowAll",
    "nameplateShowFriendlyPlayers",
    "nameplateShowEnemyMinions",
    "nameplateShowEnemyGuardians",
    "nameplateShowEnemyTotems",
    "nameplateSize",
    "nameplateStackingTypes",
    "nameplateEnemyPlayerAuraDisplay",
    "nameplateShowOffscreen",
    "nameplateTargetRadialPosition",
    "nameplateUseClassColorForFriendlyPlayerUnitNames",
    "UnitNameFriendlySpecialNPCName",
    "UnitNameGuildTitle",
    // Spelled this way in the game.
    "UnitNameHostleNPC",
    "UnitNameInteractiveNPC",
    "UnitNameNPC",
    "UnitNameOwn",
    // Forever.
    "nameplateShowEnemies",
];

const CHAT_OPTIONS: &[&str] = &[
    "chatStyle",
    "whisperMode",
    "showTimestamps",
    "colorChatNamesByClass",
    "chatBubblesParty",
    "wholeChatWindowClickable",
    "profanityFilter",
    "showToastFriendRequest",
    "showToastWindow",
];

const GAMEPLAY_OPTIONS: &[&str] = &[
    // Combat and targeting.
    "SpellQueueWindow",
    "ActionButtonUseKeyDown",
    "autoLootDefault",
    "interactOnLeftClick",
    "deselectOnClick",
    "showTargetOfTarget",
    "threatShowNumeric",
    "spellActivationOverlayOpacity",
    "Outline",
    "ShowQuestUnitCircles",
    "encounterTimelineEnabled",
    "encounterTimelineIconographyHiddenMask",
    "encounterTimelineShowSequenceCount",
    // Interface behaviour (never AllowDangerousScripts; never
    // professionsOrderRecipientDropdown, a last-selected value).
    "statusTextDisplay",
    "xpBarText",
    "tooltipShowAuraSpellIDs",
    "timeMgrUseLocalTime",
    "timeMgrUseMilitaryTime",
    "spellBookMinimize",
    "professionsAllocateBestQualityReagents",
    "professionsAllocateBestQualityReagentsCustomer",
    // Accessibility.
    "ShakeStrengthCamera",
    "ShakeStrengthUI",
    "playerColorOverrides",
    "WorldTextMinSize",
    // Social.
    "guildShowOffline",
    "autojoinBGVoice",
    "VoiceCommunicationMode",
    // Forever.
    "combinedBags",
    "showKeyring",
    "ShowAllSpellRanks",
    "outlineModeShowLootEffectWhenDisabled",
];

/// Names that must never travel (`docs/COPY-OPTIONS.md` section 2), plus the script
/// warning. In no group; a unit test keeps it that way.
pub const MUST_NOT_TRAVEL: &[&str] = &[
    "AllowDangerousScripts",
    "flaggedTutorials",
    "showTutorials",
    "showNPETutorials",
    "closedInfoFramesAccountWide",
    "talentPointsSpent",
    "accountNeedsTurnStrafeDialog",
    "actionedAdventureJournalEntries",
    "addFriendInfoShown",
    "pendingInviteInfoShown",
    "seenRegionalChatDisabled",
    "showCreateCharacterRealmConfirmDialog",
    "majorFactionRenownMap",
    "lastRenownForDelvesSeason",
    "lastSelectedTieredEntranceTier",
    "lastLockedTieredEntranceCompanionAbilities",
    "perksActivitiesCurrentMonth",
    "perksActivitiesLastPoints",
    "perksActivitiesPendingCompletion",
    "petJournalTab",
    "petJournalFilterVersion",
    "lfgListAdvancedFiltersVersion",
    "lfgListAdvancedFilterRemovedActivities",
    "auctionHouseDurationDropdown",
    "professionsOrderRecipientDropdown",
    "playerIdentityDefaultChoices",
];

// ---------------------------------------------------------------------------------------
// Parsing (rules 1 to 5)

/// One line of the file: its bytes without the `\n`, which may end in `\r`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line<'a> {
    bytes: &'a [u8],
    /// The line was ended by `\n` in the file.
    terminated: bool,
}

impl<'a> Line<'a> {
    fn cr(&self) -> bool {
        self.bytes.last() == Some(&b'\r')
    }
    fn body(&self) -> &'a [u8] {
        if self.cr() {
            &self.bytes[..self.bytes.len() - 1]
        } else {
            self.bytes
        }
    }
}

/// Rule 2: split on `\n`; each line keeps its own `\r`.
fn lines(bytes: &[u8]) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\n' {
            out.push(Line {
                bytes: &bytes[start..i],
                terminated: true,
            });
            start = i + 1;
        }
    }
    if start < bytes.len() {
        out.push(Line {
            bytes: &bytes[start..],
            terminated: false,
        });
    }
    out
}

fn is_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// What a line is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind<'a> {
    /// Rule 3: `SET <name> "<value>"`.
    Setting { name: &'a [u8], value: &'a [u8] },
    /// Rule 4: starts with `SET <name>` but does not fit rule 3.
    MalformedSet { name: &'a [u8] },
    /// Anything else.
    Unknown,
}

fn classify(body: &[u8]) -> Kind<'_> {
    let Some(rest) = body.strip_prefix(b"SET ") else {
        return Kind::Unknown;
    };
    let name_len = rest.iter().take_while(|&&b| is_name_byte(b)).count();
    if name_len == 0 {
        return Kind::Unknown;
    }
    let name = &rest[..name_len];
    let after = &rest[name_len..];
    let ok = after.len() >= 3 && after[0] == b' ' && after[1] == b'"' && after.ends_with(b"\"");
    if !ok {
        return Kind::MalformedSet { name };
    }
    // The value is everything between the first `"` after the name and the last `"`.
    let value = &after[2..after.len() - 1];
    Kind::Setting { name, value }
}

fn lower(name: &[u8]) -> String {
    name.iter()
        .map(|b| b.to_ascii_lowercase() as char)
        .collect()
}

/// Every line, with what it is, and per lower-cased name where its setting lines are.
struct Parsed<'a> {
    lines: Vec<Line<'a>>,
    kinds: Vec<Kind<'a>>,
}

impl<'a> Parsed<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        let lines = lines(bytes);
        let kinds = lines.iter().map(|l| classify(l.body())).collect();
        Self { lines, kinds }
    }

    /// The setting lines and malformed `SET` lines for `name` (case-insensitive).
    fn find(&self, name: &str) -> (Vec<usize>, bool) {
        let mut found = Vec::new();
        let mut malformed = false;
        for (i, k) in self.kinds.iter().enumerate() {
            match k {
                Kind::Setting { name: n, .. } if lower(n) == name => found.push(i),
                Kind::MalformedSet { name: n } if lower(n) == name => malformed = true,
                _ => {}
            }
        }
        (found, malformed)
    }
}

// ---------------------------------------------------------------------------------------
// Merging (rules 6 to 9)

/// Why a chosen setting was left as it was on this account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SkipReason {
    /// Rule 7: the name appears more than once in the main's or the account's file.
    Duplicate,
    /// Rule 8: the main's line for it does not fit the setting format.
    MalformedOnMain,
    /// Rule 4: the account's file has a `SET` line for it that does not fit the format.
    MalformedOnAccount,
}

/// What a merge does for the names of one group.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupChanges {
    /// Settings whose value is replaced with the main's (the account's spelling).
    pub changed: Vec<String>,
    /// Settings the main has and the account has not: added at the end.
    pub added: Vec<String>,
    /// Settings the account has and the main has not: removed (the game's default, as on
    /// the main).
    pub removed: Vec<String>,
    /// Settings left as they were, and why.
    pub skipped: Vec<(String, SkipReason)>,
}

impl GroupChanges {
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.added.is_empty() && self.removed.is_empty()
    }
}

/// The result of merging chosen names from the main's file into an account's file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merge {
    /// The account's new file bytes.
    pub bytes: Vec<u8>,
    /// Rule 9: identical to the account's bytes; nothing is to be written.
    pub unchanged: bool,
    /// Per name in the order given: what happened, by the name as listed.
    pub per_name: Vec<(String, NameOutcome)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameOutcome {
    Same,
    Changed,
    Added,
    Removed,
    Skipped(SkipReason),
    Neither,
}

impl Merge {
    /// What changed for one group's names.
    pub fn group(&self, group: SettingsGroup) -> GroupChanges {
        let mut g = GroupChanges::default();
        for name in group.names() {
            let Some((_, o)) = self.per_name.iter().find(|(n, _)| n == name) else {
                continue;
            };
            let n = name.to_string();
            match o {
                NameOutcome::Changed => g.changed.push(n),
                NameOutcome::Added => g.added.push(n),
                NameOutcome::Removed => g.removed.push(n),
                NameOutcome::Skipped(r) => g.skipped.push((n, *r)),
                NameOutcome::Same | NameOutcome::Neither => {}
            }
        }
        g
    }
}

/// Rule 2: the ending new lines take: the one most used in the target (CRLF if none).
fn new_ending(target: &[Line]) -> &'static [u8] {
    let terminated: Vec<&Line> = target.iter().filter(|l| l.terminated).collect();
    let crlf = terminated.iter().filter(|l| l.cr()).count();
    if terminated.is_empty() || crlf * 2 >= terminated.len() {
        b"\r\n"
    } else {
        b"\n"
    }
}

/// Merge `names` from `main` into `target` (either may be absent: `None`). Follows
/// `docs/COPY-OPTIONS.md` rules 2 to 9. Never decodes a value.
pub fn merge(main: Option<&[u8]>, target: Option<&[u8]>, names: &[&str]) -> Merge {
    let main_bytes = main.unwrap_or(b"");
    let target_bytes = target.unwrap_or(b"");
    let m = Parsed::new(main_bytes);
    let t = Parsed::new(target_bytes);
    let ending = new_ending(&t.lines);
    // Per target line: replaced with these bytes, removed, or kept.
    let mut replace: Vec<Option<Option<Vec<u8>>>> = vec![None; t.lines.len()];
    let mut appended: Vec<Vec<u8>> = Vec::new();
    let mut per_name = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for name in names {
        let key = name.to_ascii_lowercase();
        if !seen.insert(key.clone()) {
            continue;
        }
        let (mf, m_bad) = m.find(&key);
        let (tf, t_bad) = t.find(&key);
        let outcome = if m_bad {
            NameOutcome::Skipped(SkipReason::MalformedOnMain)
        } else if mf.len() > 1 || tf.len() > 1 {
            NameOutcome::Skipped(SkipReason::Duplicate)
        } else if t_bad {
            NameOutcome::Skipped(SkipReason::MalformedOnAccount)
        } else {
            match (mf.first(), tf.first()) {
                (Some(&mi), Some(&ti)) => {
                    let main_body = m.lines[mi].body();
                    let target_body = t.lines[ti].body();
                    // Rule 5: the target keeps its own spelling of the name.
                    let new_body = respell(main_body, target_body);
                    if new_body == target_body {
                        NameOutcome::Same
                    } else {
                        let mut line = new_body;
                        if t.lines[ti].cr() {
                            line.push(b'\r');
                        }
                        replace[ti] = Some(Some(line));
                        NameOutcome::Changed
                    }
                }
                (Some(&mi), None) => {
                    appended.push(m.lines[mi].body().to_vec());
                    NameOutcome::Added
                }
                (None, Some(&ti)) => {
                    replace[ti] = Some(None);
                    NameOutcome::Removed
                }
                (None, None) => NameOutcome::Neither,
            }
        };
        per_name.push((name.to_string(), outcome));
    }
    // Rebuild: every other line byte for byte, in its place.
    let mut out = Vec::with_capacity(target_bytes.len() + 64);
    let ended_with_newline = target_bytes.last() == Some(&b'\n');
    let mut kept_last_unterminated = false;
    for (i, line) in t.lines.iter().enumerate() {
        match &replace[i] {
            Some(None) => continue,
            Some(Some(bytes)) => out.extend_from_slice(bytes),
            None => out.extend_from_slice(line.bytes),
        }
        if line.terminated {
            out.push(b'\n');
            kept_last_unterminated = false;
        } else {
            kept_last_unterminated = true;
        }
    }
    if !appended.is_empty() {
        // The file's last line had no newline: it gets one before the new lines, and the
        // last new line goes without, so the file keeps its own shape.
        if kept_last_unterminated {
            out.extend_from_slice(ending);
        }
        let n = appended.len();
        for (k, line) in appended.into_iter().enumerate() {
            out.extend_from_slice(&line);
            let last = k + 1 == n;
            if !last || ended_with_newline || target_bytes.is_empty() {
                out.extend_from_slice(ending);
            }
        }
    }
    let unchanged = out == target_bytes;
    Merge {
        bytes: if unchanged {
            target_bytes.to_vec()
        } else {
            out
        },
        unchanged,
        per_name,
    }
}

/// The main's setting line with the target's spelling of the name.
fn respell(main_body: &[u8], target_body: &[u8]) -> Vec<u8> {
    let name_len = |b: &[u8]| b[4..].iter().take_while(|&&c| is_name_byte(c)).count();
    let tn = name_len(target_body);
    let mn = name_len(main_body);
    let mut out = Vec::with_capacity(main_body.len());
    out.extend_from_slice(b"SET ");
    out.extend_from_slice(&target_body[4..4 + tn]);
    out.extend_from_slice(&main_body[4 + mn..]);
    out
}

// ---------------------------------------------------------------------------------------
// Detection

/// A digest of the values `bytes` holds for one group's names, in a canonical form: in
/// the group's order, the name lower-cased, then its value bytes exactly, or a mark for
/// absent, or for a name that is duplicated or malformed. Nothing else in the file counts,
/// so the "seen" flags the game rewrites every session never change it (bug 5 in
/// `docs/IMPROVEMENTS.md`).
pub fn group_digest(bytes: Option<&[u8]>, group: SettingsGroup) -> String {
    let p = Parsed::new(bytes.unwrap_or(b""));
    let mut h = Sha256::new();
    for name in group.names() {
        let key = name.to_ascii_lowercase();
        h.update(key.as_bytes());
        let (found, malformed) = p.find(&key);
        if malformed || found.len() > 1 {
            h.update(b"\x00unusable\n");
            continue;
        }
        match found.first() {
            Some(&i) => {
                if let Kind::Setting { value, .. } = &p.kinds[i] {
                    h.update(b"=");
                    h.update(value);
                    h.update(b"\n");
                }
            }
            None => h.update(b"\x00absent\n"),
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// How many of a group's names `bytes` holds as setting lines (for the reset guard).
pub fn group_count(bytes: Option<&[u8]>, group: SettingsGroup) -> u64 {
    let p = Parsed::new(bytes.unwrap_or(b""));
    group
        .names()
        .iter()
        .filter(|n| !p.find(&n.to_ascii_lowercase()).0.is_empty())
        .count() as u64
}

// ---------------------------------------------------------------------------------------
// The reset guard's measures (IMPROVEMENTS 1.3)

/// Lines that start a keybind (`bind <key> <action>`).
pub fn count_binds(bytes: &[u8]) -> u64 {
    lines(bytes)
        .iter()
        .filter(|l| {
            let b = l.body();
            b.len() > 5 && b[..5].eq_ignore_ascii_case(b"bind ")
        })
        .count() as u64
}

/// Macros: each starts with a `MACRO ` line (or `VER ` in the older format).
pub fn count_macros(bytes: &[u8]) -> u64 {
    lines(bytes)
        .iter()
        .filter(|l| {
            let b = l.body();
            b.starts_with(b"MACRO ") || b.starts_with(b"VER ")
        })
        .count() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_name_in_two_groups_and_none_must_not_travel() {
        let mut seen = std::collections::BTreeMap::new();
        for g in SettingsGroup::ALL {
            for n in g.names() {
                let k = n.to_ascii_lowercase();
                if let Some(other) = seen.insert(k.clone(), g) {
                    panic!("{n} is in {other:?} and {g:?}");
                }
                assert!(
                    !MUST_NOT_TRAVEL.iter().any(|m| m.eq_ignore_ascii_case(n)),
                    "{n} must not travel"
                );
                assert!(n.bytes().all(is_name_byte), "{n} is not a setting name");
            }
        }
    }

    const CAM: &[&str] = &["cameraDistanceMaxZoomFactor", "cameraSmoothStyle"];

    #[test]
    fn rule_1_values_are_bytes_never_decoded() {
        let main = b"SET cameraSmoothStyle \"\xff\xfe\"\r\n";
        let target = b"SET cameraSmoothStyle \"0\"\r\n";
        let m = merge(Some(main), Some(target), CAM);
        assert_eq!(m.bytes, main.to_vec());
    }

    #[test]
    fn rule_2_endings_kept_and_new_lines_take_the_most_used() {
        let main = b"SET cameraDistanceMaxZoomFactor \"2.6\"\n";
        let target = b"SET a \"1\"\r\nSET b \"2\"\r\nSET c \"3\"\n";
        let m = merge(Some(main), Some(target), CAM);
        assert_eq!(
            m.bytes,
            b"SET a \"1\"\r\nSET b \"2\"\r\nSET c \"3\"\nSET cameraDistanceMaxZoomFactor \"2.6\"\r\n"
                .to_vec()
        );
        // No newline at the end: kept that way, the old last line gains one.
        let m = merge(Some(main), Some(b"SET a \"1\""), CAM);
        assert_eq!(
            m.bytes,
            b"SET a \"1\"\r\nSET cameraDistanceMaxZoomFactor \"2.6\"".to_vec()
        );
        // An empty target: CRLF.
        let m = merge(Some(main), None, CAM);
        assert_eq!(
            m.bytes,
            b"SET cameraDistanceMaxZoomFactor \"2.6\"\r\n".to_vec()
        );
    }

    #[test]
    fn rule_3_value_is_between_the_first_and_last_quote() {
        let main = b"SET cameraSmoothStyle \"a \"quoted\" b\"\r\n";
        let m = merge(Some(main), Some(b"SET cameraSmoothStyle \"0\"\r\n"), CAM);
        assert_eq!(m.bytes, main.to_vec());
        assert_eq!(
            classify(b"SET cameraSmoothStyle \"a \"quoted\" b\""),
            Kind::Setting {
                name: b"cameraSmoothStyle",
                value: b"a \"quoted\" b"
            }
        );
    }

    #[test]
    fn rule_4_unknown_lines_stay_and_a_malformed_set_skips_its_name() {
        let main = b"SET cameraSmoothStyle \"4\"\r\n";
        let target = b"# comment\r\n\r\nUNKNOWN x\r\nSET cameraSmoothStyle 3\r\n";
        let m = merge(Some(main), Some(target), CAM);
        assert!(m.unchanged);
        assert_eq!(m.bytes, target.to_vec());
        assert!(m.per_name.contains(&(
            "cameraSmoothStyle".into(),
            NameOutcome::Skipped(SkipReason::MalformedOnAccount)
        )));
    }

    #[test]
    fn rule_5_names_compare_without_case_and_keep_the_targets_spelling() {
        let main = b"SET CAMERASMOOTHSTYLE \"4\"\r\n";
        let target = b"SET cameraSmoothStyle \"0\"\r\n";
        let m = merge(Some(main), Some(target), CAM);
        assert_eq!(m.bytes, b"SET cameraSmoothStyle \"4\"\r\n".to_vec());
    }

    #[test]
    fn rule_6_replace_append_remove_and_neither() {
        let main = b"SET cameraSmoothStyle \"4\"\r\nSET other \"x\"\r\n";
        let target =
            b"SET cameraDistanceMaxZoomFactor \"1.0\"\r\nSET cameraSmoothStyle \"0\"\r\nSET mine \"y\"\r\n";
        let m = merge(Some(main), Some(target), CAM);
        assert_eq!(
            m.bytes,
            b"SET cameraSmoothStyle \"4\"\r\nSET mine \"y\"\r\n".to_vec()
        );
        let g = m.group(SettingsGroup::Camera);
        assert_eq!(g.changed, vec!["cameraSmoothStyle".to_string()]);
        assert_eq!(g.removed, vec!["cameraDistanceMaxZoomFactor".to_string()]);
        let m = merge(
            Some(b"SET cameraSmoothStyle \"4\"\r\n"),
            Some(b"SET mine \"y\"\r\n"),
            CAM,
        );
        assert_eq!(
            m.bytes,
            b"SET mine \"y\"\r\nSET cameraSmoothStyle \"4\"\r\n".to_vec()
        );
        let m = merge(Some(b"SET a \"1\"\r\n"), Some(b"SET b \"2\"\r\n"), CAM);
        assert!(m.unchanged);
    }

    #[test]
    fn rule_7_duplicates_in_either_file_are_skipped() {
        let main = b"SET cameraSmoothStyle \"4\"\r\nSET cameraSmoothStyle \"5\"\r\n";
        let target = b"SET cameraSmoothStyle \"0\"\r\n";
        let m = merge(Some(main), Some(target), CAM);
        assert!(m.unchanged);
        let m = merge(Some(b"SET cameraSmoothStyle \"4\"\r\n"), Some(main), CAM);
        assert!(m.unchanged);
        assert!(m.per_name.contains(&(
            "cameraSmoothStyle".into(),
            NameOutcome::Skipped(SkipReason::Duplicate)
        )));
    }

    #[test]
    fn rule_8_a_malformed_main_line_is_not_copied() {
        let main = b"SET cameraSmoothStyle 4\r\n";
        let target = b"SET cameraSmoothStyle \"0\"\r\n";
        let m = merge(Some(main), Some(target), CAM);
        assert!(m.unchanged);
        assert!(m.per_name.contains(&(
            "cameraSmoothStyle".into(),
            NameOutcome::Skipped(SkipReason::MalformedOnMain)
        )));
    }

    #[test]
    fn rule_9_identical_writes_nothing_and_merging_twice_is_stable() {
        let main = b"SET cameraSmoothStyle \"4\"\r\n";
        let target = b"SET x \"1\"\nSET cameraSmoothStyle \"0\"\n";
        let once = merge(Some(main), Some(target), CAM);
        let twice = merge(Some(main), Some(&once.bytes), CAM);
        assert!(twice.unchanged);
        assert_eq!(once.bytes, twice.bytes);
    }

    #[test]
    fn rule_11_the_digest_ignores_everything_outside_the_group() {
        let a = b"SET cameraSmoothStyle \"4\"\r\nSET seenRegionalChatDisabled \"1\"\r\n";
        let b = b"SET seenRegionalChatDisabled \"0\"\r\nSET flaggedTutorials \"x\"\r\nSET CAMERASMOOTHSTYLE \"4\"\n";
        assert_eq!(
            group_digest(Some(a), SettingsGroup::Camera),
            group_digest(Some(b), SettingsGroup::Camera)
        );
        let c = b"SET cameraSmoothStyle \"0\"\r\n";
        assert_ne!(
            group_digest(Some(a), SettingsGroup::Camera),
            group_digest(Some(c), SettingsGroup::Camera)
        );
        assert_eq!(
            group_digest(None, SettingsGroup::Camera),
            group_digest(Some(b"SET other \"1\"\r\n"), SettingsGroup::Camera)
        );
    }

    #[test]
    fn measures_for_the_reset_guard() {
        assert_eq!(
            count_binds(b"BINDINGMODE 0\r\nbind W MOVEFORWARD\r\nBIND S X\r\n"),
            2
        );
        assert_eq!(
            count_macros(b"MACRO 1 \"a\" I\r\n/cast x\r\nEND\r\nMACRO 2 \"b\" I\r\nEND\r\n"),
            2
        );
    }

    mod props {
        use super::super::*;
        use proptest::prelude::*;

        const NAMES: &[&str] = &["cameraSmoothStyle", "cameraDistanceMaxZoomFactor"];

        fn line() -> impl Strategy<Value = Vec<u8>> {
            prop_oneof![
                // Settings in and out of the group, any case, any value bytes.
                (
                    prop::sample::select(vec![
                        "cameraSmoothStyle",
                        "CAMERASMOOTHSTYLE",
                        "cameraDistanceMaxZoomFactor",
                        "seenThing",
                        "other"
                    ]),
                    prop::collection::vec(
                        any::<u8>().prop_filter("no newline", |b| *b != b'\n' && *b != b'\r'),
                        0..6
                    )
                )
                    .prop_map(|(n, v)| {
                        let mut l = format!("SET {n} \"").into_bytes();
                        l.extend(v);
                        l.push(b'"');
                        l
                    }),
                Just(b"SET cameraSmoothStyle broken".to_vec()),
                Just(b"# a comment".to_vec()),
                Just(Vec::new()),
                Just(b"\xc3\x28 not utf-8".to_vec()),
            ]
        }

        fn file() -> impl Strategy<Value = Vec<u8>> {
            (
                prop::collection::vec((line(), prop::sample::select(vec!["\r\n", "\n"])), 0..8),
                any::<bool>(),
            )
                .prop_map(|(ls, trailing)| {
                    let mut out = Vec::new();
                    let n = ls.len();
                    for (i, (l, e)) in ls.into_iter().enumerate() {
                        out.extend(l);
                        if i + 1 < n || trailing {
                            out.extend_from_slice(e.as_bytes());
                        }
                    }
                    out
                })
        }

        proptest! {
            #[test]
            fn merging_twice_gives_the_same_bytes(main in file(), target in file()) {
                let once = merge(Some(&main), Some(&target), NAMES);
                let twice = merge(Some(&main), Some(&once.bytes), NAMES);
                prop_assert_eq!(&once.bytes, &twice.bytes);
            }

            #[test]
            fn lines_outside_the_group_never_change_or_move(main in file(), target in file()) {
                let m = merge(Some(&main), Some(&target), NAMES);
                let is_ours = |l: &Line| match classify(l.body()) {
                    Kind::Setting { name, .. } | Kind::MalformedSet { name } => {
                        NAMES.iter().any(|n| n.eq_ignore_ascii_case(std::str::from_utf8(name).unwrap_or("")))
                    }
                    Kind::Unknown => false,
                };
                let before: Vec<&[u8]> = lines(&target).iter().filter(|l| !is_ours(l)).map(|l| l.body()).collect();
                let after: Vec<&[u8]> = lines(&m.bytes).iter().filter(|l| !is_ours(l)).map(|l| l.body()).collect();
                prop_assert_eq!(before, after);
            }

            #[test]
            fn the_digest_follows_only_the_groups_values(main in file()) {
                let m = merge(Some(&main), None, NAMES);
                // Where the merge copied everything (nothing skipped), the account's
                // group values now equal the main's.
                if m.per_name.iter().all(|(_, o)| !matches!(o, NameOutcome::Skipped(_))) {
                    let cam_only = |b: &[u8]| {
                        let p = Parsed::new(b);
                        NAMES.iter().map(|n| p.find(&n.to_ascii_lowercase()).0.len()).collect::<Vec<_>>()
                    };
                    prop_assert_eq!(cam_only(&main), cam_only(&m.bytes));
                }
            }
        }
    }
}
