//! Character folders and last played (CHARACTERS sections 2 to 4).

use std::ffi::OsString;

use jiff::Timestamp;

use super::{Character, Place, PlayTime, UnknownReason};
use crate::fsread::{self, Kind};

const SMALL_FILE: u64 = 1024 * 1024;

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

fn newest_named(entries: &[fsread::Entry], names: &[&str]) -> Option<Timestamp> {
    entries
        .iter()
        .filter(|e| e.kind == Kind::File && names.iter().any(|n| e.name.eq_ignore_ascii_case(n)))
        .filter_map(|e| fsread::file_mtime(&e.path))
        .max()
}

/// Newest logout-group time; the character's `SavedVariables/*.lua` only when the group
/// is empty (CHARACTERS 2.3 rule 1).
fn character_time(entries: &[fsread::Entry]) -> Option<Timestamp> {
    if let Some(t) = newest_named(entries, &LOGOUT_GROUP) {
        return Some(t);
    }
    let sv = entries
        .iter()
        .find(|e| e.kind == Kind::Dir && e.name.eq_ignore_ascii_case("SavedVariables"))?;
    fsread::list(&sv.path)
        .iter()
        .filter(|e| {
            e.kind == Kind::File
                && e.name
                    .to_str()
                    .is_some_and(|n| n.to_ascii_lowercase().ends_with(".lua"))
        })
        .filter_map(|e| fsread::file_mtime(&e.path))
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
    entries: &[fsread::Entry],
    forever: bool,
    now: Timestamp,
) -> AccountWalk {
    let mut walk = AccountWalk::default();
    let mut addons_times: Vec<(usize, Timestamp)> = Vec::new();

    for entry in entries {
        let lower = entry.name.to_string_lossy().to_ascii_lowercase();
        match entry.kind {
            Kind::File if lower == "cache.md5" => {
                walk.account_cache_time = fsread::file_mtime(&entry.path);
            }
            Kind::File if lower == "character-list-order.txt" => {
                if let Some(text) = fsread::read_text(&entry.path, SMALL_FILE)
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
                let realm_entries = fsread::list(&entry.path);
                let mut any = false;
                for ch in &realm_entries {
                    match ch.kind {
                        Kind::Dir | Kind::Link => {}
                        _ => continue,
                    }
                    any = true;
                    let last_played = if ch.kind == Kind::Link {
                        walk.skipped_links += 1;
                        PlayTime::Unknown(UnknownReason::Link)
                    } else {
                        let inner = fsread::list(&ch.path);
                        if let Some(t) = newest_named(&inner, &["AddOns.txt"]) {
                            addons_times.push((walk.characters.len(), t));
                        }
                        match character_time(&inner) {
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
    fn list_file() {
        let text = "Version: 2\n136 93-0A1B2C3D 1\n136 93-0A1B2C3E 2\n";
        assert_eq!(parse_character_list(text), Some((2, vec![136, 136])));
        assert_eq!(parse_character_list("Version: 2\n"), Some((0, vec![])));
        assert_eq!(parse_character_list("garbage\x00\x01"), None);
        assert_eq!(parse_character_list("Version: 2\nnot a line\n"), None);
        assert_eq!(parse_character_list(""), None);
    }
}
