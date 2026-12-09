# Linkstone command contract

The interface talks to the Rust core only through these Tauri commands. The TypeScript
shapes are in `src/api/types.ts` and `src/api/backend.ts`; the call sites are in
`src/api/tauri.ts`. This file is the list to implement against. Keep all four in step.

Conventions:

- Field names are camelCase on the wire (`#[serde(rename_all = "camelCase")]`).
- Tagged unions use a `kind` field (`#[serde(tag = "kind", rename_all = "camelCase")]`).
- `Time` is an ISO 8601 string with offset. The interface does all wording ("Played
  yesterday"); the core never sends display text except names.
- Ids (`VersionId`, `AccountId`, `CharacterId`, `HistoryId`, `PlanId`) are opaque strings,
  stable for the life of the install.
- Errors: a rejected command carries a `UiError`.
- Progress: long commands take an `onProgress` channel (`tauri::ipc::Channel<ProgressEvent>`).
- Status is **not** sent. The interface works out one status per account from
  `isMain`, `include`, `isNew`, `conditions` and the version's card
  (`src/logic/status.ts`), so the card, the rail and the rows can never disagree.

## Commands

| Command | Request | Response | Notes |
|---|---|---|---|
| `app_info` | none | `AppInfo` | First call at start. |
| `recover_pending` | none | `RecoveryReport` | Before the scan. Finishes or puts back a run that was interrupted. Called again every second while `waitingForGame` is not empty. |
| `scan` | `{ force: boolean }` | `ScanResult` | Also on window focus, at most every 2 s. |
| `version_detail` | `{ versionId }` | `VersionDetail` | Accounts in licence order. |
| `list_characters` | `{ versionId, accountId }` | `Character[]` | Every character folder of the account, newest first (order below). For the Details panel. |
| `propose_main` | `{ versionId }` | `MainProposal` | The preselected account on "Which account is your main?". |
| `set_main` | `{ versionId, accountId, acceptWarning }` | none | Also implied by `apply_plan` with `req.main`. |
| `put_off_first_run` | `{ versionId }` | none | "Do this later". The version's `firstRunState` becomes `putOff`; it is no longer offered as "Next: …". |
| `build_plan` | `{ req: BuildPlanRequest }` | `Plan` | Changes nothing. |
| `blockers` | `{ versionId }` | `Blocker[]` | Polled every 2 s while the review screen is shown. |
| `apply_plan` | `{ planId, onProgress }` | `ApplyResult` | Streams `ProgressEvent`s. |
| `cancel_waiting` | `{ planId }` | none | Only while `apply_plan` is waiting for the game or Battle.net and no account has started. `apply_plan` then resolves with `cancelled: true`. |
| `history` | `{ versionId? }` | `HistoryResult` | Newest first. |
| `preview_undo` | `{ historyId }` | `UndoPreview` | Changes nothing. |
| `undo` | `{ historyId, acceptPartial, onProgress }` | `ApplyResult` | Backs up the current state first; writes a `bringBack` entry and sets `undoneBy` on the undone one. |
| `backup_everything` | `{ versionId, onProgress }` | `{ path?: string, bytes: number }` | The user picks the folder (native dialog in the core). |
| `get_settings` | none | `Settings` | |
| `set_settings` | `{ settings: Settings }` | `Settings` | Returns what was saved. |
| `set_account_prefs` | `{ versionId, accountId, nickname?: string \| null, include?: boolean }` | none | Nickname null or blank clears it. |
| `pick_folder` | none | `PickFolderResult` | "Find it myself" and "Add a folder by hand". |
| `open_restore_point` | `{ historyId }` | none | "Show in File Explorer" on a History line (Finder on macOS). |
| `reveal_version_folder` | `{ versionId }` | none | "Show the Retail folder" and "Show" for another tool's backups. |
| `open_system_settings` | `{ page: 'ransomwareProtection' }` | none | "Open Windows Security". Windows only. |
| `copy_report` | none | `string` | Plain text for whoever helps the user. No passwords, no Battle.net numbers beyond the folder names. |
| `set_update_notice` | `{ on: boolean }` | none | "Tell me if a game update breaks a link". Also sets `updateNoticeOffered`. |
| `dismiss_question` | `{ versionId }` | none | "Not now" or "Leave it" on an account question. For `outsideFolder` the account stays not linked. |
| `dismiss_found_linked` | `{ versionId }` | none | "Got it" on the one-time "Linkstone found your accounts already linked to WoW1" note. |

`BuildPlanRequest`:

| Field | Type | Notes |
|---|---|---|
| `versionId` | string | |
| `kind` | `PlanKind` | |
| `include` | `AccountId[]` | `link`: the accounts switched on. Others: ignored, may be empty. |
| `link` | `LinkSet` | The six switches. |
| `main` | `AccountId?` | `link` during first run: the account picked as main. Applied when the plan runs, not before. |
| `newMain` | `AccountId?` | `changeMain`. |
| `winner` | `'current' \| 'newMainsOwn'?` | `changeMain`: whose addon settings every account uses. |
| `skipReadOnly` | `AccountId[]?` | Read-only files the user chose to leave as they are. |
| `takeOver` | `AccountId[]?` | "Let Linkstone manage this": accounts whose addon settings another tool points elsewhere (`outsideFolder`, `setUpByAnotherTool`). The plan backs up that setup, removes the other tool's link through the same safe path as any replacement, and links the account to the main. Each such row carries the plan note `takesOverOtherTool`. |

## Types

### AppInfo

| Field | Type | Notes |
|---|---|---|
| `version` | string | Linkstone's own version. |
| `platform` | `'windows' \| 'macos'` | |
| `webviewVersion` | string or null | |
| `runFromZip` | boolean | Started from inside a zip: the app only says to unzip it. |
| `preferencesReadOnly` | boolean | Preferences cannot be saved; everything else works. |

### ScanResult

| Field | Type | Notes |
|---|---|---|
| `versions` | `VersionSummary[]` | Visible versions only (old installs only when `showHiddenVersions`). |
| `hiddenOldInstalls` | number | For "1 old install hidden". |
| `notFound` | boolean | No WoW on this PC. |

### VersionSummary

| Field | Type | Notes |
|---|---|---|
| `id` | `VersionId` | |
| `code` | `VersionCode` | `wow`, `wowt`, `wowxptr`, `wow_beta`, `wowdev` (Retail alpha), `wow_classic`, `wow_classic_ptr`, `wow_classic_era`, `wow_classic_era_ptr`, `wow_anniversary`, `wowf`, `wow_classic_beta` (Forever test client), `wow_classic_titan`. The interface maps code to name and icon. |
| `expansion` | `ClassicExpansion` or null | `wow_classic` and `wow_classic_ptr` only, from the build: `classic`, `burningCrusade`, `wrath`, `cataclysm`, `mistsOfPandaria`, `warlordsOfDraenor`, `legion`. A key, never display text; null when unknown (the name falls back to "Classic"). |
| `oldInstall` | boolean | Battle.net no longer manages it. |
| `lastPlayed` | `Time` or null | Newest dated `lastPlayed` of any account. Picks the first-run version. |
| `playedAccountCount` | number | Accounts with at least one character or a game-written file. |
| `firstRunState` | `'needsPick' \| 'alreadyLinkedNothingToDecide' \| 'twoMains' \| 'linked' \| 'putOff'` | `alreadyLinkedNothingToDecide`: every played account already follows one main, nothing differs, nothing broken: first run is skipped and Home shows the one-time note. |
| `card` | `VersionCard` | |
| `statuses` | `AccountStatus[]` | One per account, worked out with the same function as the rows (see Status rules). Used for the rail dot. |
| `gameRunning` | boolean | Live. |
| `battleNetBusy` | boolean | Live: installing, updating or repairing this version. |

### VersionDetail

| Field | Type | Notes |
|---|---|---|
| `version` | `VersionSummary` | |
| `main` | `AccountId` or null | Null before a main is chosen. |
| `accounts` | `AccountView[]` | Licence order: this login's accounts by `licenceIndex`, then each other login, then old-style accounts whose login is unknown. Never sorted by status. |
| `card` | `VersionCard` | Same as `version.card`. |
| `drive` | string | Drive letter (or Mac volume) holding the version, for space messages. |
| `showFoundLinkedNote` | boolean | The one-time note has not been dismissed. |

### AccountView

| Field | Type | Notes |
|---|---|---|
| `id` | `AccountId` | |
| `licenceName` | string | The name the game shows at login: "WoW2". An old-style account shows its own name in capitals ("BRAMBLEMOOR") in place of "WoW1"; that is its licence name. |
| `licenceIndex` | number | The n in `#n`; 1 for an old-style account. |
| `oldStyle` | boolean | The folder is a name, not `<number>#<n>`. |
| `folder` | string | Folder name. Shown only in Details, "About this account". |
| `nickname` | string or null | |
| `loginGroup` | `{kind:'yours'} \| {kind:'other', n} \| {kind:'legacy'}` | `yours`: the login holding the main (an old-style account on that login is `yours`). `other`: each other Battle.net login. `legacy`: an old-style account whose login cannot be told. |
| `lastPlayed` | `LastPlayed` | Newest of its listed characters, or of game-written account files when it has none. |
| `characterCount` | number | From the game's own list (`character-list-order.txt` line count) when present, else the folder count. "and N more" counts from this. |
| `characterCountSource` | `'gameList' \| 'folders'` | `folders`: the Details heading reads "Characters on this PC (n)". |
| `topCharacters` | `Character[]` | Up to 3: listed characters only (when any are listed); dated or unknown first, newest first; characters not played on this PC only when the account has no other kind. |
| `realmSummary` | `{kind:'single', place: Place} \| {kind:'many'} \| {kind:'none'}` | Over the counted characters. `none` when no place is known. |
| `oldCharacterCount` | number | Listed characters last played over a year ago. |
| `leftoverFolderCount` | number | Folders of characters no longer on the game's list. |
| `isMain` | boolean | |
| `include` | boolean | The user wants it linked (the Link switch). |
| `isNew` | boolean | A licence that appeared since the user last answered about it. |
| `conditions` | `('notLinked' \| 'changed' \| 'broken')[]` | `notLinked`: wanted but never linked. `changed`: the main's keybinds, macros or HUD layout changed since last brought over. `broken`: needs fixing (`reason` says why). |
| `reason` | `StatusReason` or null | Not linked: `turnedOff`, `differentLogin`, `notPlayedForAYear`, `setUpByAnotherTool`, `managedByAnotherProgram`, `unsupportedFolderSetting`, `outsideFolder`. Needs fixing: `linkBroke`, `gameUpdateUnlinked`, `playedWhileUnlinked`, `oldCopy`, `linkedThroughAnother`, `driveNotConnected`. |
| `ownThings` | `LinkThing[]` | What it holds of its own that linking would replace. |
| `uses` | `LinkThing[]` | What it uses from the main now. |
| `broken` | `LinkThing[]` | What it should use from the main but is broken now. |
| `notes` | `('copiesKeepChangingBack' \| 'ownAddonSettings' \| 'timesReset')[]` | `timesReset`: three or more characters' times fell in one 5-second window, so they read "Unknown". |
| `addonDataSize` | `'none' \| 'little' \| 'normal'` | For "far fewer addon settings than WoW1" on the pick screen. |

### Character

| Field | Type | Notes |
|---|---|---|
| `id` | `CharacterId` | Folder-based, stable. |
| `name` | string | Display form. Forever's `First-Surname` folder becomes "First Surname". Unicode as on disk. |
| `place` | `Place` or null | Null when nothing is known. Never the raw Forever folder number. |
| `lastPlayed` | `LastPlayed` | From the logout-group files only (`docs/CHARACTERS.md` 2.3). Never from anything Linkstone wrote. |
| `listed` | boolean | Best guess that it is still on the game's list (touched in the newest `AddOns.txt` bulk write). Always true when the count comes from folders. |

Class, level, race and faction are not part of version 1.

`list_characters` order: dated first, newest first; then `unknown`; then `notOnThisPc`;
ties by name, A to Z (case-insensitive).

### Place, LastPlayed

| Type | Shape |
|---|---|
| `Place` | `{ kind: 'realm', name: string }` or `{ kind: 'playstyle', value: 'pve' \| 'pvp' \| 'rp' \| 'rppvp' \| 'hardcore' }`. A Forever playstyle only when the mapping is unambiguous (one numeric folder and one ruleset on the account); otherwise `place` is null. |
| `LastPlayed` | `{ kind: 'at', when: Time }`, `{ kind: 'notOnThisPc' }` (folder exists, no logout files), or `{ kind: 'unknown' }` (bulk-reset times, or a time in the future). |

### VersionCard

| `kind` | Fields | When |
|---|---|---|
| `linked` | `count`, `checkedAt` | Everything fine. `count` = main plus linked accounts. |
| `patchUnlinked` | `count`, `accountIds` | Broken by a game update, a broken link, play while unlinked, or a missing drive. |
| `smallFix` | `count`, `accountIds` | `oldCopy` or `linkedThroughAnother`. |
| `mainChanged` | `things`, `count` | The main's keybinds, macros or HUD layout changed. |
| `newAccount` | `accountId` | A new licence appeared. |
| `notLinked` | `count` | Accounts the user wants linked are not linked yet. |
| `notSetUp` | none | No main yet. |
| `settingsReset` | none | The version's settings folder was reset. |
| `neverPlayed` | none | No account folders. |
| `onlyOneAccount` | none | Fewer than two played accounts. |
| `accountQuestion` | `question`, `accountId`, `drive?` | `linkBroke`, `playedWhileUnlinked`, `unpluggedDrive`, `outsideFolder`. |
| `lookOnly` | `reason`, `accountIds?`, `cloudService?`, `linkstoneVersion?` | Linkstone can only look. `reason`: `safeMode`, `otherWindowsUser`, `movedByAnotherTool`, `restorePointsMoved`, `otherWindow`, `historyDamaged`, `newerHistory`, `programFilesNoPermission`, `mainKeptOutside`, `mainFolderMissing`, `twoMains`, `unsupportedDrive`, `cloudFolder`, `waitingToTidy`. `accountIds`: the main (`mainKeptOutside`, `mainFolderMissing`) or both mains (`twoMains`). `cloudService`: "OneDrive" etc. when known. `linkstoneVersion`: `newerHistory`. |

Priority when several apply: `neverPlayed`, `lookOnly`, `onlyOneAccount`, `settingsReset`,
`notSetUp`, `accountQuestion`, `patchUnlinked`, `smallFix`, `newAccount`, `notLinked`,
`mainChanged`, `linked`.

### MainProposal

| Field | Type | Notes |
|---|---|---|
| `accountId` | `AccountId` | Preselected: the account others are already linked to, else most characters and most recent play, on this login. |
| `reason` | `'alreadyLinked' \| 'mostPlayed'` | |
| `linkedTo` | `AccountId?` | Accounts are already linked to this one. |
| `twoMains` | `[AccountId, AccountId]?` | Most recently played first. |

### Plan and AccountPlan

| `Plan` field | Type | Notes |
|---|---|---|
| `planId` | `PlanId` | Valid until applied or the app closes. |
| `versionId` | `VersionId` | |
| `kind` | `PlanKind` | `link`, `repair`, `update`, `changeMain`, `unlinkAll`. |
| `accounts` | `AccountPlan[]` | `link`: every account except the main. Others: the accounts the run changes. |
| `linkCount` | number | Accounts with `include` true. |
| `questions` | `PlanQuestion[]` | `{kind:'whichSettingsWin', newMain}`, `{kind:'replaceReadOnly', accountId, thing}`. |
| `blockers` | `Blocker[]` | `gameRunning`, `battleNetUpdating`, `unsupportedDrive`, `cloudFolder`, `movedByAnotherTool`, `restorePointsMoved`, `otherWindowsUser`, `otherWindow`, `{kind:'notEnoughSpace', drive, neededBytes, freeBytes}`. |
| `newMain` | `AccountId?` | `changeMain`. |

| `AccountPlan` field | Type | Notes |
|---|---|---|
| `accountId` | `AccountId` | |
| `include` | boolean | |
| `alreadyLinked` | boolean | Addon settings already the main's: "Already linked to your main." |
| `loses` | `LinkThing[]` | What it holds that the main's will replace (before the user's switches are applied). Empty: "Nothing to replace". |
| `notes` | `PlanNote[]` | `differentLogin`, `unexpectedFile`, `{kind:'changedMoreRecently', thing}`, `{kind:'readOnly', thing}`, `takesOverOtherTool`. |
| `leftOutReason` | `StatusReason` or null | Why it starts in "Not linking" (another login, not played for a year, turned off). Null: starts switched on. |

### Progress and results

`ProgressEvent` (`kind`):

| `kind` | Fields |
|---|---|
| `started` | `totalAccounts` |
| `accountStep` | `accountId`, `step`: `waiting`, `backingUp`, `linking` (shown as "Updating" or "Fixing" by plan kind), `bringingBack`, `checking` |
| `accountDone` | `accountId` |
| `accountFailed` | `accountId`, `error: UiError`, `rolledBack: boolean` |
| `blockedByGame` / `blockedByBattleNet` | `versionId` (checked before each account) |
| `unblocked` | `versionId` (sent once when it carries on) |
| `finished` | `done`, `failed` |

Send every step: the interface paces what it shows itself (`src/logic/presenter.ts`), so
there is no need to slow anything down.

| `ApplyResult` field | Type | Notes |
|---|---|---|
| `historyId` | `HistoryId` or null | |
| `done` | number | |
| `failed` | `{ accountId, error: UiError }[]` | Each failed account was put back as it was. |
| `refused` | `UiError?` | Refused before any account changed. |
| `cancelled` | boolean? | `cancel_waiting` was called; nothing changed. |
| `notes` | `FinishNote[]` | `mainHasNoMacros`, `{kind:'mainFileEmpty', thing}`, `{kind:'characterKeybinds', count}`, `{kind:'keybindsBroughtBack', accountId}`. |
| `nextVersion` | `VersionId` or null | `link` runs: the next version by the first-run rule (not a test version, two or more played accounts, newest played) that is not linked and not put off. For "Next: Forever". |

`UiError`: `code` (`fileInUse`, `accessDenied`, `programFilesNoPermission`,
`ransomwareProtection`, `notEnoughSpace`, `gameRunning`, `otherWindow`, `busy`, `unknown`),
`program?` (fileInUse, when known), `drive?`, `neededBytes?`, `freeBytes?` (notEnoughSpace),
`detail?` (for the report only).

### History

| `HistoryEntry` field | Type | Notes |
|---|---|---|
| `id` | `HistoryId` | |
| `versionId` | `VersionId` | |
| `when` | `Time` | |
| `kind` | `'link' \| 'repair' \| 'update' \| 'changeMain' \| 'unlinkAll' \| 'backup' \| 'bringBack'` | |
| `accountIds` | `AccountId[]` | Accounts changed, licence order. |
| `things` | `LinkThing[]` | |
| `newMain` | `AccountId?` | `changeMain`: "Changed main to WoW3". |
| `undid` | `HistoryId?` | `bringBack`: the entry it undid. |
| `undoneBy` | `HistoryId?` | Set when a later entry undid this one. |
| `undoable` | boolean | |
| `backup` | `{kind:'ok'} \| {kind:'missing'} \| {kind:'partial', have, total}` | |
| `restorePointBytes` | number | |
| `savedTo` | string? | `backup`: where the copy went. |

`HistoryResult`: `entries`, `olderBackups` (count of backups another tool made).
`UndoPreview`: `comesBack: AccountId[]`, `perAccountNow: { accountId, now: 'linkedToMain' |
'ownSettings' | 'notLinked' }[]`, `alsoUndoesNewer: boolean`.

### Settings, recovery, folder picking

| Type | Fields |
|---|---|
| `Settings` | `link: LinkSet`, `showHiddenVersions`, `includeOldAccounts`, `tellMeAfterUpdate`, `updateNoticeOffered` (booleans). |
| `LinkSet` | One boolean per `LinkThing`: `addonSettings`, `keybinds`, `macros`, `hudLayout`, `gameSettings`, `chatWindows`. Defaults: the first four on. |
| `RecoveryReport` | `finished`, `rolledBack` (`{versionId, accountId}[]`), `waitingForGame` (`VersionId[]`), `needsAttention` (string[]), `safeMode` (`VersionId[]`). |
| `PickFolderResult` | `{ path?: string, result: 'root' \| 'notWow' \| 'cancelled' }`. |

## Status rules (for reference; the interface applies them)

In order: look-only version: `notChecked`. The main: `main`. No main yet: `notLinked`.
`broken`: `needsFixing`. Not included or `notLinked`: `newNotLinked` when `isNew`, else
`notLinked`. `changed`: `needsUpdate`. Otherwise `linked`. The card must never be rosier
than its worst row; the mock backend's test (`src/api/mock/scenarios.test.ts`) shows the
cases the core should produce.

## Changes from the first build

- Renamed for the one verb: `ShareThing` → `LinkThing`, `ShareSet` → `LinkSet`,
  `Settings.share` → `Settings.link`, `AccountView.shared` → `uses`, `AccountView.group` →
  `loginGroup`, plan kinds `share` → `link`, `stopSharing` → `unlinkAll`, steps
  `savingBackup` → `backingUp`, `sharing` → `linking`, `puttingBack` → `bringingBack`,
  condition `notShared` → `notLinked`, card kinds `upToDate` → `linked`,
  `patchUndidSharing` → `patchUnlinked`, `newLicence` → `newAccount`, `notShared` →
  `notLinked`, reasons `sharingBroke` → `linkBroke`, `gameUpdateUndid` →
  `gameUpdateUnlinked`, `playedWhileOff` → `playedWhileUnlinked`, `staleCopy` → `oldCopy`,
  `sharesThroughAnother` → `linkedThroughAnother`; history kinds to match.
- New: `list_characters`, `put_off_first_run`, `cancel_waiting`, `reveal_version_folder`,
  `open_system_settings`, `dismiss_found_linked`; `BuildPlanRequest.main` and `takeOver`;
  the character fields; `firstRunState`, `playedAccountCount`, `lastPlayed`,
  `expansion`, `gameRunning`, `battleNetBusy` on versions; `alreadyLinked`, `leftOutReason`
  on plan rows; `linkCount`; `nextVersion`, `cancelled`; history `accountIds`, `newMain`,
  `undid`, `undoneBy`, `savedTo`; `unblocked` progress event; space sizes on `UiError`.
- Removed: `check_main` (the pick screen works out its notes from `addonDataSize`,
  `characterCount` and `loginGroup`), `AccountView.realm` and `characters` (replaced by
  `topCharacters` and `realmSummary`), `Settings.shareAddonsWithTestRealm`.
- Kept: `dismiss_question`, `skipReadOnly`.
