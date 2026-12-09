# Linkstone research

Gathered 2026-12-08 for Retail 12.1.x and WoW: Forever 1.60.x on Windows 10; link
algorithm, journal, undo and shipping updated 2026-12-09 to match `FAILURE-MODES.md` and
`ARCHITECTURE.md`. "Tested" means run on a real PC in a throwaway folder; "source" means a
cited page; "unverified" means neither. macOS facts are in `MAC.md`. Every failure case
and its test is in `FAILURE-MODES.md`, which is the authority for them; this file gives
the facts and the normal procedures.

Corrected 2026-12-09 (later) where the build or later research showed a statement wrong;
each correction is marked **Corrected** and says what changed. Character facts (last
played, realms, Forever's playstyles, licence names) are in `CHARACTERS.md`.

## Finding installs

- **Primary: `%ProgramData%\Battle.net\Agent\product.db`** (protobuf). Field 1 is a
  repeated product: 2 = product code, 3.1 = install root, 3.13 = version subfolder,
  4.1.7 = full version, 6 = family (`wow`). WowUp parses it the same way and tries
  `X:\ProgramData` on every drive. (tested, source) On macOS it is
  `/Users/Shared/Battle.net/Agent/product.db` (`MAC.md` section 2).
- **Second opinion: `<root>\.build.info`**, a pipe-separated table with `Active` and
  `Product` columns. A stale copy can still say `Active=1`. (tested)
- **`<root>\_x_\.flavor.info`**: second line is the product code. Proves the version is
  installed, not that Battle.net still manages it. (tested)
- Hints only: the registry value `InstallPath` under
  `HKLM\SOFTWARE\WOW6432Node\Blizzard Entertainment\World of Warcraft` (whichever version
  launched last), Uninstall keys with `--uid=wow*`, `DefaultInstallPath` in
  `%APPDATA%\Battle.net\Battle.net.config`, the path of a running game exe. (tested)
- **A real root** has `.build.info` whose header ends `Product!STRING:0`, plus `Data\` or
  a `_*_` folder. **Installed** = `.flavor.info` names a known code and its exe exists.
  **Live** = installed, and listed in `product.db` or `Active=1` in that root's
  `.build.info`. Installed-but-not-live is an "old install". No `WTF` folder means never
  launched: create nothing. A hand-picked folder may be a root, a version folder or a
  `WTF` folder; walk up to the root.
- **Battle.net mid-update (lead, unverified):** a reverse-engineered `product.db` schema
  has per-product `active_operation` (update, backfill, repair, none), `playable` and
  `update_complete`. Waiting while a version has an active operation, is not playable or
  is not update-complete would answer DESIGN's open question on both platforms. Needs a
  capture of `product.db` during a real update (`MAC.md` section 2). Until then nothing
  blocks on it, and the check after every change catches an update that removed links.

| Code | Folder | Exe | Version |
|---|---|---|---|
| `wow` | `_retail_` | `Wow.exe` | Retail |
| `wowt` | `_ptr_` | `WowT.exe` | Retail test realm |
| `wowxptr` | `_xptr_` | `WowT.exe` | Second Retail test realm |
| `wow_beta` | `_beta_` | `WowB.exe` | Retail beta |
| `wowdev` | `_alpha_` | unverified | Retail alpha (instawow's table; not seen on a real install) |
| `wow_classic` | `_classic_` | `WowClassic.exe` | Classic (Mists of Pandaria) |
| `wow_classic_ptr` | `_classic_ptr_` | `WowClassicT.exe` | Classic test realm |
| `wow_classic_era` | `_classic_era_` | `WowClassic.exe` | Classic Era |
| `wow_classic_era_ptr` | `_classic_era_ptr_` | `WowClassicT.exe` | Classic Era test realm |
| `wow_anniversary` | `_anniversary_` | `WowClassic.exe` | Burning Crusade Anniversary |
| `wowf` | `_forever_` | `Wow.exe` | Forever |
| `wow_classic_beta` | `_classic_beta_` | `WowB.exe` (unverified) | Forever test client |
| `wow_classic_titan` | `_classic_titan_` | `WowClassic.exe` | Titan Reforged (China) |

Match exe names case-insensitively; ARM64 builds add `-arm64`. Retail and Forever share
`Wow.exe`, so only the folder tells them apart. The game-running check compares the
running image with the version's exe by file identity (volume serial and file ID), not by
path string, and treats a game-named process whose path can't be read as running
(FAILURE-MODES LK-01, LK-03). (Blizzard's version endpoints, WowUp, instawow)

## The settings folder

`<version>\WTF\Account\<account>\`. Account folders are named `<Battle.net number>#<n>` or
an old login name. `WTF\Account\SavedVariables` is **not** an account: the client creates
it by itself. Treat a folder as an account by its name (`^\d+#\d+$`, or an all-capitals
login name without spaces or dots) and its content; `123#2 - Copy`, `123#2.old` and
`Backup` are not accounts (FAILURE-MODES MA-04). The number before `#` groups accounts by
Battle.net login (MA-01).

| File | Scope | Holds | Share by |
|---|---|---|---|
| `SavedVariables\` | account | addon settings | folder link only |
| `bindings-cache.wtf` | account, character | keybinds | copy |
| `macros-cache.txt` | account, character | macros | copy |
| `edit-mode-cache-account.txt` | account | HUD layouts | copy |
| `config-cache.wtf` | account, character | game settings, also "seen" and progress flags | copy, off by default. **Corrected** (`COPY-OPTIONS.md`): never copied whole; chosen settings groups (camera, nameplates, chat options, gameplay options, off by default) are merged into the account-level file |
| `chat-cache.txt`, `chat-frontend-cache.txt` | character, account | chat windows | copy, off by default. **Corrected:** not copied; chat windows and tabs are per character (`COPY-OPTIONS.md` section 3) |
| `click-bindings-cache.txt`, `cooldownmanager.txt` | character | click casting, Cooldown Manager | copy (character copy, later) |
| `AddOns.txt`, `layout-local.txt` | character | addons on/off, moved frames | copy (later) |
| `cache.md5` | account, character | 240 bytes, said to be sync hashes | never copy, edit or delete; the game rebuilds it |
| `flagged-cache-*`, `*-wowlabs-cache.wtf`, `character-list-order.txt`, `tts-cache-*`, `shop2-pending-orders.txt` | account | private to each licence | never |
| `<version>\WTF\Config.wtf` | install | graphics, sound, chosen licence | never (launcher presets, later) |

- **Copied keybinds and macros** are read at that licence's next login and saved to
  Blizzard's servers when it logs out (the owner's long experience; forum threads
  disagree and there is no official statement). `synchronizeMacros` and
  `synchronizeSettings` were removed in 10.2.5; `synchronizeBindings`,
  `synchronizeConfig` and `synchronizeChatFrames` remain. (That the settings exist:
  source. That a copied file wins over that licence's server copy: the owner's experience
  only, not tested by this project and not confirmed by any source; see `COPY-OPTIONS.md`
  section 7 and FAILURE-MODES CP-06.)
- **Addon settings are written** at logout, quit, disconnect and `/reload`, whole file at
  a time, keeping one `.bak`. A folder link survives this; a link on a single file would
  not, so sharing only some addons is not possible by linking. (source, inference)
- **Two clients at once:** each loads the shared files at login and rewrites them when it
  saves. The last to save wins each file. Hits growing databases hardest (auction,
  inventory, collection addons). Change settings on the main; close it last. (inference
  from the write timing)
- **Game updates can remove the links**, leaving empty folders. (player reports since
  8.2.5) A broken link (target gone) is worse: the game cannot save that account's addon
  settings at all and does not say so (FAILURE-MODES EX-05, inference from TESTED E4).
- **Between versions:** never share settings. Sharing `Interface\AddOns` between Retail
  and its test realm is established practice. (wiki)
- **"Last played"** comes only from files the game alone writes (`cache.md5`, character
  folders), never from files Linkstone copied (MA-05). **Corrected** (`CHARACTERS.md`
  section 2): it is the newest of the files the game writes at every logout of that
  character (`layout-local.txt`, `cache.md5`, `config-cache.wtf`, `chat-cache.txt`,
  `click-bindings-cache.txt`, `tts-cache-character.txt`), never `AddOns.txt`, which the
  game writes for every character on the list at once. A folder with only `AddOns.txt` was
  never played on this PC. Forever's character folders sit under a server number, not a
  realm name.

## Links on Windows

- **Use an NTFS junction.** No administrator rights or Developer Mode needed. A directory
  symbolic link needs one or the other. Links Linkstone makes always sit on the same disk
  as their target, so a junction's limits do not matter for them; but **links found on
  disk** (made by the old script, by hand or by other tools) can point at other drives,
  old installs or cloud folders, or be directory symbolic links, chains or loops
  (FAILURE-MODES EX-05, EX-11 to EX-16, EX-24). A junction breaks if the game folder
  moves; the open-time check repairs it. (tested)
- **Create:** build the junction at a temporary name T beside P
  (`SavedVariables.linkstone-<opId>`), verify it, then rename T onto P. Creating T must
  fail if the name exists ("already exists" is never "carry on"). Never set a link in place
  on P: two writers in place both "succeed", and setting a link on an existing link
  silently re-targets it. (TESTED E5, E10; FAILURE-MODES I-5, A-04) The stored target is
  the final path of M (`GetFinalPathNameByHandleW`), never a `subst` letter (FS-06).
- **Remove (only a verified link):** open P with `FILE_FLAG_OPEN_REPARSE_POINT |
  FILE_FLAG_BACKUP_SEMANTICS` and `DELETE`; from that same handle read the tag and target
  and check them against the journal; accept only junction `0xA0000003` (not a volume-root
  target) and directory symbolic link `0xA000000C`; clear read-only on the link object if
  set (a read-only link refuses removal, TESTED E7); delete through the same handle
  (`SetFileInformationByHandle`, `FileDispositionInfo`). Removes only the link, target
  untouched. (TESTED E12; FAILURE-MODES I-7) Never a shell.
- **Identity, not strings:** two paths are the same folder only if opening both gives the
  same volume serial and file ID; string comparison fails on 8.3 names, case, trailing
  backslashes, volume-ID targets and `subst` drives (TESTED E5, E11, E14; I-1).
- **Every component must be real:** walk `<version>`, `WTF`, `Account`, `<account>` one at
  a time without following links. If `<account>` is a link to the main's account folder,
  P *is* M, and a naive move empties the main (TESTED E20; I-2). This is the most
  dangerous case.
- **What deletes the target's files:** listing a link's contents and deleting them
  (`Get-ChildItem <link> | Remove-Item`) did. Deleting the link itself, even with a
  recursive call, removed only the link in the tools tried on the test PC; older
  PowerShell builds are reported to follow it. (tested, source) Linkstone never deletes
  recursively at all.
- **Misleading checks:** a "does this folder exist" check reports true for a broken link
  (TESTED E4), and a recursive listing follows nested links (TESTED E21). Classify by
  reparse data and a following open instead.
- `New-Item -ItemType Junction` in PowerShell 5.1 fails when the target path contains
  `[x]`. (tested) Irrelevant to the app (no shell), relevant to anyone testing by hand.
- Every path given to a raw Win32 call carries the `\\?\` prefix and is built from names as
  enumerated, never trimmed or re-normalised: long paths, trailing dots and spaces, and
  device names like `CON` misbehave otherwise (TESTED E8, E13; I-10).
- Refuse when the volume lacks `FILE_SUPPORTS_REPARSE_POINTS` (exFAT, FAT32), on network
  drives, and inside cloud-synced folders or on cloud placeholders, always judged on the
  **final** path of the version folder (FS-01 to FS-06, FS-14). ReFS only after a
  self-test (FS-02). robocopy follows junctions unless told not to.

### Classifying what is at P

Before each account's step, from fresh handle reads, P is exactly one of K0 absent, K1
real with content, K2 real and empty, K3 shared with the main, K4 shared with another
account, K5 shared with a folder outside, K6 broken, K7 a file, K8 another kind of reparse
point, K9 unreadable. Definitions and detection: FAILURE-MODES section 2. Unknown means
stop, never guess. What each kind leads to:

| Kind | Share does |
|---|---|
| K0 | Create the link directly (no restore point) |
| K1 | Move P into a restore point, then link (EX-07, EX-17 variants) |
| K2 | Move the empty folder into a restore point, then link (EX-06) |
| K3 | Nothing; adopt it with no restore point (EX-01) |
| K4 | Remove the link (old target journalled), link to M (EX-04, EX-11). **Corrected** (as built, K4 and K6): the old link is parked beside P, the new link placed and verified, then the parked one removed |
| K5 | Ask first; if yes, remove the link (target journalled), link to M (EX-16) |
| K6 | Remove the link (target journalled), link to M (EX-05, EX-12) |
| K7 | Move the file into a restore point, then link (EX-14) |
| K8, K9 | Never touched; account Not included with a reason (EX-15, PM-01) |

The main's own folder M must be K1 or K2 and its account folder real; otherwise see
EX-08 and EX-09. An account folder that is itself a link is always left alone.

### Replacing a folder with a link

1. Take the per-install lock (`<version>\Linkstone\lock`). If held: another window is
   working on this version.
2. Walk every component of P and M (I-2). Compare by identity (I-1). Refuse if P resolves
   to M or inside the main's account folder.
3. Classify P (table above).
4. Game closed for that version (by file identity).
5. Journal intent; flush. If the journal can't be written, change nothing.
6. Make the restore point folder and its manifest; journal done.
7. Move P into the restore point: an exclusive, same-volume rename (`MoveFileExW` with
   write-through, without replace or copy-allowed). Journal. Access denied here is handled
   as in "A file is in use" below.
8. Create the link at T; journal. Rename T onto P; journal.
9. Verify: P's identity equals M's, and it lists. Journal `verified`.
10. Check the game again for that version.
11. On any failure, recovery follows the rule **before the link is in place, put back;
    once it is in place, finish** (journal section below).

Never merge differing content. One side wins; the other is kept in a restore point.

### A file is in use

Error 5 (access denied) on the rename is not one error: it is returned for a file open
inside P, a subfolder held open, a process whose working folder is inside P, and a real
permission problem; a handle on P itself without delete-sharing gives 32 instead (TESTED
E1, E2, E3, E9, E22). So (FAILURE-MODES PM-01):

1. Retry for up to 3 seconds with backoff (TESTED E16: a reader that let go after 0.4 s).
2. Ask Restart Manager which programs hold files under P; it names a holding process but
   sees neither folder handles nor working folders (TESTED).
3. Probe permission: open P for `DELETE` with full sharing, and the parent for
   `FILE_DELETE_CHILD`. Both fail with 5: a permission problem. Otherwise: something has it
   open.
4. Leave the account exactly as it was and show one of three messages (named program,
   unnamed holder, permission; DESIGN "Messages").

Never take ownership, change ACLs or clear attributes on anything but a verified link or a
Linkstone temp item.

### Copying a file (keybinds, macros, HUD layout, optional game settings and chat)

Per file (FAILURE-MODES CP-01 to CP-14):

1. Hash the main's file. Missing: skip and keep the target (CP-01). Zero bytes: skip
   (probably a half-written save; CP-02).
2. If the target exists: if it is a hard link to the main's file, it already matches,
   skip (CP-10); if it is read-only, ask before replacing (CP-08); if it is newer than the
   main's, say so before acting (CP-03). Copy it into the restore point and verify.
   **Corrected** (as built): it is *moved* into the restore point, not copied.
3. Write the new content fresh (create, write, flush; normal attributes, never a system
   copy, which would carry a read-only flag over; CP-09) to
   `<name>.linkstone-<opId>.tmp` beside the target. Re-read and verify the hash.
4. Check the main's file is unchanged (size, time, hash); otherwise discard the temp.
5. Rename the temp over the target with replace and write-through. Never write into an
   existing file in place: hard links make in-place writes land in the main's file
   (TESTED E15; I-8). **Corrected** (as built): the verified temp is *moved* into the
   now-empty place with an exclusive rename; nothing is replaced, and an account's copies
   roll back together unless all finished.

`cache.md5` and every character folder are never touched (CP-06, CP-07). "Changed on
main" is decided by hash only; the game rewrites files at logout with the same bytes
(CP-14). If an account's copies keep changing back (Blizzard's servers), say so after the
second time; no retry loop (CP-13).

### Changing the main

There is exactly one real shared folder per version, in the main's account folder.
Changing the main from A to B moves that real folder (FAILURE-MODES MC-01 to MC-08):

1. Remove B's link (verified, I-7).
2. Rename A's real folder to B's P (same folder tree, so instant).
3. Link A to B (built at T, renamed into place).
4. Re-point each other account from A to B, one by one.

After step 3 every account works (old links reach B through A). Recovery: until step 2 is
done, roll every unit back; once it is done, roll every unit forward. If B has its own
real settings (it was Not included), ask which win: the shared ones (B's own go to a
restore point first) or B's own (A's real folder goes to a restore point labelled "Shared
addon settings before WoW3 became main", then everyone links to B). Never merge. B as a
broken link or empty folder is cleared first; B shared with an outside folder, a file, an
unknown reparse point or unreadable is refused until fixed. If A is missing, offer B's own
or a restore point of A. Copied files: the source switches to B; nothing is copied
automatically, and Home shows "Update" if B's copies differ. A cross-volume rename (17) is
never retried as copy-and-delete.

### Undo is "bring back"

Undo is a **forward operation**: "bring back restore point R for accounts X". The current
state of each account is first saved into a new restore point (a link is removed with its
target recorded; a real folder is renamed in), then R's content is renamed into place and
verified. So every undo is itself undoable and undos work in any order (FAILURE-MODES UN).

- If sharing was undone by a game update since, the real folder found goes into the new
  restore point first (UN-01).
- A restore point moved or deleted by the user: Undo is disabled for that entry; a partly
  missing one is brought back only after asking (EX-19, EX-20). Restore points are never
  recreated or "repaired".
- "Keep a copy of the shared ones" and "Stop sharing everything" copy the main's folder
  into T (skipping links inside, verifying count, bytes and hashes), remove P's link, and
  rename T onto P (UN-04). Free space is checked first against the main's size per account
  plus 10 % and 100 MB (UN-03).
- Copied keybinds and macros come back locally, but the servers may return the shared ones
  at the next login if that licence logged out since (UN-07, unverified).
- Accounts adopted from the old script have no Linkstone restore point: offer a copy of the
  shared settings, and list the old tool's backups (UN-08).
- **Corrected** (as built): a change of main is not undone by bringing it back; the user
  changes the main back, and bring back of an operation older than a main change is
  refused.

### Where state lives, and the journal

- **Per game version, beside `WTF`:** `<version>\Linkstone\` holds `journal.jsonl`, `lock`,
  and `restore-points\<yyyymmdd-hhmmss>-<random>\`, each with `manifest.json` and a plain
  `How to put this back.txt`. Same drive as the settings, so every move is an instant
  rename; the same journal is found whichever Windows user or elevated run opens the app.
  Beside `WTF`, not inside it, so a "rename WTF" reset does not carry it off. Evidence: on
  the owner's PC an unrelated user-made folder and loose files inside a Retail version
  folder have survived years of game patches. Unverified: whether Battle.net's "Scan and
  Repair" leaves such a folder alone (FAILURE-MODES test 26).
- **App data** holds preferences and a list of known installs only.
- Restore points never contain links. A link being replaced is removed and its target is
  written into the manifest. Links found *inside* a settings folder are recorded exactly
  in the journal and the restore point's `links-taken-out.json`, taken out before the
  folder is moved in, and re-created exactly from the journal's record when it comes back
  (added after the second engine review, N-1). Manifests store paths relative to the
  version folder plus the install's product code.
- **Journal format** (FAILURE-MODES section 4): one JSON object per line,
  `{v, seq, op, unit, step, phase, ts, data, crc}`; `phase` is `intent` or `done`; `seq`
  strictly increasing; `crc` a CRC-32 of the line without it; paths stored losslessly as
  UTF-16 code units (or base64 of UTF-16LE) so names that are not valid Unicode survive,
  with a lossy copy for display only. Each append is flushed before the action.
- **Recovery at start**, before anything else, per install: take the lock; ignore a torn
  last line (its action never started); a bad middle line or a newer schema means
  look-only safe mode; a missing journal is rebuilt from links and manifests on disk. Each
  unfinished operation is reconciled from what is on disk, using the journal only to know
  where to look and what identities to expect. The state tables for share, copy, bring
  back and change main are in FAILURE-MODES section 4.

## Shipping

**Chosen (2026-12-09): Tauri 2**, pinned to the current 2.x minor (`~2.13`), with a pure
Rust core and a React 19 + TypeScript + Vite + Tailwind 4 web UI. Details, versions and
the toolchain are in `ARCHITECTURE.md`.

Why:

- **macOS** is built for from day one behind one platform interface; Tauri runs the same UI
  and core on both. Windows ships first.
- **A pure-Rust core** with no Tauri dependency can be tested exhaustively on fake install
  trees, with crash injection at every step, on cheap Linux CI runners as well as Windows
  and macOS.
- **Safety by tooling:** lints ban recursive delete and launching programs in the core;
  the UI can only call narrow commands and has no file-system access at all.
  **Corrected:** the bans apply to every crate in the workspace (`ARCHITECTURE.md` 6.5).
- **Still one small portable exe** on Windows (4-8 MB, estimate; **corrected:** 3.4 MB
  measured for the look-only build on 2026-12-09) with no installer and no admin rights. It needs the WebView2 Runtime, which Windows 11 and Windows 10 (since 1803)
  include; the app checks for it before opening a window and explains in a native message
  box if it is missing (`ARCHITECTURE.md` 3.2; FAILURE-MODES AP-01). An installer that
  brings WebView2 can come later.
- Ship 64-bit with an `asInvoker` manifest (FAILURE-MODES PM-09).

Costs accepted: a larger exe than a native-framework app, a heavy one-time local toolchain
(Microsoft C++ Build Tools with a Windows SDK, and rustup; **corrected:** installed on the
owner's PC since), and antivirus false
positives on new unsigned binaries (mitigations in `ARCHITECTURE.md` 3.5).

**Windows signing for a UK individual:** Azure Artifact Signing is US and Canada only for
individuals; SignPath Foundation is free for open-source with an automated public build;
a Certum open-source certificate is about EUR 69 a year; the Microsoft Store is free for
individuals and removes the SmartScreen prompt, but may restrict writing into the game
folder (unverified). Unsigned, the first run shows "Unknown publisher".

**macOS:** a release needs Apple Developer ID signing and notarisation (99 USD a year);
unsigned or ad-hoc builds are not workable for non-technical users on macOS 15 and 26
(`MAC.md` section 5). Not decided.

## Blizzard's rules

- Multiboxing is allowed; software that mirrors input has been actionable since
  2020-11-03, widened on 2021-05-05 to anything that would "automate or streamline
  multi-boxing in any way". Arranging local settings files is not addressed.
- Trademark guidelines allow non-commercial use of Blizzard's marks, forbid altering a
  logo beyond resizing it, combining it with your own brand, or implying endorsement.
  They do not mention software. The test-version flag the app draws on top of a version
  icon (DESIGN "Version icons") arguably alters the logo as shown; the files themselves
  are never edited. Review before any public release; the fallback is the chip beside the
  name only. **Corrected:** no flag, chip or letter is drawn on or around an icon any more
  (`docs/ux/DIRECTION.md`), so the icons are shown only resized.

## Version icons

`https://forge.akamaized.net/icons/<name>.svg` (the set Blizzard's site menu uses; the
Battle.net app shows the same art). `world-of-warcraft`, `world-of-warcraft-classic`
(Era), `world-of-warcraft-classic-tbc`, `world-of-warcraft-classic-mop`,
`world-of-warcraft-forever-infinity`. No separate test-realm, beta or alpha icons exist.
Bundled unaltered under `src/assets/version-icons/` (decided 2026-12-09); never fetched at
run time. As bundled: `retail.svg`, `classic-mists-of-pandaria.svg`, `classic-era.svg`,
`burning-crusade-anniversary.svg`, `forever.svg`; Titan Reforged has none.

## Sources

- https://warcraft.wiki.gg/wiki/CVar_synchronizeSettings ,
  https://warcraft.wiki.gg/wiki/CVar_synchronizeMacros ,
  https://warcraft.wiki.gg/wiki/Saving_variables_between_game_sessions ,
  https://warcraft.wiki.gg/wiki/Symlinking_AddOn_folders ,
  https://warcraft.wiki.gg/wiki/Multiboxing
- https://worldofwarcraft.blizzard.com/en-us/news/23558957/policy-update-for-input-broadcasting-software ,
  https://us.forums.blizzard.com/en/wow/t/policy-update-for-input-broadcasting-may-2021/956610/1
- https://www.blizzard.com/legal/38fd0408-8431-469a-99bc-2cd9eb9462c8
- https://us.forums.blizzard.com/en/wow/t/folder-junctions-overwritten/307287
- WowUp `product-db.ts` and `warcraft-platform.win.ts`; instawow `wow_installations.py`
- https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-createsymboliclinkw ,
  https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexw ,
  https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/robocopy
- https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation ,
  https://signpath.org/terms
- `FAILURE-MODES.md` section 8 (experiment log) for every TESTED E-number above
