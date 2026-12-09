# Copy options: what each settings file holds and which switches to offer

Written 2026-12-09 as research. **Built since** (commits `1c6581d`, `5c30f4b`,
`7de65ab`): the switches of section 6 (keybinds, macros and HUD layout on; camera,
nameplates, chat options and gameplay options off, merged into the account's own file by
`crates/linkstone-engine/src/settings.rs`), with addon settings as the eighth thing (the
link itself, no switch); the whole-file game settings and chat windows copies are retired.
The four groups stay off by default until an in-game test shows the game accepts a merged
file at login. The third review's merge findings (N3-2 to N3-4) are fixed (`faed082`) and the
fourth review confirmed them closed: a main line in a form the strict parser does not read
(a BOM, extra spaces, a tab, lower-case `set`) is skipped, never treated as missing; a
value holding a quote or a control byte is never written; the composed file is read back
and checked before it replaces anything; a read-only `config-cache.wtf` is left alone with
a note. A main file that is missing or lacks a chosen group asks before the group is
copied (`SettingsLookReset`, `SettingsMissingOnMain`). The group lists in
`settings.rs` match the names in section 6's table, and a test pins each group's size.
Facts marked **(measured)**
come from names and counts taken read-only from a real install (Retail 12.x, nine
accounts; WoW: Forever, two accounts). **(source)** means a primary source listed at the
end, **(report)** a forum or addon page, **(inference)** reasoning not yet checked in game,
**(unverified)** an open question.

## The answer in short

- **Graphics and sound are not in `config-cache.wtf`.** They live in the install-level
  `WTF\Config.wtf`, which every account on that install already shares (unless the player
  starts the game with extra Config files the player made). Linkstone never needs to copy
  them. `config-cache.wtf` at account level holds the account's *options*: camera,
  nameplates, chat options, combat and interface choices, collection filters, and a large
  share of bookkeeping that belongs to that licence alone (tutorials seen, renown last
  seen, Trading Post progress).
- **Stop copying `config-cache.wtf` as a whole file.** Copy chosen groups of settings
  instead: rewrite the other account's file with the main's values for a fixed list of
  names and leave every other line exactly as it was. The file format is one simple line
  per setting, so the merge is small and safe to build; a whole-file copy carries 25 of
  the 111 measured settings that should never travel.
- **Drop the "Chat windows" switch.** The windows, tabs, channels and colours a character
  sees are in that character's own `chat-cache.txt`, which Linkstone does not copy. The
  account-level `chat-cache.txt` the switch looks for does not exist on the measured
  install, and what the account-level `chat-frontend-cache.txt` does is undocumented. Chat
  *options* (style, timestamps, class colours, whisper tabs, bubbles) become their own
  switch, taken from `config-cache.wtf`.
- **Seven switches** (table in section 6): Keybinds, Macros, HUD layout, Camera,
  Nameplates, Chat options, Gameplay options.

## 1. What each file is

### Install level (`<version>\WTF\`)

| File | Holds | Written | Server copy | Copy to another account? |
|---|---|---|---|---|
| `Config.wtf` | Graphics (every `graphics*`, `RAID*` and LOD setting), sound volumes and device, resolution and window, frame-rate caps, text and audio language, mouse speed, camera field of view, some nameplate scales (`nameplateGlobalScale`, the personal resource display), floating combat text, the chosen region, plus a few leftovers the game parks there (`lastRenownForMajorFaction*`, `seen*` popups) **(measured)** | By the client when settings change and at exit **(source: wiki Config.wtf)** | No | Not applicable: it is already shared by every account on the install. Never touch |
| Extra Config files the player made | Copies of `Config.wtf` used with a launch option | By the player | No | Never touch |

So the owner's guess is half right: the file with graphics is `Config.wtf`, at install
level, not any "cache" file. Nameplate *scale* and camera *field of view* are there too,
which is why they already match on every account.

### Account level (`<version>\WTF\Account\<account>\`)

| File | Holds | Server copy and who wins | Whole-file copy safe? |
|---|---|---|---|
| `bindings-cache.wtf` | Account keybinds, `bind <key> <action>` lines (203 lines Retail, 114 Forever) **(measured)** | Yes, `synchronizeBindings` (default 1) **(source)**. A copied file is accepted at that licence's next login and saved to the server when it logs out (owner's long experience; forum threads disagree, no blue post) | Yes. Characters that use their own keybinds are not affected |
| `macros-cache.txt` | General (account) macros, `VER`/`END` blocks **(measured)** | Yes, always (`synchronizeMacros` was removed in 10.2.5) **(source)**. Same experience as keybinds | Yes. Character macros live in character folders |
| `config-cache.wtf` | Account-scoped settings, `SET name "value"` lines; the wiki's CVar list marks these names "Account" scope **(source)**. Only settings changed from default seem to be written (a setting appears on 7 or 8 of 9 accounts) **(inference)** | Yes, `synchronizeConfig` (default 1): "save character- and account-scoped CVars to the server", restored from the server if the file is deleted **(source)**. Which wins against a copied file at login is **not documented or reported**; it is the same sync family as keybinds, so the same behaviour is likely **(inference, unverified)** | Works, but carries per-licence bookkeeping (section 2). Merge chosen groups instead |
| `edit-mode-cache-account.txt` | The account's Edit Mode layouts (layout type "Account"), one encoded line (2,493 bytes Retail, starting `2`; 83 bytes Forever, starting `5`) **(measured)** | Players and addon authors report layouts are stored on the server and follow you between PCs **(report)**; who wins against a copied file is unverified | Yes within one version, with the caveat in section 4 |
| `chat-frontend-cache.txt` | Chat-window blocks in the same shape as a character's `chat-cache.txt` (`CHANNELS`, `ZONECHANNELS`, `MESSAGES`, `COLOR`, `SHOWN`, `LOCKED`, `END`), 326 lines Retail, empty on Forever **(measured)**. No public source names it **(unverified)**; "frontend" is Blizzard's word for the login screens, so it may be the chat layout used before a character is chosen or a template for new characters **(inference)** | `synchronizeChatFrames` (default 1) exists **(source)**; whether it covers this file is unknown | Unknown effect. Do not offer until tested |
| `flagged-cache-account.txt` | One encoded line of flags (1,501 bytes Retail, 2 bytes Forever) **(measured)**; tutorial and "seen" flags **(inference)** | Likely | Never: belongs to the licence |
| `tts-cache-account.txt` | Text-to-speech voice settings, 8 short lines, identical on both versions measured (so probably defaults) **(measured)** | Likely | Do not offer: rarely changed, accessibility users set it once |
| `bindings-wowlabs-cache.wtf`, `config-wowlabs-cache.wtf` | Keybinds and settings for the event game mode (Plunderstorm); Retail only **(measured)** | Likely | Do not offer: only matters during an event |
| `cache.md5` | Small binary, said to be the sync hashes | n/a | Never touch: the game rebuilds it |

### Character level (`...\<account>\<realm>\<character>\`)

Linkstone does not copy into character folders. Listed so the switches can say what they
do *not* cover. Counts are from 204 Retail character folders (41 of them played on this
PC) and 5 Forever ones **(measured)**.

| File | Holds | Note |
|---|---|---|
| `config-cache.wtf` | Character-scoped settings (41) | Not copied |
| `bindings-cache.wtf` | Only for characters set to "character specific keybindings" (2) | These characters ignore the account keybinds |
| `macros-cache.txt` | Character macros tab (24) | Untouched by the Macros switch |
| `chat-cache.txt` | That character's chat windows, tabs, channels and colours (41) | This is what players mean by "chat windows" |
| `edit-mode-cache-character.txt` | Character-only Edit Mode layouts and which layout the character uses **(inference from the API: a layout list with one `activeLayout`)** (41) | See section 4 |
| `click-bindings-cache.txt` | Click casting (41) | Later, as a character copy |
| `cooldownmanager.txt` | Cooldown Manager layouts (20); Retail only | Later, as a character copy |
| `layout-local.txt`, `AddOns.txt` | Moved frames; which addons are on | Later, as a character copy |
| `flagged-cache-character.txt`, `tts-cache-character.txt`, `cache.md5` | Per-character flags, voice, hashes | Never |
| `*.old` | The game's previous copy of the file above | Never |

## 2. What is inside the account `config-cache.wtf`

Retail: 111 setting names across the nine accounts **(measured)**, sorted here:

| Group | Count | Notable names |
|---|---|---|
| Camera | 12 | `cameraDistanceMaxZoomFactor` (max zoom out), `cameraSmoothStyle` (camera follow), `CameraKeepCharacterCentered`, the four yaw and pitch speeds (`cameraYawMoveSpeed`, `cameraPitchMoveSpeed`, `cameraYawSmoothSpeed`, `cameraPitchSmoothSpeed`), saved view distances `cameraDistanceA/E`, `cameraPitchA/E`, `cameraYawA` |
| Nameplates | 18 | `nameplateShowAll`, `nameplateShowFriendlyPlayers`, `nameplateShowOnlyNameForFriendlyPlayerUnits`, `nameplateShowEnemyMinions`, `nameplateShowEnemyGuardians`, `nameplateShowEnemyTotems`, `nameplateSize`, `nameplateStackingTypes` (stacking or overlapping), `nameplateEnemyPlayerAuraDisplay`, `nameplateShowOffscreen`, `nameplateTargetRadialPosition`, `nameplateUseClassColorForFriendlyPlayerUnitNames`, the six `UnitName*` name display options (`UnitNameOwn`, `UnitNameNPC`, `UnitNameHostleNPC` as the game spells it, `UnitNameInteractiveNPC`, `UnitNameFriendlySpecialNPCName`, `UnitNameGuildTitle`) |
| Chat options | 9 | `chatStyle` (IM or classic), `whisperMode` (new tab or inline), `showTimestamps`, `colorChatNamesByClass`, `chatBubblesParty`, `wholeChatWindowClickable`, `profanityFilter`, the two toast options (`showToastFriendRequest`, `showToastWindow`) |
| Combat and targeting | 13 | `SpellQueueWindow`, `ActionButtonUseKeyDown`, `autoLootDefault`, `interactOnLeftClick`, `deselectOnClick`, `showTargetOfTarget`, `threatShowNumeric`, `spellActivationOverlayOpacity`, `Outline`, `ShowQuestUnitCircles`, the three `encounterTimeline*` options |
| Interface behaviour | 10 | `statusTextDisplay`, `xpBarText`, `tooltipShowAuraSpellIDs`, the clock (`timeMgrUseLocalTime`, `timeMgrUseMilitaryTime`; the third measured name, `timeMgrAlarmTime`, is a personal alarm and is never copied), `spellBookMinimize`, the two professions "best quality reagents" options (`professionsAllocateBestQualityReagents`, `professionsAllocateBestQualityReagentsCustomer`), `AllowDangerousScripts` (the warning shown before a `/run` script) |
| Accessibility | 4 | `ShakeStrengthCamera`, `ShakeStrengthUI` (motion sickness), `playerColorOverrides` (custom colours), `WorldTextMinSize` |
| Social | 3 | `guildShowOffline`, `autojoinBGVoice`, `VoiceCommunicationMode` |
| Collection and journal filters | 17 | Mount, pet, toy, heirloom, wardrobe and transmog filters, `petJournalSort`, Group Finder filters and search languages, `serviceTypeFilter` |
| **Must not travel** (seen, done, progress, last selected, per licence) | 25 | `flaggedTutorials`, `showTutorials`, `showNPETutorials`, `closedInfoFramesAccountWide`, `talentPointsSpent`, `accountNeedsTurnStrafeDialog`, `actionedAdventureJournalEntries`, `addFriendInfoShown`, `pendingInviteInfoShown`, `seenRegionalChatDisabled`, `showCreateCharacterRealmConfirmDialog`, `majorFactionRenownMap`, `lastRenownForDelvesSeason`, `lastSelectedTieredEntranceTier`, `lastLockedTieredEntranceCompanionAbilities`, the three `perksActivities*` (Trading Post), `petJournalTab`, `petJournalFilterVersion`, `lfgListAdvancedFiltersVersion`, `lfgListAdvancedFilterRemovedActivities`, `auctionHouseDurationDropdown`, `professionsOrderRecipientDropdown`, `playerIdentityDefaultChoices` |

Forever has 28 names across its two accounts **(measured)**. Most are the Retail names; the
Forever-only ones sort as: `cameraView` (camera), `nameplateShowEnemies` (nameplates),
`combinedBags`, `showKeyring`, `ShowAllSpellRanks`, `outlineModeShowLootEffectWhenDisabled`
(gameplay), `disableSuggestedLevelActivityFilter` (filters). One group list by name serves
every version: a name a version lacks is simply not there to copy.

### What goes wrong if the "must not travel" entries are copied

None of these hold real progress; the server keeps that. They are the client's memory of
what this licence has seen and chosen, so copying them is mostly noise, but noise the
player sees and that is then saved to that licence's server copy at logout **(inference)**:

- Tutorials and help tips are marked seen (or unseen) on a licence that has not seen them.
- Renown and Delves "last seen" values belong to the main: the other licence may replay
  or miss "renown increased" and new-tier notices.
- Trading Post activity progress shown before the server refreshes it is the main's.
- The talent "spend your points" prompt, journal pop-ups, the turn and strafe keybind
  notice and the "add friend" help are decided by the main's history.
- `AllowDangerousScripts` turns off the script warning on every account at once.
- Filter "version" names reset or skip the game's own filter migration.

### Whole file or merge: recommendation

**Merge chosen groups.** Reasons:

- **Benefit:** the player picks Camera without also getting the main's chat style, and no
  per-licence bookkeeping ever travels. "What this account loses" becomes a short list of
  named settings, not "all your game settings".
- **Cost is small:** the format is plain text, one `SET name "value"` per line (measured on
  the event-mode settings file; the same writer as `Config.wtf`). The merge is a few
  hundred lines of Rust plus tests, and it reuses the existing temp, verify and rename
  path and the whole-file backup, so undo stays a whole-file restore.
- **New settings each patch:** with an allowlist they are never copied, which is the safe
  failure. A patch adding a camera setting means that setting is not shared until the list
  is updated; nothing breaks. A whole-file copy would carry every new flag blindly.
- **The client rewrites the file at logout** from what it loaded, so a merged file is
  rewritten in the game's own order with the merged values. That is fine. A merge done
  while that account is logged in is lost at its logout, exactly as for a whole-file copy;
  the existing "game is running" check covers both.
- **Server copy:** if the server were to win over a changed local file, both approaches
  fail the same way. The in-game test below settles it for both.

**How to parse and write `config-cache.wtf` safely**

1. Read the bytes. Do not decode the file as text for writing; only setting names need
   comparing, and they are ASCII.
2. Line endings: split on `\n`; a line keeps its own trailing `\r` if it had one. Remember
   whether the file ended with a newline. New lines take the ending most used in the
   target file (CRLF if the file has none yet).
3. A **setting line** is exactly `SET` + one space + a name (`[A-Za-z0-9_]+`) + one space +
   `"` + value + `"`, then the optional `\r`. The value is everything between the first
   `"` after the name and the last `"` on the line; never unescape or re-quote it.
4. Everything else (blank lines, any other verb, comments, a `SET` line that does not fit
   step 3) is an **unknown line**: kept byte for byte in its place, never moved, never
   removed. If an unknown line starts with `SET` and a name from the chosen groups, that
   name is skipped for this account and reported ("left as it was").
5. Names compare without regard to case (the game treats setting names that way); the
   target keeps its own spelling.
6. For each name in the chosen groups:
   - main has a setting line, target has one: replace the target's line in place with the
     main's line bytes (with the target's line ending);
   - main has one, target has none: append the main's line at the end;
   - main has none, target has one: remove the target's line, so the account goes back to
     the game's default, as the main has **(inference that a missing line means
     default; check in the test below)**;
   - neither: nothing.
7. A name that appears more than once in either file: skip it for that account and
   report it. Never guess which copy the game uses.
8. A malformed line in the **main's** file: that name is not copied anywhere.
9. Result identical to the target's bytes: write nothing. Running the merge twice gives
   the same bytes.
10. Write through the existing copy path: full original into the restore point, new
    content to a temp file, verify, rename into place. The backup is the whole original
    file, so "bring back" needs no merge logic.
11. The group lists are data in the app (one list per group, names only), reviewed each
    major patch against a fresh measurement like the one this document used.

**In-game test before the switches default on** (one account, Retail and Forever): change
max camera zoom on the main, merge Camera to a second licence that has logged in before,
log in on it and check the zoom, log out, log back in and check again; also check a
setting the main has at default comes back as default. Then the same for keybinds on a
licence never logged in on this PC.

## 3. Chat

- **In `config-cache.wtf` (account):** chat *options*: IM or classic style, new whisper
  tab or inline, timestamps, class-coloured names, party bubbles, whole-window clicking,
  profanity filter. Shared by every character on the account. These are worth a switch.
- **In `chat-cache.txt` (character):** the actual windows and tabs, which message types and
  channels each tab shows, colours, locked and shown state. Each character has its own;
  this is what "Chat windows" sounds like to a player. Linkstone does not copy into
  character folders, so it cannot deliver this today.
- **In `chat-frontend-cache.txt` (account):** the same window format, purpose undocumented
  (section 1). Copying it may change nothing a player sees on existing characters
  **(unverified)**.
- **The current switch** copies `chat-cache.txt` at account level (no such file was found
  on the measured install, so that half copies nothing) and `chat-frontend-cache.txt`
  (unknown effect).

**Recommendation:** remove "Chat windows". Add "Chat options" (the 9 chat settings, merged).
Revisit chat windows when character copies arrive; test `chat-frontend-cache.txt` then
(copy it to a test licence, create a new character, see whether its windows match).

## 4. Other files

| File | Decision | Reason |
|---|---|---|
| `edit-mode-cache-account.txt` | **Offer** (HUD layout) | Copies the account layouts. Each character remembers which layout it uses in its own character file **(inference from the API's single `activeLayout` per list; players report the choice is per character)**. So a character on an account layout gets the main's version of that layout; a character on a character-only layout or a preset sees no change; the main's character-only layouts do not arrive. The active choice is a position in the list (presets, then account, then character layouts), so if the main has fewer account layouts, a character may land on a different layout or fall back to a preset **(unverified)**. Hence the warning in section 6 |
| `edit-mode-cache-character.txt` | Do not offer (character) | Character-level; revisit with character copies |
| `click-bindings-cache.txt` | Do not offer now | Character-level; good candidate for a later "copy to characters" step |
| `cooldownmanager.txt` | Do not offer now | Character-level and Retail only; the Cooldown Manager also has account and character layout types **(source: UI code)**, so where the account ones live needs checking first |
| `tts-cache-account.txt` | Do not offer | Rarely changed; measured files were identical anyway |
| `flagged-cache-*` | Never touch | Licence's own flags |
| `cache.md5` | Never touch | Game rebuilds it; editing it risks the sync deciding the wrong way |
| `*-wowlabs-cache.wtf` | Do not offer | Event mode only; rarely relevant |
| `Config.wtf` and extra Config files the player made | Never touch | Install-level, already shared |
| Collection and journal filters (in `config-cache.wtf`) | Do not offer | Low value, and two filter "version" names must not travel; a later "Collection filters" switch is possible |

## 5. Differences between versions

| Version | Account files | Notes |
|---|---|---|
| Retail 12.x | All in section 1, plus the event-mode pair **(measured)** | Encounter Timeline, Cooldown Manager and Trading Post settings are Retail-only |
| WoW: Forever 1.60.1 | Same set without the event-mode pair; `chat-frontend-cache.txt` empty **(measured)** | Edit Mode present (modern engine). Its Edit Mode file uses a different format marker (`5`) from Retail (`2`) **(measured)**, so never copy across versions. Fewer account settings (28 names) |
| Classic Era 1.15.9, TBC Anniversary 2.5.6, MoP Classic 5.5.4 | `bindings-cache.wtf`, `macros-cache.txt`, `config-cache.wtf` **(unverified on an install; long-standing on Classic per player reports)**. Edit Mode came to all Classic clients with the 2026 patches, which "include all Modern changes up to 12.0.7" **(source: wiki TOC page, via the Toolkit's flavour notes)**, so `edit-mode-cache-account.txt` is likely **(unverified)** | Many Retail setting names do not exist; the allowlist simply finds fewer. Show the HUD layout switch only when the main has the file |
| Test realms (PTR) and beta | Separate version folders and separate server copies | Treat as their own version. Never copy to or from Retail. Test realm accounts are rebuilt from the live account when copied over, which can overwrite settings **(report)** |

No version is documented as breaking when a same-version file is copied. The one known
trap is crossing versions, which Linkstone already refuses.

## 6. Switches to build

Shown per version only when the main has the file (or at least one setting of the group).

| Switch | Hint | Behind it | Default | Versions | Warning |
|---|---|---|---|---|---|
| Keybinds | Your main's keybinds | `bindings-cache.wtf` (whole file) | On | All | "Characters set to use their own keybinds keep them." (existing text) |
| Macros | General macros, not character macros | `macros-cache.txt` (whole file) | On | All | None |
| HUD layout | Your main's Edit Mode layouts | `edit-mode-cache-account.txt` (whole file) | On | Retail, Forever, Classic if present | "Characters keep the layout they chose. Layouts saved for one character aren't copied." |
| Camera | Zoom distance, camera follow, turn speed | Camera group (12 Retail names, plus `cameraView`) | Off until the in-game test, then on | All | None |
| Nameplates | Which nameplates show, size, stacking, names | Nameplates group (18, plus `nameplateShowEnemies`) | Off until tested, then on | All | "Nameplate scale is already the same on every account." (as the hint's second line, optional) |
| Chat options | Chat style, timestamps, class colours, whisper tabs | Chat group (9) | Off | All | "Chat windows and tabs are set per character and aren't copied." |
| Gameplay options | Combat, targeting, interface and accessibility choices | Combat and targeting (13), interface behaviour (9, without `AllowDangerousScripts`), accessibility (4), social (3), Forever extras | Off | All | None |

`AllowDangerousScripts` and the 25 "must not travel" names are in no group, so never copied.

**Changes to today's switches**

| Today | Change | What an account loses (kept in its backup) |
|---|---|---|
| Keybinds | Keep | Its own account keybinds |
| Macros | Keep, hint added | Its own general macros |
| HUD layout | Keep, warning added | Its own account Edit Mode layouts |
| Game settings | **Split** into Camera, Nameplates, Chat options, Gameplay options, each a merge | Only the named settings in the switches turned on; everything else in its file stays its own |
| Chat windows | **Remove** (and its two `CopyFile` entries); options move to Chat options | Nothing any more |

**When it takes effect** (one sentence for the app):
"Copied settings take effect the next time you log in on that account; log out normally
so the game keeps them."

## 7. Independent check (2026-12-09)

The owner asked for a second look, by someone who did not trust this document, at whether
each thing Linkstone links or copies really works on another account. It used this
project's docs and public sources only (no game folder was read). Its result stands over
the sections above wherever they say more.

**Nothing tied to the account a file came from was found inside the files** (no account
name, licence or character identifier in keybinds, macros or the layout structure, as far
as sources and this project's own measurements show). What is not established is the
other half: **whether the game keeps a file Linkstone has put there**, because each of
these also has a copy on Blizzard's servers per licence and nothing official says which
side wins at login.

| Thing | Works on another account? | What is not known |
|---|---|---|
| Addon settings (the link) | Yes, with a caveat | Each client loads at login and writes at logout or `/reload`. With two clients open the last save wins and the other's changes are lost (one forum report of exactly that). Per-character addon data and which addons are switched on stay per account. How particular addons behave when two accounts use one file (gold and alt trackers above all) is unknown |
| Keybinds | Content yes; whether it sticks is unknown | One player report of success, one guide saying edited files were kept. Neither covers a licence whose server copy is newer (an account not played on this PC for a while) |
| Macros | Unknown | The only reports found on the point are of the server's older copy overwriting a changed file at the loading screen (2019, and 2025 with every sync setting off). Action-bar buttons find a macro by the number stored in the file, so after a copy a button on the other account can point at a different macro or go blank |
| HUD layout | Unknown | Blizzard's interface code lists account layouts before character layouts and numbers them together, so a different number of account layouts can move a character onto another layout. That characters keep the layout they chose is therefore not established |
| Camera, nameplates, chat, gameplay | Unknown | Nothing shows the game accepts an edited account settings file over the server copy. They stay off by default |

**Where this document and the app said more than the evidence supports:**

- "Accepted at next login" for keybinds and macros was tagged as tested; it is the owner's
  experience on his own accounts (`RESEARCH.md` is corrected; CP-06 already said unverified).
- Macros "same experience as keybinds", whole-file copy "Yes", no warning (sections 1 and 6).
- "A character on a character-only layout or a preset sees no change" (section 4).
- "Same sync family as keybinds, so the same behaviour is likely" for the game options:
  the keybind behaviour is itself not established.
- "Keeping one `.bak`" and "whole file at a time" for addon settings are not in the page
  cited for them.
- App text that states these flatly: `hudLayout`, `tipLogIn`, the playing-two-at-once tip
  and `gameOptionsHint` in `src/text/en.ts`. Rewording waits for the owner and the in-game
  tests.

**Missed here before:** `cache.md5` (the game's own record of a synced file, which
Linkstone does not change; what the client does on a mismatch is undocumented); a public,
reverse-engineered list of every synced file type, which includes the account Edit Mode
cache and `chat-frontend-cache.txt`; macro numbers on action bars; the stale-licence case;
what happens when two clients write the same addon file at the same moment.

Only the game can settle these. The tests are in `HANDOFF.md` ("In-game tests for what is
copied").

## Sources

Primary:

- https://warcraft.wiki.gg/wiki/CVar_synchronizeConfig
- https://warcraft.wiki.gg/wiki/CVar_synchronizeSettings ,
  https://warcraft.wiki.gg/wiki/CVar_synchronizeMacros
- https://warcraft.wiki.gg/wiki/Console_variables/Complete_list (scopes and defaults of
  `synchronizeBindings`, `synchronizeChatFrames`, `synchronizeConfig`, and of the
  account settings named above)
- https://warcraft.wiki.gg/wiki/Config.wtf , https://warcraft.wiki.gg/wiki/Config-cache.wtf
  (the latter last edited 2010)
- https://warcraft.wiki.gg/wiki/Structure_EditModeLayouts (layout types Preset, Account,
  Character, Override; one `activeLayout`)
- Blizzard interface source, https://github.com/Gethe/wow-ui-source (`live`):
  `Blizzard_APIDocumentationGenerated/EditModeManagerDocumentation.lua`,
  `Blizzard_EditMode/Shared/EditModeManager.lua` and `EditModeDialogs.lua` (account and
  character layouts), `Blizzard_CooldownViewer/CooldownViewerSettings.lua` (character
  layout type), `Blizzard_SettingsDefinitions_Frame/Social.lua` (`chatStyle`)
- https://warcraft.wiki.gg/wiki/TOC_format (Classic clients include modern changes up to
  12.0.7), as summarised in the WoW Toolkit's flavour notes

Supporting (reports, not official):

- https://us.forums.blizzard.com/en/wow/t/feature-request-edit-mode-layout-choice-per-client-installation/1437596
  (layouts believed stored on the server)
- https://www.curseforge.com/wow/addons/account-ui-profiles (character layouts not copied
  between characters), https://www.curseforge.com/wow/addons/devicelayout ,
  https://www.curseforge.com/wow/addons/account-wide-ui (chat windows are per character)
- The owner's long experience of copying keybind and macro files between licences

Measured: the read-only names-and-counts file taken from the owner's install on
2026-12-09; no file contents beyond first words were read.
