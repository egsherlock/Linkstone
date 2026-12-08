# Linkstone research

Gathered 2026-12-08 for Retail 12.1.x and WoW: Forever 1.60.x on Windows 10. "Tested"
means run on a real PC in a throwaway folder; "source" means a cited page; "unverified"
means neither.

## Finding installs

- **Primary: `%ProgramData%\Battle.net\Agent\product.db`** (protobuf). Field 1 is a
  repeated product: 2 = product code, 3.1 = install root, 3.13 = version subfolder,
  4.1.7 = full version, 6 = family (`wow`). WowUp parses it the same way and tries
  `X:\ProgramData` on every drive. (tested, source)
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

| Code | Folder | Exe | Version |
|---|---|---|---|
| `wow` | `_retail_` | `Wow.exe` | Retail |
| `wowt` | `_ptr_` | `WowT.exe` | Retail test realm |
| `wowxptr` | `_xptr_` | `WowT.exe` | Second Retail test realm |
| `wow_beta` | `_beta_` | `WowB.exe` | Retail beta |
| `wow_classic` | `_classic_` | `WowClassic.exe` | Classic (Mists of Pandaria) |
| `wow_classic_ptr` | `_classic_ptr_` | `WowClassicT.exe` | Classic test realm |
| `wow_classic_era` | `_classic_era_` | `WowClassic.exe` | Classic Era |
| `wow_classic_era_ptr` | `_classic_era_ptr_` | `WowClassicT.exe` | Classic Era test realm |
| `wow_anniversary` | `_anniversary_` | `WowClassic.exe` | Burning Crusade Anniversary |
| `wowf` | `_forever_` | `Wow.exe` | Forever |
| `wow_classic_beta` | `_classic_beta_` | `WowB.exe` (unverified) | Forever test client |
| `wow_classic_titan` | `_classic_titan_` | `WowClassic.exe` | Titan Reforged (China) |

Match exe names case-insensitively; ARM64 builds add `-arm64`. Retail and Forever share
`Wow.exe`, so only the folder tells them apart. (Blizzard's version endpoints, WowUp,
instawow)

## The settings folder

`<version>\WTF\Account\<account>\`. Account folders are named `<Battle.net number>#<n>` or
an old login name. `WTF\Account\SavedVariables` is **not** an account: the client creates
it by itself. Treat a folder as an account by its content.

| File | Scope | Holds | Share by |
|---|---|---|---|
| `SavedVariables\` | account | addon settings | folder link only |
| `bindings-cache.wtf` | account, character | keybinds | copy |
| `macros-cache.txt` | account, character | macros | copy |
| `edit-mode-cache-account.txt` | account | HUD layouts | copy |
| `config-cache.wtf` | account, character | game settings, also "seen" and progress flags | copy, off by default |
| `chat-cache.txt`, `chat-frontend-cache.txt` | character, account | chat windows | copy, off by default |
| `click-bindings-cache.txt`, `cooldownmanager.txt` | character | click casting, Cooldown Manager | copy (character copy, later) |
| `AddOns.txt`, `layout-local.txt` | character | addons on/off, moved frames | copy (later) |
| `cache.md5` | account, character | 240 bytes, said to be sync hashes | never copy; the game rebuilds it |
| `flagged-cache-*`, `*-wowlabs-cache.wtf`, `character-list-order.txt`, `tts-cache-*`, `shop2-pending-orders.txt` | account | private to each licence | never |
| `<version>\WTF\Config.wtf` | install | graphics, sound, chosen licence | never (launcher presets, later) |

- **Copied keybinds and macros** are read at that licence's next login and saved to
  Blizzard's servers when it logs out (the owner's long experience; forum threads
  disagree and there is no official statement). `synchronizeMacros` and
  `synchronizeSettings` were removed in 10.2.5; `synchronizeBindings`,
  `synchronizeConfig` and `synchronizeChatFrames` remain. (source, tested)
- **Addon settings are written** at logout, quit, disconnect and `/reload`, whole file at
  a time, keeping one `.bak`. A folder link survives this; a link on a single file would
  not, so sharing only some addons is not possible by linking. (source, inference)
- **Two clients at once:** each loads the shared files at login and rewrites them when it
  saves. The last to save wins each file. Hits growing databases hardest (auction,
  inventory, collection addons). Change settings on the main; close it last. (inference
  from the write timing)
- **Game updates can remove the links**, leaving empty folders. (player reports since
  8.2.5)
- **Between versions:** never share settings. Sharing `Interface\AddOns` between Retail
  and its test realm is established practice. (wiki)

## Links on Windows

- **Use an NTFS junction.** No administrator rights or Developer Mode needed. A directory
  symbolic link needs one or the other. Both folders sit on the same disk, so a
  junction's limits do not matter. It breaks if the game folder moves; the open-time
  check repairs it. (tested)
- **Create:** `CreateFile` on an empty folder, then `DeviceIoControl` with
  `FSCTL_SET_REPARSE_POINT`. **Remove:** confirm the reparse attribute and the junction
  tag `0xA0000003`, then `RemoveDirectoryW`. Never a shell.
- **What deletes the target's files:** listing a link's contents and deleting them
  (`Get-ChildItem <link> | Remove-Item`) did. Deleting the link itself, even with a
  recursive call, removed only the link in PowerShell 5.1, `rd /s /q`, .NET Framework 4.8
  and Node 22 on the test PC; older PowerShell builds are reported to follow it. (tested,
  source)
- `New-Item -ItemType Junction` in PowerShell 5.1 fails when the target path contains
  `[x]`. (tested)
- Refuse when the volume lacks `FILE_SUPPORTS_REPARSE_POINTS` (exFAT, FAT32), on network
  drives, and inside cloud-synced folders. robocopy follows junctions unless told not to.

### Replacing a folder with a link

1. Resolve full paths (`\\?\` prefix). The destination must be
   `...\WTF\Account\<account>\SavedVariables` under a detected version.
2. The main's folder must be a real folder, not a link.
3. Destination already links to the main: nothing to do. Links elsewhere: stop, offer
   repair. Real folder: count its files and bytes.
4. Game closed (compare each process's full image path with that version's exe).
5. Journal `planned`, flushed.
6. Move the real folder into the restore point (same disk, so it is a rename). Journal.
7. Create the junction. Journal.
8. Read the link back, check its target, list it. Journal `verified`.
9. On any failure: remove the link, move the folder back.

Never merge differing content. Undo: confirm the link still points where the journal
says, ask "bring back the old settings" or "keep a copy of the shared ones", copy if
needed (skipping links, verifying counts), remove the link, move the folder into place.

**Journal:** append-only JSON lines in `%LOCALAPPDATA%\Linkstone\journal.jsonl`:
`{id, ts, op, state, link, target, backup, backupFileCount, backupBytes, volumeSerial,
appVersion}`. On start, finish or roll back anything not `verified`.

## Shipping

| Option | Size | Needs | Verdict |
|---|---|---|---|
| Wrapped PowerShell script | ~100 KB | nothing | No: classic antivirus false positive |
| **C# WPF, .NET Framework 4.8** | 150-400 KB | nothing | **Chosen** |
| Current .NET, self-contained | 60-150 MB | nothing | Too big |
| Tauri 2 | 3-10 MB | WebView2 | Runner-up |
| Go or Rust native UI | 3-15 MB | nothing | More hand work |
| Electron | 90-150 MB | nothing | Too big |

Signing for a UK individual: Azure Artifact Signing is US and Canada only for
individuals; SignPath Foundation is free for open-source with an automated public build;
a Certum open-source certificate is about EUR 69 a year; the Microsoft Store is free for
individuals and removes the SmartScreen prompt, but may restrict writing into the game
folder (unverified). Unsigned, the first run shows "Unknown publisher".

## Blizzard's rules

- Multiboxing is allowed; software that mirrors input has been actionable since
  2020-11-03, widened on 2021-05-05 to anything that would "automate or streamline
  multi-boxing in any way". Arranging local settings files is not addressed.
- Trademark guidelines allow non-commercial use of Blizzard's marks, forbid altering a
  logo beyond resizing it, combining it with your own brand, or implying endorsement.
  They do not mention software.

## Version icons

`https://forge.akamaized.net/icons/<name>.svg` (the set Blizzard's site menu uses; the
Battle.net app shows the same art). `world-of-warcraft`, `world-of-warcraft-classic`
(Era), `world-of-warcraft-classic-tbc`, `world-of-warcraft-classic-mop`,
`world-of-warcraft-forever-infinity`. No separate test-realm or beta icons exist.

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
  https://learn.microsoft.com/en-us/dotnet/api/system.io.directory.delete ,
  https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/robocopy
- https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation ,
  https://signpath.org/terms
