# Linkstone design

What the user sees and why. Agreed 2026-12-08 after an independent review; updated
2026-12-09 with the owner's decisions (`DECISIONS.md`), the mandatory amendments of
`FAILURE-MODES.md`, and, later that day, the interface direction in `docs/ux/DIRECTION.md`,
which followed the owner's review of the first build and is folded in below.

Where to find the detail:

- `docs/ux/DIRECTION.md`: the rulings, and the order when the specs disagree. It wins
  over this file on screens, wording, account presentation and button placement.
- `docs/ux/FLOW.md`: every screen, the term table, version names, account presentation,
  button rules (the base spec). `docs/ux/CLARITY.md`: fixes on top. `docs/ux/MOTION.md`:
  motion. This file does not copy them.
- `src/text/en.ts`: the exact words on screen. Wording marked "new wording, owner has not
  reviewed" there is not approved yet.
- `FAILURE-MODES.md`: the authority for every failure case behind the states and messages
  below.

This file keeps what the specs do not cover: what is linked and copied, defaults, the
checks before any change, the safety rules, the look-only states and the messages per
situation.

## Who it is for

Players with more than one WoW licence on a Battle.net account. They know their characters,
not their folders. They will not read a manual. Every screen answers one question, has at
most one main button, and starts with a safe default.

## Words

The verb is **link**. An account is linked to your main, or it is not. "Link" is used for
the act ("Link now"), the state ("Linked"), its loss ("A game update unlinked WoW2") and its
undoing ("Unlink all accounts"). Things are never linked: a linked account *uses* your
main's addon settings, keybinds, macros and HUD layout. Because Battle.net also uses "link"
for attaching a licence to a Battle.net account, headings and buttons other than "Link now"
name what is linked ("Link 3 accounts", "Link your Retail accounts"). Full term table:
`FLOW.md` section 2.

| Use | Not |
|---|---|
| main, other accounts | master, slave, source, target |
| link, linked, unlink | share, shared, sync, junction, symlink |
| addon settings, keybinds, macros, HUD layout | SavedVariables, bindings-cache, Edit Mode cache, WTF |
| version (Retail, Forever...) | flavour, product, install type |
| backup, bring back, undo | restore point (on screen), rollback |
| fix, update | repair, sync |
| Battle.net login | Battle.net account ("account" already means each licence here) |
| PC, drive (Windows); Mac, folder (macOS) | the other platform's words |

"Copy report" stays: it copies text to the clipboard. In messages below, "WoW2" stands for
the account's display name: its nickname if the user set one, else the in-game licence
name ("WoW2", or the old-style account name for accounts that have one). The same display
name is used in every row, card, message and History line. The folder name
(`<number>#<n>`) never appears outside the Details panel.

## What a linked account uses

Inside one version, from the main account to each other account:

| Thing | How | Default |
|---|---|---|
| Addon settings | The other account uses the main's folder directly, through a link. Always in step. | On |
| Keybinds | Copied. Offered again when the main's change. | On |
| Macros | Copied. | On |
| HUD layout | Copied. | On |
| Game settings (camera, nameplates, chat options) | Copied. The file also holds "seen" flags. | Off |
| Chat windows | Copied. | Off |

Copies take effect the next time that licence logs in, and are kept once it logs out
normally. Nothing is ever linked between versions. Character folders are never touched.

The user learns one idea and one habit, said once on the finished screen and in Details:
"Addon settings stay in step by themselves. When you change keybinds, macros or HUD layout
on your main, Linkstone offers to update the others." The app compares the main's copied
files by content and says when they have changed (`FLOW.md` 2.2).

## Version names and icons

- Blizzard's own icons, one per game family, bundled unaltered
  (`src/assets/version-icons/`). **Nothing is drawn on or around an icon**: no letters,
  flags, chips or badges. The name beside the icon says which version it is.
- Names (`FLOW.md` 3.1): Retail, Retail test realm, Retail test realm 2, Retail beta,
  Retail alpha, Classic, Classic test realm, Classic Era, Classic Era test realm, Burning
  Crusade Anniversary, Forever, Forever test client, Titan Reforged. Every test version's
  name starts with its parent's name.
- **Classic is named by its current expansion** when the build tells us ("Mists of
  Pandaria Classic"), falling back to "Classic".
- Names are never shortened. In the left rail a long name wraps under itself, not under the
  icon. Test versions are indented under their parent with a slightly smaller icon.
- Titan Reforged has no icon; it keeps an empty slot so names line up.
- The app's own window and taskbar icon is Linkstone's own mark
  (`src/assets/linkstone-mark.svg`, `src-tauri/icons/`), never a game icon.

## Screens

Detail, layout and every state: `FLOW.md` sections 4 to 7, with `CLARITY.md`'s fixes and
`DIRECTION.md`'s rulings. What each screen is for:

### Buttons

The main button sits bottom right; "Back" or "Cancel" sits directly to its left;
reassurance sits bottom left in the same footer. One order everywhere, including inline
confirmations and Details. Enter presses the main button; Esc cancels or closes.

### First open

1. **Looking for WoW.** Linkstone's mark at once, a spinner only if it takes more than a
   second. Nothing found: "Couldn't find World of Warcraft on this PC." with "Find it
   myself" and "Look again". Only one account: "Only one account here, so there's nothing
   to link yet."
2. **"Which account is your main?"** No separate welcome screen: this is it. One line that
   defines the word: "The one you play most. Linkstone makes your other accounts use its
   addon settings, keybinds, macros and HUD layout." A quiet safety line: "Nothing changes
   until you press Link now. Everything replaced is backed up first." Then one pick list
   with the suggestion preselected, accounts in licence order, old ones folded away. A
   warning (no characters, far fewer addon settings, a different Battle.net login,
   accounts already linked to another main) is a line under the list, and the main button
   relabels itself ("Use WoW4 anyway") rather than opening a dialog. "Do this later" is a
   quiet text button bottom left. "Is it safe?" (four short lines on what Linkstone
   changes and how to undo it) is one click away, here and in Settings.
3. **"Here's what will change."** One sentence naming the main ("3 accounts will be linked
   to WoW1. They'll use its addon settings, keybinds, macros and HUD layout."), with a
   "Change" control for the six things above. Then only the accounts that will change,
   each with what it loses ("Replaced, and kept in a backup: ..."). Accounts left out are a
   quiet group below: shown open when there are three or fewer, folded behind "Not linking
   (n)" when there are more. The main is not a row. Main button "Link now".
4. **Linking.** The rows turn into progress: Waiting, Backing up, Linking, Checking, then
   a tick and Linked. Progress counts accounts, never files. Waiting screens carry Cancel
   and "Nothing has changed yet." Pace and minimum display times: `MOTION.md`.
5. **Linked.** The ticked rows stay as the proof, with the headline ("Linked. 3 accounts
   now use WoW1's setup."), the mark's closing rings and at most three short guidance
   lines. "Next: Forever" when another version is waiting; Undo bottom left.

If one account fails, the others stay done. The failed one is put back exactly as it was
and shows the reason in plain words with "Try again". Headline: "3 of 4 linked."

### Home

- **Left rail:** each installed version's icon and name in a fixed order (`FLOW.md` 3.2).
  A dot appears only when a version needs attention; there is no green dot for "fine".
  At the bottom: History, Settings, and "1 old install hidden" when there is one.
- **Version page:** the version's card (one sentence, at most one button, and "Check
  again" beside the last-checked time), then the accounts: the main, the linked accounts,
  then "Not linked (n)".
- **Account rows** show the display name as the title and up to three recent characters
  beneath with "and N more": realms on Retail-style versions, playstyles (PvE, PvP, RP,
  RP-PvP, Hardcore) on Forever. Recently played characters lead; characters not played
  for over a year are muted. Rows keep their licence order and are never re-sorted by
  status. Sizes: `FLOW.md` 4.7.
- **Details** (a side panel): the full character list grouped by realm or playstyle and
  sorted by last played, what this account uses from your main, a nickname, the Link
  toggle, why it is not linked or needs fixing, and "Fix now" for a broken account. The
  folder name appears here only, small, for support.
- **Every card that asks for something carries the button for it**, or a short numbered
  how-to when the way out is outside Linkstone.
- **Take over another tool's setup:** where an account's addon settings point somewhere
  other than the main, the card offers "Let Linkstone manage this", which goes through the
  normal review screen. Accounts another tool already linked to the main correctly are
  simply "Linked".

### Statuses and colours

One status per account: **Main**, **Linked**, **Needs update**, **Needs fixing**, **Not
linked**, plus **New, not linked yet** and **Not checked** (grey, when the app cannot
check, for example in a look-only version). One source of truth: the version card is never
rosier than its worst row, a row never claims more than is known, and the main's row
always says Main. The interface works the status out from what the core sends
(`src/api/CONTRACT.md` "Status rules"), and a test enforces the rule for every sample
scenario.

Colour: red only for "broken, needs fixing"; amber only for "needs update" and questions;
grey for not linked and not checked. Green appears only as the success tick while linking
and on the finished state.

Reasons (exact words in `en.ts`): Not linked: "You chose not to link it", "Different
Battle.net login", "Not played for over a year", "Set up by another tool", "Managed by
another program", "Uses a folder setting Linkstone doesn't support". Needs fixing: "The
link broke", "A game update unlinked it", "Played while unlinked", "Has an old copy of your
main's addon settings", "Linked through another account" (a small fix).

**What "Needs fixing" puts at stake** is said under the card, so nobody postpones a fix
without knowing: a broken link means addon changes made on that account aren't saved; a
game update that unlinked it means it uses its own addon settings, not your main's; played
while unlinked means fixing replaces what it saved, which is kept and can be brought back.

### Change main

In Settings. Pick the new main from the accounts.

- New main with no addon settings of its own, or already linked: "WoW3 will become your
  main. Everyone keeps the same addon settings. Keybinds and macros will come from WoW3
  from now on."
- New main with its own addon settings: "WoW3 has its own addon settings. Which should
  everyone use?" with "The ones your accounts use now" (preselected) and "WoW3's own", and
  "The other set is kept and can be brought back." The two sets are never merged.
- Progress as in Linking. Keybinds, macros and HUD layout are not copied straight away; if
  the new main's differ, Home shows "Update 3 accounts".
- Refused until fixed when the new main's folder is not usable; when the current main's
  settings are missing, the user is offered the new main's own or a backup.
- A change of main is not undone directly: the user changes the main back. Undo of an
  operation from before a main change is refused until the main is changed back ("This was
  done before you changed your main, so it can be undone only after you change the main
  back.").

### History

Every change as a dated line with the version's icon and what it did ("Linked 3 accounts",
"Fixed 1 link", "Changed main to WoW3", "Unlinked 4 accounts", "Brought back 2 accounts").
Undo on a line brings back what that line replaced: it says what comes back and what each
account has now, keeps a copy of the current state first, and works in any order. After an
undo, one sentence says what is now true. "Show in File Explorer" opens a line's backup.

- A backup that has gone: Undo is disabled with a plain reason. Part of a backup gone:
  "Bring back what's there?" after saying how much is missing.
- Accounts found already linked by another tool get a History line saying so, and that
  unlinking gives each its own copy back.
- Older backups made by another tool are listed under their own heading, never touched.
- The size of what is stored, and "Backups are kept inside the game folder. Uninstalling
  the game removes them." Nothing is deleted unless the user deletes it.
- Each backup folder holds a plain "How to put this back.txt" in player language, for when
  the app can't be opened.
- "Back up everything now" is designed as a page action here (a full copy of that
  version's settings, saved where the user picks). **Not built yet**: the command answers
  "not built yet" in every build, and the interface hides the button until it is.

### Settings

Two groups (`FLOW.md` 7.5, `CLARITY.md` fix 10). Group 1, named after the selected
version: "Also use your main's" with Game settings and Chat windows, "Change main", and,
last, in a separated danger area, "Unlink all accounts" (its dialog says exactly what it
does, focus on Cancel). Group 2, "Linkstone": "Tell me if a game update breaks a link",
"Show hidden versions", "Include old accounts", "Add a folder by hand", "Copy report",
and "Is it safe?". On Mac, the line "Mac: preview, not tested with the game".

"Tell me if a game update breaks a link" is designed (opt-in, off by default, offered once
on the finished screen, checks at Windows sign-in) but **not built yet**: the command
answers "not available yet" in every build. The finished screen still shows the offer, and
pressing "Turn on" gets the look-only preview line.

### Look-only

Two different things show the same calm, look-only face:

- **The look-only build** (the default build today, `ARCHITECTURE.md` 6.9). It shows real
  installs, accounts, characters and statuses, and the review screen shows what *would*
  change ("Here's what would change"), but it cannot change anything: "This preview can
  only look. Linking arrives in the next build." and "A preview: nothing here changes your
  game."
- **A look-only version** inside a build that can make changes: recovery could not tidy
  up, the history file is damaged or newer, the settings were moved by another tool,
  Linkstone runs as another Windows user, another window is working, the backup folder
  was moved, the main's folder is unusable, the drive or a cloud folder does not allow
  links. The card says why, says the game works as normal, and carries the way out (a
  button or a numbered how-to, and "Copy report"). Accounts there read "Not checked".

### Dev-only

The scenario switcher and icon sheet exist only in development builds and never ship.

## Defaults that are not settings

- Backups are always made.
- The check for broken links runs every time the app opens, on "Check again", and after
  every change.
- **Defaults never undo an existing link.** An account already linked to the main stays
  included, whatever its age or Battle.net login. The two rules below apply only to
  accounts that are not linked yet.
- Accounts not played for over a year start not linked.
- Accounts in another Battle.net login group start not linked, labelled "Looks like a
  different Battle.net login": copied macros and keybinds reach that account's server copy
  at its next logout, so a family member's account on the same PC must never be swept in.
  The group holding the chosen main is "yours"; old login-name folders count as another
  group.
- A new licence is offered as soon as its folder appears (after its first login): "New
  account found: WoW5. Link it to your main?"
- Old installs that Battle.net no longer manages are hidden.
- The main of record is the one the install's own history names (`<version>\Linkstone`),
  not the one saved in this PC's preferences, so it holds for every Windows user and after
  the preferences are lost. With no history, the app suggests the account existing links
  lead to; picking a different one asks first ("Your accounts are already linked to WoW1.
  Picking WoW3 makes it the main instead. WoW1's addon settings are kept and can be
  brought back.").

## Checks before any change

- That version's game must be closed. No override. The screen says which version and
  carries on by itself once it is closed. Looking at status is always allowed.
- Battle.net itself may stay open. Designed: wait while Battle.net is installing, updating
  or repairing that version. **Not built**: there is no reliable signal yet (`RESEARCH.md`
  "Finding installs"), so the app never waits for it; the check after every change catches
  an update that removed links.
- Checked again before and after each account.
- The drive must allow links (not exFAT or FAT32, not a network drive), and the game must
  not sit inside a cloud-synced folder or on cloud placeholder files. Judged on where the
  folders really are, not the path as typed (a `subst` drive letter, or a folder moved
  elsewhere by another tool, counts as where it leads).
- Only one Linkstone window works on a version at a time, and one change at a time in the
  app.
- Linkstone run as a different Windows user (for example "Run as administrator" on a
  standard account) only looks; it changes nothing.
- Enough free space for what is about to happen.
- Anything left half-done by a crash is finished or put back first, and the user is told
  which.
- The main's settings folder is pinned for the whole run: if it changes mid-run, the run
  stops, the current account is put back, and the screen says so.
- The plan shown is the plan run: if anything changed since the review screen, nothing is
  done and the new plan is shown.

## Messages

The situation and the gist; the exact words are in `src/text/en.ts`. Refusals lead with
"Nothing was changed." Mac builds say "Mac" and "folder" where Windows says "PC" and
"drive", and add the macOS permission messages in `MAC.md` section 4.

| Situation | Message (gist) |
|---|---|
| Game running | "Close World of Warcraft (Retail) to continue. This carries on by itself once it's closed." |
| Battle.net updating (designed, not built) | "Battle.net is updating Retail. This carries on when it finishes." |
| Only one account | "Only one account found for Retail, so there's nothing to link yet. Bought another licence? Log in on it once, then come back." |
| Other account has its own addon settings (review row) | Replaced, and kept in a backup |
| Unsupported drive | "Can't link accounts here: WoW is on a drive that doesn't allow it." |
| Cloud folder | "Can't link accounts here: WoW is inside your OneDrive folder, which keeps copies of everything in it." |
| A file is in use, program known | "Couldn't link WoW2: CurseForge has some of its files open. Close CurseForge, then press Try again." |
| A file or the folder is in use, program unknown | "Couldn't link WoW2: something is using its files or its folder. Close your addon manager and any File Explorer windows in the WoW folder, then press Try again." |
| Windows won't allow it | "Windows won't let Linkstone change WoW2's settings. They may belong to another Windows user on this PC." |
| Program Files, no permission | "Windows won't let Linkstone change files in this WoW folder, usually because WoW is set to run as administrator." + "Copy report" |
| Ransomware protection | "Windows security blocked Linkstone from changing your WoW folder." + the steps and "Open Windows Security" |
| Not enough space | Says how much is needed and how much is free on that drive |
| Not enough space to unlink | "Unlinking 4 accounts needs 480 MB, so each keeps its own copy. Drive C: has 210 MB free." |
| Already linked (review row) | "Already linked to your main." |
| Different login (review row) | "Looks like a different Battle.net login. Only link it if it's yours." |
| Link broke | "WoW2's link broke. The folder it used has moved or gone." + what is at stake + "Fix now" |
| Linked to an unplugged drive | "WoW2 is linked to addon settings on drive E:, which isn't connected. Link it to your main instead?" |
| Played while unlinked | "WoW2 was played while it was unlinked, so it saved its own addon settings." + "Fixing replaces them with your main's. WoW2's are kept and can be brought back." |
| Linked to an outside folder | "WoW2 is linked to a folder outside this game. Link it to your main instead?" + "Link to your main", "Leave it", or "Let Linkstone manage this" |
| An old copy of the main's (row) | "Has an old copy of your main's addon settings" |
| Linked to two mains | "Your accounts are linked to two different mains, WoW1 and WoW3. Pick one. The other's addon settings are kept and can be brought back." |
| Main's settings kept outside the game | "WoW1's addon settings are kept in a folder outside the game, set up by another tool. Linkstone can't link to them safely. Pick another main, or undo that setup first." |
| Main's settings folder missing | "WoW1's addon settings folder is missing. Pick another main or bring back a backup." |
| Account folder joined by another tool (Details) | Another tool has joined this account's whole folder to another account; Linkstone leaves it alone |
| Settings moved by another tool | "Retail's settings have been moved to another place by another tool. Linkstone only works with them inside the game folder." |
| Unexpected file (review row) | "WoW2 has an unexpected file where its addon settings go. It will be moved into the backup." |
| Managed by another program | Leaves it alone |
| Case-sensitive folder | "Left out: its folder treats capital letters as different, which Linkstone can't link safely." |
| Other accounts use this folder (review row) | "2 other accounts use WoW3's settings now, as if it were a main. They will use your main's instead." |
| Links inside a settings folder (review row) | "A link inside its settings folder is kept as it is." |
| Backup folder moved | "Linkstone's backup folder for Retail has been moved. Put it back in the game folder to make changes." |
| Settings were reset | "It looks like Retail's settings were reset. Your old ones are still in the game folder. Link your accounts again?" + "Link again" |
| Main has no macros (finished) | "Your main has no saved macros yet, so other accounts' macros were left as they are." |
| Main's file empty (finished) | "Your main's keybinds file is empty, so it wasn't copied." |
| Alt changed more recently (review row) | "WoW3's keybinds were changed more recently than your main's." |
| Read-only file | "WoW3's keybinds file is locked (read-only). Replace it anyway?" + "Replace it", "Skip" |
| Character keybinds (finished) | "12 characters use their own keybinds, so those weren't changed." |
| Copies keep changing back | "WoW3's keybinds keep changing back. They may be saved on Blizzard's servers for that licence." |
| After bringing back keybinds | "WoW3's old keybinds are back. If you've logged in on WoW3 since it was linked, the game may bring your main's back from Blizzard's servers." |
| Main's folder changed mid-run | "Stopped: your main's settings changed" + who was put back and that the others weren't touched |
| Plan changed since the review | "Something in the WoW folder changed since this was checked, so nothing was done yet. This is what will change now." |
| Something unexpected found by recovery | A headline per kind, "Nothing was lost.", and "Linkstone only looks at this version until this is sorted out." |
| Interrupted, game open | "Linkstone was interrupted last time. Close World of Warcraft (Retail) so it can tidy up." |
| Interrupted, tidied | "WoW2 was put back as it was." or "WoW2's link was finished." |
| History file damaged | "Linkstone's record of past changes is damaged. Your settings and game are fine." + "Copy report" |
| Newer history | "A newer Linkstone was used here. Update Linkstone to make changes." |
| Another window | "Linkstone is already working on Retail in another window." |
| Different Windows user | "Linkstone is running as a different Windows user. Close it and open it normally to make changes." |
| Preferences can't be saved | "Linkstone can't save its preferences on this PC. Everything else still works." |
| Run from a zip | "Unzip Linkstone first, then open it from there." |
| WebView2 missing (native message box) | Explains the free Microsoft component and offers its download page |
| Update notice (designed, not built) | "A game update unlinked your Retail accounts. Open Linkstone to fix it." |
| Mac, preview build | "Mac: preview, not tested with the game" |

## Version 1 and later

**Version 1 (Windows):** find installs, propose the main, link (the six things), the review
screen, backups and undo as bring back, the open-time check and fix, changed-on-main
detection, new-licence detection, take over another tool's setup, change main, unlink all,
"Copy report", "Is it safe?". Designed for version 1 but not built yet: "Tell me if a game
update breaks a link" (opt-in), "Back up everything now", waiting for Battle.net updates.

**Mac:** compiled and core-tested in CI, released later, labelled "Mac: preview, not tested
with the game" until a Mac owner has run the `MAC.md` checklist and a link has survived one
game patch. A Mac release needs Apple signing, which is not decided.

**Out for now** (`DIRECTION.md` 16): an "All versions" overview page and "Fix all" (the
rail's attention dots cover it); class colours (later, only if the data is there: the game
does not store class or level outside addon data, `CHARACTERS.md` section 5).

**Later:** launcher shortcuts with a low-graphics preset; copy one character's setup to
another; turn data-collecting addons off on other accounts' characters; use Retail's
addons on its test realm; an update check for Linkstone itself; an installer that brings
WebView2; a light theme (only the dark theme exists).

## For the owner to confirm

One list, gathered from `DIRECTION.md`, `FLOW.md` section 10, `DECISIONS.md` and
`src/text/en.ts`. Nothing here is decided until the owner says so.

Interface:

1. "WoW2" as the account title, with characters beneath (or the newest character as the
   title).
2. "Linked" as the healthy status word (over "Up to date").
3. Classic named by its expansion ("Mists of Pandaria Classic").
4. The pace of the linking sequence (about 3.5 seconds for an instant four-account run).
5. "Do this later" on the pick screen (remove it if first run should be a single path).
6. "Retail test realm 2": Battle.net's own label for the second PTR was not checked.
7. Every line in `src/text/en.ts` marked "new wording, owner has not reviewed" (the four
   "Is it safe?" lines, undo and History wording, the look-only preview lines, several
   refusals and progress titles).
8. A light theme, and when.

Product and release:

9. The app identifier `io.github.egsherlock.linkstone` (provisional; it must not change
   once a build has been given to anyone).
10. Windows code signing: unsigned ("Unknown publisher"), SignPath Foundation (needs an
    open-source repo with a public CI build), a Certum open-source certificate (about
    EUR 69 a year), or the Microsoft Store (may restrict writing into the game folder).
11. Open source or private (decides SignPath eligibility and whether CI minutes are free).
12. Paying for Apple signing (Developer ID and notarisation, 99 USD a year), needed for any
    Mac release; and finding a Mac tester with WoW to run the `MAC.md` checklist.
13. The update notice trigger: check only at Windows sign-in (planned), or also watch while
    signed in, which needs Linkstone running in the background.
14. The first run of a build with changes on a real install: the order in
    `REVIEW-ENGINE-2.md` section 7 (the rehearsal on a copy first, then one real non-main
    account), each run with his word.
15. Real-machine checks that need his say per run: a game patch on a linked install, a
    Battle.net "Scan and Repair" with the `Linkstone` folder present, a Program Files
    install, copied keybinds and macros kept after login and logout (`FAILURE-MODES.md`
    section 6, items 25-28).

Settled since the earlier lists, kept for the record: the on-icon marker and its trademark
review (no marks are drawn now), flag colours (no flags), Linkstone's own mark (designed),
installing Build Tools and rustup (installed).

## Open questions

- How to tell reliably that Battle.net is mid-update for a version (lead: `product.db`
  operation fields; `RESEARCH.md` "Finding installs").
- Whether Battle.net's "Scan and Repair" leaves the `Linkstone` folder in a version folder
  alone.
- Confirm on more installs that folder `<number>#<n>` is the licence the game calls
  "WoW<n>" (checked on one install, `CHARACTERS.md` section 6).
- Classic versions have not been checked on a real install.
- Forever's playstyle comes from codes in the character list file, with medium confidence
  (one ruleset seen locally, `CHARACTERS.md` 3.3).
