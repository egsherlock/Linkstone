# Linkstone design

What the user sees and why. Agreed 2026-12-08 after an independent review; updated
2026-12-09 with the owner's decisions (`DECISIONS.md`), the mandatory amendments of
`FAILURE-MODES.md`, the interface direction in `docs/ux/DIRECTION.md`, and, that evening,
the screens as built after the polish pass (commit `7de65ab`) and later interface commits up
to `af6b961`, and the copy options of `COPY-OPTIONS.md`.

Where to find the detail:

- `docs/ux/DIRECTION.md`: the rulings, and the order when the specs disagree. It wins
  over this file on screens, wording, account presentation and button placement.
- `docs/ux/POLISH.md`: the newest layer: the visual system, one specification per
  component, layout per screen, class colours, accessibility. `docs/ux/FLOW.md`: every
  screen, the term table, version names, account presentation, button rules (the base).
  `docs/ux/CLARITY.md`: fixes on top. `docs/ux/MOTION.md`: motion. This file does not copy
  them.
- `src/text/en.ts`: the exact words on screen. Wording marked "new wording, owner has not
  reviewed" there is not approved yet.
- `COPY-OPTIONS.md`: what each settings file holds and what Linkstone copies.
- `FAILURE-MODES.md`: the authority for every failure case behind the states and messages
  below.

This file keeps what the specs do not cover: what is linked and copied, defaults, the
checks before any change, the safety rules, the look-only states and the messages per
situation, and a short account of each screen as built.

## Who it is for

Players with more than one WoW licence on a Battle.net account. They know their characters,
not their folders. They will not read a manual. Every screen answers one question, has at
most one main button, and starts with a safe default.

## Words

The verb is **link**. An account is linked to your main, or it is not. "Link" is used for
the act ("Link now"), the state ("Linked"), its loss ("A game update unlinked WoW2") and its
undoing ("Unlink", "Unlink all accounts"). Things are never linked: a linked account *uses*
your main's addon settings, and gets copies of its keybinds, macros and HUD layout. Because
Battle.net also uses "link" for attaching a licence to a Battle.net account, headings and
buttons other than "Link now" name what is linked ("Link 3 accounts", "Link WoW3"). Full
term table: `FLOW.md` section 2.

| Use | Not |
|---|---|
| main, other accounts | master, slave, source, target |
| link, linked, unlink | share, shared, sync, junction, symlink |
| addon settings, keybinds, macros, HUD layout, camera, nameplates, chat options, gameplay options | SavedVariables, bindings-cache, config-cache, Edit Mode cache, WTF |
| version (Retail, Forever...) | flavour, product, install type |
| backup, bring back, undo, put back | restore point (on screen), rollback |
| fix, update | repair, sync |
| Battle.net login | Battle.net account ("account" already means each licence here) |
| PC, drive, File Explorer (Windows); Mac, folder, Finder (macOS); computer, folder, file manager (Linux) | another system's words |

Words by system (DECISIONS 2026-12-10, night, item 7; `src/text/en.ts`, the helpers `pc()`, `driveWord()`, `signIn()` and `fileManager()`). The macOS and Linux words are new wording the owner has not reviewed.

| | Windows | macOS | Linux |
|---|---|---|---|
| The machine | PC | Mac | computer |
| A drive by its name | drive C: | (no name is sent: the place is left out) | (the same) |
| A drive as a thing plugged in (removable, network, not connected) | drive | disk | disk |
| The file manager | File Explorer | Finder | file manager |
| Signing in | Windows | your Mac | your computer |
| Another user | another Windows user on this PC | another user on this Mac | another user on this computer |
| Opened with raised rights | Run as administrator | (nothing said) | started with sudo |
| A folder it may not change | WoW set to run as administrator | Blizzard's steps for resetting game folder permissions | the folder belongs to another user |

macOS and Linux have no drive letters, so the backend sends an empty drive name there and every sentence that names one reads without it: "Linkstone needs 120 MB free and there is 40 MB." On Linux nothing names a Windows-only thing (drive letters, Program Files, Run as administrator, Windows Security, WebView2).

"Copy report" stays: it copies text to the clipboard. In messages below, "WoW2" stands for
the account's display name: its nickname if the user set one, else the in-game licence
name ("WoW2", or the old-style account name for accounts that have one). The same display
name is used in every row, card, message and History line. The folder name
(`<number>#<n>`) never appears outside the Details panel.

## What a linked account uses

Inside one version, from the main account to each other account (`COPY-OPTIONS.md`
section 6). The switches are one app-wide set, in Settings ("What Linkstone copies"); they
apply to every version and are used the next time the user links or updates. The link
flow's last page, "Choose what to copy", shows the same rows; a switch there changes the
saved switches, so there is one set of choices and Settings shows what was chosen there.

| Thing | How | Default |
|---|---|---|
| Addon settings | The other account uses the main's folder directly, through a link. Always in step. This is linking itself, so it has no switch. | On |
| Keybinds | The main's file copied. Characters set to use their own keybinds keep them. Offered again when the main's change. | On |
| Macros | The main's general macros copied (not character macros). | On |
| HUD layout | The main's Edit Mode layouts copied. Characters keep the layout they chose. | On |
| Camera, Nameplates, Chat options, Gameplay options ("Game options") | Only the chosen settings of each group are copied, merged into the other account's own options file; everything else in that file stays its own. Settings that must not travel between licences are in no group. | Off |

Copies take effect the next time that licence logs in, and are kept once it logs out
normally. Nothing is ever linked between versions. Character folders are never touched.
The old "Game settings" and "Chat windows" switches are gone: chat windows and tabs are set
per character and are not copied. **The four game options stay off by default until the
owner's in-game test shows the game accepts a merged file at login.**

The user learns one idea and one habit, said once on the finished screen and in Details:
"Addon settings stay in step by themselves. When you change keybinds, macros or HUD layout
on your main, Linkstone offers to update the others." The app compares the main's copied
files and settings groups by content and says when they have changed.

**A main that looks wiped** (`IMPROVEMENTS.md` 1.3). Keybinds and macros reach Blizzard's
servers at the next logout, so a wiped main must never spread. Linkstone asks before any
run, when "Link now" is pressed and before a one-press Update or Fix:

- After an earlier copy, when the main holds far less than what the accounts got last
  time: "Your main's macros look reset (53 before, none now). Copy them to your other
  accounts anyway?", with "Skip macros this time" first and default, and "Copy anyway".
- On a first link, when the main holds far less than an account's own: "Your main has 2
  keybinds; WoW3 has 200. Copy your main's keybinds to it anyway?". Only the accounts at
  risk are held back; the others get the copy, and "Choose what to copy" says under that
  thing what was held back, naming the account.
- Whenever the main's file holds none at all while an account has some, it always asks.
- The same for a chosen game-options group the main's file lacks.

Unanswered, that thing is left out and the rest goes ahead. Very small sets (under 10
keybinds or 3 macros) are below the guard's floor and are copied without a question.

**Read-only files** are never a blocking question. A read-only keybinds, macros or layout
file on an account shows a quiet line under that thing on "Choose what to copy" ("WoW5's
keybinds are read-only and will be left alone.") with "Replace anyway"; it is replaced only
if the user presses that. A read-only game options file is always left alone, with a line saying so.

## Version names and icons

- Blizzard's own icons, one per game family, bundled unaltered
  (`src/assets/version-icons/`). **Nothing is drawn on or around an icon**: no letters,
  flags, chips or badges. The name beside the icon says which version it is.
- Names (`FLOW.md` 3.1): Retail, Retail test realm, Retail test realm 2, Retail beta,
  Retail alpha, Classic, Classic test realm, Classic Era, Classic Era test realm, Burning
  Crusade Anniversary, Forever, Forever test client, Titan Reforged. **Classic is named by
  its current expansion** when the build tells us ("Mists of Pandaria Classic").
- Names are never shortened. In the left rail a long name wraps under itself. Test
  versions are indented under their parent with a slightly smaller icon. Titan Reforged has
  no icon; it keeps an empty slot so names line up.
- The app's own window and taskbar icon is Linkstone's own mark, never a game icon.
- **Linkstone's mark** (the owner chose "A, Linked stones, refined" on 2026-12-10): two
  linked stones, one grey, one gold, each a rounded squircle (superellipse, exponent 3.2),
  heavier strokes than the first mark, the pair centred in its square; the grey stone
  passes over the gold at the top crossing and under it at the bottom. One geometry in
  three places: `src/assets/linkstone-mark.svg` (header, start screen), the app icon
  `src/assets/linkstone-app-icon.svg` (the mark on a dark rounded tile; the source of
  `src-tauri/icons/`), and the finished screen's mark, drawn inline from
  `src/ui/markGeometry.ts` so its stones can slide together; a test keeps the three equal.
  In the Windows icon the 16, 24, 32 and 48 px sizes (and `32x32.png`) draw the mark larger
  on a full tile, so it still reads at 16 px; the larger sizes are the source as it is.

## Characters and class colours

Each account shows its recent characters: realms on Retail-style versions, playstyles (PvE,
PvP, RP, RP-PvP, Hardcore) on Forever. Recently played characters lead; characters not
played for over a year are muted. Character names are drawn in their class colour when the
game's own settings name a class that exists in that version (`CHARACTERS.md` section 8;
colours in `POLISH.md` 3.6, all readable on every surface). Unknown class, an old character
and every name in a dimmed account are plain text. Class colour appears only on character
names, never on account titles, History, banners, dialogs or the rail. The class as a word
appears only in Details, with one quiet line saying where it comes from.

## Screens as built

Detail and every state: `FLOW.md`, `CLARITY.md`, `POLISH.md` section 5. What each screen is
for and what the polish pass settled:

### Buttons and boxes

The main button sits bottom right; "Back" or "Cancel" sits directly to its left;
reassurance sits bottom left in the same footer. One order everywhere. Enter presses the
main button; Esc cancels or closes. **A box means something to do**: good news and healthy
states are plain lines, not cards.

### First open

1. **Looking for WoW.** Nothing found: "Couldn't find World of Warcraft on this PC." ("Mac",
   "computer") with a line on where to look; on Linux, where the game is inside a Wine folder:
   "WoW is inside its Wine folder (with Lutris, usually in Games in your home folder). Show
   Linkstone that Wine folder or the World of Warcraft folder inside it; Ctrl+H shows hidden
   folders." Buttons: "Find it myself" and "Look again". Only one account: "Only one account here, so there's
   nothing to link yet."
2. **"Which account is your main?"** The pick list is the welcome. One line defines the
   word ("The one you play most. Linkstone makes your other accounts use its addon
   settings, keybinds, macros and HUD layout."), a quiet safety line ("Nothing changes until
   you press Link now. Everything replaced is backed up first."), the suggestion
   preselected, old accounts folded away. Warnings are a line under the list, and the main
   button relabels itself ("Use WoW4 anyway"). "Do this later" bottom left on the first open; opened from Home, "Back" at the bottom
   right instead. "Is it safe?"
   one click away.
   The link flow has one decision per page, with its three stages as a progress bar in the
   footer, above the buttons ("1 Main", "2 Accounts", "3 What to copy"; a finished stage
   ticked, the current one marked; the numbers are the stage's, not the page's).
3. **"Choose accounts to link."** One sentence ("3 accounts will be linked to WoW1."), then
   the accounts with their switches, and only what is about each account itself (the
   Linked tag, another login, an unexpected file, why it is left out). Accounts left out are
   a quiet group, folded behind "Not linking (n)" when there are more than three. Nothing
   about what is copied. Main button "Continue".
4. **"Choose what to copy."** One sentence that counts the accounts linked or brought up to
   date, "Addon settings are always linked. These are copied from your main as well.", "Kept
   for next time. Also in Settings." with "Select all" (or "Clear all") for both lists, then
   Settings' own rows. Under a thing, only when it
   applies, what is true of it on the accounts, naming them: changed more recently than
   the main's, held back, read-only with "Replace anyway", what is replaced (never for an
   account it is held back for), a count of game options that change. A switch here is the saved
   setting. A quiet link "Back up everything first". Main button "Link now" (or "Update N
   accounts"), off for a moment as the page appears and while the plan for the main,
   switches and read-only answers on screen is still being built. Opened from "Link all
   versions" for one version, it says it links that version only, and its finished screen
   offers "Link the other versions".
5. **Linking.** Rows turn into progress: Waiting, Backing up, Linking, Checking, then a tick
   and Linked. Waiting screens carry Cancel and "Nothing has changed yet."
6. **Linked.** The ticked rows stay as the proof, with the headline, the mark's closing
   rings and at most three guidance lines ("Log in on each account once, then log out
   normally, so the game keeps the new keybinds and macros."). "Next: Forever" when another
   version is waiting; Undo bottom left.

If one account fails, the others stay done. The failed one is put back exactly as it was
and shows the reason in plain words with "Try again".

If one account is refused because something about it changed after the review (one of its
files was locked during the run; `planChanged` on that account), it does not read as a
failure: "Something about WoW3 changed after you reviewed it, so nothing was changed on it."
with "Review again" on its row, which opens that version's review again with that account
on. "Try again" is not offered for it (it would meet the same thing); when it is the only
account left, the footer has Done alone. In a run of several versions the finished screen
for all of them says the same line under the version, with "Review Retail".

**Questions that must be answered** have their own screen before anything runs, and an
unanswered one is refused by name, never guessed:

- Others already use another main: "Your accounts already use WoW1's addon settings" with
  "Keep WoW1 as the main" or "Make WoW3 the main" (WoW1's are kept as a backup).
- Changed links, on an undo: the list of links that were inside an account's settings
  folder is missing or damaged, or an old link would now lead into the game folder, with
  "Leave WoW3 as it is" or "Undo anyway".
- A partly missing backup, on an undo: "5 of 6 files are still in the backup. Bring back
  what's there?" with "Bring back what's there" or "Don't bring it back".

An undo with several questions asks them in turn ("Question 1 of 2"). If anything changed
on disk after "Choose what to copy" was shown, the new plan is shown there again and needs a
fresh press.

### Home: a version's page

- **Left rail:** each installed version's icon and name in a fixed order. A dot appears only
  when a version needs the user (never for a test version or one put off). At the bottom:
  Backups, History and Settings.
- **Old installs** (Battle.net no longer manages them) are in the list, after all the
  others: the name greyed, "Old install" as a quiet second line under it, and the icon shown
  without colour (the file is untouched; nothing is drawn on or around it, DECISIONS
  2026-12-09, late). It opens like any version. Where a version is named without that second
  line (its page title, History, Backups, the narrow rail's tooltip) it is "Retail (old
  install)".
- **Hide.** Pointing at a version's row, or moving focus into it with the keyboard (on a
  touch screen: while the row holds focus), shows a small "Hide" at the row's right (on an
  old install's row, "Remove" instead: below). Screen
  readers always have it ("Hide Classic Era"). It is not offered on the last version still
  shown. Hiding asks nothing (it is undone from the drawer): the row folds away, and if it
  was the version open, the first version still shown opens. A refusal is said quietly under
  the row ("The last version shown can't be hidden." in a race; otherwise the usual "couldn't
  save" line).
- **Remove (an old install only, DECISIONS 2026-12-10).** An old install's row offers
  "Remove" where another row offers "Hide": one action a row, shown and refused the same
  way. **The owner approved the words "Remove from list"; the row button is shortened to
  "Remove" for width** ("Remove from list" covers the name and the "Old install" line at
  the rail's widths), with the full meaning in its tooltip and its accessible name.
  Awaiting his word on the short form. The tooltip, which is also the button's description
  for keyboard and screen-reader users: "Stops showing it here and leaves it out of linking
  and backups. Nothing on your PC is deleted. Put it back in Settings." ("Mac" on macOS, "computer" on Linux).
  Screen readers have the name "Remove Retail (old install) from the list". It asks
  nothing: the row folds away, focus goes to the row beside it, and if it was the version
  open, the first version still shown opens; when it leaves one version and the rail goes,
  focus goes to the top bar's version name. A removed version is in neither the list nor the Hidden drawer, nor its count (an
  old install that was hidden and is then removed leaves the drawer too); it is only in
  Settings, to put back. When removing it leaves one version, the rail goes, as for a
  single version. Refusals, under the row: "Only an old install can be removed from the
  list." and "The last version shown can't be removed." (both races: the button is not
  offered then), otherwise the usual "couldn't save" line. An old install already in the
  drawer keeps "Show" there and nothing else.
- **A hidden or removed version that needs the person comes back** (review R7-1): while its
  card says something is broken or asks a question, recovery left a step for it, or a job
  on it is unfinished, the core sends it neither hidden nor removed, so it is in the list
  with its dot until that is settled; the stored mark then applies again.
- **The Hidden line and drawer.** When anything is hidden, one quiet line sits at the foot
  of the versions, just above Backups, History and Settings, always in view: "Hidden" and
  the count, with a small chevron. Nothing at all when nothing is hidden. Pressing it opens a
  drawer upward over the foot of the list (nothing else moves): each hidden version as a row
  (greyed name, "Old install" under it where it is one, icon without colour) with "Show".
  The line stays where it was and its chevron turns. The line again, Escape, or a press
  outside closes it; showing the last hidden version closes it and the line goes. Opened
  from the keyboard, focus goes to the first "Show"; Escape returns it to the line; after
  "Show", focus goes to that version's row in the list. A long drawer scrolls inside itself
  and never covers the logo.
- **What hiding means.** A hidden version is left out of the list, of "Link all versions"
  (not counted, not offered), of first run's choice of version, of "Next: Forever" on a
  finished screen, and of "Back up now" (the core leaves it out). A removed version is left
  out of all of those too (one rule in the interface's code, "shown" means neither hidden
  nor removed). History keeps its entries,
  and a hidden version's page still opens from there. Nothing on disk changes; recovery,
  the game check and Undo ignore hiding.
- **The narrow rail** (icons only): "Hide" does not fit on a row and is not offered there;
  hiding is done from the wide rail. The Hidden line is a small eye-off icon with the count
  ("2 versions hidden" as its tooltip), and its drawer opens as a panel beside the rail,
  wide enough to read, with the same rows and "Show".
- **Under the title, one status line** when nothing needs doing ("3 accounts linked to WoW1",
  then "Checked just now" and "Check again"); counts never include the main. When something
  needs doing, one action card with one button; Update and Fix run in one press and the card
  says what the press does ("Copies your main's keybinds to 3 accounts. Backed up first.").
  Linking from Home always goes through the link flow, from the accounts page when the
  version has a main. At most one info card.
- **Accounts:** "Main" (with a quiet "Change" beside it), "Linked accounts", "Not linked
  (n)". Rows show the display name and up to three recent characters with "and N more";
  they keep licence order and are never re-sorted by status. A version with no main yet
  shows one "Accounts" list.
- **Unlink:** at the bottom of the version's page, two quiet rows, never red: "Unlink one
  account" (choose an account, then keep a copy or put back what it had) and "Unlink all
  accounts".
- **Details** (a side panel): the full character list grouped by realm or playstyle and
  sorted by last played, with class colours; what this account uses from your main and a
  "Not copied: ..." line; a nickname; "Fix now" for a broken account; and, at the bottom,
  "Unlink WoW3" for a linked account or "Link WoW3" for one that is not. For the main,
  "Change main". The folder name appears here only.
- **Every card that asks for something carries the button for it**, or a short numbered
  how-to when the way out is outside Linkstone.
- **At large text** the left rail folds to its icons, and dialog footers never clip: with
  three buttons, Cancel moves to the left or the buttons stack with the main one first.
- **Link all versions:** a quiet entry under the version list in the rail, shown only when
  two or more versions have something to link (accounts not linked, no main yet, or accounts
  found already linked that the copy switches can still bring into line). It opens the link
  flow for all of them: "Which account is your main?" for each version with no saved main,
  one after another (each can be skipped), then "Choose accounts to link" with a card per
  version (its main, "Change" opening Change main for that version when a main is recorded
  and its main page when none is, its own switch, its
  accounts as one version's accounts page shows them), then "Choose what to copy" once for
  all of them, naming the version beside an account when more than one is in the run. A
  version that needs an answer (a question its own flow asks), has no main yet, or is
  blocked (the game open) is off and says why in one line, with "Review Retail" or "Pick a
  main" where that helps. "Link now" runs the versions one after another, each its own change in History
  with its own Undo; the first that is refused or fails stops the rest, and the finished
  screen says which were done, where it stopped and why, and which were not started.
- **Take over another tool's setup:** where an account's addon settings point somewhere
  other than the main, the card offers "Let Linkstone manage this", through the link flow.
  Accounts another tool already linked correctly are "Linked"; when that tool linked only
  the addon settings, the link flow can bring the rest into line.

### Unlinking

"Unlink WoW3?" ("WoW3 stops following WoW1.") with two choices:

- **"Keep a copy of what it uses now"**: the account gets its own folder holding a copy of
  the main's addon settings as they are today. Needs room for that copy.
- **"Put back what it had before linking"**: its own addon settings and copied files from
  the day Linkstone linked it. Offered only when that backup is still complete and the main
  has not changed since; otherwise the dialog says why there is no older copy (another tool
  had already linked it, or the backup is gone).

"Your main isn't changed. This is backed up too, so you can undo it from History." An
account unlinked by choice reads "Not linked" and is not offered again for linking,
whoever opens the app, until switched back on. "Unlink all accounts" gives every linked
account its own copy of what it uses now.

### Statuses and colours

One status per account: **Main**, **Linked**, **Needs update**, **Needs fixing**, **Not
linked**, plus **New, not linked yet** and **Not checked** (grey, when the app cannot check,
for example in a look-only version). The version card is never rosier than its worst row, a
row never claims more than is known, and the main's row always says Main. The interface
works the status out from what the core sends (`src/api/CONTRACT.md` "Status rules").

Colour: red only for "broken, needs fixing"; amber only for "needs update" and questions;
grey for not linked and not checked. Green appears only as the success tick while linking
and on the finished state. Class colours are not status and never sit where status does.

Reasons (exact words in `en.ts`): Not linked: "You chose not to link it", "Different
Battle.net login", "Not played for over a year", "Set up by another tool", "Managed by
another program", "Uses a folder setting Linkstone doesn't support". Needs fixing: "The
link broke", "A game update unlinked it", "Played while unlinked", "Has an old copy of your
main's addon settings", "Linked through another account". What "Needs fixing" puts at
stake is said under the card.

### Change main

From "Change" beside Main, or Settings. Pick the new main. With no addon settings of its
own, or already linked: "WoW3 will become your main. Every account keeps the addon settings
it uses now. From now on, keybinds, macros and HUD layout come from WoW3. Nothing is copied
until you update the other accounts." With its own: "WoW3 has its own addon settings. Which
should everyone use?" ("The ones your accounts use now", preselected, or "WoW3's own"). The
two sets are never merged. A change of main is not undone directly: the user changes the
main back, and an undo from before a main change is offered again once the main is changed
back.

### History

**One list across every game version**, newest first, grouped by day, with a filter by
version. Each line says what it did ("Linked 3 accounts", "Fixed 1 link", "Changed main to
WoW3", "Unlinked WoW3", "Brought back 2 accounts", "Backed up everything"). Undo is shown
only when it would be accepted; otherwise one line says why (the main has changed since,
and to which account to change it back; the backup is missing). Undo says what comes back
and what each account has now, keeps a copy of the current state first, and works in any
order. The core can limit an undo to chosen accounts; "Put back what it had before linking"
uses that for one account. After an undo, one sentence says what is now true.
"Show in File Explorer" opens a line's backup.

- Backups made with "Back up everything now" are History lines too, never undoable, marked
  unfinished or missing when that is so.
- Older backups made by another tool are listed under "Made by another tool", never touched.
- Storage: "Backups use 98 MB", split per version, with "They stay until you delete them.
  Uninstalling WoW deletes them too, so keep a copy elsewhere if you want one." and the
  button "Back up everything now" for the version chosen in the filter.
- Each backup folder holds a plain "How to put this back.txt" in player language.

### Back up everything now

Built, in every build, because it never writes under a game folder. "Copies Retail's
settings and backups to a folder you choose." The game must be closed. The user picks a
folder; Linkstone refuses one inside any World of Warcraft folder ("Linkstone won't save a
backup inside a World of Warcraft folder. Choose a folder somewhere else."), one that cannot
be written to, or one without room. Progress shows files and size ("1,204 of 3,310 files ·
412 MB of 1.3 GB") with Cancel. Every file is checked after copying; files that changed while
being copied are named in the result. A backup stopped early keeps what it copied and is
listed in History as unfinished. Links inside the settings folder are recorded, not
followed.

### Backups

*Built 2026-12-09 night, interface on sample data only; never opened in the real window.*
The owner's picture (`.dev/screenshots/proposals/backups-page.png`). Reached from the rail:
"Backups", above History and Settings, with an archive-box icon; in the top bar when there is
only one version. The same page whichever version was open. On this page a **full backup**
is a copy of all the game settings of every version on the rail; plain "backup" elsewhere
still means the small copies kept for Undo, and none of those words changed.

- **Back up now.** One card: "Last full backup: today, 14:02" (or "4 days ago" with the exact
  day and time beside the versions and size), or "No full backups yet" with "Back up now to
  keep a copy of all your game settings." The primary "Back up now" backs up every version on
  the rail into the backup folder, no picker. While it runs: "Backing up Retail…", the thin
  bar, "1,204 of 3,310 files · 127 MB of 318 MB", and Cancel in the button's place. After, one
  line per version: "Backed up: 318 MB, 3,310 files.", files that could not be copied (the
  existing line), "Stopped because the game was opened.", "Cancelled.", "Stopped before the
  end." (each with the count copied and "kept as unfinished"), "Not started.", "Not backed up:
  the game is open. Close it, then back up again.", "Not backed up: it needs 1.3 GB free on
  drive C: and there is 400 MB.", or the existing nothing-to-back-up line. A tick or an amber
  mark beside each, never colour alone. A refusal of the whole press: "busy" in the existing
  words; a folder that cannot be used as "Nothing was backed up: the backup folder can't be
  used." with "See the backup folder", which takes focus to the folder row.
- **Backup folder.** The default is "Linkstone backups" in the person's Documents folder
  (DECISIONS 2026-12-10; the user folder when Documents cannot be found). The path as a
  person reads it ("Documents › Linkstone backups"; "OneDrive › Documents › Linkstone
  backups" where OneDrive keeps Documents; "E: › WoW backups"; the user folder's own name is
  left out, the full path is the tooltip), "Full backups here
  use 2.1 GB · 182.0 GB free", "Show in folder" (only when the folder is there) and "Change"
  (the system's folder picker; cancelled changes nothing). States, one line each: the default
  not made yet ("It will be made when you first back up."); missing ("This folder isn't
  there. If it's on a drive that isn't plugged in, plug it in, or choose another folder.");
  not usable, with the reason (inside a game folder, inside Linkstone's own folder, a shortcut
  to another folder, read-only, unreadable, not an ordinary folder). Warnings, never refusals,
  one calm line each: kept in OneDrive (the service named when known), a removable drive, a
  network drive, the same drive as the game ("For more safety, choose another drive.").
  After a change: "Backups already made stay where they are." A refused folder uses the
  existing backup refusal words.
- **Your full backups.** Newest first, one row per press: when ("Today, 14:02", "8 Dec,
  21:14"), why ("Made by you"; "Before a change" and "On a schedule" are worded for later),
  which versions, total size, and a quiet "First" mark ("First for Retail" when only one of
  the set's versions is its first). A line per version that is not fine: its folder is gone,
  unfinished with counts (and "stopped when the game was opened"), or damaged. "Show in
  folder" per backup: one button for a one-version set, a named button per version for a
  set of several. Backups made in another folder are under "In an earlier folder". When the
  record of backups could not be read: "Linkstone no longer has its list of earlier full
  backups, so some may be missing here. The backups themselves are untouched." With none:
  "Full backups you make will be listed here."
- **Not built, though in the picture:** "Automatic backups" (before linking, on a schedule,
  how often, running in the background) and "What is kept" (how many). The core stores
  those values and nothing acts on them, so no switch for them is shown; they go between
  "Back up now" and the folder when they are built. Works the same in the look-only build.
- The older "Back up everything now" in History and "Back up everything first" on the link
  flow are unchanged: they still ask for a folder each time.

### Settings

- **The same page whichever version was last open:** no version card. A version's main is
  changed with "Change" beside the main on its own page.
- **What Linkstone copies:** the switches above, one per row, for every version; the same
  set "Choose what to copy" changes.
- **Linkstone:** "Include old accounts", "Add a folder by hand". ("Show hidden versions" is
  gone: versions are hidden and shown from the version list.)
- **Removed from the list** (only while an old install is removed, DECISIONS 2026-12-10),
  after Linkstone and before Help: the line "These old installs aren't shown in the list.
  Nothing on your PC was deleted." ("Mac" on macOS, "computer" on Linux), then each removed old install as a row (its icon
  without colour, its name greyed, "Old install" under it) with "Put back". Putting back
  returns it to the list where it was (and to the drawer if it was hidden before); its row
  leaves here, and the section goes with the last one. Focus then goes to the next "Put
  back" (or the one before it), and when the section has gone, to the heading of the
  Linkstone section above.
  "Tell me if a game update breaks a link" is designed but not built, so neither the
  switch nor the finished screen's offer is shown.
- **Help:** "Is it safe?" and "Copy report" (the report names the build, the switches and
  the backups).
- **The preview line**, at the top of Settings on the preview systems (DECISIONS 2026-12-10,
  night, item 4), none on Windows. macOS: "Mac: preview, not tested with the game. Use Back up
  now before you link." Linux: "Linux: preview, not yet tried on a real install. Use Back up
  now before you link."

### Look-only

Two different things show the same calm, look-only face:

- **The look-only build** (a testing build since 2026-12-09, when the exe people use became
  the one that changes files; `ARCHITECTURE.md` 6.9). It shows real
  installs, accounts, characters and statuses, and the link flow shows what *would* change,
  but nothing that cannot work looks pressable: change buttons are absent, with the reason
  said once ("This copy of Linkstone can only look. It changes nothing."). "Back up
  everything now" works here.
- **A look-only version** inside a build that can make changes: recovery could not tidy up,
  the history file is damaged or newer, the settings were moved by another tool, Linkstone
  runs as another user, another window is working, the backup folder was moved, the main's
  folder is unusable, the drive or a cloud folder does not allow links. The card says why,
  says the game works as normal, and carries the way out. Accounts there read "Not checked".

### Closing while it works

Closing while only waiting for the game cancels the wait and closes at once: nothing has
changed. Once an account has started changing, and during tidying after a crash, a close is
held: "Linkstone is finishing a change. It will close when it is done." On Windows a restart
or sign-out also waits, with its own reason.

### Dev-only

The scenario switcher and icon sheet exist only in development builds and never ship.

## Defaults that are not settings

- Backups are always made before anything is replaced.
- The check for broken links runs every time the app opens, on "Check again", and after
  every change.
- **Defaults never undo an existing link.** An account already linked to the main stays
  included, whatever its age or Battle.net login. The rules below apply only to accounts
  that are not linked yet.
- Accounts not played for over a year start not linked.
- Accounts in another Battle.net login group start not linked, labelled "Looks like a
  different Battle.net login": copied macros and keybinds reach that account's server copy
  at its next logout, so a family member's account must never be swept in.
- A new licence is offered as soon as its folder appears: "New account found: WoW5. Link it
  to your main?" An account unlinked by choice is not.
- Old installs that Battle.net no longer manages are shown, greyed, after the others; no
  version starts hidden.
- The four game options are off.
- The main of record is the one the install's own history names, not this PC's
  preferences. With no history, the app suggests the account existing links lead to;
  picking a different one asks first.

## Checks before any change

- That version's game must be closed. No override. The screen says which version and
  carries on by itself once it is closed. Looking at status is always allowed.
- Battle.net itself may stay open. Designed: wait while Battle.net is updating that version.
  **Not built**: there is no reliable signal yet, so the app never waits for it; the check
  after every change catches an update that removed links.
- Checked again before and after each account.
- The drive must allow links (not exFAT or FAT32, not a network drive; on Mac, APFS or
  HFS+ only), and the game must not sit inside a cloud-synced folder or on cloud
  placeholder files. Judged on where the folders really are, not the path as typed.
- Only one Linkstone window works on a version at a time, and one change at a time in the
  app.
- Linkstone run as a different user only looks; it changes nothing.
- Enough free space for what is about to happen.
- Anything left half-done by a crash is finished or put back first, and the user is told
  which.
- The main's settings folder is pinned for the whole run: if it changes mid-run, the run
  stops, the current account is put back, and the screen says so.
- The plan shown is the plan run: if anything changed since "Choose what to copy" showed it, nothing is
  done and the new plan is shown.

## Messages

The situation and the gist; the exact words are in `src/text/en.ts`. Refusals lead with
"Nothing was changed." where something could have changed. Mac builds say "Mac" and
"folder" where Windows says "PC" and "drive", and add the macOS permission messages in
`MAC.md` section 4; Linux builds say "computer" and "folder" (the table under "Words"
above).

| Situation | Message (gist) |
|---|---|
| Game running | "Close World of Warcraft (Retail) to continue. This carries on by itself once it's closed." |
| Battle.net updating (designed, not built) | "Battle.net is updating Retail. This carries on when it finishes." |
| Only one account | "Only one account found for Retail, so there's nothing to link yet. Bought another licence? Log in on it once, then come back." |
| What is replaced ("Choose what to copy") | Under each thing, never for an account it is held back for ("Replaced on every account, and kept in a backup.", "Addon settings are replaced on WoW2 and WoW3, and kept in a backup.") |
| Main looks wiped | "Your main's macros look reset (53 before, none now). Copy them to your other accounts anyway?" + "Skip macros this time", "Copy anyway" |
| Main has far less on a first link | "Your main has 2 keybinds; WoW3 has 200. Copy your main's keybinds to it anyway?" |
| Copy held back (under the thing, "Choose what to copy") | "Keybinds not copied to WoW3: your main has far fewer." (no name when it is every account) or "Macros not copied: your main's macros look as if they were reset." |
| Read-only file (under the thing, "Choose what to copy") | "WoW5's keybinds are read-only and will be left alone." + "Replace anyway" |
| Read-only game options file | "Game options left alone: this account's game settings file is read-only." |
| Options file can't be read as settings | Game options left alone, with the reason |
| Others already use another main | "Your accounts already use WoW1's addon settings" + "Keep WoW1 as the main", "Make WoW3 the main" |
| Partly missing backup (undo) | "5 of 6 files are still in the backup. Bring back what's there?" |
| Unsupported drive | "Can't link accounts here: WoW is on a drive that doesn't allow it." |
| Cloud folder | "Can't link accounts here: WoW is inside your OneDrive folder, which keeps copies of everything in it." |
| A file is in use, program known | "Couldn't link WoW2: CurseForge has some of its files open. Close CurseForge, then press Try again." |
| A file or the folder is in use, program unknown | "Couldn't link WoW2: something is using its files or its folder. ..." |
| Windows won't allow it | "Windows won't let Linkstone change WoW2's settings. They may belong to another Windows user on this PC." |
| Program Files, no permission | "Windows won't let Linkstone change files in this WoW folder, usually because WoW is set to run as administrator." + "Copy report" |
| Ransomware protection | "Windows security blocked Linkstone from changing your WoW folder." + the steps and "Open Windows Security" |
| macOS privacy protection | "macOS privacy protection blocked Linkstone from changing your WoW folder." + the steps and "Open System Settings" (Privacy & Security, Files and Folders) |
| Linux: something blocked a change | "Something on this computer blocked Linkstone from changing your WoW folder." + "Check that your user owns the WoW folder and can change it, then press Try again." No button: Linux has no such settings page |
| Not enough space | Says how much is needed and how much is free on that drive; with no drive name (macOS, Linux) it names no place |
| Not enough space to unlink | "Unlinking 4 accounts needs 480 MB, so each keeps its own copy. Drive C: has 210 MB free." |
| Already linked (accounts page row) | The two-ring mark and "Linked" beside the name; no sentence |
| Different login (accounts page) | Its own group, "Another Battle.net login", with "Only link these if they're yours." under the heading |
| Link broke | "WoW2's link broke. The folder it used has moved or gone." + what is at stake + "Fix now" |
| Linked to an unplugged drive | "WoW2 is linked to addon settings on drive E:, which isn't connected. Link it to your main instead?" |
| Played while unlinked | "WoW2 was played while it was unlinked, so it saved its own addon settings." + what fixing does |
| Linked to an outside folder | "WoW2 is linked to a folder outside this game. Link it to your main instead?" |
| Linked to two mains | "Your accounts are linked to two different mains, WoW1 and WoW3. Pick one. ..." |
| Main's settings kept outside the game | "WoW1's addon settings are kept in a folder outside the game, set up by another tool. ..." |
| Main's settings folder missing | "WoW1's addon settings folder is missing. Pick another main or bring back a backup." |
| Account folder joined by another tool (Details) | "Another tool has joined this account's whole folder to another account. Linkstone leaves it alone." |
| Settings moved by another tool | "Retail's settings have been moved to another place by another tool. ..." |
| Unexpected file (accounts page row) | "WoW2 has an unexpected file where its addon settings go. It will be moved into the backup." |
| Case-sensitive folder | "Left out: its folder treats capital letters as different, which Linkstone can't link safely." |
| Other accounts use this folder (accounts page row) | "2 other accounts use WoW3's settings now, as if it were a main. They will use your main's instead." |
| Backup folder moved | "Linkstone's backup folder for Retail has been moved. Put it back in the game folder to make changes." |
| Settings were reset | "It looks like Retail's settings were reset. Your old ones are still in the game folder. Link your accounts again?" |
| Main has no macros (finished) | "Your main has no saved macros yet, so other accounts' macros were left as they are." |
| Character keybinds (finished) | "12 characters use their own keybinds, so those weren't changed." |
| Copies keep changing back | "WoW3's keybinds keep changing back. They may be saved on Blizzard's servers for that licence." |
| After bringing back keybinds | "WoW3's old keybinds are back. If you've logged in on WoW3 since it was linked, the game may bring your main's back from Blizzard's servers." |
| Unlinked one | "Unlinked WoW3. It keeps its own copy now." or "WoW3 has what it had before <date>." |
| Undo from before a main change | Says which account was the main then; change the main back to undo it |
| Main's folder changed mid-run | "Stopped: your main's settings changed" + who was put back |
| One account changed after the review (finished screen) | "Something about WoW3 changed after you reviewed it, so nothing was changed on it." + "Review again" |
| Plan changed since "Choose what to copy" was shown | "Something in the WoW folder changed since this was checked, so nothing was done yet. This is what will change now." |
| Backup destination inside the game | "Linkstone won't save a backup inside a World of Warcraft folder. Choose a folder somewhere else." |
| Backup stopped early | "Stopped before the end. N files were copied to ..., kept and listed in History as unfinished." |
| Closing during a change | "Linkstone is finishing a change. It will close when it is done." |
| Something unexpected found by recovery | A headline per kind, "Nothing was lost.", and "Linkstone only looks at this version until this is sorted out." |
| Interrupted, tidied | "WoW2 was put back as it was." or "WoW2's link was finished." |
| History file damaged | "Linkstone's record of past changes is damaged. Your settings and game are fine." + "Copy report" |
| Newer history | "A newer Linkstone was used here. Update Linkstone to make changes." |
| Another window | "Linkstone is already working on Retail in another window." |
| Different Windows user | "Linkstone is running as a different Windows user. Close it and open it normally to make changes." |
| Preferences can't be saved | "Linkstone can't save its preferences on this PC. Everything else still works." |
| Run from a zip | "Unzip Linkstone first, then open it from there." |
| WebView2 missing (native message box) | Explains the free Microsoft component and offers its download page |
| Mac, preview build | "Mac: preview, not tested with the game. Use Back up now before you link." |
| Linux, preview build | "Linux: preview, not yet tried on a real install. Use Back up now before you link." |

## Version 1 and later

**Version 1 (Windows):** find installs, propose the main, link with the eight things, the
review screen, backups and undo as bring back (for chosen accounts), the open-time check and
fix, changed-on-main detection, new-licence detection, take over another tool's setup,
change main, unlink one account or all, "Back up everything now", class colours, "Copy
report", "Is it safe?". Designed for version 1 but not built yet: "Tell me if a game update
breaks a link", waiting for Battle.net updates.

**Mac:** the platform layer and packaging are built; nothing has run on a real Mac. Released
later, labelled "Mac: preview, not tested with the game" until a Mac tester has run the
`MAC.md` checklist and a link has survived one game patch. A Mac release needs Apple
signing, which is not decided.

**Out for now** (`DIRECTION.md` 16): an "All versions" overview page and "Fix all". (One
review that links every version is built: "Link all versions" on Home, above.)

**Later:** launcher shortcuts with a low-graphics preset; copy one character's setup to
another; per-account exceptions for copies; use Retail's addons on its test realm; an update
check for Linkstone itself; an installer that brings WebView2; a light theme.

## For the owner to confirm

One list, gathered from `DIRECTION.md`, `FLOW.md` section 10, `POLISH.md` (its wording
suggestions), `IMPROVEMENTS.md`, `DECISIONS.md` and `src/text/en.ts`. Nothing here is
decided until the owner says so.

Interface:

1. "WoW2" as the account title, with characters beneath (or the newest character as the
   title).
2. "Linked" as the healthy status word (over "Up to date").
3. Classic named by its expansion ("Mists of Pandaria Classic").
4. The pace of the linking sequence (about 3.5 seconds for an instant four-account run).
5. "Do this later" on the pick screen.
6. "Retail test realm 2": Battle.net's own label for the second PTR was not checked.
7. Every line in `src/text/en.ts` marked "new wording, owner has not reviewed", including
   the copy switch labels and hints, the wiped-main question, the unlink dialogs, the
   backup lines, History's new lines and the look-only preview lines.
8. `POLISH.md`'s wording suggestions (marked **suggestion** there).
9. A light theme, and when.

Product and release:

10. The in-game test of the four game options: does the game accept a merged options file
    at login, and keep it? Until then they stay off by default.
11. The app identifier `io.github.egsherlock.linkstone` (provisional; it must not change
    once a build has been given to anyone).
12. Windows code signing: unsigned, SignPath Foundation (needs an open-source repo with a
    public CI build), a Certum open-source certificate (about EUR 69 a year), or the
    Microsoft Store.
13. Open source or private (decides SignPath eligibility and whether CI minutes are free).
14. Paying for Apple signing (Developer ID and notarisation, 99 USD a year), and finding a
    Mac tester with WoW and two licences to run the `MAC.md` checklist.
15. The update notice trigger: check only at Windows sign-in, or also while signed in.
16. The first run of a build with changes on a real install: one non-main account, under
    the conditions in `REVIEW-ENGINE-3.md` section 5, with his word for that run.
17. Real-machine checks that need his say per run: a game patch on a linked install, a
    Battle.net "Scan and Repair" with the `Linkstone` folder present, a Program Files
    install, copied keybinds and macros kept after login and logout (`FAILURE-MODES.md`
    section 6, items 25-28).
18. `IMPROVEMENTS.md` items marked "owner's call" and not built (section 5 of that file).

Settled since the earlier lists, kept for the record: the on-icon marker and its trademark
review (no marks are drawn now), flag colours (no flags), Linkstone's own mark (designed),
installing Build Tools and rustup (installed), class colours (built).

## Open questions

- How to tell reliably that Battle.net is mid-update for a version (lead: `product.db`
  operation fields; `RESEARCH.md` "Finding installs").
- Whether Battle.net's "Scan and Repair" leaves the `Linkstone` folder alone.
- Confirm on more installs that folder `<number>#<n>` is the licence the game calls
  "WoW<n>".
- Classic versions have not been checked on a real install, including whether they record
  a class (`CHARACTERS.md` section 8).
- Forever's playstyle comes from codes in the character list file, with medium confidence.
