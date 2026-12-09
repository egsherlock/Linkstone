//! "Your main's keybinds changed" and "keeps changing back" (FAILURE-MODES CP-13, CP-14).
//!
//! What Linkstone copied, and the hashes involved, come from the journal's copy records
//! ([`crate::history::conventions`]). The main's and each account's files are hashed now
//! (SHA-256). A change is decided by hash only, never by time or size: the game rewrites
//! these files at logout with the same bytes (CP-14).

use std::collections::BTreeMap;
use std::path::Path;

use linkstone_core::model::AccountId;
use linkstone_core::platform::Fs;
use linkstone_core::restore::sha256_hex;
use serde::{Deserialize, Serialize};

use linkstone_engine::settings::{self as cs, SETTINGS_FILE, SettingsGroup};

use crate::detect::{Account, Version};
use crate::history::{CopyFact, History};

/// The copied things, named as the interface's `LinkThing` (addon settings are linked,
/// not copied, so they are not here).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Thing {
    Keybinds,
    Macros,
    HudLayout,
    GameSettings,
    ChatWindows,
}

impl Thing {
    pub const ALL: [Thing; 5] = [
        Thing::Keybinds,
        Thing::Macros,
        Thing::HudLayout,
        Thing::GameSettings,
        Thing::ChatWindows,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Thing::Keybinds => "keybinds",
            Thing::Macros => "macros",
            Thing::HudLayout => "hudLayout",
            Thing::GameSettings => "gameSettings",
            Thing::ChatWindows => "chatWindows",
        }
    }

    pub fn from_key(key: &str) -> Option<Thing> {
        Thing::ALL.into_iter().find(|t| t.key() == key)
    }

    /// Account-level files per thing (RESEARCH "The settings folder").
    pub fn files(self) -> &'static [&'static str] {
        match self {
            Thing::Keybinds => &["bindings-cache.wtf"],
            Thing::Macros => &["macros-cache.txt"],
            Thing::HudLayout => &["edit-mode-cache-account.txt"],
            Thing::GameSettings => &["config-cache.wtf"],
            Thing::ChatWindows => &["chat-cache.txt", "chat-frontend-cache.txt"],
        }
    }
}

/// The SHA-256 of a plain file, or `None` when it is missing, empty or not readable. An
/// empty main file is never copied (CP-02), so it never counts as a change either.
pub fn hash_file(fs: &dyn Fs, path: &Path) -> Option<String> {
    let info = fs.file_info(path).ok()?;
    if info.is_dir || info.is_link || info.len == 0 {
        return None;
    }
    fs.read_file(path).ok().map(|b| sha256_hex(&b))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountWatch {
    /// Things whose main file differs from what was last copied to this account.
    pub needs_update: Vec<Thing>,
    /// Per thing: times the account's copy was found changed back while the main's had
    /// not changed (CP-13).
    pub changed_back: BTreeMap<Thing, u32>,
    /// Things Linkstone has copied to this account at least once.
    pub copied: Vec<Thing>,
    /// Chosen settings groups whose values on the main differ from what was last copied
    /// to this account (also reported as [`Thing::GameSettings`] in `needs_update`).
    pub settings_need_update: Vec<SettingsGroup>,
    /// Settings groups copied (or confirmed the same) to this account at least once.
    pub settings_copied: Vec<SettingsGroup>,
}

impl AccountWatch {
    /// "Keeps changing back" is said after the second time (CP-13).
    pub fn keeps_changing_back(&self) -> Vec<Thing> {
        self.changed_back
            .iter()
            .filter(|(_, n)| **n >= 2)
            .map(|(t, _)| *t)
            .collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WatchReport {
    /// Things changed on the main since they were last copied to at least one account.
    pub main_changed: Vec<Thing>,
    pub accounts: BTreeMap<AccountId, AccountWatch>,
    /// Settings groups whose values changed on the main since they were last copied to
    /// at least one account.
    pub settings_changed: Vec<SettingsGroup>,
}

impl WatchReport {
    pub fn account(&self, id: &AccountId) -> Option<&AccountWatch> {
        self.accounts.get(id)
    }
}

/// A settings file's bytes, read as the engine reads it: absent, a link, a folder or over
/// the size cap reads as `None`.
fn settings_bytes(fs: &dyn Fs, path: &Path) -> Option<Vec<u8>> {
    let info = fs.file_info(path).ok()?;
    if info.is_dir || info.is_link || info.len > cs::MAX_SETTINGS_FILE {
        return None;
    }
    fs.read_file(path).ok()
}

/// Compare the main's files now with what the journal says was copied to each account.
/// Settings groups are watched when the latest Link, Fix or Update chose them.
pub fn evaluate(fs: &dyn Fs, version: &Version, main: &Account, history: &History) -> WatchReport {
    let chosen: Vec<SettingsGroup> = history
        .settings_chosen
        .iter()
        .flatten()
        .filter_map(|k| SettingsGroup::from_key(k))
        .collect();
    evaluate_with(fs, version, main, history, &chosen)
}

/// As [`evaluate`], with the settings groups switched on now (a group switched off is
/// not watched). A group is judged only by the values of its own named settings in the
/// main's `config-cache.wtf`, so the flags the game rewrites each session never count.
pub fn evaluate_with(
    fs: &dyn Fs,
    version: &Version,
    main: &Account,
    history: &History,
    groups_on: &[SettingsGroup],
) -> WatchReport {
    let mut report = WatchReport::default();
    let main_settings = settings_bytes(fs, &main.path.join(SETTINGS_FILE));
    let main_group = |g: SettingsGroup| cs::group_digest(main_settings.as_deref(), g);
    let mut main_hashes: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut main_hash = |file: &str| -> Option<String> {
        main_hashes
            .entry(file.to_string())
            .or_insert_with(|| hash_file(fs, &main.path.join(file)))
            .clone()
    };

    for account in &version.accounts {
        if account.id == main.id || account.folder_is_link {
            continue;
        }
        // Copies to this account, grouped by file, oldest first.
        let mut by_file: BTreeMap<(String, String), Vec<&CopyFact>> = BTreeMap::new();
        for c in history
            .copies
            .iter()
            .filter(|c| c.unit == account.folder_name)
        {
            by_file
                .entry((c.thing.clone(), c.file.clone()))
                .or_default()
                .push(c);
        }
        if by_file.is_empty() {
            continue;
        }
        let mut w = AccountWatch::default();
        let account_settings = std::cell::OnceCell::new();
        for ((thing_key, file), copies) in &by_file {
            if let Some(g) = SettingsGroup::from_key(thing_key) {
                if !w.settings_copied.contains(&g) {
                    w.settings_copied.push(g);
                }
                if !w.copied.contains(&Thing::GameSettings) {
                    w.copied.push(Thing::GameSettings);
                }
                if !groups_on.contains(&g) {
                    continue;
                }
                let last = copies[copies.len() - 1];
                let now = main_group(g);
                if last.source_sha.as_deref() != Some(now.as_str()) {
                    w.settings_need_update.push(g);
                    if !w.needs_update.contains(&Thing::GameSettings) {
                        w.needs_update.push(Thing::GameSettings);
                    }
                }
                // CP-13 by values: what was written is the main's group values.
                let mut back = 0u32;
                for pair in copies.windows(2) {
                    let (prev, next) = (pair[0], pair[1]);
                    if !prev.same
                        && next.target_before != prev.source_sha
                        && next.source_sha == prev.source_sha
                    {
                        back += 1;
                    }
                }
                let acc = account_settings
                    .get_or_init(|| settings_bytes(fs, &account.path.join(SETTINGS_FILE)));
                if !last.same
                    && last.source_sha.as_deref() == Some(now.as_str())
                    && cs::group_digest(acc.as_deref(), g) != now
                {
                    back += 1;
                }
                if back > 0 {
                    *w.changed_back.entry(Thing::GameSettings).or_default() += back;
                }
                continue;
            }
            let Some(thing) = Thing::from_key(thing_key) else {
                continue;
            };
            if !w.copied.contains(&thing) {
                w.copied.push(thing);
            }
            // Whole-file game settings and chat windows are no longer copied
            // (`docs/COPY-OPTIONS.md` section 6); old records are not watched, so the
            // flags the game rewrites each session never raise "changed".
            if matches!(thing, Thing::GameSettings | Thing::ChatWindows) {
                continue;
            }
            let last = copies[copies.len() - 1];
            let main_now = main_hash(file);
            // The main has the file now and it is not what was last copied or confirmed
            // (a confirmation of "the main has none" counts: the main gained it since).
            // Only the main's side decides: the account's own file changing afterwards
            // (the game rewrites it at logout) is never "needs update" (CP-14).
            if let Some(now) = &main_now
                && last.source_sha.as_ref() != Some(now)
                && !w.needs_update.contains(&thing)
            {
                w.needs_update.push(thing);
            }
            // CP-13: between copies, the account's file was not what was written although
            // the main's was the same; and the same now.
            let mut back = 0u32;
            for pair in copies.windows(2) {
                let (prev, next) = (pair[0], pair[1]);
                if prev.written_sha.is_some()
                    && next.target_before != prev.written_sha
                    && next.source_sha == prev.source_sha
                {
                    back += 1;
                }
            }
            let target_now = hash_file(fs, &account.path.join(file));
            if last.written_sha.is_some()
                && target_now != last.written_sha
                && main_now.is_some()
                && main_now == last.source_sha
            {
                back += 1;
            }
            if back > 0 {
                *w.changed_back.entry(thing).or_default() += back;
            }
        }
        for t in &w.needs_update {
            if !report.main_changed.contains(t) {
                report.main_changed.push(*t);
            }
        }
        for g in &w.settings_need_update {
            if !report.settings_changed.contains(g) {
                report.settings_changed.push(*g);
            }
        }
        report.accounts.insert(account.id.clone(), w);
    }
    report.main_changed.sort();
    report.settings_changed.sort();
    report
}
