//! Character folders and last played (CHARACTERS sections 2 to 4).

use std::ffi::OsString;

use jiff::Timestamp;

use super::{Character, Place, PlayTime, UnknownReason};
use crate::codes::{Expansion, VersionCode};
use crate::disk::{Disk, Entry, Kind};

const SMALL_FILE: u64 = 1024 * 1024;

/// `config-cache.wtf` is read for the class only when it is at most this big (1 MiB, like
/// every other small game file detection reads). Real ones are a few kilobytes; a bigger
/// or unreadable file gives no class rather than being read whole.
pub(crate) const CONFIG_CACHE_CAP: u64 = SMALL_FILE;

/// The class IDs a game version has (CHARACTERS 8.5): Retail 1 to 13; Mists 1 to 11;
/// Wrath and Cataclysm (Titan, and Classic while on those) 1 to 9 and 11; Forever,
/// Anniversary, Era (and Classic while on Classic or The Burning Crusade) 1 to 5, 7 to 9
/// and 11. 14 (Adventurer) and 15 (Traveler) are never player classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassSet(u16);

impl ClassSet {
    const fn of_ids(ids: &[u8]) -> ClassSet {
        let mut bits = 0u16;
        let mut i = 0;
        while i < ids.len() {
            bits |= 1 << ids[i];
            i += 1;
        }
        ClassSet(bits)
    }
    pub const RETAIL: ClassSet = ClassSet::of_ids(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]);
    pub const MISTS: ClassSet = ClassSet::of_ids(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
    pub const WRATH: ClassSet = ClassSet::of_ids(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 11]);
    pub const ORIGINAL: ClassSet = ClassSet::of_ids(&[1, 2, 3, 4, 5, 7, 8, 9, 11]);
    pub const NONE: ClassSet = ClassSet(0);

    /// The set for a version. Classic (and its test realm) follows the expansion its
    /// build says; without one, nothing is trusted.
    pub fn of(code: VersionCode, expansion: Option<Expansion>) -> ClassSet {
        use VersionCode as V;
        match code {
            V::Wow | V::Wowt | V::Wowxptr | V::WowBeta | V::Wowdev => Self::RETAIL,
            V::WowClassicTitan => Self::WRATH,
            V::Wowf
            | V::WowClassicBeta
            | V::WowAnniversary
            | V::WowClassicEra
            | V::WowClassicEraPtr => Self::ORIGINAL,
            V::WowClassic | V::WowClassicPtr => match expansion {
                Some(Expansion::Classic | Expansion::BurningCrusade) => Self::ORIGINAL,
                Some(Expansion::Wrath | Expansion::Cataclysm) => Self::WRATH,
                Some(Expansion::MistsOfPandaria) => Self::MISTS,
                // Later Classic expansions are not in the table yet: Mists' classes plus
                // Demon Hunter from Legion on would be a guess, so only Mists' are trusted.
                Some(Expansion::WarlordsOfDraenor | Expansion::Legion) => Self::MISTS,
                None => Self::NONE,
            },
        }
    }

    pub fn contains(self, id: i64) -> bool {
        (1..=15).contains(&id) && self.0 & (1 << id) != 0
    }
}

/// The value of the last `SET EJLootClass` line, tolerant of spaces, quotes, case and line
/// endings. `None` when there is none or it is not a whole number.
pub(crate) fn last_loot_class(text: &str) -> Option<i64> {
    let mut found = None;
    for line in text.split(['\n', '\r']) {
        // `SET`, the name and the value, with any run of spaces between them.
        let Some((set, rest)) = line.trim().split_once(char::is_whitespace) else {
            continue;
        };
        let Some((name, value)) = rest.trim_start().split_once(char::is_whitespace) else {
            continue;
        };
        if !set.eq_ignore_ascii_case("SET") || !name.eq_ignore_ascii_case("EJLootClass") {
            continue;
        }
        found = Some(value.trim().trim_matches('"').trim().parse::<i64>().ok());
    }
    found.flatten()
}

/// The character's class from its own `config-cache.wtf` (a plain file in the
/// character's folder; a link there is never followed), when valid for the version.
fn character_class(d: Disk<'_>, entries: &[Entry], classes: ClassSet) -> Option<u8> {
    let file = entries
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case("config-cache.wtf"))?;
    if file.kind != Kind::File {
        return None;
    }
    let text = d.read_text(&file.path, CONFIG_CACHE_CAP)?;
    let id = last_loot_class(&text)?;
    classes.contains(id).then_some(id as u8)
}

/// Written by the game at every logout of that character, within a second or two
/// (CHARACTERS 2.1). `AddOns.txt`, `.old` files and the only-when-changed files are
/// deliberately absent.
const LOGOUT_GROUP: [&str; 6] = [
    "layout-local.txt",
    "cache.md5",
    "config-cache.wtf",
    "chat-cache.txt",
    "click-bindings-cache.txt",
    "tts-cache-character.txt",
];

/// Bulk-reset window and size (CHARACTERS 2.3 rule 3).
const BULK_WINDOW_MS: i64 = 5_000;
const BULK_MIN: usize = 3;
/// Slack for "in the future" (rule 4): file times and the clock can differ by a moment.
const FUTURE_SLACK_MS: i64 = 60_000;

#[derive(Debug, Default)]
pub(super) struct AccountWalk {
    pub characters: Vec<Character>,
    pub realm_folders: Vec<OsString>,
    pub listed_count: Option<u32>,
    /// First column of each line of `character-list-order.txt` (Forever's ruleset).
    pub list_rulesets: Vec<u32>,
    pub account_cache_time: Option<Timestamp>,
    pub older_settings_backups: u32,
    pub skipped_links: u32,
}

/// `character-list-order.txt`: `Version: 2`, then `<group> <serverId>-<GUID> <order>` per
/// character. Returns the line count and each line's first column; `None` if damaged.
pub(crate) fn parse_character_list(text: &str) -> Option<(u32, Vec<u32>)> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let header = lines.next()?;
    if !header.to_ascii_lowercase().starts_with("version:") {
        return None;
    }
    let mut groups = Vec::new();
    for line in lines {
        let mut cols = line.split_whitespace();
        let group: u32 = cols.next()?.parse().ok()?;
        let guid = cols.next()?;
        if !guid.contains('-') {
            return None;
        }
        groups.push(group);
    }
    Some((groups.len() as u32, groups))
}

fn is_future(t: Timestamp, now: Timestamp) -> bool {
    t.as_millisecond() > now.as_millisecond() + FUTURE_SLACK_MS
}

fn newest_named(d: Disk<'_>, entries: &[Entry], names: &[&str]) -> Option<Timestamp> {
    entries
        .iter()
        .filter(|e| e.kind == Kind::File && names.iter().any(|n| e.name.eq_ignore_ascii_case(n)))
        .filter_map(|e| d.file_mtime(&e.path))
        .max()
}

/// Newest logout-group time; the character's `SavedVariables/*.lua` only when the group
/// is empty (CHARACTERS 2.3 rule 1).
fn character_time(d: Disk<'_>, entries: &[Entry]) -> Option<Timestamp> {
    if let Some(t) = newest_named(d, entries, &LOGOUT_GROUP) {
        return Some(t);
    }
    let sv = entries
        .iter()
        .find(|e| e.kind == Kind::Dir && e.name.eq_ignore_ascii_case("SavedVariables"))?;
    d.list(&sv.path)
        .iter()
        .filter(|e| {
            e.kind == Kind::File
                && e.name
                    .to_str()
                    .is_some_and(|n| n.to_ascii_lowercase().ends_with(".lua"))
        })
        .filter_map(|e| d.file_mtime(&e.path))
        .max()
}

fn display_name(folder: &OsString, forever: bool) -> String {
    let name = folder.to_string_lossy();
    if forever {
        // Forever folders are `First-Surname`; the game shows a space (CHARACTERS 4).
        name.replace('-', " ")
    } else {
        name.into_owned()
    }
}

pub(super) fn walk_account(
    d: Disk<'_>,
    entries: &[Entry],
    forever: bool,
    classes: ClassSet,
    now: Timestamp,
) -> AccountWalk {
    let mut walk = AccountWalk::default();
    let mut addons_times: Vec<(usize, Timestamp)> = Vec::new();

    for entry in entries {
        let lower = entry.name.to_string_lossy().to_ascii_lowercase();
        match entry.kind {
            Kind::File if lower == "cache.md5" => {
                walk.account_cache_time = d.file_mtime(&entry.path);
            }
            Kind::File if lower == "character-list-order.txt" => {
                if let Some(text) = d.read_text(&entry.path, SMALL_FILE)
                    && let Some((count, groups)) = parse_character_list(&text)
                {
                    walk.listed_count = Some(count);
                    walk.list_rulesets = groups;
                }
            }
            // The account's own settings folder is measured in `addon_data`, link or not.
            Kind::Dir | Kind::Link if lower == "savedvariables" => {}
            Kind::Link => walk.skipped_links += 1,
            Kind::Dir if lower.starts_with("savedvariables") => {
                if !lower.contains(".linkstone-") {
                    walk.older_settings_backups += 1;
                }
            }
            Kind::Dir => {
                let realm_entries = d.list(&entry.path);
                let mut any = false;
                for ch in &realm_entries {
                    match ch.kind {
                        Kind::Dir | Kind::Link => {}
                        _ => continue,
                    }
                    any = true;
                    let mut class_id = None;
                    let last_played = if ch.kind == Kind::Link {
                        walk.skipped_links += 1;
                        PlayTime::Unknown(UnknownReason::Link)
                    } else {
                        let inner = d.list(&ch.path);
                        class_id = character_class(d, &inner, classes);
                        if let Some(t) = newest_named(d, &inner, &["AddOns.txt"]) {
                            addons_times.push((walk.characters.len(), t));
                        }
                        match character_time(d, &inner) {
                            Some(t) if is_future(t, now) => {
                                PlayTime::Unknown(UnknownReason::FutureDate)
                            }
                            Some(t) => PlayTime::Played(t),
                            None => PlayTime::NotPlayedHere,
                        }
                    };
                    let place = if forever {
                        None
                    } else {
                        Some(Place::Realm(entry.name.to_string_lossy().into_owned()))
                    };
                    walk.characters.push(Character {
                        id: format!(
                            "{}/{}",
                            entry.name.to_string_lossy(),
                            ch.name.to_string_lossy()
                        ),
                        realm_folder: entry.name.clone(),
                        folder_name: ch.name.clone(),
                        path: ch.path.clone(),
                        name: display_name(&ch.name, forever),
                        place,
                        last_played,
                        in_newest_addons_cluster: false,
                        class_id,
                    });
                }
                if any {
                    walk.realm_folders.push(entry.name.clone());
                }
            }
            _ => {}
        }
    }

    // The newest `AddOns.txt` cluster marks the characters on the list at that moment
    // (CHARACTERS 4, signal 2). A hint only.
    if let Some(newest) = addons_times.iter().map(|(_, t)| *t).max() {
        for (i, t) in &addons_times {
            if newest.as_millisecond() - t.as_millisecond() <= BULK_WINDOW_MS {
                walk.characters[*i].in_newest_addons_cluster = true;
            }
        }
    }
    walk
}

/// Applies the bulk-reset rule, sorts newest first and works out the account's last
/// played. Returns `(characters, bulk_reset_suspected, account_last_played)`.
pub(super) fn finish(
    mut chars: Vec<Character>,
    account_cache_time: Option<Timestamp>,
    now: Timestamp,
) -> (Vec<Character>, bool, PlayTime) {
    let mut dated: Vec<(usize, i64)> = chars
        .iter()
        .enumerate()
        .filter_map(|(i, c)| c.last_played.time().map(|t| (i, t.as_millisecond())))
        .collect();
    dated.sort_by_key(|(_, t)| *t);
    let mut in_cluster = vec![false; dated.len()];
    let mut end = 0;
    for start in 0..dated.len() {
        end = end.max(start);
        while end + 1 < dated.len() && dated[end + 1].1 - dated[start].1 <= BULK_WINDOW_MS {
            end += 1;
        }
        if end + 1 - start >= BULK_MIN {
            in_cluster[start..=end].iter_mut().for_each(|f| *f = true);
        }
    }
    let bulk = in_cluster.iter().any(|f| *f);
    for (k, (i, _)) in dated.iter().enumerate() {
        if in_cluster[k] {
            chars[*i].last_played = PlayTime::Unknown(UnknownReason::BulkReset);
        }
    }

    chars.sort_by(|a, b| {
        let rank = |p: &PlayTime| match p {
            PlayTime::Played(t) => (0, -t.as_millisecond()),
            PlayTime::Unknown(_) => (1, 0),
            PlayTime::NotPlayedHere => (2, 0),
        };
        rank(&a.last_played)
            .cmp(&rank(&b.last_played))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });

    let last = if let Some(t) = chars.iter().filter_map(|c| c.last_played.time()).max() {
        PlayTime::Played(t)
    } else if chars.is_empty() {
        match account_cache_time {
            Some(t) if is_future(t, now) => PlayTime::Unknown(UnknownReason::FutureDate),
            Some(t) => PlayTime::Played(t),
            None => PlayTime::NotPlayedHere,
        }
    } else if bulk {
        PlayTime::Unknown(UnknownReason::BulkReset)
    } else if let Some(PlayTime::Unknown(r)) = chars
        .iter()
        .map(|c| c.last_played)
        .find(|p| matches!(p, PlayTime::Unknown(_)))
    {
        PlayTime::Unknown(r)
    } else {
        PlayTime::NotPlayedHere
    };
    (chars, bulk, last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loot_class_lines() {
        assert_eq!(last_loot_class("SET EJLootClass \"9\"\n"), Some(9));
        assert_eq!(
            last_loot_class("SET EJLootClass \"9\"\r\nSET EJLootClass \"3\"\r\n"),
            Some(3)
        );
        assert_eq!(last_loot_class("  set   ejlootclass   \" 7 \"  "), Some(7));
        assert_eq!(last_loot_class("SET EJLootClass 4"), Some(4));
        assert_eq!(last_loot_class("SET EJLootClass \"-1\"\n"), Some(-1));
        assert_eq!(last_loot_class("SET EJLootClass \"warrior\"\n"), None);
        assert_eq!(
            last_loot_class("SET EJLootClass \"9\"\nSET EJLootClass \"x\"\n"),
            None
        );
        assert_eq!(last_loot_class("SET EJLootSpec \"62\"\n"), None);
        assert_eq!(last_loot_class(""), None);
    }

    #[test]
    fn class_sets() {
        use crate::codes::{Expansion as E, VersionCode as V};
        let retail = ClassSet::of(V::Wow, None);
        assert!((1..=13).all(|i| retail.contains(i)));
        for bad in [-1, 0, 14, 15, 16, 255, i64::MAX] {
            assert!(!retail.contains(bad), "{bad}");
        }
        let era = ClassSet::of(V::WowClassicEra, None);
        assert!(era.contains(11) && era.contains(1));
        assert!(!era.contains(6) && !era.contains(10) && !era.contains(12));
        assert_eq!(ClassSet::of(V::Wowf, None), era);
        assert_eq!(ClassSet::of(V::WowAnniversary, None), era);
        let titan = ClassSet::of(V::WowClassicTitan, None);
        assert!(titan.contains(6) && !titan.contains(10));
        let mists = ClassSet::of(V::WowClassic, Some(E::MistsOfPandaria));
        assert!(mists.contains(10) && !mists.contains(12));
        assert_eq!(ClassSet::of(V::WowClassic, None), ClassSet::NONE);
    }

    #[test]
    fn list_file() {
        let text = "Version: 2\n136 93-0A1B2C3D 1\n136 93-0A1B2C3E 2\n";
        assert_eq!(parse_character_list(text), Some((2, vec![136, 136])));
        assert_eq!(parse_character_list("Version: 2\n"), Some((0, vec![])));
        assert_eq!(parse_character_list("garbage\x00\x01"), None);
        assert_eq!(parse_character_list("Version: 2\nnot a line\n"), None);
        assert_eq!(parse_character_list(""), None);
    }
}
