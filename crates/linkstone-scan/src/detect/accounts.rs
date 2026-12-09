//! Accounts under `WTF/Account`, their licence names and login groups.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use jiff::Timestamp;

use super::characters::{self, AccountWalk};
use super::{Account, AddonData, LoginKey, Place, PlayTime, SettingsFolder, Version};
use crate::codes::{LearnedPlaystyle, Playstyle, Ruleset};
use crate::disk::{self, Disk, Entry, Kind};

const SMALL_FILE: u64 = 1024 * 1024;

/// Files the game writes in an account folder; one of them, or `SavedVariables`, makes a
/// correctly named folder an account (FAILURE-MODES MA-04).
const ACCOUNT_FILES: [&str; 8] = [
    "bindings-cache.wtf",
    "macros-cache.txt",
    "config-cache.wtf",
    "edit-mode-cache-account.txt",
    "cache.md5",
    "character-list-order.txt",
    "chat-cache.txt",
    "flagged-cache-account.txt",
];

/// `SET accountList "!LEGACY|WoW2|WoW3"` from `Config.wtf` and the other `Config*.wtf`
/// files in `WTF` (CHARACTERS 6), one list per `SET accountList` line. `!` marks the
/// last-chosen licence and is dropped.
pub(super) fn licence_lists(d: Disk<'_>, wtf_entries: &[Entry]) -> Vec<Vec<String>> {
    let mut files: Vec<&Entry> = wtf_entries
        .iter()
        .filter(|e| {
            e.kind == Kind::File
                && e.name.to_str().is_some_and(|n| {
                    let l = n.to_ascii_lowercase();
                    l.starts_with("config") && l.ends_with(".wtf")
                })
        })
        .collect();
    // Config.wtf first, then the others by name.
    files.sort_by_key(|e| (!e.name.eq_ignore_ascii_case("Config.wtf"), e.name.clone()));
    let mut out: Vec<Vec<String>> = Vec::new();
    for file in files {
        let Some(text) = d.read_text(&file.path, SMALL_FILE) else {
            continue;
        };
        for line in text.lines() {
            let mut words = line.trim().splitn(3, char::is_whitespace);
            let (Some(set), Some(name), Some(value)) = (words.next(), words.next(), words.next())
            else {
                continue;
            };
            if !set.eq_ignore_ascii_case("SET") || !name.eq_ignore_ascii_case("accountList") {
                continue;
            }
            let value = value.trim().trim_matches('"');
            let mut list: Vec<String> = Vec::new();
            for item in value.split('|') {
                let item = item.trim().trim_start_matches('!').trim();
                if item.is_empty() || list.iter().any(|o| o.eq_ignore_ascii_case(item)) {
                    continue;
                }
                list.push(item.to_string());
            }
            if !list.is_empty() && !out.contains(&list) {
                out.push(list);
            }
        }
    }
    out
}

/// Every name from every list, first appearance first.
pub(super) fn union(lists: &[Vec<String>]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in lists.iter().flatten() {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(item)) {
            out.push(item.clone());
        }
    }
    out
}

/// `WoW7` gives 7.
fn wow_index(entry: &str) -> Option<u32> {
    let rest = entry
        .get(..3)?
        .eq_ignore_ascii_case("wow")
        .then(|| &entry[3..])?;
    if rest.is_empty() || rest.len() > 9 || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok()
}

/// Puts old-style accounts into the numbered login they were merged into, where that can be
/// established; such an account takes licence index 1 in that login (CHARACTERS 6).
/// (a) An `accountList` names it alongside `WoW<n>` entries that are all folders of exactly
/// one login without a `#1` folder. (b) Failing that, exactly one old-style account is left
/// and exactly one login without `#1` is unclaimed. Anything else stays its own group.
fn merge_old_style(accounts: &mut [Account], lists: &[Vec<String>]) {
    let mut logins: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    for a in accounts.iter() {
        if let (LoginKey::Number(n), None) = (&a.login, &a.legacy_name) {
            logins.entry(n.clone()).or_default().insert(a.licence_index);
        }
    }
    let without_one: Vec<&String> = logins
        .iter()
        .filter(|(_, idx)| !idx.contains(&1))
        .map(|(n, _)| n)
        .collect();

    let mut assigned: Vec<(usize, String)> = Vec::new();
    for (i, a) in accounts.iter().enumerate() {
        let Some(name) = &a.legacy_name else {
            continue;
        };
        let mut found: BTreeSet<&String> = BTreeSet::new();
        let mut unclear = false;
        for list in lists
            .iter()
            .filter(|l| l.iter().any(|x| x.eq_ignore_ascii_case(name)))
        {
            let idx: Vec<u32> = list.iter().filter_map(|x| wow_index(x)).collect();
            if idx.is_empty() {
                continue;
            }
            let matching: Vec<&&String> = without_one
                .iter()
                .filter(|n| idx.iter().all(|i| logins[**n].contains(i)))
                .collect();
            match matching.as_slice() {
                [one] => {
                    found.insert(**one);
                }
                _ => unclear = true,
            }
        }
        if !unclear && found.len() == 1 {
            assigned.push((i, (*found.iter().next().unwrap_or(&&String::new())).clone()));
        }
    }
    // Two old-style accounts claiming one login: neither is merged.
    let claimed: Vec<String> = assigned.iter().map(|(_, n)| n.clone()).collect();
    assigned.retain(|(_, n)| claimed.iter().filter(|c| *c == n).count() == 1);

    let left: Vec<usize> = accounts
        .iter()
        .enumerate()
        .filter(|(i, a)| a.legacy_name.is_some() && !assigned.iter().any(|(j, _)| j == i))
        .map(|(i, _)| i)
        .collect();
    let free: Vec<&&String> = without_one
        .iter()
        .filter(|n| !assigned.iter().any(|(_, m)| m == **n))
        .collect();
    if let ([i], [n]) = (left.as_slice(), free.as_slice()) {
        assigned.push((*i, (**n).clone()));
    }

    for (i, n) in assigned {
        accounts[i].login = LoginKey::Number(n);
        accounts[i].licence_index = 1;
    }
}

/// What a folder name says it is.
enum NameKind {
    Numbered { login: String, index: u32 },
    Legacy(String),
    NotAccount,
}

fn name_kind(name: &str) -> NameKind {
    if let Some((login, index)) = name.split_once('#') {
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if digits(login)
            && digits(index)
            && index.len() <= 9
            && let Ok(index) = index.parse()
        {
            return NameKind::Numbered {
                login: login.to_string(),
                index,
            };
        }
        return NameKind::NotAccount;
    }
    let legacy = !name.is_empty()
        && name.len() <= 64
        && name.bytes().any(|b| b.is_ascii_uppercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    if legacy {
        NameKind::Legacy(name.to_string())
    } else {
        NameKind::NotAccount
    }
}

fn licence_for(kind: &NameKind, list: &[String]) -> (String, u32) {
    match kind {
        NameKind::Numbered { index, .. } => {
            let default = format!("WoW{index}");
            let name = list
                .iter()
                .find(|l| l.eq_ignore_ascii_case(&default))
                .cloned()
                .unwrap_or(default);
            (name, *index)
        }
        NameKind::Legacy(folder) => {
            let pos = list.iter().position(|l| l.eq_ignore_ascii_case(folder));
            let name = pos.map(|p| list[p].clone()).unwrap_or(folder.clone());
            // A merged old login takes WoW1's place (CHARACTERS 6).
            let index = pos.map(|p| p as u32 + 1).unwrap_or(1);
            (name, index)
        }
        NameKind::NotAccount => (String::new(), 0),
    }
}

/// Reads every account. `stored` is the Forever folder map saved from earlier runs for this
/// version's product code; the updated map is returned.
pub(super) fn read_accounts(
    d: Disk<'_>,
    version: &mut Version,
    now: Timestamp,
    stored: &BTreeMap<String, LearnedPlaystyle>,
) -> BTreeMap<String, LearnedPlaystyle> {
    let account_dir = {
        let entries = d.list(&version.path);
        let Some(wtf) = disk::find(&entries, "WTF") else {
            return stored.clone();
        };
        let wtf_entries = d.list(&wtf.path);
        let Some(acc) = disk::find(&wtf_entries, "Account") else {
            return stored.clone();
        };
        acc.path.clone()
    };
    let forever = version.code.is_forever();
    let mut walks: Vec<(Account, AccountWalk)> = Vec::new();

    for entry in d.list(&account_dir) {
        let Some(name) = entry.name.to_str() else {
            version.ignored_folders.push(entry.name.clone());
            continue;
        };
        if !matches!(entry.kind, Kind::Dir | Kind::Link) {
            continue;
        }
        // The client's own account-wide folder: not an account, and not worth listing.
        if name.eq_ignore_ascii_case("SavedVariables") {
            continue;
        }
        let kind = name_kind(name);
        let login = match &kind {
            NameKind::Numbered { login, .. } => LoginKey::Number(login.clone()),
            NameKind::Legacy(n) => LoginKey::Legacy(n.clone()),
            NameKind::NotAccount => {
                version.ignored_folders.push(entry.name.clone());
                continue;
            }
        };
        let folder_is_link = entry.kind == Kind::Link;
        let inner = if folder_is_link {
            Vec::new()
        } else {
            d.list(&entry.path)
        };
        let has_content = inner.iter().any(|e| {
            ACCOUNT_FILES
                .iter()
                .chain(std::iter::once(&"SavedVariables"))
                .any(|f| e.name.eq_ignore_ascii_case(f))
        });
        if !folder_is_link && !has_content {
            version.ignored_folders.push(entry.name.clone());
            continue;
        }
        let (licence_name, licence_index) = licence_for(&kind, &version.licence_list);

        let walk = if folder_is_link {
            AccountWalk::default()
        } else {
            characters::walk_account(
                d,
                &inner,
                forever,
                characters::ClassSet::of(version.code, version.expansion),
                now,
            )
        };
        let addon_data = if folder_is_link {
            AddonData {
                folder: SettingsFolder::Absent,
                files: 0,
                bytes: 0,
            }
        } else {
            addon_data(d, &inner)
        };
        let account = Account {
            id: linkstone_core::model::AccountId(name.to_string()),
            folder_name: entry.name.clone(),
            path: entry.path.clone(),
            login,
            legacy_name: match &kind {
                NameKind::Legacy(n) => Some(n.clone()),
                _ => None,
            },
            licence_name,
            licence_index,
            folder_is_link,
            characters: Vec::new(),
            listed_count: walk.listed_count,
            bulk_reset_suspected: false,
            last_played: PlayTime::NotPlayedHere,
            addon_data,
            older_settings_backups: walk.older_settings_backups,
            skipped_links: walk.skipped_links,
            has_game_files: !walk.characters.is_empty() || walk.account_cache_time.is_some(),
        };
        walks.push((account, walk));
    }

    let merged = if forever {
        combine_forever(stored, learn_forever_servers(&walks))
    } else {
        stored.clone()
    };

    for (mut account, walk) in walks {
        let mut chars = walk.characters;
        if forever {
            for c in &mut chars {
                c.place = c
                    .realm_folder
                    .to_str()
                    .and_then(|f| merged.get(f))
                    .and_then(|l| match l {
                        LearnedPlaystyle::Known(p) => Some(Place::Playstyle(*p)),
                        LearnedPlaystyle::Conflict => None,
                    });
            }
        }
        let (chars, bulk, last) = characters::finish(chars, walk.account_cache_time, now);
        account.characters = chars;
        account.bulk_reset_suspected = bulk;
        account.last_played = last;
        version.accounts.push(account);
    }
    merge_old_style(&mut version.accounts, &version.licence_lists);
    version.accounts.sort_by(|a, b| {
        (a.licence_index, &a.login, &a.id).cmp(&(b.licence_index, &b.login, &b.id))
    });
    merged
}

/// This scan's findings over the saved map. A saved value is never overwritten by a
/// different one: both are dropped and the number is marked as a conflict (unknown).
fn combine_forever(
    stored: &BTreeMap<String, LearnedPlaystyle>,
    found: HashMap<String, Option<Playstyle>>,
) -> BTreeMap<String, LearnedPlaystyle> {
    let mut out = stored.clone();
    for (folder, value) in found {
        let new = match (stored.get(&folder), value) {
            (Some(LearnedPlaystyle::Conflict), _) | (_, None) => LearnedPlaystyle::Conflict,
            (Some(LearnedPlaystyle::Known(a)), Some(b)) if *a != b => LearnedPlaystyle::Conflict,
            (_, Some(b)) => LearnedPlaystyle::Known(b),
        };
        out.insert(folder, new);
    }
    out
}

/// Forever folder number to playstyle, learned only from accounts with exactly one numeric
/// realm folder and exactly one ruleset on their list (CHARACTERS 3.3). A number two
/// accounts disagree on comes back as `None`.
fn learn_forever_servers(walks: &[(Account, AccountWalk)]) -> HashMap<String, Option<Playstyle>> {
    let mut learned: HashMap<String, Option<Playstyle>> = HashMap::new();
    for (_, walk) in walks {
        let numeric: Vec<&str> = walk
            .realm_folders
            .iter()
            .filter_map(|f| f.to_str())
            .filter(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
            .collect();
        let mut rulesets: Vec<Ruleset> = Vec::new();
        for r in walk
            .list_rulesets
            .iter()
            .map(|id| Ruleset::from_content_set(*id))
        {
            if r != Ruleset::Ignored && !rulesets.contains(&r) {
                rulesets.push(r);
            }
        }
        let ([folder], [Ruleset::Known(style)]) = (numeric.as_slice(), rulesets.as_slice()) else {
            continue;
        };
        learned
            .entry((*folder).to_string())
            .and_modify(|e| {
                if *e != Some(*style) {
                    *e = None;
                }
            })
            .or_insert(Some(*style));
    }
    learned
}

fn addon_data(d: Disk<'_>, account_entries: &[Entry]) -> AddonData {
    let Some(sv) = account_entries
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case("SavedVariables"))
    else {
        return AddonData {
            folder: SettingsFolder::Absent,
            files: 0,
            bytes: 0,
        };
    };
    let folder = match sv.kind {
        Kind::Dir => SettingsFolder::Real,
        Kind::Link => SettingsFolder::Link,
        Kind::File => SettingsFolder::File,
        Kind::Other => SettingsFolder::Absent,
    };
    let (mut files, mut bytes) = (0u32, 0u64);
    if folder == SettingsFolder::Real {
        for e in d.list(&sv.path) {
            let is_lua = e
                .name
                .to_str()
                .is_some_and(|n| n.to_ascii_lowercase().ends_with(".lua"));
            if e.kind == Kind::File && is_lua {
                files += 1;
                bytes += d.file_len(&e.path).unwrap_or(0);
            }
        }
    }
    AddonData {
        folder,
        files,
        bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names() {
        assert!(matches!(
            name_kind("123456789#2"),
            NameKind::Numbered { index: 2, .. }
        ));
        assert!(matches!(name_kind("LEGACYNAME"), NameKind::Legacy(_)));
        for bad in [
            "123#2 - Copy",
            "123#2.old",
            "Backup",
            "SavedVariables",
            "123#",
            "#2",
            "A B",
            "A.B",
        ] {
            assert!(matches!(name_kind(bad), NameKind::NotAccount), "{bad}");
        }
    }

    #[test]
    fn licence_names() {
        let list = vec!["LEGACY".to_string(), "WoW2".to_string()];
        let n = NameKind::Numbered {
            login: "1".into(),
            index: 2,
        };
        assert_eq!(licence_for(&n, &list), ("WoW2".into(), 2));
        let n7 = NameKind::Numbered {
            login: "1".into(),
            index: 7,
        };
        assert_eq!(licence_for(&n7, &list), ("WoW7".into(), 7));
        assert_eq!(
            licence_for(&NameKind::Legacy("LEGACY".into()), &list),
            ("LEGACY".into(), 1)
        );
    }
}
