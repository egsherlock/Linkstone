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
    "cameraYawSmoothSpeed",
    "cameraPitchSmoothSpeed",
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
    "nameplateShowOnlyNameForFriendlyPlayerUnits",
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
    // timeMgrAlarmTime is a personal alarm: deliberately in no list, never touched.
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
    match strict(body) {
        Kind::Unknown => match loose_name(body) {
            Some(name) => Kind::MalformedSet { name },
            None => Kind::Unknown,
        },
        k => k,
    }
}

/// N3-2, N3-3: a line that probably sets a name although the strict reading does not take
/// it (a byte-order mark, leading spaces or tabs, any case of `set`, any run of spaces or
/// tabs after it). Only ever used to skip that name; never to write.
fn loose_name(body: &[u8]) -> Option<&[u8]> {
    let mut rest = body.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(body);
    while let [b' ' | b'\t', tail @ ..] = rest {
        rest = tail;
    }
    if rest.len() < 4 || !rest[..3].eq_ignore_ascii_case(b"set") {
        return None;
    }
    rest = &rest[3..];
    let blanks = rest
        .iter()
        .take_while(|b| matches!(b, b' ' | b'\t'))
        .count();
    if blanks == 0 {
        return None;
    }
    rest = &rest[blanks..];
    let n = rest.iter().take_while(|&&b| is_name_byte(b)).count();
    (n > 0).then(|| &rest[..n])
}

/// N3-4: a value that is never written: a quote, or any control byte (CR, LF, NUL, tab
/// and the rest), which a reader could take as the end of the value or the line.
fn unsafe_value(value: &[u8]) -> bool {
    value.iter().any(|&b| b < 0x20 || b == 0x7f || b == b'"')
}

fn strict(body: &[u8]) -> Kind<'_> {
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
    /// N3-4: the main's value holds a quote or a control byte: never written.
    UnsafeValueOnMain,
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
    /// N3-4: the composed file failed the check made after composing it (a line it added
    /// is not a chosen setting in the strict form, a must-not-travel name appeared, or the
    /// line count is not the one computed). Nothing is to be written; `bytes` is the
    /// account's own.
    pub refused: bool,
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
        let main_unsafe = mf.iter().any(|&i| match &m.kinds[i] {
            Kind::Setting { value, .. } => unsafe_value(value),
            _ => false,
        });
        let outcome = if m_bad {
            NameOutcome::Skipped(SkipReason::MalformedOnMain)
        } else if mf.len() > 1 || tf.len() > 1 {
            NameOutcome::Skipped(SkipReason::Duplicate)
        } else if t_bad {
            NameOutcome::Skipped(SkipReason::MalformedOnAccount)
        } else if main_unsafe {
            NameOutcome::Skipped(SkipReason::UnsafeValueOnMain)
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
    let added = per_name
        .iter()
        .filter(|(_, o)| *o == NameOutcome::Added)
        .count();
    let removed = per_name
        .iter()
        .filter(|(_, o)| *o == NameOutcome::Removed)
        .count();
    let refused = !composed_ok(&t, &out, names, t.lines.len() + added - removed);
    let unchanged = refused || out == target_bytes;
    Merge {
        bytes: if unchanged {
            target_bytes.to_vec()
        } else {
            out
        },
        unchanged,
        per_name,
        refused,
    }
}

/// N3-4: the composed file read back strictly. Every line that was not in the account's
/// file must be a strict setting line for a chosen name with a value that may be written;
/// no line that was not there before may name a must-not-travel setting, read strictly or
/// loosely; and the number of lines is the one computed from the changes.
fn composed_ok(original: &Parsed, out: &[u8], names: &[&str], expected_lines: usize) -> bool {
    let before: std::collections::HashSet<&[u8]> =
        original.lines.iter().map(|l| l.body()).collect();
    let composed = lines(out);
    if composed.len() != expected_lines {
        return false;
    }
    let chosen = |n: &[u8]| names.iter().any(|c| c.as_bytes().eq_ignore_ascii_case(n));
    let forbidden = |n: &[u8]| {
        MUST_NOT_TRAVEL
            .iter()
            .any(|c| c.as_bytes().eq_ignore_ascii_case(n))
    };
    composed.iter().all(|l| {
        let body = l.body();
        if before.contains(body) {
            return true;
        }
        if loose_name(body).is_some_and(forbidden) {
            return false;
        }
        match strict(body) {
            Kind::Setting { name, value } => {
                chosen(name) && !forbidden(name) && !unsafe_value(value)
            }
            _ => false,
        }
    })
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
                    if unsafe_value(value) {
                        h.update(b"\x00unusable\n");
                        continue;
                    }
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

    /// The measured Retail counts (`docs/COPY-OPTIONS.md` section 2) plus the Forever-only
    /// names: camera 12 + `cameraView`; nameplates 18 + `nameplateShowEnemies`; chat 9;
    /// gameplay 13 combat + 8 interface (the measured 10 without `AllowDangerousScripts`
    /// and the personal `timeMgrAlarmTime`) + 4 accessibility + 3 social + 4 Forever.
    #[test]
    fn group_sizes_match_the_measured_list() {
        assert_eq!(SettingsGroup::Camera.names().len(), 13);
        assert_eq!(SettingsGroup::Nameplates.names().len(), 19);
        assert_eq!(SettingsGroup::ChatOptions.names().len(), 9);
        assert_eq!(SettingsGroup::GameplayOptions.names().len(), 32);
        for n in [
            "cameraYawMoveSpeed",
            "cameraPitchMoveSpeed",
            "cameraYawSmoothSpeed",
            "cameraPitchSmoothSpeed",
        ] {
            assert!(SettingsGroup::Camera.names().contains(&n), "{n}");
        }
        assert!(
            SettingsGroup::Nameplates
                .names()
                .contains(&"nameplateShowOnlyNameForFriendlyPlayerUnits")
        );
        // A personal alarm: never copied, and not listed as must-not-travel either.
        for g in SettingsGroup::ALL {
            assert!(
                !g.names()
                    .iter()
                    .any(|n| n.eq_ignore_ascii_case("timeMgrAlarmTime"))
            );
        }
        assert!(
            !MUST_NOT_TRAVEL
                .iter()
                .any(|n| n.eq_ignore_ascii_case("timeMgrAlarmTime"))
        );
    }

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
        assert_eq!(
            classify(b"SET cameraSmoothStyle \"a \"quoted\" b\""),
            Kind::Setting {
                name: b"cameraSmoothStyle",
                value: b"a \"quoted\" b"
            }
        );
        // N3-4: such a value is read, but never written.
        let main = b"SET cameraSmoothStyle \"a \"quoted\" b\"\r\n";
        let target = b"SET cameraSmoothStyle \"0\"\r\n";
        let m = merge(Some(main), Some(target), CAM);
        assert!(m.unchanged);
        assert!(m.per_name.contains(&(
            "cameraSmoothStyle".into(),
            NameOutcome::Skipped(SkipReason::UnsafeValueOnMain)
        )));
    }

    /// N3-2: a main line the strict reading does not take never counts as absent, so the
    /// account's value stays exactly as it is.
    #[test]
    fn n3_2_a_loosely_written_main_line_skips_the_name_for_every_account() {
        let target: &[u8] = b"SET cameraSmoothStyle \"0\"\r\nSET mine \"1\"\r\n";
        for main in [
            &b"\xEF\xBB\xBFSET cameraSmoothStyle \"4\"\r\n"[..],
            b"SET  cameraSmoothStyle \"4\"\r\n",
            b"SET\tcameraSmoothStyle \"4\"\r\n",
            b"  SET cameraSmoothStyle \"4\"\r\n",
            b"\tSET cameraSmoothStyle \"4\"\r\n",
            b"set cameraSmoothStyle \"4\"\r\n",
            b"Set \t camerasmoothstyle \"4\"\r\n",
            b"SET cameraSmoothStyle 4\r\n",
        ] {
            let m = merge(Some(main), Some(target), CAM);
            assert!(m.unchanged, "{:?}", String::from_utf8_lossy(main));
            assert!(m.per_name.contains(&(
                "cameraSmoothStyle".into(),
                NameOutcome::Skipped(SkipReason::MalformedOnMain)
            )));
        }
    }

    /// N3-3: an account line the strict reading does not take is never doubled.
    #[test]
    fn n3_3_a_loosely_written_account_line_is_never_given_a_second_line() {
        let main = b"SET cameraSmoothStyle \"4\"\r\n";
        for target in [
            &b"\xEF\xBB\xBFSET cameraSmoothStyle \"0\"\r\nSET mine \"1\"\r\n"[..],
            b"SET\tcameraSmoothStyle \"0\"\r\n",
            b" set CAMERASMOOTHSTYLE \"0\"\n",
        ] {
            let m = merge(Some(main), Some(target), CAM);
            assert!(m.unchanged, "{:?}", String::from_utf8_lossy(target));
            assert!(m.per_name.contains(&(
                "cameraSmoothStyle".into(),
                NameOutcome::Skipped(SkipReason::MalformedOnAccount)
            )));
        }
        // A byte-order mark before another name leaves the chosen ones working.
        let target = b"\xEF\xBB\xBFSET mine \"1\"\r\nSET cameraSmoothStyle \"0\"\r\n";
        let m = merge(Some(main), Some(target), CAM);
        assert_eq!(
            m.bytes,
            b"\xEF\xBB\xBFSET mine \"1\"\r\nSET cameraSmoothStyle \"4\"\r\n".to_vec()
        );
    }

    /// N3-4: values with a control byte or a quote are never written.
    #[test]
    fn n3_4_unsafe_values_are_skipped() {
        let target = b"SET cameraSmoothStyle \"0\"\r\n";
        for main in [
            &b"SET cameraSmoothStyle \"5\rSET AllowDangerousScripts \"1\"\r\n"[..],
            b"SET cameraSmoothStyle \"5\x00\"\r\n",
            b"SET cameraSmoothStyle \"a\"b\"\r\n",
            b"SET cameraSmoothStyle \"\t\"\r\n",
        ] {
            let m = merge(Some(main), Some(target), CAM);
            assert!(m.unchanged, "{:?}", String::from_utf8_lossy(main));
            assert!(!String::from_utf8_lossy(&m.bytes).contains("AllowDangerousScripts"));
        }
        // Appending is refused the same way.
        let m = merge(
            Some(b"SET cameraSmoothStyle \"5\rSET AllowDangerousScripts \"1\"\r\n"),
            Some(b"SET mine \"1\"\r\n"),
            CAM,
        );
        assert!(m.unchanged);
    }

    /// N3-4: the composed file is read back, and anything that is not a chosen setting in
    /// the strict form refuses the whole write.
    #[test]
    fn n3_4_the_composed_file_is_checked() {
        let original = Parsed::new(b"SET mine \"1\"\r\n");
        let names = &["cameraSmoothStyle"][..];
        assert!(composed_ok(
            &original,
            b"SET mine \"1\"\r\nSET cameraSmoothStyle \"4\"\r\n",
            names,
            2
        ));
        // Wrong count.
        assert!(!composed_ok(
            &original,
            b"SET mine \"1\"\r\nSET cameraSmoothStyle \"4\"\r\n",
            names,
            3
        ));
        // A must-not-travel name that was not there before.
        assert!(!composed_ok(
            &original,
            b"SET mine \"1\"\r\nSET AllowDangerousScripts \"1\"\r\n",
            &["cameraSmoothStyle", "AllowDangerousScripts"],
            2
        ));
        // A new line that is not a chosen setting.
        assert!(!composed_ok(
            &original,
            b"SET mine \"1\"\r\nSET other \"1\"\r\n",
            names,
            2
        ));
        // A must-not-travel line the account already had is its own: kept.
        let own = Parsed::new(b"SET flaggedTutorials \"x\"\r\n");
        assert!(composed_ok(
            &own,
            b"SET flaggedTutorials \"x\"\r\nSET cameraSmoothStyle \"4\"\r\n",
            names,
            2
        ));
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

        /// A canonical setting line, perturbed the ways N3-2 and N3-3 found: a byte-order
        /// mark, leading blanks, any case of `set`, spaces or tabs after it.
        fn perturbed() -> impl Strategy<Value = (Vec<u8>, bool)> {
            (
                prop::sample::select(vec![
                    "cameraSmoothStyle",
                    "CAMERASMOOTHSTYLE",
                    "cameraDistanceMaxZoomFactor",
                    "other",
                ]),
                0u8..10,
                prop::sample::select(vec!["0", "1", "2.5", ""]),
            )
                .prop_map(|(n, how, v)| {
                    let line = match how {
                        0 => format!("\u{feff}SET {n} \"{v}\""),
                        1 => format!(" SET {n} \"{v}\""),
                        2 => format!("\tSET {n} \"{v}\""),
                        3 => format!("set {n} \"{v}\""),
                        4 => format!("SET  {n} \"{v}\""),
                        5 => format!("SET\t{n} \"{v}\""),
                        6 => format!("Set \t {n} \"{v}\""),
                        _ => format!("SET {n} \"{v}\""),
                    };
                    (line.into_bytes(), how >= 7)
                })
        }

        fn perturbed_file() -> impl Strategy<Value = Vec<u8>> {
            prop::collection::vec(perturbed(), 0..6).prop_map(|ls| {
                let mut out = Vec::new();
                for (l, _) in ls {
                    out.extend(l);
                    out.extend_from_slice(b"\r\n");
                }
                out
            })
        }

        /// Every value a name held (strictly or loosely) in the account's file.
        fn held(bytes: &[u8], name: &str) -> usize {
            lines(bytes)
                .iter()
                .filter(|l| {
                    let b = l.body();
                    let n = match strict(b) {
                        Kind::Setting { name, .. } | Kind::MalformedSet { name } => Some(name),
                        Kind::Unknown => loose_name(b),
                    };
                    n.is_some_and(|n| n.eq_ignore_ascii_case(name.as_bytes()))
                })
                .count()
        }

        proptest! {
            #[test]
            fn perturbed_lines_never_lose_a_value_or_gain_a_second_line(
                main in perturbed_file(),
                target in perturbed_file(),
            ) {
                let m = merge(Some(&main), Some(&target), NAMES);
                for name in NAMES {
                    let before = held(&target, name);
                    let after = held(&m.bytes, name);
                    let removed = m.per_name.iter().any(|(n, o)| n == name && *o == NameOutcome::Removed);
                    let added = m.per_name.iter().any(|(n, o)| n == name && *o == NameOutcome::Added);
                    // Removed only when the account held one strict line and the main has
                    // none in any form.
                    if removed {
                        prop_assert_eq!(before, 1);
                        prop_assert_eq!(held(&main, name), 0);
                        prop_assert_eq!(after, 0);
                    } else if added {
                        prop_assert_eq!(before, 0);
                        prop_assert_eq!(after, 1);
                    } else {
                        // Kept, replaced in place or skipped: never fewer, never more.
                        prop_assert_eq!(before, after);
                    }
                }
            }
        }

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
