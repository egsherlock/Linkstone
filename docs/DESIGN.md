# Linkstone design

Agreed 2026-12-08. An independent review reshaped the first drawings; this is the result.
Updated 2026-12-09 with the owner's decisions (`DECISIONS.md`) and the mandatory
amendments of `FAILURE-MODES.md`, which is the authority for every failure case behind the
states and messages below.

## Who it is for

Players with more than one WoW licence on a Battle.net account. They know their characters,
not their folders. They will not read a manual. Every screen answers one question, has at
most one main button, and starts with a safe default.

## Words

| Use | Not |
|---|---|
| main, other accounts | master, slave, source, target |
| share, shared | link, junction, symlink, sync |
| addon settings, keybinds, macros, HUD layout | SavedVariables, bindings-cache, Edit Mode cache |
| version (Retail, Forever...) | flavour, product, install type |
| restore point, undo, bring back | backup folder, rollback |
| Battle.net login | Battle.net account ("account" already means each licence here) |
| PC, drive (Windows); Mac, folder (macOS) | the other platform's words |

In messages below, "WoW2" stands for the account's display name: its nickname if the user
set one, else the in-game licence name.

## What gets shared

Inside one version, from the main account to each other account:

| Thing | How | Default |
|---|---|---|
| Addon settings | The other account uses the main's files directly. Always in step. | On |
| Keybinds | Copied. Redone when the main's change. | On |
| Macros | Copied. | On |
| HUD layout | Copied. | On |
| Game settings (camera, nameplates, chat options) | Copied. The file also holds "seen" flags. | Off |
| Chat windows | Copied. | Off |

Copies take effect the next time that licence logs in, and are kept once it logs out
normally. Nothing is ever shared between versions. Character folders are never touched.

The user does not need to know which things are "linked" and which are "copied". The app
watches the main's copied files and says when they have changed.

## Version icons and test-version markers

Blizzard's own flat icon set, one per game family, bundled with the app. The icon files
are never edited. Versions that share a family's icon (test realms, beta, alpha, the
Forever test client) get a small corner flag drawn by the app on top of the icon, and the
same word as a chip beside the version's name wherever a name is shown. Flags and chips
are in capitals and colour-coded, one colour per word, the same everywhere; the word is
always readable, so colour is never the only cue.

| Version | Icon | Flag and chip |
|---|---|---|
| Retail | World of Warcraft | |
| Retail test realm, second test realm | World of Warcraft | PTR |
| Retail beta | World of Warcraft | BETA |
| Retail alpha | World of Warcraft | ALPHA |
| Classic (currently Mists of Pandaria) | Classic, mint | |
| Classic test realm | Classic, mint | PTR |
| Classic Era | Classic, gold | |
| Classic Era test realm | Classic, gold | PTR |
| Burning Crusade Anniversary | Classic, green | |
| Forever | Forever | |
| Forever test client | Forever | TEST |
| Titan Reforged (China) | none found yet | |

The two Retail test realms both show PTR; their names tell them apart ("Retail test
realm", "Retail test realm 2"). Proposed colours: PTR amber, BETA blue, ALPHA purple, TEST
teal (the owner may change them).

Icons get a slot of at least 32 px in lists, and the version's name is always beside them.
They appear in: the list of game versions (left rail), each version's status card header,
the setup and review screen headers, and History lines. The app's own window and taskbar
icon is Linkstone's own mark (not designed yet), never a game icon.

The owner asked for the on-icon flag and may still switch style. Trade-off: Blizzard's
trademark guidelines forbid altering a logo beyond resizing, so before any public release
this is reviewed and may fall back to the chip beside the name only.

## Screens

### First run

1. **Finding WoW.** A spinner, shown only if it takes more than a second. If nothing is
   found: "Couldn't find World of Warcraft on this PC." ("on this Mac" on macOS) with
   "Find it myself" and "Look again".
2. **"Is this your main?"** One card: the version's icon and name, the proposed main's
   top characters, realm and when it was last played. Buttons: "Yes, continue",
   "Pick another" (the accounts as cards). The app proposes the account that already
   holds the shared addon settings, else the one with the most characters and the most
   recent play. If the chosen account has no characters or far less addon data than
   another: "This account has no characters and almost no addon settings. Most people
   pick the account they play most. Use it anyway?" with "Pick another", "Use it anyway".
   If the other accounts already share another account's addon settings: "Your accounts
   already share WoW1's addon settings. Keep WoW1 as your main?" with "Keep WoW1",
   "Use WoW3 instead" (the second runs "Change main" below).
3. **"Here's what will happen."** (the review screen) "Shared with these accounts: addon
   settings, keybinds, macros and HUD layout." with one "Change" control that opens the
   six toggles above. Then the other accounts, **grouped by Battle.net login**: first
   "Your Battle.net login" (the one holding the main), then each "Another Battle.net
   login", then "Older WoW login" for old login-name folders. Each account row: its name,
   an Include toggle, and what it will lose ("Its addon settings and macros will be
   replaced by your main's", "Nothing to replace", "Already shares your main's addon
   settings."). Rows in another group carry "Looks like a different Battle.net login.
   Only include it if it's yours." Before acting, rows also say anything that needs saying
   first (a stray file, keybinds changed more recently than the main's, a locked file).
   One line: "Everything replaced is backed up first. Undo any time from History."
   Buttons: "Share now", "Back". Other versions found are listed below as "Forever: set
   up later".

### Working and finished

Pressing "Share now", "Fix now" or "Update" turns the account rows into progress:
waiting, "Saving a backup", "Sharing", "Checking", then a green tick and "Shared". One
bar and "2 of 4 accounts" above. Progress counts accounts, never files.

Finished: "All set. 4 accounts now share your main's setup." Then "Log in once on each
account to pick up keybinds and macros." and the tip "Playing on two at once? Change
addon settings on your main and close it last." Any copy notes go here, one line each
("Your main has no saved macros yet, so other accounts' macros were left as they are.").
Then, once only (the first time any version finishes setting up), the update-notice
offer: "Want a heads-up if a game update undoes sharing? Linkstone can check when you sign
in to Windows." with "Turn on" and "No thanks". Buttons: "Done", and a quieter "Undo".

If one account fails, the others stay done. The failed one is put back exactly as it was
and shows in red with the reason in plain words and "Try again". Headline: "3 of 4 done."

### Home

- Left rail: each version's icon (with its flag), name (with its chip) and a status dot.
  Hidden when only one version is visible. At the bottom: History, Settings, and "1 old
  install hidden" when there is one.
- Version card: the version's icon and name in the header, one sentence and at most one
  button.
  - "All 4 accounts up to date" (no button; "Checked just now")
  - "A game update undid sharing on 1 account" + "Fix now"
  - "Sharing needs a small fix on 1 account" + "Fix now"
  - "Your main's keybinds changed" + "Update 3 accounts"
  - "New licence found. Share your main's setup with it?" + "Share", "Not now"
  - "Not set up yet" + "Set up"
  - "It looks like Retail's settings were reset. Your old ones are still in the game
    folder. Set up sharing again?" + "Set up"
  - "Not played on this PC yet. Play it once, then come back." (no button)
  - Look only (safe mode, another Windows user, settings moved by another tool): the
    matching message from "Messages", no button or "Copy report".
- **What "Needs fixing" puts at stake** is said under the card sentence, so nobody
  postpones a fix without knowing:
  - Sharing broken (the folder it used has moved or gone): "Until it's fixed, addon
    changes made on WoW2 aren't saved."
  - Sharing undone by a game update: "Until it's fixed, WoW2 uses its own addon settings,
    not your main's. Changes made there won't reach your other accounts."
  - Played while sharing was off: "WoW2 was played while sharing was off, so it saved its
    own addon settings. Fixing replaces them with your main's. WoW2's are kept and can be
    brought back."
- Account list: each account by its characters ("Brightmane, Stoneleaf and 12 more"),
  realm and last played, the in-game licence name ("WoW2") and folder name small and
  grey, and one status with its reason. Grouped by Battle.net login as on the review
  screen. Clicking opens Details: what is shared with this account, a nickname, the
  Include toggle, and why it is Not included or Needs fixing.

### Statuses

One per account, the worst one wins: **Main**, **Up to date**, **Needs update**,
**Needs fixing**, **Not included**.

Reasons shown in Details (and on the row where it helps):

- Not included: "You turned it off", "Different Battle.net login", "Not played for over a
  year", "Set up by another tool" (its whole folder is shared by another tool), "Managed
  by another program", "Uses a folder setting Linkstone doesn't support".
- Needs fixing: "Sharing broke", "A game update undid sharing", "Played while sharing was
  off", "A copy of your main's that no longer updates", "Shares through another account"
  (small fix).

### Change main

In Settings, "Change main", with a warning first. Plain words:

1. Pick the new main from the accounts.
2. If the new main has never had its own addon settings, or already shares the main's:
   "WoW3 will become your main. Everyone keeps the same addon settings. Keybinds and
   macros will come from WoW3 from now on." with "Change main", "Cancel".
3. If the new main has its own addon settings: "WoW3 has its own addon settings. Which
   should everyone use?" with "The ones your accounts use now" and "WoW3's own", and under
   them "The other set is kept and can be brought back." Nothing is preselected except
   "The ones your accounts use now". The two sets are never merged.
4. Progress as in "Working". The settings move to the new main; nobody's addon settings
   change unless the user picked "WoW3's own".
5. Keybinds, macros and HUD layout are not copied straight away. If the new main's differ
   from the others', Home shows "Update 3 accounts".

Refused until fixed: "WoW3's addon settings folder needs fixing before it can be your
main." If the current main's settings are missing: "Your main's addon settings are
missing. Use WoW3's own, or bring back a backup?"

Undoing a main change is a bring back like any other: the user brings back a named set of
settings for named accounts.

### History

Every change as a dated line with the version's icon ("Shared with 4 accounts, 8 Dec") and
"Undo". Undo brings back what that line replaced: it says what comes back, and keeps a
copy of the current state first, so every undo can itself be undone and undos can be done
in any order. For each line it shows which accounts it would change now and what each has
now.

- A backup that has gone: Undo is disabled, with "This backup is missing. It may have been
  moved or deleted, so this change can't be undone from here."
- Part of a backup gone: "Part of this backup is missing (12 of 493 files). Bring back
  what's there?" with "Bring back what's there", "Cancel".
- Older backups made by another tool are listed under their own heading, never touched:
  "Found 3 older backups of addon settings made by another tool. Linkstone leaves them
  where they are."
- Also here: "Back up everything now" (a full copy of that version's settings, saved where
  the user picks), the size of what is stored, and "Backups are kept inside the game
  folder. Uninstalling the game removes them." Nothing is deleted unless the user deletes
  it.
- Each backup folder holds a plain "How to put this back.txt" in player language, for when
  the app can't be opened.

### Settings

One "Advanced" area: game settings and chat windows toggles, share addons between Retail
and its test realm (later), add a folder by hand, show hidden versions, change main (with
a warning), include old accounts, "Tell me after a game update" (off unless turned on),
"Stop sharing everything", "Copy report". On Mac, the line "Mac: preview, not tested with
the game".

## Defaults that are not settings

- Backups are always made.
- The check for broken sharing runs every time the app opens and after every change.
- **Defaults never undo existing sharing.** An account that already shares the main's
  addon settings stays included, whatever its age or Battle.net login. The two rules
  below apply only to accounts that are not already shared.
- Accounts not played for over a year start as "Not included".
- Accounts in another Battle.net login group start as "Not included", labelled "Looks like
  a different Battle.net login": copied macros and keybinds reach that account's server
  copy at its next logout, so a family member's account on the same PC must never be
  swept in. The group holding the chosen main is "yours"; old login-name folders count as
  another group.
- A new licence is offered as soon as its folder appears (after its first login): "New
  licence found".
- Old installs that Battle.net no longer manages are hidden.
- "Tell me after a game update" is off. It is offered once on the finished screen and is
  always in Settings.

## Checks before any change

- That version's game must be closed. No override. The screen says which version and
  carries on by itself once it is closed. Looking at status is always allowed.
- Battle.net itself may stay open. The app waits only while Battle.net is installing,
  updating or repairing that version.
- Checked again right before and right after each account.
- The drive must allow shared folders (not exFAT or FAT32, not a network drive), and the
  game must not sit inside a cloud-synced folder or on cloud placeholder files. These are
  judged on where the folders really are, not on the path as typed (a drive letter made
  with `subst`, or a folder moved elsewhere by another tool, counts as where it leads).
- Only one Linkstone window works on a version at a time.
- Linkstone run as a different Windows user (for example "Run as administrator" on a
  standard account) only looks; it changes nothing.
- Enough free space for what is about to happen.
- Anything left half-done by a crash is finished or put back first, and the user is told
  which.

## Messages

| Situation | Message |
|---|---|
| Game running | "Close World of Warcraft (Retail) to continue. This carries on by itself once it's closed." |
| Battle.net updating | "Battle.net is updating Retail. This carries on when it finishes." |
| Only one account | "Only one account found for Retail. Nothing to share yet. Bought another licence? Log in on it once, then come back." |
| Other account has its own addon settings | "This account has its own addon settings. Your main's will replace them. Theirs are kept and can be brought back." |
| Unsupported drive | "Can't share settings here: WoW is on a drive that doesn't allow it." |
| A file is in use, program known | "Couldn't change WoW2: CurseForge has one of its files open. Close CurseForge and try again." + "Try again" |
| A file is in use, program unknown | "Couldn't change this account: a file was in use. Close anything that has it open and try again. A folder window or a command window open inside WoW's folder can also cause this." + "Try again" |
| Windows won't allow it | "Windows won't let Linkstone change WoW2's settings. They may belong to another Windows user on this PC." + "Try again" |
| Program Files, no permission | "Windows won't let Linkstone change files in this WoW folder. If you always run WoW as administrator, that's why." + "Copy report" |
| Ransomware protection | "Windows security blocked Linkstone from changing your WoW folder. Allow Linkstone under Ransomware protection, then try again." |
| Not enough space | "Not enough free space on drive C: to do this safely. Free up some space and try again." |
| Not enough space to stop sharing | "Giving 4 accounts their own copy needs 480 MB. Drive C: has 210 MB free." |
| Already shared (review row) | "Already shares your main's addon settings." |
| Different login (review row) | "Looks like a different Battle.net login. Only include it if it's yours." |
| Sharing broke | "Sharing broke on WoW2. The folder it used has moved or gone. Until it's fixed, addon changes made on WoW2 aren't saved." + "Fix now" |
| Sharing from an unplugged drive | "WoW2 shared addon settings from drive E:, which isn't connected. Share your main's instead?" + "Share your main's", "Not now" |
| Played while sharing was off | "WoW2 was played while sharing was off, so it saved its own addon settings. Fixing replaces them with your main's. WoW2's are kept and can be brought back." + "Fix now", "Not now" |
| Shared with an outside folder | "WoW2 shares addon settings with a folder outside this game. Share your main's instead?" + "Share your main's", "Leave it" |
| A copy that no longer updates (row) | "Its addon settings are a copy of your main's that no longer updates." |
| Two mains found | "Your accounts share addon settings from two accounts, WoW1 and WoW3. Pick one main. The other's settings are kept and can be brought back." |
| Main's settings kept outside the game | "Your main's addon settings are kept in a folder outside the game, set up by another tool. Linkstone can't share them safely. Pick another main, or undo that setup first." |
| Main's settings folder missing | "Your main's addon settings folder is missing. Pick another main or bring back a backup." |
| Account folder shared by another tool (Details) | "This account's whole folder is shared with another account by another tool. Linkstone leaves it alone." |
| Settings moved by another tool | "Retail's settings have been moved to another place by another tool. Linkstone can't work there yet." |
| Stray file (review row) | "WoW2 has a stray file where its addon settings belong. It will be moved into the backup." |
| Managed by another program | "WoW2's addon settings folder is managed by another program. Linkstone leaves it alone." |
| Unsupported folder setting | "WoW2's folder uses a setting Linkstone doesn't support." |
| Backup folder moved | "Linkstone's backup folder for Retail has been moved. Put it back in the game folder to make changes." |
| Settings were reset | "It looks like Retail's settings were reset. Your old ones are still in the game folder. Set up sharing again?" + "Set up" |
| Main has no macros (finished) | "Your main has no saved macros yet, so other accounts' macros were left as they are." |
| Main's file empty (finished) | "Your main's keybinds file is empty, so it wasn't copied." |
| Alt changed more recently (review row) | "WoW3's keybinds were changed more recently than your main's. They'll be replaced and kept in the backup." |
| Read-only file | "WoW3's keybinds file is locked (read-only). Replace it anyway?" + "Replace it", "Skip" |
| Character keybinds (finished) | "12 characters use their own keybinds, so those weren't changed." |
| Copies keep changing back | "WoW3's keybinds keep changing back. They may be saved on Blizzard's servers for that licence." |
| After bringing back keybinds | "WoW3's old keybinds are back. If you've logged in on WoW3 since sharing, the game may bring the shared ones back from Blizzard's servers." |
| Interrupted, game open | "Linkstone was interrupted last time. Close World of Warcraft (Retail) so it can tidy up." |
| Interrupted, tidied | "Linkstone was interrupted last time. WoW2 was put back as it was." or "... WoW2's sharing was finished." |
| History file damaged | "Linkstone's history file is damaged. Your settings are fine. Nothing will change until this is sorted out." + "Copy report" |
| Newer history | "This history was written by a newer Linkstone. Update Linkstone to make changes." |
| Another window | "Linkstone is already working on Retail in another window." |
| Different Windows user | "Linkstone is running as a different Windows user. Close it and open it normally to make changes." |
| Preferences can't be saved | "Linkstone can't save its preferences on this PC. Everything else still works." |
| Run from a zip | "Unzip Linkstone first, then open it from there." |
| Update notice (system notification) | "A game update undid sharing on Retail. Open Linkstone to fix it." |
| Mac, preview build | "Mac: preview, not tested with the game" |

Mac builds use "Mac" and "folder" where Windows says "PC" and "drive", and add the macOS
permission messages in `MAC.md` section 4.

## Version 1 and later

**Version 1 (Windows):** find installs, propose the main, share (the six things), the
grouped review screen, restore points and undo as bring back, the open-time check and
repair, changed-on-main detection, new-licence detection, change main, test-version
markers, "Tell me after a game update" (opt-in, off by default), "Back up everything
now", "Stop sharing everything", "Copy report".

**Mac:** built and tested in CI from the start, released later, labelled "Mac: preview,
not tested with the game" until a Mac owner has run the `MAC.md` checklist and a link has
survived one game patch. A Mac release needs Apple signing, which is not decided.

**Later:** launcher shortcuts with a low-graphics preset; copy one character's setup to
another; turn data-collecting addons off on other accounts' characters; share addons
between Retail and its test realm; update check for Linkstone itself; an installer that
brings WebView2.

## Open

- How to tell reliably that Battle.net is mid-update for a version (lead: `product.db`
  operation fields; `RESEARCH.md` "Finding installs").
- Whether Battle.net's "Scan and Repair" leaves the `Linkstone` folder in a version folder
  alone.
- Confirm that folder `<number>#<n>` is the licence the game calls "WoW<n>".
- Classic versions have not been checked on a real install.
- Linkstone's own app mark is not designed yet.
- Decisions waiting for the owner are listed in `DECISIONS.md`.
