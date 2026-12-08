# Linkstone design

Agreed 2026-12-08. An independent review reshaped the first drawings; this is the result.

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
| restore point, undo | backup folder, rollback |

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

## Screens

### First run

1. **Finding WoW.** A spinner, shown only if it takes more than a second. If nothing is
   found: "Couldn't find World of Warcraft on this PC." with "Find it myself" and
   "Look again".
2. **"Is this your main?"** One card: the version's icon and name, the proposed main's
   top characters, realm and when it was last played. Buttons: "Yes, continue",
   "Pick another" (the accounts as cards). The app proposes the account that already
   holds the shared addon settings, else the one with the most characters and the most
   recent play. If the chosen account has no characters or far less addon data than
   another: "This account has no characters and almost no addon settings. Most people
   pick the account they play most. Use it anyway?" with "Pick another", "Use it anyway".
3. **"Here's what will happen."** "Shared with these accounts: addon settings, keybinds,
   macros and HUD layout." with one "Change" control that opens the six toggles above.
   Then one row per other account: its name, an Include toggle, and what it will lose
   ("Its addon settings and macros will be replaced by your main's" or "Nothing to
   replace"). One line: "Everything replaced is backed up first. Undo any time from
   History." Buttons: "Share now", "Back". Other versions found are listed below as
   "Forever: set up later".

### Working and finished

Pressing "Share now", "Fix now" or "Update" turns the account rows into progress:
waiting, "Saving a backup", "Sharing", "Checking", then a green tick and "Shared". One
bar and "2 of 4 accounts" above. Progress counts accounts, never files.

Finished: "All set. 4 accounts now share your main's setup." Then "Log in once on each
account to pick up keybinds and macros." and the tip "Playing on two at once? Change
addon settings on your main and close it last." Buttons: "Done", and a quieter "Undo".

If one account fails, the others stay done. The failed one is put back exactly as it was
and shows in red with the reason in plain words and "Try again". Headline: "3 of 4 done."

### Home

- Left rail: each version's icon, name and a status dot. Hidden when only one version is
  visible. At the bottom: History, Settings, and "1 old install hidden" when there is one.
- Version card: one sentence and at most one button.
  - "All 4 accounts up to date" (no button; "Checked just now")
  - "A game update undid sharing on 1 account" + "Fix now"
  - "Your main's keybinds changed" + "Update 3 accounts"
  - "New licence found. Share your main's setup with it?" + "Share", "Not now"
  - "Not set up yet" + "Set up"
  - "Not played on this PC yet. Play it once, then come back." (no button)
- Account list: each account by its characters ("Thunderhoof, Mistweave and 12 more"),
  realm and last played, the in-game licence name ("WoW2") and folder name small and
  grey, and one status. Clicking opens Details: what is shared with this account, a
  nickname, the Include toggle.

### Statuses

One per account, the worst one wins: **Main**, **Up to date**, **Needs update**,
**Needs fixing**, **Not included**.

### History

Every change as a dated line ("Shared with 4 accounts, 8 Dec") with "Undo". Undo says
what comes back and keeps a copy of the current state. Also here: "Back up everything
now" (a full copy of that version's settings) and the size of what is stored. Nothing is
deleted unless the user deletes it.

### Settings

One "Advanced" area: game settings and chat windows toggles, share addons between Retail
and its test realm, add a folder by hand, show hidden versions, change main (with a
warning), include old accounts, "Tell me after a game update", "Stop sharing everything",
"Copy report".

## Defaults that are not settings

- Backups are always made.
- The check for broken sharing runs every time the app opens and after every change.
- Accounts not played for over a year start as "Not included".
- Accounts that belong to a different Battle.net account start as "Not included": copied
  macros and keybinds reach that account's server copy at its next logout, so a family
  member's account on the same PC must never be swept in.
- A never-played licence is included.
- Old installs that Battle.net no longer manages are hidden.

## Checks before any change

- That version's game must be closed. No override. The screen says which version and
  carries on by itself once it is closed. Looking at status is always allowed.
- Battle.net itself may stay open. The app waits only while Battle.net is installing,
  updating or repairing that version.
- Checked again right before each account.
- The drive must allow shared folders (not exFAT or FAT32, not a network drive), and the
  game must not sit inside a cloud-synced folder.
- Anything left half-done by a crash is finished or put back first.

## Messages

| Situation | Message |
|---|---|
| Game running | "Close World of Warcraft (Retail) to continue. This carries on by itself once it's closed." |
| Battle.net updating | "Battle.net is updating Retail. This carries on when it finishes." |
| Only one account | "Only one account found for Retail. Nothing to share yet. Bought another licence? Log in on it once, then come back." |
| Other account has its own addon settings | "This account has its own addon settings. Your main's will replace them. Theirs are kept and can be brought back." |
| Unsupported drive | "Can't share settings here: WoW is on a drive that doesn't allow it." |
| A file is in use | "Couldn't change this account: a file was in use. Close anything that has it open and try again." |

## Version icons

Blizzard's own flat icon set, one per game family, shown whole and unaltered. Versions
that share a family's icon get a small tag beside it.

| Version | Icon | Tag |
|---|---|---|
| Retail | World of Warcraft | |
| Retail test realms, beta | World of Warcraft | PTR, PTR 2, Beta |
| Classic (currently Mists of Pandaria) | Classic, mint | |
| Classic test realm | Classic, mint | PTR |
| Classic Era | Classic, gold | |
| Classic Era test realm | Classic, gold | PTR |
| Burning Crusade Anniversary | Classic, green | |
| Forever | Forever | |
| Forever test client | Forever | Test |
| Titan Reforged (China) | none found yet | |

Icons get a slot of at least 32 px in lists, and the version's name is always beside them.

## Version 1 and later

**Version 1:** find installs, propose the main, share (the six things), restore points and
undo, the open-time check and repair, changed-on-main detection, new-licence detection,
"Stop sharing everything", "Copy report".

**Later:** "Tell me after a game update"; launcher shortcuts with a low-graphics preset;
copy one character's setup to another; turn data-collecting addons off on other accounts'
characters; share addons between Retail and its test realm; update check.

## Open

- Bundle the icons or fetch them from Blizzard on first run.
- How to tell reliably that Battle.net is mid-update for a version.
- Confirm that folder `<number>#<n>` is the licence the game calls "WoW<n>".
- Classic versions have not been checked on a real install.
