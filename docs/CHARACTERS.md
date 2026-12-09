# Characters: what the game's own files say

Gathered 2026-12-09 for Retail 12.1.7.71319 and WoW: Forever 1.60.1.71309 (Windows 10),
for the account list and account details screens: each account's characters, where they
live, and when each was last played. Offline, from files only, read-only, and never
depending on an addon.

Every claim is marked **LOCAL** (checked on the owner's install, read-only), **SOURCE**
(cited page) or **UNVERIFIED**. The local install had Retail (9 account folders, 2 of
them with character folders: 64 and 140), Forever (2 accounts, 5 character folders) and
an old beta (1 character folder). Classic, Classic Era and Anniversary had no `WTF`
folder there, so everything about them is SOURCE or UNVERIFIED. All names below are
invented.

## 1. Summary

- **Last played** = the newest modification time among the files the game writes at
  every logout of that character (`layout-local.txt`, `cache.md5`, `config-cache.wtf`,
  `chat-cache.txt`, `click-bindings-cache.txt`, `tts-cache-character.txt`, the files in
  the character's `SavedVariables`). Never `AddOns.txt`, never `.old` files. A folder that
  holds only `AddOns.txt` has **never been played on this PC**: say "Not played here", not
  a date. (LOCAL)
- **Most "characters" are only folders.** On the account with 140 character folders the
  game's own list has 29 characters today; on the one with 64 folders it has 64; another
  account lists 19 characters and has no character folders at all. (LOCAL)
- **Retail and Classic-family realm folders are the realm's display name.** Forever's are a
  number (`93` here) that is not in the client's data tables; the ruleset can be read
  from `character-list-order.txt` instead. (LOCAL, SOURCE)
- **Class, level, race and faction are not stored by the game outside addon data.** Three
  common addons store class in an easy form (section 6). Optional extra only.

## 2. Last played

### 2.1 Which files change when

At logout the game writes one group of per-character files within the same second or
two. Other files are written only when their content changes, and `AddOns.txt` is written
for **every character on the list at once**. (LOCAL: 42 full Retail character folders,
3 Forever, 1 beta; offsets measured against `config-cache.wtf`.)

| File (in `<realm>\<character>\`) | Written when | Use for last played |
|---|---|---|
| `layout-local.txt` | every logout (0 s offset in 42/42) | **Yes, primary.** Present even in a 2-year-old folder that has no `config-cache.wtf` |
| `cache.md5` | every logout (0-2 s) | Yes |
| `config-cache.wtf` | every logout (0 s) | Yes (missing in one very old folder) |
| `chat-cache.txt`, `click-bindings-cache.txt`, `tts-cache-character.txt` | every logout (0-2 s) | Yes |
| `SavedVariables\*.lua` and the folder itself | every logout (0-1 s) | Yes, as corroboration |
| `macros-cache.txt`, `edit-mode-cache-character.txt`, `flagged-cache-character.txt`, `bindings-cache.wtf`, `cooldownmanager.txt` | only when changed (days to years older than the logout group) | No: too old, and copy tools may write them |
| `*.old` | the previous copy, rotated at logout | No |
| `AddOns.txt` | for every character on the list when the enabled-addon set is changed at character select | **Never** |

`AddOns.txt` proof (LOCAL): on one account all 64 folders' `AddOns.txt` share one 5-second
window on one day; on the other, clusters of 48, 29, 29 and 16 folders on four days. No
logout-group file shows any such cluster (none of `config-cache.wtf`, `layout-local.txt`,
`macros-cache.txt`, `edit-mode-cache-character.txt` has 3+ characters in one 5 s window).

### 2.2 Candidate rules on the local data

Buckets from 2026-12-09: in the last 30 days / 30 days to 1 year / older / no logout files
("not played here").

| Account (folders) | newest of everything | newest except `AddOns.txt` | `layout-local.txt` | `config-cache.wtf` | `cache.md5` | `AddOns.txt` only |
|---|---|---|---|---|---|---|
| Retail A (64) | 64 / 0 / 0 / 0 | 2 / 4 / 0 / 58 | 2 / 4 / 0 / 58 | 2 / 4 / 0 / 58 | 2 / 4 / 0 / 58 | 64 / 0 / 0 / 0 |
| Retail B (140) | 3 / 68 / 69 / 0 | 3 / 25 / 8 / 104 | 3 / 25 / 8 / 104 | 3 / 25 / 7 / 105 | 3 / 25 / 8 / 104 | 0 / 71 / 68 / 1 |
| Forever A (2) | 2 / 0 / 0 / 0 | 1 / 0 / 0 / 1 | 1 / 0 / 0 / 1 | same | same | 2 / 0 / 0 / 0 |
| Forever B (3) | 3 / 0 / 0 / 0 | 2 / 0 / 0 / 1 | 2 / 0 / 0 / 1 | same | same | 3 / 0 / 0 / 0 |
| Beta (1) | 0 / 0 / 1 / 0 | 0 / 0 / 1 / 0 | same | same | same | same |

Cross-check (LOCAL): SavedInstances' own `LastSeen` (an addon's record, shared by all
licences here) puts 5 characters in the last 30 days; the recommended rule finds 2 + 3 = 5.

### 2.3 Recommended rule

1. Take the newest mtime of the logout group that exists: `layout-local.txt`,
   `cache.md5`, `config-cache.wtf`, `chat-cache.txt`, `click-bindings-cache.txt`,
   `tts-cache-character.txt`. Ignore `AddOns.txt`, `.old`, and the only-when-changed
   files. Do not read into `SavedVariables` unless the group is empty (cheaper, and the
   group already covers it).
2. **None present** → "Not played on this PC" (sort last, no date).
3. **Bulk reset check:** if 3 or more characters of one account have their logout-group
   time within the same 5 seconds, treat those times as copied or restored, not played:
   show "Unknown" for them and say so once on the account. Real logouts are at least
   seconds apart, because one client logs out one character at a time.
4. A date in the future (clock change, file from another PC) → "Unknown".

Show relative times ("Today", "3 days ago", "Last year") from this value; sort accounts'
characters newest first.

### 2.4 Things that could reset times in bulk

- **The owner's copy script** (`WoW_Master_Tool.ps1`, read-only check, LOCAL) copies only
  account-level files (`bindings-cache.wtf`, `macros-cache.txt`,
  `edit-mode-cache-account.txt`, `flagged-cache-account.txt`, `config-cache.wtf`, and the
  two `wowlabs` files) with `Copy-Item`. It never touches character folders. Windows file
  copy keeps the source's last-write time (UNVERIFIED for every copy method).
- **Backups:** the install has a `WTF.7z` backup. 7-Zip restores keep stored mtimes by
  default (UNVERIFIED); a tool or cloud sync that does not would set every file to the
  restore time. Rule 3 catches that.
- **Linkstone itself** must never write into character folders (it does not, per
  `DESIGN.md`), or it would corrupt this signal.

## 3. Where a character lives

### 3.1 Retail

- Realm folders are the realm's **display name**, with spaces, apostrophes and accented
  letters (LOCAL: 43 realm folders, 15 with spaces, 3 with apostrophes, 3 with accented
  letters, e.g. a French and an Italian realm). Not the normalised name ("Area 52" keeps
  its space).
- Seen locally, one folder named like a generic server label with a number
  (`EU <letters> Realm <number>`), one character, last played about 21 months ago;
  probably a temporary event realm such as Plunderstorm (UNVERIFIED). Show it as written.
- Test realms use their realm name, e.g. `Test Server (US PVE)` in older guides (SOURCE:
  https://warcraft.wiki.gg/wiki/MigrateWTFscript, page marked outdated). The local beta
  uses a four-word realm name with spaces (LOCAL).
- **Transfers and renames:** the client does not move folders. After a realm transfer or
  rename the character gets a new folder and the old one stays; players move files by hand
  (SOURCE: the Migrate WTF script page above; https://us.forums.blizzard.com/en/wow/t/2386497
  "copy into that folder instead"). So one character can appear twice, under old and new
  realm or name. Connected realms keep their own names, so no folder change (UNVERIFIED).
- **Localised names:** EU realms keep their own language's name on an English client
  (LOCAL: French, German and Italian names). Whether Russian realms appear in Cyrillic and
  whether a client's locale changes any folder name: UNVERIFIED. Treat folder names as
  opaque Unicode, display them as is.

### 3.2 Classic, Classic Era, Anniversary, MoP Classic

Same layout as Retail: `WTF\Account\<account>\<Realm Name>\<Character>\`, realm display
name (SOURCE: https://warcraft.wiki.gg/wiki/Saved_variables and the Migrate WTF page;
not checked locally, these versions have no `WTF` here). Era realm consolidations and the
Anniversary realm moves (2026-01-13) would leave the old realm folder behind (UNVERIFIED,
by the rule above).

### 3.3 WoW: Forever

- Folder under the account is a **number**: `93` here (both accounts, created on launch
  day 2026-11-05, LOCAL); `91` on a US PvE player's install, where `GetRealmName()`
  returned "CAMWOW US2 Realm 7 PvE" (SOURCE:
  https://github.com/thechainercygnus/character-planner/issues/177); `70` on the beta
  (SOURCE: https://us.forums.blizzard.com/en/wow/t/2386497). One beta report also had a
  second, named folder ("Classic Beta PvE 2") holding only `AddOns.txt` per character
  (SOURCE:
  https://eu.forums.blizzard.com/en/blizzard/t/classic-forever-beta-savedvariables-are-written-on-logoutreload-but-not-loaded-back-%E2%80%93-every-addon-loses-its-settings/17983).
- **What the number is:** most likely the server-side realm ID of the ruleset's home realm
  in that region (EU PvP = 93 here, US PvE = 91). It is **not** in the client's data
  tables: absent from `Cfg_SuperDistrict`, `Cfg_Categories`, `Cfg_Regions`, `Cfg_Configs`;
  there is no `Cfg_Realms` table for the Forever build (SOURCE: wago.tools DB2 for
  1.60.1.71309, e.g. https://wago.tools/db2/Cfg_SuperDistrict?build=1.60.1.71309). Nothing
  in `_forever_\WTF`, `_forever_\Cache` or `.build.info` names it (LOCAL). Since the
  2026-11-20 hotfix the game hides realm names and IDs from addons on Forever ("empty
  string or zero"), and realm IDs inside GUIDs are scrambled (SOURCE:
  https://kami-labs.fr/en/wow-forever/layer-swap-addons-de-couche-wow-forever/). The
  folder predates that hotfix. Blizzard's web Game Data API needs an API key and network,
  so it is out for an offline tool; whether it lists Forever realms is UNVERIFIED.
- **The ruleset, from the game's own file (LOCAL + SOURCE):** each Forever line of
  `<account>\character-list-order.txt` starts with a number (here `136`). That matches
  `Cfg_SuperDistrict.ContentSetID`, which links to `AvailableSuperDistrict.DisplayName`:

  | First column (ContentSetID) | SuperDistrict | Ruleset name in game data | Show as |
  |---|---|---|---|
  | 136 | 1 (also 14, no display row) | PvP | PvP |
  | 137 | 2 | Normal | PvE |
  | 138 | 3 | Roleplay | RP |
  | 139 | 15 | Roleplay PvP | RP-PvP |
  | 140 | 4 | Hardcore | Hardcore |
  | 156 | 7 | CN Beta Event | (ignore) |
  | other | | | "Ruleset unknown" |

  Local evidence: both accounts have only `136`, and one character is known to be on PvP.
  Retail lines have `0` there. Confidence: medium (one ruleset seen locally). The lines
  carry a character GUID, not a name, so a ruleset can be tied to the numeric folder only
  when an account has one numeric folder and one ruleset value; otherwise show the folder
  as "Ruleset unknown".
- **Shipping the mapping:** ship the small table above (from DB2, dated, with the build),
  plus a learned folder-number map filled when an account is unambiguous (`93` → EU PvP
  here). Refresh it from wago.tools at release time, not at runtime. Stability: the
  ContentSet and SuperDistrict IDs come from game data and have been stable from build
  1.60.1.69876 (the column names say so) to 71309; a new ruleset (Hardcore went live
  "after launch") adds rows (UNVERIFIED beyond that).
- **Unknown ID:** show "WoW: Forever, ruleset unknown" and the number small ("server 93"),
  never a guessed name.
- **Not for good:** game data allows Normal ↔ Roleplay transfers, and Hardcore → PvP,
  Normal, Roleplay or RP-PvP (after death) (SOURCE: wago.tools `SuperDistrictTransfer`;
  Blizzard: https://news.blizzard.com/en-us/article/24302070/). After a transfer the
  character would get a folder under the other number and the old folder stays
  (UNVERIFIED).

## 4. Character folder names

- Retail: the name as shown, first letter capital (LOCAL: 204 folders, all plain ASCII
  letters here; no hyphens, no spaces). Names with accented letters are stored as those
  letters (NTFS is Unicode; UNVERIFIED locally, none present). Read with `read_dir` as
  `OsString`, convert with `to_string_lossy`, never re-encode; Unicode normalisation form
  (NFC/NFD) on Mac is UNVERIFIED.
- Forever: `First-Surname` (LOCAL: all 5 folders). Display with a space. A hyphen is never
  a realm separator there. An earlier note that folders were keyed by first name only is
  wrong for live (LOCAL).
- **Folders stay for ever.** Deleted, renamed, transferred and boosted-then-moved
  characters leave their folder (LOCAL: 140 folders against 29 characters on the list;
  SOURCE for transfers above). So "characters" means "character folders on this PC".
- **Current roster, two signals (LOCAL):**
  1. `character-list-order.txt` (account folder): `Version: 2`, then one line per
     character on the account the last time character select was shown on this PC:
     `<group> <serverId>-<GUID hex> <order>`. Line count matched exactly: 64 for the
     64-folder account, 29 for the 140-folder one, 19 for an account with no character
     folders. Names are not in it, and its server IDs do not map 1:1 to realm folders (31
     IDs vs 38 realm folders), so use only the count.
  2. The newest `AddOns.txt` bulk cluster (section 2.1) touches exactly the characters on
     the list at that moment: 64 of 64, and 29 of 140 (matching the list count above).
     Characters outside the newest cluster are probably gone or moved; characters created
     after it are missing from it, so this is a hint, not proof.
- **How to say it:** "29 characters" from the list when present; folder-only extras under
  a collapsed "Older characters on this PC (111)" with the line "Characters you've
  deleted, renamed or moved can still have a folder here." Never "deleted".

## 5. Class, level, race, faction

**Not stored by the game outside addon data** (LOCAL): `WTF\SavedVariables\
Blizzard_GlueSavedVariables.lua` holds three UI flags; `character-list-order.txt` holds
GUIDs; `config-cache.wtf` (account and character) holds settings only; `Config.wtf` has
`lastCharacterIndex` and `accountList`, no character data.

Addons that store class per character (account `SavedVariables`):

| Addon (file) | Key path | Fields | Local |
|---|---|---|---|
| Syndicator, required by Baganator (`Syndicator.lua`) | `SYNDICATOR_DATA.Characters["<Name>-<RealmNormalized>"].details` | `className` (token, e.g. `"WARRIOR"`), `class` (ID), `race`, `faction`, `realm`, `realmNormalized`, `character`, `guild`; **no level** | 59 retail, 2 Forever (key `"<First Surname>-<realm>"`); file 1.6 MB |
| ElvUI (`ElvUI.lua`) | `ElvDB.class[<realm>][<name>]` | class token; also `ElvDB.faction`, `ElvDB.gold` | 59 characters, 24 realms |
| SavedInstances (`SavedInstances.lua`) | `SavedInstancesDB.Toons["<Name> - <Realm>"]` | `Class` (token), `Level`, `Race`, `Faction`, `LastSeen` (Unix time), `GUID` | 20 characters |
| DataStore / Altoholic (`DataStore_Characters.lua`) | UNVERIFIED (not installed here) | | |

- **Reliability:** good when present, but only for characters logged in since the addon
  was installed, and the format can change with any addon update. Account-wide files can
  list characters from **other licences** when `SavedVariables` is shared (as on this PC,
  by junction), so match by realm + name against this account's folders and ignore the
  rest. Realm keys differ (display name vs normalised without spaces); normalise both
  sides by removing spaces and apostrophes for the match.
- **How common:** Baganator/Syndicator and ElvUI are among the most-installed UI addons;
  exact shares UNVERIFIED.
- **Reading safely in Rust:** never execute the Lua. These files are machine-written
  literal assignments (`NAME = { ["key"] = value, ... }`): a small hand-written reader
  for strings, numbers, booleans, nil and nested tables, with a size cap (say 32 MB), a
  depth cap and a time cap, reading only the wanted top-level global and skipping the
  rest. A parser crate such as `full_moon` also works but parses the whole file into a
  syntax tree (version and speed UNVERIFIED). Treat every value as untrusted text.
- **Cost:** one optional module, a few hundred lines plus tests, about 10-50 ms per
  account on this PC's file sizes (UNVERIFIED). Colours come from a shipped table of the
  13 class tokens. Fall back to no colour, never a guessed one.

## 6. Recognising an account

- **Licence names (LOCAL + SOURCE):** `SET accountList "!LEGACY|WoW2|WoW3|..."` sits in
  `Config.wtf` or the other `Config*.wtf` files in `WTF` (here only in the five extra
  configs, not the main one). Pipe-separated, `!` marks the last-chosen one. Folders are
  `<Battle.net account number>#<n>` and map to `WoW<n>`; an account merged from a
  pre-Battle.net login keeps its old name in capitals as the folder and shows that name
  in place of `WoW1` (SOURCE: https://www.wowhead.com/guide=934; LOCAL: the list had the
  legacy name plus `WoW2`-`WoW7`, matching folders `#2`-`#7` and the legacy folder). A
  folder with a **different number before the `#`** is another Battle.net login; its
  `WoW1` is a different licence. Never show the number itself.
- **Last character logged in:** the character whose logout-group time is newest in that
  account. `lastCharacterIndex` in `Config*.wtf` is a position in a list, per config
  file, not per account: don't use it.
- **Character-select order:** `character-list-order.txt` gives order by GUID only; not
  usable without names. Sort by last played instead.
- **Counts:** "29 characters" (from the list) is a good one-line identity next to the top
  three recently played names.
- Account folders with no character folders and no list file: "No characters played on
  this PC".

## 7. Data model

Per account:

| Field | Derived from | Reliability | When missing |
|---|---|---|---|
| `folder` | account folder name | exact | |
| `licence_label` | `accountList` entry matched to `#<n>` or legacy name | high | `WoW<n>` from the folder, or the legacy name |
| `login_group` | prefix before `#` (hashed, never shown) | exact | |
| `listed_count` | lines in `character-list-order.txt` | high, as of last character select on this PC | use folder count, say "on this PC" |
| `last_played` | max of its characters' `last_played` | as below | "Not played on this PC" |
| `bulk_reset_suspected` | rule 2.3.3 | heuristic | false |

Per character:

| Field | Derived from | Reliability | When missing |
|---|---|---|---|
| `name` | folder name (Forever: hyphen → space) | exact for the folder | |
| `realm` (Retail, Classic) | parent folder name | exact, may be a pre-transfer name | |
| `forever_server_id` | parent folder number | exact | |
| `ruleset` (Forever) | list file first column → shipped table, only when unambiguous | medium | "Ruleset unknown" |
| `last_played` | newest logout-group mtime | high (LOCAL cross-check 5/5) | "Not played on this PC" |
| `time_trusted` | not in a bulk cluster, not in the future | heuristic | "Unknown" |
| `probably_current` | in the newest `AddOns.txt` cluster | medium hint | not shown |
| `class`, `level`, `race`, `faction` | optional: Syndicator, ElvUI, SavedInstances | good if present | no colour, no level |
