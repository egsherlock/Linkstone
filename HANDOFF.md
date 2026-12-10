# Handoff

Read this first in every session. Keep it short and current: state, what is in flight,
what needs the owner's word, what to do next. Detail lives in `docs/`.

**Written 2026-12-09, at the end of the overnight build.** Sessions for Linkstone start in
this folder from now on (the project began inside the owner's WoW Toolkit project, which
keeps the original research in its `docs/account-link-tool.md`).

## The first release is out (2026-12-10, morning)

**`v0.1.0` is published** at https://github.com/egsherlock/Linkstone/releases/tag/v0.1.0,
built from `058f2ee` by `.github/workflows/release.yml` (run by hand; publishing the draft
made the tag). The repo is public. The owner's word for all of it is in
`docs/DECISIONS.md` (top section); it covered that night's pushes, the visibility change
and this one release, and nothing after it. The next push, tag or release needs his word
again.

Downloads: `Linkstone-0.1.0-windows.exe`, `Linkstone-0.1.0-macos.dmg` (universal, ad-hoc
signed, not notarized), `Linkstone-0.1.0-linux.AppImage`, `Linkstone-0.1.0-linux.deb`,
`SHA256SUMS.txt`. Every hash was checked after download, and the public links answer
without signing in.

**What was really run, and where:**
- Every download was started once on a fresh GitHub machine with no game (Windows Server
  2025, macOS 26, Ubuntu 22.04 and 24.04; the AppImage and the installed deb both). Each
  stayed up, showed the "not found" screen in that system's words, and logged
  "this build can change game files: yes". The overseer looked at every screenshot.
- Tests at `058f2ee`: Windows and Linux in `test.yml` (the whole workspace, the app
  included, on both); macOS in the release run (the whole workspace and the app with
  `changes`). Locally: 655 Rust tests on Windows, 179 of the app with `changes`, 707
  interface tests, 516 Rust tests in WSL.
- **The Linux game check against a real Wine process** (GitHub's runners, Wine 10.0 and
  Wine 6.0.3): a program started by Wine as `Wow.exe` shows that name as its short name
  and its path as a command-line word, with the Wine loader as the image; Linkstone's own
  check saw it, by the short names alone and by the command line alone, and stopped
  seeing it once Wine was closed. A Windows program under Wine wrote and replaced files
  through a relative symbolic link to a folder, and the link was still a link.
- Two independent reviews that night: L5 (Linux and Mac safety, 8 findings, all fixed or
  recorded) and R8 (the release, CI and the front page, 11 findings; the open ones are
  below).

**Not run, and the release notes and README say so:** the Mac app on a real Mac; anything
against the game on a Mac or under Wine; the real game seen by the Linux game check (only
a renamed notepad); Proton, Lutris and Bottles in fact (the places Linkstone looks for
their Wine folders come from general knowledge); the Windows exe of this release on the
owner's PC (his own run was on 2026-12-09's build; `target/release/linkstone.exe` on disk
is still the 05:03 build from `9672a30`, older than the release). `docs/LINUX.md` has a
tester's checklist, as `docs/MAC.md` has.

**Open, for the owner:**
- **A licence.** There is no LICENSE file, so the code is "all rights reserved" though
  public. The downloads bundle open-source libraries without a notices file (review
  R8-6): a `THIRD-PARTY-NOTICES.txt` should be made (for example with `cargo about`) and
  attached to the next release.
- **Apple notarization** needs his Apple developer account (99 USD a year). Until then a
  Mac user must run one Terminal line; the README and the notes say why.
- **Windows code signing**: not done; SmartScreen warns, and the README says how to go on.
- The repo's social preview image (`docs/images/social-preview.jpg`) can only be set by
  him, in the repo's settings.
- New wording he has not reviewed: every macOS and Linux string (marked in `en.ts`), the
  "Remove" label, the deb's long description in `src-tauri/tauri.linux.conf.json`.
- `test.yml` still runs its macOS job only weekly, on tags and by hand (it was set that
  way when macOS minutes cost money; the repo is public now, so they are free). Running it
  on every push would have caught that night's Mac-only test failure a day earlier.

**Open, smaller:** the README's macOS steps could offer System Settings, Privacy &
Security, "Open Anyway" before the Terminal line (R8-7; not verified on a Mac for an
ad-hoc signed app); `release.yml` builds Linux on `ubuntu-22.04`, which GitHub removes on
2027-04-17 (move to 24.04 before then); cloud folders (`~/Dropbox` and the like) are not
recognised on Linux; an immutable file (`chattr +i`) is refused cleanly but with a vague
reason (PM-11); WebKitGTK's blank-window fault on some graphics drivers was not seen in
CI and no workaround is set (where one would go: `src-tauri/src/main.rs`, before the app
starts).

**How Linux is tested here:** the crates other than the app run for real in WSL (Ubuntu,
Rust installed, no sudo), with the build output in WSL's own `/tmp`:
`wsl -d Ubuntu -- bash <script> test -p <crate>` from PowerShell, where the script does
`cd` into the repo under `/mnt/`, sets `CARGO_TARGET_DIR=/tmp/linkstone-target` and runs
`~/.cargo/bin/cargo "$@"`. The app crate needs WebKitGTK and builds on Linux only in CI.

**How to release next time:** raise the version in the root `Cargo.toml` and
`src-tauri/tauri.conf.json`, push with the owner's word, run `release.yml` by hand from
`main`, read the run (the older-Wine steps in the Linux job only warn), look at every
`smoke-*` screenshot, write what changed at the top of the draft's notes, publish with
the owner's word. Publishing creates the tag; the run the tag starts sees the release is
out and stops without building.

## Where it stands

Linkstone is built and released (above). **The owner has run it for real** (2026-12-09,
about 15:00, his own doing, on the exe built that afternoon). What his recordings and
message show, and no more: on Retail he opened the review from the "found already linked"
note and pressed Link now on eight accounts the old script had linked; the run finished
("Linked. 8 accounts now use the main's setup", one thing left alone, macros replaced and
backed up); he then pressed Undo, which reported done, and Home showed all eight still
linked, as they were before Linkstone touched them. On Forever he recorded the pick and
the review (one account) and nothing shows whether he pressed Link now. **Still to ask
him:** whether anything looked wrong in game afterwards, whether Forever was linked, and
whether he wants Retail linked again.

**After that run he sent a list of what was unclear, and the interface was changed the
same evening** (`docs/ux/DIRECTION.md` rulings 18 to 24, `docs/DECISIONS.md` top section):
the flicker between steps (a real fault, only in the real window), "Back" on the pick
screen, the "found already linked" note and its review, one "Linked" mark, Battle.net
login groups, what the screen says after an undo, a calmer review. **None of that has been
seen in the real window yet:** the exe on disk is the afternoon's until `npm run app:build`
is run again, and the flicker fix in particular can only be proved there (the dev browser
never showed the fault).

- **One exe, the app that links:** `target/release/linkstone.exe` (from `npm run app:build`,
  built with the `changes` feature). The owner asked for one exe on 2026-12-09, after he
  opened the look-only build and found it could not link (`docs/DECISIONS.md`, top). No
  agent has launched it; the owner opens it himself.
- **A look-only build still exists for testing**, in its own folder so it can never be
  mistaken for the real one: `npm run app:build:look-only` makes
  `target/look-only/release/linkstone.exe`. It shows every install, account and character
  and refuses every write to a game folder in code.
- **Everything that changes files has been run on a copy.** The rehearsal
  (`crates/linkstone-scan/examples/rehearsal.rs`) copies a real install's settings into a
  temp folder and takes the copy through sixteen steps: back up everything and verify it,
  link (adopting links another tool made), recovery, a game update emptying links then
  fix, keybind changes then update, copying camera and nameplate settings, change of main
  and back, undo, putting back what an account had before linking, unlink all, unlink
  one, the game being open, an interrupted link. On the final build it passed 16 of 16 on
  Retail and on Forever, and the real folders were compared entry by entry before and
  after and were unchanged.
- **Four independent reviews** of the engine (`docs/REVIEW-ENGINE.md` to `-4.md`). No
  experiment in any of them lost data. The fourth confirmed the third's findings closed
  and found five low ones, all since fixed. Its verdict: on Windows, nothing in the engine
  stands between this build and a first supervised run on one real non-main account; the
  four game options may be offered, off by default. That verdict does not cover macOS.
- **Tests on the final commit, from a clean checkout:** 528 Rust tests on Windows plus
  108 end-to-end tests of the full app on fake installs; 444 interface tests; 424 Rust
  tests on Linux. The engine's suite includes a simulated crash at every file operation.
  GitHub's run on the last commit is green on Windows, Linux and macOS.
- **macOS:** built and tested, never run for real. GitHub's macOS runner passes 427 tests
  across the core, engine, detection and backup crates, 56 tests of the look-only app and
  108 end-to-end tests of the full app on fake installs. The first Mac run of the engine
  found four real Mac-only faults (a Locked file was not unlocked before being replaced;
  Finder's `.DS_Store` counted as a file in two places); all are fixed and pass there.
  The app has never been opened on a Mac or run against the game there.

**Where the night of 2026-12-09 left things.** The owner said to build the three designs
in `docs/DECISIONS.md` (top section), then asked for a different shape for them, shown as
pictures in `.dev/screenshots/proposals/` (not in git). He said "all looks awesome" to the
flow and Settings pictures, and chose the flat class icons.

Pushed to GitHub through the release of 2026-12-10 (top section). `target/release/linkstone.exe` was rebuilt at 05:03 on 2026-12-10 from
`9672a30` (the app that changes files; it has the Backups page with the Documents default,
the Hidden drawer, the progress bar, the rail highlight change, Remove from list and logo A). No agent has launched it; the owner has not yet tried it.
- **The step flow** (interface only): linking is three pages, Main, Accounts and "What to
  copy", for one version or for every version at once ("Link all versions" in the rail).
  What is chosen on "What to copy" is saved and is what Settings shows. Settings has no
  version card. The "old install hidden" note sits under the version list with Show and
  Hide. The overseer ran the four interface gates (496 tests) and looked at the pages on
  sample data. **An independent review found 18 things (U1 to U18, in the session's record), none of
  which changes files a person was not shown, but four a player would hit or misread:
  "Change" on a Link-all card for a version that already has a main dead-ends in the real
  app (the engine refuses a link whose main differs from the recorded one; the mock did
  not); choices on "What to copy" are saved at once and the page did not say so; a
  "replaced" line with no subject; holding Enter ran through to "Link now". All 18 are fixed
  and committed; the overseer re-ran the gates (510 tests) and looked at the pages. Two
  fixes have no test of their own (a shown plan must match the main and the read-only
  answers; the lines for a version that leaves the run because its plan could not be read
  or it gained a blocker). The fixes have not had a second independent look.** Never opened in the real
  window: the step change, the stage line and the run starting from "What to copy" need
  checking there (the last flicker only showed in the real window).
- **Engine** (`63b820b`): the "changed more recently" note carries how many keybinds or
  macros each side holds and is not raised for a file that is empty in fact; a file made
  read-only while a run is under way is refused and that account rolled back, where before
  it was replaced without asking. Reviewed independently (findings R5-1 to R5-7, in the
  session's record); R5-2 to R5-6 are fixed. Rust gates and the every-crash-point run pass
  on Windows; not run on Linux or macOS.

Open from that review:
- **R5-1, done on both sides:** an account refused because a file was locked after the
  review now fails with `planChanged` and a short detail naming the file. The finished
  screen says so and offers "Review again".
- **Full paths in error details: fixed.** Every engine and core error that can reach the
  interface shows the path inside the version folder, or its last two names. A test
  drives eight failure kinds through the commands and checks no full path comes back.
  Logs do not reach "Copy report". **Still open:** the short form keeps the account
  folder name (the Battle.net account number, for example `Account\123456789#2`), which
  the report otherwise promises never to carry (AP-06); and three places outside the
  engine may still put a full path in a detail (`src-tauri/src/commands.rs` "could not
  open the folder", `src-tauri/src/core/backup.rs` `{other:?}`, the backup crate's
  `platform_stop`). Not covered by the new test: undo failures.
- The reset guard's count now skips a byte-order mark. Done.
- R5-7 (an undo replaces a read-only file without asking) is still open; it needs a
  decision.
- The "changed since the plan" refusal at the start of an account (I-3) still reaches the
  player as `unknown`.

To build next (the owner has agreed the shape of 1; the rest are drawn or asked for):
1. **Needs Rust as well:** a different choice of what is copied for one version; class
   icons beside character names (Blizzard's flat class emblems, 13 files; downloading and
   bundling them needs the owner's yes); an Appearance section (theme System, Dark or
   Light; accent colour; class icons on or off; `appearance.png`), not yet agreed.
2. **Backups: agreed by the owner, design in `docs/DECISIONS.md` ("full backups (the
   design)"). Steps 1 and 2 are built and committed:** every backup returns a ledger of
   exactly what it created; the record of backups lives in its own file in the app data
   folder (older records are moved out of the settings file, even one over its size
   cap); a remembered backup folder (default "Linkstone backups" in the user folder,
   made on first use) with refusals and warnings; the commands `backups_overview`,
   `back_up_now`, `set_backup_settings`, `change_backup_folder`,
   `reveal_backup_folder`; a backup and a change can no longer run at once; a backup
   stops if the game is opened part-way. The overseer re-ran every gate and read the code
   that writes. `cargo deny` is not installed on this PC, so it was not run (no
   dependency changed). No independent review yet; nothing run in the real window or on
   a real install; the new code is not type-checked for macOS or Linux locally.
   **Stored but acted on by nothing yet:** `beforeChange`, `scheduled`, `howOften`,
   `keep`, `background`. The interface must not show a switch for any of them until
   the app acts on it.
   **The Backups page is built and committed** (rail entry beside History and Settings;
   "Back up now" for every version on the rail with progress by version and Cancel; the
   backup folder with its states, warnings, "Change" and "Show in folder"; the list of
   full backups, the earlier-folder group, the lost-record line). "Automatic backups" and
   "What is kept" from the owner's picture are not on it, on purpose. Checked on sample
   data in the dev browser only (572 interface tests): never opened in the real window,
   never run against the real `back_up_now` or `change_backup_folder`. All its wording is
   new and unreviewed by the owner. No independent review yet. The older "Back up
   everything first" link and History's backup button still use the folder picker.
   **Next:** before-a-change (app and interface, reviewed), the schedule, the background
   switch (reviewed) and removal (reviewed, crash tests at every step).
   **For whoever builds the schedule:** start-up recovery returns an empty report without
   marking itself run if a backup holds the lock; harmless today, must be settled then.
   **For whoever builds removal:** file identities may not be stable on FAT or exFAT;
   removal must fail safe there (keep the backup).
   **The default folder is now "Linkstone backups" in Documents** (his word, 2026-12-10;
   `docs/DECISIONS.md` top section): the real Documents folder on Windows, `~/Documents`
   on macOS, the XDG documents folder on Linux, else the user folder. Not decided: on
   macOS, a "no" to the system's Documents prompt leaves the default not usable rather
   than falling back to the user folder. Controlled folder access refusing a write under
   Documents gives the generic refusal, not the PM-07 wording; its real error codes are
   unverified. The app crate cannot be type-checked for macOS or Linux on this PC (native
   build scripts fail first); CI does that.
   Put to the owner and not answered: what to call full backups on screen now that
   restore points are already called backups.
   **"Remove from list" for an old install is built** (his yes, 2026-12-10;
   `docs/DECISIONS.md`): the row's button, a "Removed from the list" section in Settings
   with "Put back", command `set_version_removed`. Independently reviewed (R7-1 to R7-9,
   no blocker, all fixed): a removed or hidden version that needs the person comes back
   into the list until that is settled. Open: the button reads "Remove", not the approved
   "Remove from list" (width), waiting for his word; on a version that is back because it
   needs the person, "Remove" and "Hide" are still offered and do nothing visible; a
   recovery attention item carries no version id on the wire, so its notice shows the open
   page's account names and "Show in File Explorer" can be refused when another version's
   page is open (older than this feature; needs a wire change); the app-only paths of
   "needs the person" (an attention item, a look-only hold from recovery, a running
   change) have no test of their own. All new wording is marked unreviewed.
   **Logo A is in** (his choice): the mark, the app icon and the six icon files; the
   icon's 16 to 48 px sizes draw the mark larger. The exe's own icon is only seen after a
   rebuild and has not been looked at on the taskbar.
   **The GitHub page and the release workflow are written** (`README.md`,
   `docs/images/`, `.github/workflows/release.yml`), and the workflow has made the first
   release (top section). For the owner: no LICENSE file; no code signing; `package.json`
   says 0.0.0 and is not checked; there is no changelog file (the release notes carry
   what changed). **The banner is on the page** (his yes, 2026-12-10): `docs/images/banner.jpg`,
   the logo carved into a stone with the tagline "Set it up once. Play it on every
   account."; the stone picture was made for the project from the logo on the owner's fal
   account (about 31 cents), and it is not Blizzard's art. Its sources and the script that
   lays out the text are in `.dev/screenshots/proposals/branding/` (`stone-v2-*.png`,
   `banner-v2.mjs`; not in git). `docs/images/social-preview.jpg` (1280x640) is for the
   repo's social preview, which only the owner can set, in the repo's settings on GitHub.
   The page has not been looked at on GitHub itself.
   **The rail's highlight stays in its group** (his word, 2026-12-10): it slides between
   versions and between Backups, History and Settings, and fades between the two groups.
   Checked frame by frame in the dev browser (`.dev/screenshots/94-rail-*.png`), not in
   the real window.
   **The step indicator is built** (his choice, `docs/DECISIONS.md` top section): the
   dots at the top are gone; the three stages are a progress bar in the footer, above the
   buttons, in the first run and "Link all versions". Checked in the dev browser at
   1000x640, the minimum size and a narrow window (`.dev/screenshots/96-steps-*.png`);
   not seen in the real window; its colour change was not watched live. One new
   screen-reader string, `stageDone`, is marked unreviewed.
   **Hiding versions is built and committed** (his design, `docs/DECISIONS.md` top
   section): an old install is shown greyed with "Old install" under it; "Hide" on a
   row; a "Hidden" line at the bottom of the versions that opens a drawer with "Show";
   Settings no longer has "Show hidden versions". One difference from his picture: the
   "Hidden" line stays at the bottom and the drawer opens above it (his picture drew the
   line moving to the top of the open drawer). Checked on sample data in the dev browser
   (594 interface tests), not in the real window and not on a touch screen.
   **Also built:** an account refused because something changed after the review says so
   on the finished screen and offers "Review again" (the interface half of R5-1).
   **An independent review of the Rust work of this stretch (R6-1 to R6-15) found no
   blocker. R6-1 to R6-9, R6-11, R6-13 and R6-14 are fixed and committed** (the overseer
   re-ran every gate): error details hide the Windows user name and the account, realm
   and character folder names; a close during a backup stops it and records it first,
   and the app closes after four seconds whatever happens (the window side is untested);
   "Show in folder" opens only a plain folder; the ledger never claims a file the run did
   not make; a damaged settings file is kept aside, not replaced; a Windows folder with
   the read-only attribute is no longer refused as a backup folder. The fixes have not
   had a second independent look. **Open from it:** R6-10 (start-up recovery and the
   lock, for the schedule step); R6-12 ("first" counts backups in any folder); and, found
   while fixing: `AttentionNotice.tsx` builds its own "Copy report" text from the raw
   path and account folder, so the account number still reaches the clipboard from that
   card; a backup's saved-to path in History is a full path (on screen only).
3. **The per-account keybinds and macros choice** (engine): "keep its own" and "use this
   account's for everyone", shown under the thing on "What to copy". The engine plan is
   summarised in `DECISIONS.md` (top section, items 4 to 8). Needs a fifth independent
   engine review before any real run, and the in-game macro test first (below).
4. **A motion pass at the end**, asked for by the owner: every animation and transition,
   in the real window as well as the dev browser. The interface builder's notes for it:
   "Link now" into the run is a plain swap (crossfade?); the stage line changes colour
   while the page slides; notes appearing under a switch pop in; "Select all" flips seven
   switches at once; "Skip" slides like Continue; the faded "Link now" while a plan
   rebuilds may flicker on a fast machine.

## What the owner can do today

| To | Do this |
|---|---|
| Link, update, undo, unlink, back up | Open `target/release/linkstone.exe` (the first real run has a checklist below) |
| See every screen on sample data | Start `linkstone-ui` (in `.claude/launch.json`), then open `http://localhost:1420/?scenario=linked`. `src/api/mock/scenarios.ts` lists the scenario names |
| Read every word on screen | `src/text/en.ts`. New wording is marked for review |
| See the screenshots | `.dev/screenshots/` (not in git; `npm run screenshots` remakes them, including a set at 150% text) |

## Needs the owner's word (never do these without it)

1. **An agent launching `target/release/linkstone.exe`, or any build with the `changes`
   feature, on this PC.** It is the owner's to open. One yes covers one run. To see the
   real window start, build and launch the look-only one (`npm run app:build:look-only`);
   for screens, use the sample scenarios.
2. **The first real run.** The checklist is below.
3. **Running the rehearsal on the real install** (`rehearsal` without `--fake`). It only
   reads the real folders, but it reads all of them. `--fake` needs no permission.
4. **Pushing to GitHub** in a new session, and tags, releases or anything public. (The
   owner asked for the pushes made during the overnight build.)
5. **Deleting anything outside this project.**

## First real run: checklist

Do this once, together, when the owner says go.

1. Close World of Warcraft and Battle.net.
2. Copy the whole `WTF` folder of the version somewhere safe by hand, in Explorer. This is
   the copy that does not depend on Linkstone being right. (Forever's was made on
   2026-12-09 before anything was linked: `.dev/safety-copies/forever-WTF-2026-12-09`,
   427 files, each compared with the original, not in git. Make a fresh one if the game
   has been played since. Retail's has not been made.)
3. Open `linkstone.exe` and, before pressing anything, check Home shows what you expect:
   the right main, which accounts are already linked, which are not.
4. In game, check the main's keybinds, macros and HUD layout are complete. A wiped main is
   the one thing a copy would spread. Linkstone asks when it sees one, but look anyway.
5. In History, press "Back up everything now" and choose a plain local folder (not a
   network path). Wait for it to finish.
6. Start with the version that has the least to lose (on the owner's PC: Forever, where
   nothing is linked yet). Pick the main. On the review screen switch off every account
   except one, and leave the four game options off.
7. Press Link now. Read the finished screen.
8. Open the game on that account: addon settings should be the main's. Log out normally.
9. Back in Linkstone: History, Undo that change. In game, check the account has its own
   settings again.
10. If all of that is right, link it again, then go on to the other version, where
    Linkstone should offer to take over the links the old script made without moving
    anything.

If "something changed on disk" appears, read the review again before pressing. Stop at the
first surprise and keep the window open: Settings has "Copy a report", which holds no
personal details.

## In-game test for the game options

Camera, Nameplates, Chat options and Gameplay options are off by default because one
thing is unproven: that the game accepts a settings file Linkstone has edited and keeps it
after a logout. Do this after the first real run, on one account.

1. On the main, in game: set the camera's maximum distance to something obvious and change
   one nameplate option. Log out normally.
2. In Linkstone, Settings: switch on Camera and Nameplates. Home shows "Needs update" for
   the other accounts. Update one account.
3. Log in on that account and check:

| Check | Expected | If not |
|---|---|---|
| Camera distance right after login | Same as the main | The game ignored the edited file: switch them off, tell the next session |
| Nameplate option right after login | Same as the main | Same |
| A setting that account had and the main leaves at default | Back to the game's default | The "missing means default" rule is wrong: tell the next session before using these switches |
| Log out, log back in | Still the main's values | The server's copy won over the file: switch them off |
| Any other option on that account (chat style, auto loot) | Unchanged | Stop, Undo from History, report |
| Tutorial pop-ups and "new feature" hints | None come back | A per-account flag travelled: stop, Undo, report |

On the rehearsal's copy of the owner's settings, switching on Camera and Nameplates would
remove one nameplate setting from seven accounts, because the main does not have that
line. That is the "missing means default" rule at work, and the third row above is the
check for it.

## In-game tests for what is copied

From the independent check (`docs/COPY-OPTIONS.md` section 7). Only the owner can run
these; the game is closed whenever Linkstone runs. A is the main, B another account.

| # | Test | What it settles |
|---|---|---|
| 1 | Set an obvious keybind on A, update B, log in on B and check. Log out, restart the game, check again | Keybinds stick on an account played recently |
| 2 | The same on an account not played on this PC for weeks | Whether a newer server copy wins |
| 3 | Before copying, note a general macro on one of B's action bars. After copying: are B's general macros A's, and what does that button do now? Relog and check again | Macros stick; what happens to action-bar buttons |
| 4 | Give A a different number of account layouts from B. Try B characters on an account layout, a character-only layout and a preset; after copying, which layout is each on? Relog | Whether characters keep their layout |
| 5 | The game-options table above | Edited settings are accepted and kept |
| 6 | Change one addon setting on A, log out, log in on B | The link works for that addon |
| 7 | With both open: change X on A and Y on B, log out A then B, restart: which survived? Then exit both at the same moment and look for an addon reset or errors | Two clients at once |
| 8 | For each big addon in use (gold, auction and alt trackers), log in on B and look for sync warnings or duplicated characters | Addons that assume one account |
| 9 | After B has logged out with copied keybinds, Undo in Linkstone, log in on B: its old keybinds, or A's? | Whether an undo of a copy sticks |
| 10 | After the next game update, check Linkstone still shows the links | Whether updates remove links |
| 11 | After a "use this account's for everyone" run (not built yet): log in and out on the main, then check its file is still the new set and what its action-bar macro buttons do | Whether the game keeps a replaced file on the main |

## Decisions waiting for the owner

- **Asked on 2026-12-09, not yet answered:** is the folded version of the per-account
  choice the one to build (the drawing above); may the overseer do a read-only line count
  of one keybinds file on an account that never changed a keybind (his Forever alt), to
  learn whether the game's defaults can be told apart; and the overseer's defaults in
  `docs/DECISIONS.md` (top section, item 7).
- Emails on Battle.net login groups: advised against (no reliable source, personal data).
- The rebuilt interface as a whole, and every string marked for review in `src/text/en.ts`.
- "WoW2" as an account's title; "Linked" as the status word; Classic named by expansion.
- The Linkstone mark, and the pace of the linking sequence.
- Class colours on character names; the background greys were made less blue to sit
  beside them (`docs/ux/POLISH.md` 3.6).
- Blizzard's Classic icons carry a "CLASSIC" wordmark that is unreadable at small sizes.
  They are shown unaltered. Cropping it is the owner's call.
- The four game options: stay off by default until the in-game test.
- Link from Home goes through the review screen; Update and Fix stay one press.
- Deleting old backups from inside Linkstone: not built, on purpose, until asked for.
- The update notice: hidden, not built.
- Code signing on Windows; a licence (the repo is public with none). The app identifier
  `io.github.egsherlock.linkstone` is final.
- macOS: Apple's developer programme, a Mac owner to test (`docs/MAC.md` has the tester's
  checklist), minimum macOS 12, the privacy-prompt sentences in `src-tauri/Info.plist`.

## Not built or not verified

`docs/ARCHITECTURE.md` section 11 is the full list. The ones that matter most:

- **Found by the review of 2026-12-09 night (findings R5-1 to R5-7, in the session's
  record, not a doc), not fixed:** an undo ("bring back") moves the account's current
  keybinds, macros or layout file aside without checking whether it is read-only, so a
  file the player locked is replaced without being asked. The same case is closed for
  linking and updating by the uncommitted engine work. Needs its own small fix and tests.

- The only real runs are the owner's own on 2026-12-09 (above): one link and one undo on
  Retail over accounts that were already linked. A first link of an account that was not
  linked before, an update, a fix, an unlink and a change of main have never run for real.
- The evening's interface changes in the real window (above).
- Whether the game accepts an edited `config-cache.wtf` (the test above).
- macOS: the app has never been opened on a Mac and never run against the game there;
  whether the Mac game saves addon settings through a symlinked folder is unproven;
  `.github/workflows/mac-app.yml` (builds the Mac app) has never run.
- A Windows restart or shutdown during a change: the block is registered, never tried on
  a real restart.
- SmartScreen and antivirus behaviour with an unsigned exe.
- Battle.net mid-update has no reliable signal.
- Classic flavours other than the ones installed here: detection is from research.
- Cloud-folder and network-drive checks ran on fake answers only.
- The interface's motion was last watched in a visible browser before the polish pass.

## How to run things

PowerShell, from this folder. Cargo is not on the Bash tool's path here.

```
npm run dev                         interface on sample data, port 1420
npm run typecheck; npm run lint; npm run test; npm run build
npm run app:build                   the exe: target/release/linkstone.exe, the app that links
                                    (an agent never launches it without the owner's word)
npm run app:build:look-only         a look-only exe in target/look-only/release/, for testing
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p linkstone-app --features changes
cargo run --release -p linkstone-scan --example rehearsal -- --fake
```

Linux: the PC has Ubuntu under WSL with Rust installed. From this folder as WSL sees it,
with the build folder kept in the Linux home:

```
CARGO_TARGET_DIR="$HOME/linkstone-target" "$HOME/.cargo/bin/cargo" test --no-fail-fast -p linkstone-core -p linkstone-testkit -p linkstone-scan -p linkstone-engine -p linkstone-backup
```

GitHub: `.github/workflows/test.yml` runs Windows, Linux and the licence check on every
push. The macOS job runs weekly, on tags, and when the workflow is started by hand
(`gh workflow run test.yml --ref main`); a macOS minute counts ten times against the
quota, and a run takes a few minutes.

**Verify a subagent's work before pushing it:** check the commit out in a separate clean
worktree with a forced checkout, print the commit at the start and the end of the run, and
run every gate there, the interface's included. Two lessons from the build: a changed lock
file once blocked the checkout silently, so a whole run re-tested old code; and generated
types pushed ahead of the interface that uses them broke CI.

## Next steps, in order

1. The owner rebuilds (`npm run app:build`), looks at the evening's changes in the real
   window, and answers the three waiting designs.
2. The rest of the first real run (checklist above: he went straight to Retail and all
   eight accounts, so steps 6 to 9 on one account that was not linked before are still
   worth doing), then the in-game test.
3. Fix what those find. Then decide: a licence, signing, who tests on a Mac and on Linux
   (`docs/MAC.md` and `docs/LINUX.md` have the checklists).
4. Smaller things left open on purpose: the scan crate still reports copied game options
   as one "game settings" thing internally (the app translates it); the tester's Mac
   checklist in `docs/MAC.md` has never been walked.

## Housekeeping

The build's scratch under the Windows temp folder (a `verify` worktree of this repo, the
reviewers' scratch crates, leftover test folders, logs) was deleted on 2026-12-09 with the
owner's OK. Nothing is left there, and this repo has no extra worktree. The next
verification makes its own clean worktree (see "Verify a subagent's work" above) and
removes it with `git worktree remove` when done.

- The Linux-side build folders in Ubuntu's home were deleted the same day, also with the
  owner's OK. The Linux command above makes `linkstone-target` again, so the next Linux
  run builds from nothing.
- Inside this project, safe to remove but they may hold junctions, so remove them with a
  tool that does not follow links: `target/backup-staging`, `target/rehearsal-check`.
