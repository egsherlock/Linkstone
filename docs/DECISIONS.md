# Linkstone decisions

A dated log of what was decided and why. Newest decisions override older ones and any
other doc. The owner sets the direction; the overseeing session acts as architect and
fills in the detail. Everything here stands until the owner overturns it. Entries marked
"reconciled" were choices made while making the docs agree.

From 2026-12-09 evening the newest sections are placed first, newest at the top; the
sections after them run oldest first, as they were written.

## 2026-12-10, night: the repo is public, a first release, and Mac and Linux builds

The owner's word, before he slept: make a tagged release people can download, make the
repo public, and deliver Mac and Linux releases, "the experience and functionality all the
same and tailored to each operating system"; "handle this all yourself". The detail below
is the overseer's. It overturns two older lines: "Windows ships first; macOS is released
later as a preview", and Linux being "for type-checking and tests only".

1. **The repo is public** (done 2026-12-10, after the whole history was searched for
   personal details and secrets and none was found; every commit carries a GitHub
   no-reply address).
2. **One release, `v0.1.0`, with a download for each system**, built only by the release
   workflow and published by the overseer on the owner's word for this release:
   `Linkstone-0.1.0-windows.exe`, `Linkstone-0.1.0-macos.dmg` (universal),
   `Linkstone-0.1.0-linux.AppImage`, `Linkstone-0.1.0-linux.deb`, and `SHA256SUMS.txt`.
   The Windows name gains "-windows" over what ARCHITECTURE 8.2 had.
3. **The app identifier is final**: `io.github.egsherlock.linkstone`. A build has been
   given out, so it never changes.
4. **Mac and Linux are previews and say so**, in the app (Settings), in the README and in
   the release notes: neither has been run against a real install, and the app has never
   been opened on a real Mac. Static checks and CI runs are not proof.
5. **macOS is not notarized**: there is no Apple developer account (99 USD a year, the
   owner's to decide). The build is ad-hoc signed; on current macOS a downloaded copy
   opens only after its quarantine mark is removed with one Terminal line, which the
   README gives.
6. **Linux means Wine.** The game runs on Linux only through Wine (Lutris, Bottles, Steam
   Proton, plain prefixes). Linkstone runs natively and works on the game's files inside
   the prefix; the link is a relative symbolic link, as on macOS.
   - **The game counts as running** when the process list cannot be read, when a process
     is the version's program by file identity (as everywhere), or, on Linux only, when
     any process's short name or the last part of its first command-line word is one of
     that version's program names, without regard to case, wherever it runs from. That
     over-blocks a second copy of the same version in another folder, on purpose.
     (Widened the same night after review L5-1: the short name of any of the process's
     threads and any word of its command line count too, each enough by itself.)
   - **Installs are found** by looking in the usual places for Wine prefixes (a folder
     holding `drive_c`), reading Battle.net's list inside each, and turning its Windows
     paths into real ones through the prefix's drive letters, name by name without regard
     to case; two names that differ only in case make the path unusable. A folder added
     by hand may be the prefix itself.
   - **Names that differ only in case** inside a settings folder are refused, as on a
     case-sensitive Mac volume (EX-25): Wine reads names without case, so two would be
     one to the game.
   - **NTFS and FAT volumes are refused on Linux.** An NTFS game folder may be shared with
     Windows, whose links and records the Linux build cannot read.
7. **Words by system.** Windows: "PC", "drive", "File Explorer". macOS: "Mac", "folder",
   "Finder". Linux: "computer", "folder", "file manager". On screen the link is still
   only ever called a link; the README names it once for the technically minded: a
   junction on Windows, a symbolic link (symlink) on macOS and Linux.
8. **Every download is started once in CI before the release is published** (the window
   opens on a machine with no game), and the Linux game-running check is run against a
   real Wine process there.

## 2026-12-10: an old install can be removed from the list

The owner asked whether an old install could be ignored or removed from the list "instead
of hiding", and said yes to this: "Remove from list" for old installs; it disappears
completely, touches nothing on disk, and comes back only if it is installed again or put
back in Settings.

1. **Only an old install can be removed.** Its row offers "Remove from list" where another
   version's row offers "Hide" (the overseer's: one action a row). A removed version is
   not in the list and not under "Hidden".
2. **Settings lists what was removed**, each with a way to put it back; the section is
   absent when nothing is removed.
3. **It comes back by itself** when Battle.net lists that version again: removal applies
   only while it is still an old install.
4. **Removed means what hidden means, no less** (the overseer's): left out of "Link all
   versions", the first run, "Next:" and the default "Back up now"; start-up recovery, the
   game-running check, Undo and History ignore it. Nothing on disk changes. The last
   version shown cannot be removed.
5. **Something wrong brings it back** (the overseer's, from the independent review, R7-1):
   a removed or hidden version that needs the person (a link that went, an unfinished run,
   Linkstone's own record damaged, the main's folder missing, recovery holding it) is shown
   in the list until that is settled, then is removed or hidden again. What is stored does
   not change. An update on offer or an account not yet linked does not bring it back.
6. **The row's button reads "Remove"**, not the approved "Remove from list", because the
   full words cover the version's name in the rail; the tooltip and the screen-reader name
   carry the rest. Waiting for the owner's word.

## 2026-12-10: logo A, and the GitHub page

1. **The mark is option A, "Linked stones, refined"** (the owner's choice from
   `.dev/screenshots/proposals/branding/logo-options.png`): today's two linked stones,
   heavier, rounder and centred. The small sizes of the Windows icon draw the mark larger
   on its tile so it holds at 16 px.
2. **The download is one exe on the GitHub Releases page**, as `docs/ARCHITECTURE.md` 8.2
   already had it: `Linkstone-<version>.exe` with its SHA-256, built only by the release
   workflow from a `v*` tag into a draft the owner publishes. No installer and no code
   signing yet. The README is written for after the first release, with one note at the
   top to delete then.
3. **The page opens with a banner** (the owner's yes): the mark carved into a stone of
   our own design, never Blizzard's hearthstone art, with the name and the tagline he
   asked for in place of "One setup for every World of Warcraft account", which he found
   cheap: "Set it up once. Play it on every account." and under it "Addons, keybinds,
   macros and UI, linked across all your World of Warcraft accounts." The app's own icon
   stays the plain mark.

## 2026-12-10: backups default to Documents; the rail's highlight stays in its group

1. **The default folder for full backups is "Linkstone backups" in Documents** (the
   owner's word; his picture said Documents, the first build used the user folder). He
   asked for a sensible default on macOS and Linux as well. The overseer's detail: on
   Windows the real Documents folder, wherever it has been moved to; on macOS
   `~/Documents`; on Linux the XDG documents folder. If Documents cannot be found or is
   not a plain folder, the user folder is used, as before. A Documents folder that is
   synced to a cloud is still used; the page's existing warning says so. Known costs,
   accepted: Windows' Controlled folder access, where a person has turned it on, can
   refuse writes under Documents, and macOS asks once before the first write there.
2. **The highlight in the left rail slides only inside its own group** (the owner's
   words): between versions, and between Backups, History and Settings. Between the two
   groups it does not travel; it fades out of one and into the other.

## 2026-12-10: the steps show as a progress bar at the bottom

The owner did not like the line of dots and names at the top of the link flow. Shown four
options (`.dev/screenshots/proposals/options-steps.png`), he chose the progress bar, and
then, shown it at the top and at the bottom
(`.dev/screenshots/proposals/options-steps-top-bottom.png`), chose the bottom.

1. **The three stages are a progress bar in the footer, above the buttons**, aligned to the
   content column: Main, Accounts, What to copy. A finished stage has a tick, the current
   one is marked, the later ones are quiet. It is not a control.
2. **The stages are numbered** (1 Main, 2 Accounts, 3 What to copy), as in his picture. The
   number is the stage's, not the page's: the Main stage can still be one page or several.
   This replaces "never numbered" in the earlier polish notes.
3. It stands still while the pages change, as the line at the top did, and it shows
   wherever that line showed: the first run and "Link all versions".

## 2026-12-09, late: versions can be hidden, and an old install is shown

The owner's design, from his own words and a picture he said yes to
(`.dev/screenshots/proposals/options-hidden-drawer.png`). It replaces the "1 old install
hidden" note and the "Show hidden versions" switch, which he found confusing: he could not
tell what was hidden.

1. **An old install is shown, not hidden.** It sits in the version list after the others,
   greyed, with "Old install" under its name. Its icon is desaturated on screen ("show it
   and desaturate", his words). That is his exception to "nothing is drawn on or around a
   version icon": the bundled file stays unaltered and nothing is added to it; only an old
   install's icon, and a hidden version's in the drawer, is shown without colour.
2. **Any version can be hidden**, not only an old install. Pointing at a row in the list
   shows "Hide" on that row. The last version still shown cannot be hidden.
3. **Hidden versions sit under one quiet line, "Hidden" with a count, at the bottom of the
   versions**, just above History. The line is absent when nothing is hidden. Clicking it
   opens a drawer upward that lists what is hidden, each with "Show"; clicking again
   closes it.
4. **What hiding means (the overseer's, until he says otherwise).** A hidden version is
   left out of the list, of "Link all versions" and of "Back up now"; it is remembered per
   version across restarts. It changes nothing on disk. History keeps its entries.
   Start-up recovery, the game-running check and Undo ignore hiding entirely: safety never
   depends on what is shown.
5. Settings loses "Show hidden versions". A stored "show hidden versions: on" from an
   older build needs no migration: old installs are now shown by default.

## 2026-12-09, night: full backups (the design)

The owner said yes to a Backups page (`.dev/screenshots/proposals/backups-page.png`):
backups by hand, a full backup before every change, backups on a schedule, and keeping
the first and the newest few. A read-only study of the code produced this design. It is
the overseer's until the owner overturns it; the items marked **his call** have been put
to him. Built in the order at the end; `HANDOFF.md` says how far it has got.

1. **Two faults in what exists, fixed first.** The record of backups sits in the app's
   settings file, which has a size cap and is replaced by defaults when over it: years of
   scheduled backups would wipe the settings and the record. The record moves to its own
   file, with a per-backup ledger beside it. And the game is checked only when a backup is
   planned: the backup now stops if the game is opened part-way.
2. **A backup stays a whole, plain copy** in its own dated folder with its manifest and
   its note, browsable in File Explorer. No hard links between backups, no archive, no
   shared store: one damaged file must never damage another backup. Disk cost is the
   settings folder's size times the number kept.
3. **The backup folder.** One folder, remembered, default in the person's own user folder
   ("Linkstone backups"), not Documents: OneDrive and iCloud commonly take Documents over,
   which would upload every backup, and on a Mac a background start would raise a privacy
   prompt. **His call** (the picture said Documents). Refused: inside a game folder,
   inside Linkstone's own data folder, or a link. Warned, not refused: cloud-synced,
   removable, network, same drive as the game. Changing the folder never moves old
   backups; they stay listed, and are never removed automatically.
4. **Before a change.** In the app's core, so nothing can skip it: wait for the game to
   close, back up that version, then run. Applies to link, update, fix, unlink, change
   main, take over and undo; not to start-up recovery, which cannot wait. If the backup
   fails or is cancelled nothing runs, and the person may try again, change the folder, or
   say "without a full backup" for that reason only. A backup that finishes with files it
   could not copy is a question, not a go-ahead. Restore points are unchanged: they are
   what Undo uses; the full backup covers what Undo cannot.
5. **What is kept, and removing.** Per version: the first complete backup, the newest N
   complete ones (3, 5 or 10), and the newest scheduled one. Only backups Linkstone made
   automatically, in the current folder, with a ledger, can ever be removed; backups made
   by hand and every older record never are. Removal happens only right after a new
   backup has completed and verified, with the game closed. It removes a backup only when
   every file and folder in it is one the ledger says Linkstone created there, with the
   same identity, size and fingerprint, and nothing else is in it; files one at a time
   through the platform layer, folders only once empty, the folder first renamed "(being
   removed)" so a half-done removal is visible, and resumed with the same checks after a
   crash. Anything that does not match stops it and the backup is kept. Lowering the
   number kept asks first, with the count and size. This is a new exception to "never
   delete" and changes `CLAUDE.md` and FAILURE-MODES I-11 in the commit that builds it,
   after its own independent review. Restore points are still never removed.
6. **The schedule.** Daily, twice a week (every three and a half days, not fixed
   weekdays) or weekly, counted in UTC from the last complete backup; several missed
   periods make one backup. It runs at a quiet moment: no game open, nothing else running
   in Linkstone, the computer up ten minutes, the person idle ten minutes, on mains power.
   Opened by the person while one is due, it runs once the scan is done. It yields at once
   to a change the person starts. No notifications at first: the tray and the page say
   what happened.
7. **Running in the background** is off by default and changes the person's system only
   when switched on: one start-up entry (a per-user Run value on Windows, one LaunchAgent
   file on a Mac) written by Linkstone's own code, removed exactly when switched off, and
   a tray icon; closing the window then keeps Linkstone in the tray. Refused when run
   from a zip or a temp folder. Never in the look-only build, which also never removes a
   backup. Needs its own review.
8. **Words.** Restore points are already called "backups" on screen ("kept in a backup").
   A page of full copies beside that will confuse. **His call**; the overseer suggests
   "full backups" on the new page.
9. **Build order:** the ledger and manifest (backup crate); the record, folder and
   commands without removal (app); the page (interface); before-a-change (app and
   interface, reviewed); the schedule; the background switch (reviewed); removal
   (reviewed, with crash tests at every step); docs.

## 2026-12-09, night: the owner approves the three designs

Shown as pictures (today beside proposed), the owner said to build all three designs left
waiting in the section below (its items 2, 4 and 6). What is built is said in `HANDOFF.md`;
this records what was decided.

1. **What's copied is always showing on the review**, as a row of buttons, not a folded
   line. Interface only.
2. **One review that links every version**, one "Link now", the versions run one after
   another, each its own History entry with its own Undo. Reached from Home; the first-run
   flow is unchanged. A version that needs an answer the compact card cannot ask safely
   (a blocking question, the game running) is not run from that screen: it points to that
   version's own review. Interface only. Overrides DIRECTION ruling 16's "out for now".
3. **A choice per account, for keybinds and for macros: your main's (default), keep its
   own, or use this account's for everyone.** The owner found the first drawing too heavy,
   so the choice is folded behind the "changed more recently" notice (one link, "Choose
   which to use"), opens under it, and folds back to one line once picked. He has seen
   that drawing and not yet answered. HUD layout stays out: its measure is bytes, and
   replacing the main's layouts could move the main's own characters onto another layout.
4. **"Use this account's for everyone" lets a run write the main's keybinds or macros
   file.** This is the owner's decision and it narrows two written rules, which change in
   `FAILURE-MODES.md` in the same commit as the code that does it, not before:
   - CP-05 ("the main's file is unchanged at the end"): the source is the main's file,
     except in the one unit that gives the main another account's file; that unit runs
     first, nothing else in the run starts unless it finishes, and every later copy checks
     against the hash the main's file must then hold. So the main is never behind another
     account at any crash point.
   - H-1 (an undo never brings back the main's own account): the main's addon settings
     folder is still never brought back. Whole keybinds and macros files that a run
     replaced in the main's folder are brought back like any account's files. An operation
     older than a later change of main stays refused as a whole.
   The two files are never merged; one whole file wins and the other is kept in a restore
   point. It is never automatic: newest-wins would let an account with the game's default
   keybinds replace the main's. No real run of it before a fifth independent engine review.
5. **"Keep its own"** leaves that account's file as it is for this run, and records that
   it was kept so Home does not keep offering an update for it. The choice is for one run;
   it is not remembered.
6. **The note carries counts** (how many keybinds or macros each side holds, which the
   engine already measures for its guards), and there is no note when the account's own
   file is missing or holds none. Whether a file holding only the game's defaults can be
   told apart is still unknown (item 3 of the section below); the owner has been asked for
   a read-only line count of one such file.
7. **The overseer's defaults, for the owner to overturn:** an account on another Battle.net
   login is not offered as the set for everyone; the one-press update on Home opens the
   review instead of running when an account carries a "changed more recently" note; the
   finished screen of a for-everyone run says to log in on the main first, until a real
   check shows whether the game keeps a replaced file on the main at its next login
   (known only from the owner's experience with copied files on other accounts).

8. **The independent check the owner asked for** (`docs/COPY-OPTIONS.md` section 7) found
   nothing account-specific inside the files, but that whether the game keeps a copied
   file rests on the owner's experience alone, and for macros the only public reports are
   of the server's copy winning. Two consequences: the docs that said more are corrected
   or marked; and "use this account's for everyone" for macros carries one more risk on
   the main itself, since action-bar buttons find macros by number, so the main's buttons
   can point at different macros afterwards. That goes in front of the owner before that
   part is built, and into the in-game tests in `HANDOFF.md`.
9. **Asked the same night, drawn, not yet answered** (`.dev/screenshots/proposals/`):
   a link flow of one decision per page with "Choose what to copy" as its own step and
   every version at once (`new-flow.png`); Settings without the version card, one list of
   what is copied with a place to make one version different (`new-settings.png`); a full
   backup made as part of every run, keeping the first ever made and the newest (the
   overseer's change to his "replace itself": one kept backup could be overwritten by a
   bad state); class icons beside character names, where he chose Blizzard's flat class
   emblems over the in-game squares (`class-icons.png`; neither set has a licence that
   covers bundling in an app, the same footing as the version icons); and an Appearance
   section in Settings with theme (System, Dark, Light), accent colour and a class icons
   switch (`appearance.png`). If he says yes to the flow, items 1 and 2 above are reshaped
   into its steps 2 and 3, and the per-account choice of item 3 sits on the "Choose what
   to copy" page under the thing it is about.

10. **Later the same night.** The owner said "all looks awesome" to the flow and Settings
    pictures, so the step flow and Settings without the version card are being built
    (interface only; "a different choice for one version" waits, since it needs Rust). He
    also asked for: the rail's "1 old install hidden" to make sense (it only opened
    Settings; it moves under the version list with a button that shows the install); a
    Backups page beside History and Settings, with backups by hand and on a schedule
    (drawn as `backups-page.png`, not yet agreed); and a pass over every animation and
    transition once everything else is in. On scheduled backups the overseer's advice,
    put to him: Linkstone can only back up while it is running, so a schedule needs an
    opt-in "keep running in the background" (start with the computer, wait in the tray),
    off by default, with a backup that is due running the next time Linkstone is opened;
    a scheduled backup waits until the game is closed, so it never copies a file the game
    is half-way through writing; and removing old backups needs its own rule and review.

## 2026-12-09, late: after the owner's first real run (the interface)

The owner ran the real app: Retail (eight accounts the old script had already linked;
Linkstone took them over and copied macros, and he then pressed Undo) and Forever (pick
and review, recorded). He sent six screenshots, two recordings and a list of what was
unclear. What was built in answer is in `docs/ux/DIRECTION.md`, rulings 18 to 24 and the
note on ruling 9. Recorded here: the one real fault, and what was asked for but not built.

1. **The flicker between steps was a fault in the real app only.** The step change used
   the motion library's `popLayout`, which lifts the leaving step out of the page by
   adding a style element. The app's content security policy (`style-src 'self'`) blocks
   that, so in the real window the arriving step was drawn under the leaving one for a
   moment and then jumped up. The dev browser has no such policy, so no test or
   screenshot showed it. Fixed by stacking both steps in one grid cell; a test keeps
   `popLayout` out of `src/`. Lesson: anything that adds styles at run time must be tried
   under the app's policy, not only in the dev browser.
2. **Not built, waiting for the owner: "use this account's keybinds for everyone".** He
   asked for a way, when the review says an account's keybinds or macros were changed
   more recently than the main's, to make that account's set the one every account uses.
   Read-only study of the engine: it fits as one more ordinary unit, run first, that
   replaces the main's one file with the other account's (the main's old file into a
   restore point), with the other accounts then copying from that set. Two things make it
   the owner's call: it is the first time a link or update would write into the main's
   folder (FAILURE-MODES CP-05 says the main's file is unchanged at the end), and for it
   to be undoable the rule that an undo never brings back the main's own account (H-1,
   second review) must be narrowed to allow whole files only. Medium size; it would need
   its own independent review before a real run.
3. **Not built: telling "default" keybinds from real ones.** The note compares modified
   times only, once the contents differ (`plan.rs`, CP-03). Nothing measured or published
   says what an account that never changed a keybind has on disk, so "looks like the
   game's defaults" cannot be claimed yet. What can be said truthfully is a count on each
   side ("your main has 203 keybinds, WoW2 has 114"), which the engine already measures
   for its first-copy guard. One supervised look at a fresh licence's files would settle
   it; that needs the owner's word.
4. **Not built, waiting for the owner: linking every version in one go.** DIRECTION
   ruling 16 left an all-versions flow out "until someone asks"; he has now asked. Every
   version's accounts must still be shown before anything is replaced, so it is one
   review with a part per version and one "Link now", then the versions run one after
   another. Interface work only; the engine runs each version as it does today.
5. **Emails on login groups: advised against** (DIRECTION ruling 20).
6. **Not built, waiting for the owner: choosing what is copied while linking, per version
   and per account.** Asked the same evening. Per run it exists already: the review's
   "What's copied" switches apply to that run only (one version), but they sit folded
   away, so he did not see them as part of the flow. The design shows them as an open row
   of chips on the review. Per account is new: the plan request carries one set of
   switches for the whole run, so "this account keeps its own keybinds" needs a
   per-account set in the request and the engine (IMPROVEMENTS 3.4 costed it as medium).
   It belongs with item 2: one control per account and thing, with three answers (your
   main's, keep its own, use this one's for everyone). Graphics and sound need no copying:
   the game keeps them in one file per install, already used by every account on it
   (`docs/COPY-OPTIONS.md`).

## 2026-12-09, afternoon: one exe (the owner's decision)

1. **One exe, and it is the app that links.** `npm run app:build` builds
   `target/release/linkstone.exe` with the `changes` feature. `linkstone-full.exe`,
   `npm run app:build:full` and `target/full` are gone. Reason: the owner opened the
   look-only exe, could not link, and asked why the app was not finished; a finished app
   is the one that does the job. Supersedes item 7 of the evening section below and item 4
   of "later still" ("The default build is look-only").
2. **Cargo's own default stays look-only.** `changes` is still a feature, off unless asked
   for, so `npm run app:dev`, a plain `cargo run` and a plain `cargo test` cannot change a
   game folder, and the look-only tests keep running in CI. The Mac workflow is unchanged:
   its default bundle is look-only and its tester bundle is named as one, because the app
   has never been opened on a Mac.
3. **A look-only exe is built into its own folder** (`npm run app:build:look-only`,
   `target/look-only/release/`), never beside or over the real one. Reason: an agent that
   needs to see the real window start must not launch a build that can change files on the
   owner's PC without the owner's word, and a look-only exe under the real one's name is
   what caused the confusion.

## 2026-12-09, night: the third review closed, the fourth review, plan identity (newest first)

Recorded from the commits `f1354a6` to `af6b961` and the code at `af6b961`. Each says what
was decided and why. Where an older entry below disagrees, these win.

1. **No silent defaults in the file layer.** The `Fs` and `LinkOps` traits have no default
   method bodies; every implementation and wrapper implements every call or names a
   shared fallback (`linkstone_core::platform::fallback`). Reason: three calls with default
   bodies had silently gone around the app's look-only wrapper.
2. **A read-only `config-cache.wtf` is left alone**, with a note; nothing is unlocked and
   nothing is asked. Reason: a player who locked the file meant it, and the game options
   are optional.
3. **On macOS a Locked file the user agreed to replace is unlocked, replaced, and locked
   again if the change is rolled back; Finder's own files never count** in a decision, a
   count or a plan's fingerprint. Reason: the four engine tests that failed on GitHub's
   macOS runner at `df0e7ee`. The fixes are proven on Windows and Linux through fakes, and
   on the macOS runner at `b1d14fc`, where all four pass.
4. **The guard asks whenever the main holds none at all**, and its keybind floor is ten
   (fourth review L4-1). Reason: a player with a few custom binds or macros lost them
   silently on a wiped main.
5. **A plan's id is bound to its request, every answer and the disk it was built from**; a
   rebuilt plan gets a new id and must be shown and pressed again (fourth review L4-2).
   **Read-only files are replaced only when listed** (`replaceReadOnly`; empty or absent
   means leave alone, L4-3). **Undo answers name the accounts and counts they answer**
   and are refused if the question changed (L4-5). Reason: the user must have seen the plan
   that runs, and a safe default must not depend on what the client sends.
6. **Read-only files are never a blocking question**: a quiet line on the account's review
   row with "Replace anyway". Reason: one locked file should not stop every other account.
7. **The fourth independent review** (`REVIEW-ENGINE-4.md`, at `f6e6e41`) confirmed the
   third pass's findings closed by experiment and found five Lows, none able to lose data;
   all five are fixed (`4961e8e`, `30055c9`, `4e2437b`). Its verdict: on Windows nothing in
   the engine stands between the code and the first supervised run on one real non-main
   account, under its conditions; the four game-option switches may be offered, off by
   default. Reason: the same standard as the earlier reviews.
8. **Every engine question reaches the interface, and a must-answer question has its own
   screen** (others already use another main, changed links, a partly missing backup; an
   undo with several asks them in turn). An unanswered one is refused by name. The app's
   mappings of questions, notes, blockers and causes have no catch-all, so a new engine
   variant does not build until it is mapped. Reason: a question the interface could not
   show was a question nobody could answer.
9. **The first-copy guard is built** (`MainHasFarLess`, `SettingsMissingOnMain`): on a
   first copy the main is compared with each account's own file, and only the accounts at
   risk are held back, each with a note. Supersedes the "in progress" in the evening
   section, item 11. Reason: third review N3-1, the case where a wiped main matters most.
10. **The settings merge became tolerant on reading and strict on writing**: an oddly
    written line is never treated as missing; a value with a quote or a control byte is
    never written; the composed file is read back and checked before it replaces
    anything. Reason: third review N3-2 to N3-4.
11. **The backup's and the app's tests run beyond Windows**: the backup suite on Linux and
    macOS in CI, the app's tests in the macOS job (all passing there at `b1d14fc`), and the
    full app's end-to-end tests in the Windows job on every push.
    Reason: the Mac app needs the same proof as the engine.
12. **The core's unused record of links kept inside a restore point (`links.json`) is
    removed**; inner links are recorded in the journal and `links-taken-out.json` only.
    Reason: dead code describing an abandoned design misleads readers.

## 2026-12-09, evening: backup, copy options, unlinking, polish, macOS (newest first)

Recorded from the commits `8d5eb5b` to `a55f130` and the code at `a55f130`. Each says what
was decided and why. Where an older entry below disagrees, these win.

1. **The third independent review is being acted on** (`REVIEW-ENGINE-3.md`, at `b5d0c9b`):
   no High, one Medium (N3-1: the wiped-main guard cannot judge a first copy) and twelve
   Low. Reason: the same standard as the first two reviews; every finding is fixed or
   accepted before the first supervised run on a real account. The fixes are in progress.
2. **The engine's whole test suite runs on every platform** (Windows, Linux, macOS) through
   the test kit's portable fixtures; CI's Linux and macOS jobs run it. Reason: the Unix
   platform layer must be proven by the same tests as Windows before any Mac release.
   Fixes it found: refused writes retried and explained, a fallback move never leaving a
   second name in a backup, Finder's files never counted as game files, Linkstone's own
   files never opened through a link, removal and unlocking acting on the object they
   checked.
3. **The interface polish pass** (`docs/ux/POLISH.md`, built in `7de65ab`) is the newest
   layer of the interface specs, below `DIRECTION.md` (which now says how it ranks).
   Boxes only where something is asked, six type sizes and four radii, one specification
   per component. Reason: an independent critique found too many look-alike boxes, the
   same thing drawn several ways, and loose values.
4. **No pressable change action in the look-only build.** Change buttons are absent and the
   reason is said once. Reason: a button that cannot work reads as broken.
5. **Class colours on character names**, read from the game's own per-character setting
   (`EJLootClass`, `CHARACTERS.md` section 8), only when it names a class of that version,
   in colours lifted where needed to pass contrast on every surface (`POLISH.md` 3.6), and
   never where status is shown. Supersedes `DIRECTION.md` ruling 16's "later". Reason: the
   owner asked for characters to be recognisable at a glance; the data turned out to be in
   the game's own files for about 39 characters in 40 on Retail and Forever.
6. **The window is held only while files are changing** (start-up recovery included), and
   on Windows a shutdown block reason covers exactly that time; closing while only waiting
   for the game cancels the wait (`src-tauri/src/close_guard.rs`, FAILURE-MODES CR-08).
   Reason: a close mid-step is safe thanks to the journal, but finishing is calmer; holding
   the window while nothing changes would trap the user (third review N3-11).
7. **A separate build for the app that changes files:** `npm run app:build:full` builds
   with `changes` into `target/full` and copies it beside the look-only exe as
   `linkstone-full.exe`. Reason: the look-only exe must never be overwritten by the one
   that can change files. *Superseded the next afternoon: one exe (top of this file).*
8. **An account unlinked by choice is recorded in the install's own history** and not
   offered for linking again, whoever opens the app (third review N3-12). Reason: a
   per-user preference alone would nag another Windows user.
9. **Unlinking lives on the version's page** ("Unlink one account", "Unlink all accounts",
   quiet rows), with a per-account choice: keep a copy of what it uses now, or put back
   what it had before linking (offered only when that bring back would be accepted).
   Details' "Link this account" switch became an "Unlink WoW3" or "Link WoW3" button.
   Reason: the owner asked for a visible way to unlink one account; the switch claimed an
   account was unlinked while its link stayed on disk (`IMPROVEMENTS.md` 1.1).
10. **History is one list across every game version**, merged by time, with a filter by
    version; undo can be limited to chosen accounts; an entry that cannot be undone says
    why (`notUndoable`), and undo is offered only when it would be accepted. Reason: the
    owner asked for one place to see every change; an Undo that is then refused erodes
    trust.
11. **A guard against copying a main that looks wiped** (`MainLooksReset`,
    `SettingsLookReset`): a thing whose main file holds less than half of what the
    accounts got last time (above a small floor) is left out unless the user answers "Copy
    anyway". A first-copy version comparing with the account's own file
    (`MainHasFarLess`, `SettingsMissingOnMain`) is in progress on 2026-12-09 (*built since:
the night section, item 9*). Reason:
    keybinds and macros reach Blizzard's servers at the next logout, so a wiped main would
    spread beyond the PC (`IMPROVEMENTS.md` 1.3, third review N3-1).
12. **Copy options reworked** (`COPY-OPTIONS.md`): eight things; addon settings, keybinds,
    macros and HUD layout on by default; camera, nameplates, chat options and gameplay
    options off by default and copied as chosen settings merged into the other account's
    own `config-cache.wtf`, never the whole file (`linkstone_engine::settings`); the
    whole-file "Game settings" and "Chat windows" copies are retired; changes detected per
    group. The switches are one app-wide set in Settings. They stay off by default until
    the owner's in-game test confirms a merged file is accepted at login. Reason: the
    measured file holds settings that must never travel between licences, and chat windows
    are per character, so the old whole-file copies did harm.
13. **The journal learned what the new features need:** a copy "confirmed the same"
    (nothing written, still counted as a copy), copies voided by a bring back so an account
    reads against the copy before, one shared reader of copy history for the planner and
    detection, reasons an entry cannot be undone, bring back and unlink for chosen
    accounts, and `before_linking` (which operation holds what an account had before it
    was linked). Inner links taken out of a restore point are recorded in the journal and
    in `links-taken-out.json` (the core's older `links.json` is not used for this).
    Reason: the rehearsal on a copy of a real install found an account whose keybinds
    already matched the main's never showed "Needs update", and an undo that History
    offered but the engine refused (commit `c48f2ee`).
14. **"Back up everything now" is a crate of its own** (`linkstone-backup`) and works in
    both builds: a version's whole settings folder copied to a folder the user picks, never
    following a link, every file verified by hash, an "(unfinished)" name until verified,
    the destination refused when it is inside the game (by identity, path form and from the
    game's side), wired into the app through a narrow writer that allows only that folder,
    and listed in History as kind `backup`. A browsable folder rather than a zip; `zip` and
    `dunce` left the workspace. Reason: the owner wanted a full copy before trusting
    Linkstone with anything, which the look-only build can already give safely.
15. **The rehearsal is the gate before any real account.** `rehearsal --fake` may be run by
    anyone; the real mode only by the overseeing session with the owner's word. It has 16
    steps and, by the overseer's record, has passed on a faithful copy of a real install
    with the source shown unchanged. Reason: proving the whole life cycle on a copy is the
    cheapest way to find what fakes miss.
16. **macOS packaging by hand only:** `.github/workflows/mac-app.yml` builds an ad-hoc
    signed look-only app and, clearly named, a tester-only app with `changes`, never
    notarised; the macOS bundle settings live in `src-tauri/tauri.macos.conf.json`. Reason:
    a macOS minute costs ten times a Linux one, and no Mac release happens before signing
    is decided and a tester has run the `MAC.md` checklist.

## 2026-12-08

- **Name: Linkstone.** A private repo was created under that name.
- **Design agreed after an independent review** (`DESIGN.md`): one question per screen, at
  most one main button, safe defaults, plain words ("main", "other accounts", "share"),
  no technical terms on normal screens. Reason: the users are gamers, not technical, and
  will not read a manual. *Superseded in part 2026-12-09 (later): the verb is "link", never
  "share"; see "Docs brought into line", item 1.*
- **Addon settings are shared by a folder link; keybinds, macros and HUD layout are
  copied.** Reason: the game rewrites each addon file whole, so only a folder link stays
  in step; the other files are per licence and are kept by the servers after a copy.
- **Game settings and chat windows are copied only when turned on.** Reason: the game
  settings file also holds "seen" and progress flags.
- **Nothing is ever shared between versions; character folders are never touched.**
- **Never merge two accounts' settings.** One side wins; the other goes into a restore
  point.
- **Nothing changes while that version's game is running; no override.** Battle.net may
  stay open. Reason: the game saves settings at logout and would overwrite or race the
  change.
- **Windows links are NTFS junctions.** Reason: no administrator rights or Developer Mode
  needed.
- **No shell strings; no recursive delete; restore points are never deleted by the app.**
  Reason: an unquoted or followed path can empty the wrong folder.
- **Accounts on a different Battle.net login start Not included.** Reason: copied macros
  and keybinds reach that licence's server copy at its next logout, so a family member's
  account must never be swept in. (Refined 2026-12-09.)
- **No multiboxing features.** Reason: Blizzard's input-broadcasting policy.
- **Blizzard's version icons, never a game icon as the app's own.** (Marker style revised
  2026-12-09; markers dropped altogether later that day, "Docs brought into line", item 1.)
- **Progress counts accounts, never files.**
- **History (one-line record):** a C# WPF app on .NET Framework 4.8 was chosen on this date
  and replaced by Tauri on 2026-12-09.

## 2026-12-09

### Decided (the owner's direction, the architect's detail)

1. **Stack: Tauri 2**, pinned to the current 2.x minor (`~2.13`), Rust stable with the
   MSVC toolchain on Windows, web UI in React 19 + TypeScript + Vite + Tailwind 4
   (`ARCHITECTURE.md`). Reason: macOS from day one behind one platform interface, a pure
   Rust core that can be tested exhaustively with crash injection, and safety rules that
   tooling can enforce.
2. **Layout and command surface as `ARCHITECTURE.md`:** web UI at the repo root,
   `src-tauri` app crate, pure-Rust `linkstone-core` with no Tauri dependency, narrow
   commands only. Reason: the core is testable on its own and the UI can touch no file.
   *Superseded in part: one core crate became four Rust crates plus the app ("Docs brought
   into line", item 2).*
3. **State lives in a `Linkstone` folder inside each game version's folder, beside `WTF`**
   (journal, lock, restore points). App data holds preferences only. Reason: same drive,
   so moves are instant renames; it survives the app being run by a different Windows user
   or elevated. Evidence: on the owner's PC an unrelated user-made folder and loose files
   inside a Retail version folder have survived years of game patches. Unverified: whether
   Battle.net's "Scan and Repair" leaves such a folder alone.
4. **Every mandatory amendment of `FAILURE-MODES.md` (A-01 to A-12) is accepted** and folded
   into the docs (table below). `FAILURE-MODES.md` stays the authority for cases and tests.
5. **Non-mandatory amendments are adopted** unless they conflict with a decision here or
   with `DESIGN.md`'s wording rules (table below).
6. **Defaults never undo existing sharing.** An account already shared with the main stays
   included whatever its age or Battle.net login. Accounts are grouped by Battle.net
   number on the review screen; "different Battle.net login starts Not included" applies
   only to accounts not already shared. Reason: a setup made by hand or by the old script
   must not be broken by the app's caution.
7. **"Tell me after a game update" is in version 1**, opt-in, off by default, offered once
   on the finished screen and always in Settings. Reason: a broken link means the game
   cannot save that account's addon settings at all. *Still decided; not built yet
   (`ARCHITECTURE.md` 6.8). Now worded "Tell me if a game update breaks a link".*
8. **Test-version markers:** a small colour-coded corner flag in capitals ("PTR", "BETA",
   "ALPHA", "TEST") drawn by the app on the shared icon, and the same word as a chip
   beside the version's name wherever a name is shown. The icon file is never edited.
   Reason: the owner asked for an on-icon marker (and may still switch style). Trade-off:
   Blizzard's trademark guidelines forbid altering a logo beyond resizing, so before any
   public release this is reviewed and may fall back to the chip only. *Superseded: no
   flags, chips or letters on or around an icon ("Docs brought into line", item 1).*
9. **Where icons appear:** the version list, each version's status card header, the setup
   and review headers, History lines. The app's own window and taskbar icon is Linkstone's
   own mark (not designed yet), never a game icon. *Updated: the mark is designed and
   bundled (`src/assets/linkstone-mark.svg`, `src-tauri/icons/`); where icons appear is
   now `docs/ux/FLOW.md` 3.3.*
10. **macOS:** built for from day one behind the same platform interface, tested in CI,
    released later; Windows ships first. Labelled "Mac: preview, not tested with the game"
    until a Mac owner has run the `MAC.md` checklist and a link has survived one game
    patch. A Mac release needs Apple Developer ID signing and notarization, which costs
    money: not decided. The top Mac risk: unproven that the Mac client saves addon
    settings through a symlinked folder.
11. **Version icons are bundled, unaltered, under `src/assets/version-icons/`.** Reason:
    the content security policy allows no remote content, and the app must work offline.
12. **The app identifier is not decided:** `<app-id>` everywhere until it is.
    *Superseded: `io.github.egsherlock.linkstone`, provisional ("Docs brought into line",
    item 10).*
13. **Local build needs:** Microsoft C++ Build Tools (MSVC compiler and a Windows SDK) and
    rustup. Not installed on the owner's PC; the owner's permission is needed first. The
    web UI builds and runs in a browser against the mock backend without them.
    *Superseded: installed ("Docs brought into line", item 11).*

### Earlier choices recorded in `ARCHITECTURE.md` (same date)

- Tauri CLI from npm, pinned by the lockfile, not `cargo install`. Reason: prebuilt,
  pinned, and what CI detects.
- MSVC only for releases; GNU only as a stopgap for core tests. Reason: GNU builds need a
  loader DLL beside the exe and the target is unmaintained.
- One portable exe for version 1; an NSIS per-user installer later. WebView2 is checked
  before any window, with a native message box if missing (this is how FAILURE-MODES
  AP-01 is met in version 1).
- Release builds only in CI, uploaded to draft releases; the owner publishes.
- No JavaScript-facing plugins; no `fs`, `shell`, `process` or `http` plugins; strict CSP.
- `ts-rs` for shared types, not `tauri-specta` (still a release candidate).
- Progress through a Tauri channel per operation.
- TypeScript 6.0.x, not 7 (lint support).
- No `chrono` (flagged unmaintained); `jiff` for time.

### Reconciled while making the docs agree

- **macOS link target is relative** (`../<main>/SavedVariables`), as `MAC.md` says, over
  FAILURE-MODES' "always absolute". Reason: Linkstone never moves a link (it builds T in
  the same folder and removes links rather than storing them), and a relative target
  survives the user moving the whole game folder. Windows junctions stay absolute (the
  final path of the main's folder).
- **No copy-then-delete fallback on a cross-volume move** on any platform (FAILURE-MODES
  MC-07, FS-05), over `MAC.md`'s "on `EXDEV`, copy-verify-then-delete". Reason: the
  no-delete rule, and restore points always sit on the settings' volume anyway.
- **Moves use an exclusive rename**, not `std::fs::rename`, which replaces an existing
  file (FAILURE-MODES section 7), over `ARCHITECTURE.md`'s original crate table.
- **Link removal goes through one handle with the tag and target checked** (I-7), not the
  `junction` crate's `delete` or a plain `remove_dir`. *Extended: the `junction` crate is
  not used at all ("Docs brought into line", item 3).*
- **Do not rely on std's `is_symlink()` for junctions** (FAILURE-MODES section 7), over
  `ARCHITECTURE.md`'s "std reports junctions as symlinks".
- **Journal states and recovery rules are FAILURE-MODES section 4's** intent/done records,
  replacing `ARCHITECTURE.md`'s simpler state list.
- **Restore point folder names** `<yyyymmdd-hhmmss>-<random>`; ordering by journal
  sequence number, never by time.
- **App data folder** is Tauri's `%LOCALAPPDATA%\<app-id>\` (and the macOS equivalent),
  not `%LOCALAPPDATA%\Linkstone\`.
- **Fonts:** bundled Inter with the system UI font as fallback on both platforms, over
  `MAC.md`'s "system fonts". *Superseded: as built, the system UI font, with bundled Cinzel
  for the wordmark only ("Docs brought into line", item 12).*
- **User-facing word "Battle.net login"**, not "Battle.net account", because "account"
  already means each licence in the app.
- **Both Retail test realms show "PTR"**; their names tell them apart. *Superseded: no
  flags; the names alone tell them apart.*
- **The update notice checks at Windows sign-in** (a per-user start entry, check-only,
  no window), registered only while the setting is on (`ARCHITECTURE.md` 6.8).
- **"Back up everything now" asks where to save**, through a save dialog opened by Rust;
  the path never passes through the UI.
- **Retail alpha (`wowdev`, `_alpha_`)** added to the version table from instawow's list,
  so the ALPHA flag has a version to apply to; its exe is unverified. *The flag is gone;
  the row stays ("Retail alpha").*
- **Example character names** in `DESIGN.md` replaced with invented ones.

### FAILURE-MODES amendments

| Amendment | Status | Folded into |
|---|---|---|
| A-01 Settle the platform in every doc | Adopted (mandatory) | All docs; WebView2 check and `asInvoker` 64-bit manifest in `ARCHITECTURE.md` 3.1-3.2, `RESEARCH.md` "Shipping"; Rust re-checks stay in FAILURE-MODES section 7 |
| A-02 Identity and path walk | Adopted (mandatory) | `RESEARCH.md` "Links on Windows" and the procedure; `ARCHITECTURE.md` 4.2, 6.3 |
| A-03 K0-K9 classification | Adopted (mandatory) | `RESEARCH.md` "Classifying what is at P"; `ARCHITECTURE.md` 6.2, 6.3 |
| A-04 Build the link beside P, rename into place | Adopted (mandatory) | `RESEARCH.md`; `ARCHITECTURE.md` crate table and `LinkOps` |
| A-05 Where restore points and the journal live | Adopted (mandatory), per owner decision 3 | `RESEARCH.md`, `ARCHITECTURE.md` 6.2, `MAC.md`; History lines in `DESIGN.md` |
| A-06 Link removal through one handle | Adopted (mandatory) | `RESEARCH.md`; `ARCHITECTURE.md` crate table |
| A-07 Journal format and recovery rule | Adopted (mandatory) | `RESEARCH.md` "Where state lives"; `ARCHITECTURE.md` 5, 6.2, 7.2 |
| A-08 Lossless path encoding | Adopted (mandatory) | `RESEARCH.md`; `ARCHITECTURE.md` crate table |
| A-09 Undo is a forward "bring back" | Adopted (mandatory) | `DESIGN.md` History; `RESEARCH.md` "Undo is bring back"; `ARCHITECTURE.md` commands |
| A-10 "A file is in use" is not one error | Adopted (mandatory) | `RESEARCH.md` "A file is in use"; three messages in `DESIGN.md` |
| A-11 Define "change main" | Adopted (mandatory) | `DESIGN.md` "Change main"; `RESEARCH.md` "Changing the main"; `ARCHITECTURE.md` `build_plan` |
| A-12 Defaults never undo existing sharing | Adopted (mandatory), per owner decision 6 | `DESIGN.md` defaults and review screen; `ARCHITECTURE.md` `propose` |
| A-13 Update notice in version 1 / say what is at stake | Adopted, both halves, per owner decision 7 | `DESIGN.md` Home and Settings; `ARCHITECTURE.md` 6.8 |
| A-14 Drive checks on final paths | Adopted | `DESIGN.md` checks; `RESEARCH.md`; `ARCHITECTURE.md` `checks` |
| A-15 Copy rules | Adopted | `RESEARCH.md` "Copying a file" |
| A-16 Old-tool leftovers | Adopted | `RESEARCH.md` classification (K3 adopt); `DESIGN.md` History |
| A-17 Game check by identity, before and after | Adopted | `DESIGN.md` checks; `RESEARCH.md` |
| A-18 Status reasons | Adopted | `DESIGN.md` Statuses |
| A-19 Elevation policy | Adopted | `DESIGN.md` checks and messages; `ARCHITECTURE.md` `checks` |
| A-20 "How to put this back.txt" | Adopted | `DESIGN.md` History; `RESEARCH.md`; `ARCHITECTURE.md` `restore` |
| A-21 New messages | Adopted | `DESIGN.md` "Messages" (Mac wording rule added) |
| A-22 Correct "Links on Windows" | Adopted | `RESEARCH.md` |
| A-23 Allow removal of own temp items | Adopted | `CLAUDE.md` hard rules; `ARCHITECTURE.md` 6.5 |

None was rejected: no amendment conflicts with a decision above or with the wording rules.

## Open decisions for the owner

*Superseded 2026-12-09 (later): the live list is `DESIGN.md` "For the owner to confirm".
This list is kept as written. Since settled: the app identifier (provisional), installing
Build Tools and rustup (done), Linkstone's own mark (designed), keeping the on-icon marker
and flag colours (no marks are drawn now).*

- **The app identifier** (`<app-id>`): must be chosen once before the first build and
  never changed (it names the WebView2 data folder and the macOS app support folder).
- **Paying for Apple signing** (Developer ID and notarization, 99 USD a year): needed for
  any Mac release.
- **Finding a Mac tester** with WoW to run the `MAC.md` checklist.
- **Keeping the on-icon marker if the app goes public**, or falling back to the chip
  beside the name (trademark guidelines).
- **Windows code signing:** unsigned ("Unknown publisher"), SignPath Foundation (needs an
  open-source repo with a public CI build), a Certum open-source certificate (~EUR 69 a
  year), or the Microsoft Store (may restrict writing into the game folder).
- **Open source or private:** decides SignPath eligibility and whether CI minutes are free.
- **Installing Build Tools and rustup** on the owner's PC (about 5-7 GB, one admin
  install), needed before any Rust work locally.
- **The update notice trigger:** check only at Windows sign-in (planned), or also watch
  while signed in, which needs Linkstone running in the background.
- **Real-machine checks that need the owner's say per run:** a game patch on a shared
  install, a Battle.net "Scan and Repair" with the `Linkstone` folder present, a Program
  Files install, copied keybinds and macros kept after login and logout
  (FAILURE-MODES section 6, items 25-28).
- **Linkstone's own app mark** (window and taskbar icon): not designed.
- **Flag colours** for PTR, BETA, ALPHA, TEST (proposed: amber, blue, purple, teal).

## 2026-12-09, later: the web UI exists

- **The web UI was built against the mock backend** (all screens in `DESIGN.md`, 54 mock
  scenarios, dark theme only so far). Type check, lint, 94 unit tests and the production
  build pass. It has never talked to a real backend or a real install.
- **To reconcile into `ARCHITECTURE.md` before the core is written:** the UI needed three
  things the command surface did not have: `check_main` (the warning for a hand-picked
  main), `dismiss_question` ("Not now" / "Leave it"), and `skipReadOnly` on `build_plan`.
  *Done: `check_main` was later removed (the pick screen works its notes out from the
  scan); the others are in `src/api/CONTRACT.md`.*
  Progress gained a `blockedByBattleNet` event and a `puttingBack` step; `ApplyResult`
  gained `refused` and `notes`.
- **Wording the UI had to invent** is marked "not in DESIGN.md" in `src/text/en.ts` (undo
  confirmation, History line names, a few Settings hints and messages). The owner has not
  reviewed it; move each into `DESIGN.md` once approved.
- **Known shortfalls:** on Classic icons at 44 px and up the corner flag covers part of
  the word "CLASSIC"; below 40 px the flag shows one letter and the chip carries the word;
  no light theme; the production build still contains the mock backend; the no-WoW screen
  is sparse. *Since then: the flags are gone and the production build drops the mock;
  still no light theme.*

## 2026-12-09, later still: built, reviewed, docs brought into line

The interface was rebuilt after the owner's review, the Rust core, engine and app were
built, the engine was reviewed twice, and the docs were brought into line with the code.
Item 1 is the owner's direction; the rest record what was built and why. Where an
older entry above disagrees, these win, and the older entry is marked.

1. **Interface direction** (`docs/ux/DIRECTION.md`, the owner's words). The verb is
   **link**, never "share": "Link now", "Linked", "Unlink all accounts". Statuses: Main,
   Linked, Needs update, Needs fixing, Not linked, plus "New, not linked yet" and "Not
   checked". **Nothing on or around a version icon**: no letters, flags, chips or badges;
   the name beside it does the work. Buttons bottom right, "Back" to the left of the main
   one. Classic named by its current expansion. A cleaner first open: the pick-your-main
   list is the welcome. Each account shows its recent characters, with realms on
   Retail-style versions and playstyles on Forever. Supersedes decision 8 and the marker
   lines above.
2. **Five crates, not one core crate.** `linkstone-core` (platform layer, classification,
   journal, restore points), `linkstone-testkit` (fake installs, the temp-folder fence,
   crash and fault injection), `linkstone-engine` (plan, run, recover, history),
   `linkstone-scan` (detection, status, proposals, preferences, report; reads the journal
   through the engine's record names) and `src-tauri` (the app, `linkstone.exe`). Reason:
   detection and the engine can be tested and reviewed on their own, and the app stays
   thin.
3. **Links are made by the project's own code over `windows-sys`**, not the `junction`
   crate. Reason: `junction::create` passes the target through `GetFullPathNameW`, which
   trims trailing dots and spaces from names, so a link could point at a different folder
   (FAILURE-MODES I-10, FS-09).
4. **The default build is look-only.** *(Superseded for the exe people use, 2026-12-09
   afternoon, "one exe"; still true of Cargo's default.)* The Cargo feature `changes` is off by default;
   without it every write to a game folder is refused in code (`src-tauri/src/guard.rs`),
   and the engine is wired in only with it on. Reason: the app could be run on real PCs
   before the engine had ever touched a real install. No `changes` build has been run
   against a real install.
5. **The main of record is read from the install's own journal**, not from preferences,
   and the main's folder is pinned by identity for the whole run (first engine review H-1,
   H-2). Reason: a stale main in preferences could silently swap everyone's settings, and a
   main folder swapped mid-run could link accounts outside the game.
6. **Restore points never hold links** (second engine review N-1). Links found inside a
   settings folder are recorded in `links.json`, taken out before the folder is backed up,
   and re-created exactly on undo. *Corrected in the evening section, item 13: the record
   is in the journal and `links-taken-out.json`.* Reason: a restore point is the one thing a user may
   delete by hand, and deleting a folder that holds a junction with a tool that follows it
   deletes the target's files.
7. **A question before making a different account the main than existing links lead to**,
   when no journal names a main (second review N-2).
8. **A refused change is diagnosed into three causes:** a file open (with the program
   named), the folder itself held, or no permission (FAILURE-MODES A-10; first review
   departure 10).
9. **Character facts** (`docs/CHARACTERS.md`): last played is the newest of the files the
   game writes at every logout of that character, never `AddOns.txt`; Forever's numeric
   folder is a server number, and its playstyle comes from codes in the character list file
   (medium confidence); class and level are not available without reading addon data, so
   they are not shown. *Superseded for class: the evening section, item 5.*
10. **App identifier: `io.github.egsherlock.linkstone`**, provisional until the owner
    confirms it. Supersedes decision 12.
11. **The toolchain is installed** on the owner's PC: Rust stable MSVC, Visual Studio Build
    Tools, and the Linux and macOS targets for type-checking only. Supersedes decision 13.
12. **Fonts:** the system UI font, with Cinzel bundled for the wordmark only. Supersedes
    the Inter reconciliation above.
13. **Copies never replace a file:** the old file is moved into the restore point and the
    verified temp moved into place (first review departure 2). **A change of main is not
    undone directly:** the user changes the main back, and bring back of an operation
    older than a main change is refused (departure 6).
14. **The lint bans apply to the whole workspace**, not only the core and the test kit:
    `clippy.toml` with `[lints] workspace = true` in every crate (`ARCHITECTURE.md` 6.5).
15. **The owner's open items are one list** in `DESIGN.md` "For the owner to confirm".
