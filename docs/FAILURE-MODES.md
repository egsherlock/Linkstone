# Linkstone failure modes

Written 2026-12-09 by the standing risk owner. It lists what can go wrong when Linkstone
shares, repairs and removes shared addon settings, copies files, makes restore points and
undoes changes, and says how the app must detect and handle each case. The implementation
will be reviewed against this file.

**Evidence marks.** TESTED: run on Windows 10 22H2 (NTFS, not elevated, Developer Mode on,
`LongPathsEnabled=1`) in a throwaway temp folder through the raw Win32 calls Linkstone will
use (C# P/Invoke on .NET Framework 4.8). SOURCE: cited page. UNVERIFIED: neither; the
builders must check it. Everything TESTED must be re-checked from Rust once the core
exists (section 7).

**Platform note.** Settled 2026-12-09: Tauri 2 with a pure-Rust core (`DECISIONS.md`).
All docs now agree (A-01 done). The experiments in section 8 were run through C#
P/Invoke only as a convenient harness for the raw Win32 calls; section 7 lists what must
be re-checked from Rust. Every amendment in section 5 was accepted; `DECISIONS.md` lists
each one and where it was folded in.

**Build note (2026-12-09, later).** The core, engine and app now exist (`ARCHITECTURE.md`)
and were reviewed against this file four times (`REVIEW-ENGINE.md` to
`REVIEW-ENGINE-4.md`; a later review wins where they differ). This file stays the authority for the cases; notes marked
**As built** say where the code departs from or settles what is written here. No build
that changes files has been run against a real install. The messages quoted in section 3
are the wording of the morning of 2026-12-09 and say "share"; the words on screen now use
"link" throughout (`DESIGN.md` "Messages", `src/text/en.ts`), and those win.

**Placeholders.** `<root>` the World of Warcraft install root, `<version>` a version folder
such as `_retail_`, `<account>` a folder under `<version>\WTF\Account\`, **P** the settings
folder being changed (`<version>\WTF\Account\<account>\SavedVariables`), **M** the main
account's settings folder, **R** a restore point folder, **T** a temporary name beside P.
"Link" in this file means an NTFS junction unless it says directory symbolic link (on macOS
and Linux every link Linkstone makes is a relative symbolic link). User
messages never say junction, symlink, SavedVariables or WTF (when this was written they
did not say "link" either; since the interface direction of 2026-12-09, "link" is the one
verb on screen); accounts are named the way the Home screen names them (shown here as
"WoW2").

## Contents

1. Invariants every case relies on
2. Classifying what is at P
3. Cases: existing state (EX), changing the main (MC), permissions (PM), locks (LK),
   file system (FS), crashes and the journal (CR), the copy step (CP), undo (UN),
   multi-account safety (MA), the app itself (AP), full backups (BK), macOS outline (MAC).
   Linux cases (added 2026-12-10, night; `LINUX.md`) sit in their families: EX-26, PM-10,
   PM-11, LK-11, LK-12, FS-16, FS-17, AP-07
4. Journal and recovery state machine
5. Amendments to DESIGN.md and RESEARCH.md
6. Test list for the builders
7. Results to re-check from Rust
8. Experiment log

---

## 1. Invariants

Every case below assumes these. A build that breaks one of them fails review.

- **I-1 Identity by handle, never by string.** Two paths are "the same folder" only if
  opening both (following links) gives the same volume serial and file ID (as built: the
  128-bit `FILE_ID_INFO`, so ReFS works too). String
  comparison fails on 8.3 names, case, trailing backslashes, volume-ID targets and `subst`
  drives (TESTED E5, E11, E14).
- **I-2 Every component is real.** Before acting on P, walk `<version>`, `WTF`, `Account`,
  `<account>` one component at a time with `FILE_FLAG_OPEN_REPARSE_POINT` and require each
  to be a plain directory (no reparse attribute). If `<account>` is itself a link to the
  main's account folder, P *is* M: a naive "move P into the restore point" moves the main's
  settings away, and the link created next would point at itself (TESTED E20: the naive
  reparse check on P reported "not a link"; moving it emptied the main).
- **I-3 Classify, then act.** P is classified into exactly one kind (section 2) from fresh
  handle reads immediately before each account's step. Unknown means stop, never guess.
- **I-4 Write-ahead journal.** An intent record is appended and flushed
  (`FlushFileBuffers`) before every change on disk, and a done record after it. If the
  journal cannot be written, nothing is changed.
- **I-5 Build beside, then rename into place.** A new link is made at a temporary name T
  next to P, verified, then renamed onto P. A new file is written to a temp name, flushed,
  verified, then renamed over the old one. Nothing is ever half-made at P itself (TESTED
  E10 shows why: two writers creating a link in place both "succeed").
- **I-6 One writer per install.** A per-install lock file, opened with no sharing, is held
  for every change and every recovery. A single-instance check guards the window too.
- **I-7 Remove only a verified link, through its own handle.** Open P with
  `FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS` and `DELETE`, read the tag and
  target from that handle, check them against the journal, then delete through the same
  handle (`SetFileInformationByHandle`, `FileDispositionInfo`). Allowed tags: junction
  `0xA0000003` (not a volume mount point) and directory symbolic link `0xA000000C`. TESTED
  E12: removes only the link, target untouched.
- **I-8 Never write into an existing file in place.** Hard links make in-place writes land
  in the main's file (TESTED E15).
- **I-9 Check the game before and after each account.** Not once per run.
- **I-10 Every path passed to a raw Win32 call carries the `\\?\` prefix** and is built
  from names as enumerated, never re-normalised (TESTED E8, E13).
- **I-11 Nothing is deleted except:** a link verified under I-7; an empty folder or temp
  file whose exact name and file ID the journal says Linkstone created. Everything else
  is moved into a restore point.

## 2. Classifying what is at P

Read with `GetFileAttributesW`, then a handle opened on P itself
(`FILE_FLAG_OPEN_REPARSE_POINT`) and `FSCTL_GET_REPARSE_POINT`, then a second handle that
follows links, for identity.

| Kind | Condition | Meaning |
|---|---|---|
| K0 absent | attributes fail with 2 | Never saved addon settings, or mid-operation |
| K1 real, has content | directory, no reparse attribute, any file inside | The account's own settings |
| K2 real, empty | as K1, no files at any depth | Never used, or a game update removed the link |
| K3 shared with main | junction or directory symlink, follow-open succeeds, identity equals M | Healthy |
| K4 shared with another account | follow-open identity equals another account's P in the same version | Old main, chain or split setup |
| K5 shared with a folder outside | follow-open succeeds, identity is not any account's P in this version | Old install, another drive, cloud folder, custom store |
| K6 broken | follow-open fails with 2 or 3 (TESTED E4), 1921 for loops (TESTED E6), 123 for a relative junction (TESTED E5), 267 for a junction to a file (TESTED E18) | Target gone, moved, looped or invalid |
| K7 file | not a directory (includes a file symlink, TESTED E11, and a plain file, TESTED E18) | Stray file. **As built:** on Windows a file symbolic link is K7 but the account is left out, not moved (EX-14). On Unix there is no file or folder kind on a symlink: every symlink at P is a link, and one that leads to a file is K6 broken (`MAC.md` section 3) |
| K8 other reparse | any other tag, or a junction whose target is a volume root `\??\Volume{...}\` | Cloud placeholder, mount point, dedup, unknown. Never touched |
| K9 unreadable | access denied or sharing violation on the read itself | Permissions or locks |

Directory symbolic links are classified by their target like junctions. A relative
symbolic link resolves against the link's own folder (TESTED E11: it broke when the link
was moved one level).

---

## 3. Cases

Each case: **Situation**, **Detect**, **Do**, **Message** (what the user sees), **Recover**
(what the user does), **Auto-test** (against a fake install tree), **Evidence**.

### Existing state (EX)

**EX-01 Shared by the old script or by hand, pointing at the chosen main.**
- Detect: K3. Often with `SavedVariables_backup_<timestamp>` folders beside it.
- Do: adopt. Journal an `adopted` record with the link's stored target and identity. No
  restore point (nothing was replaced). Never rewrite a healthy link just to make it "ours".
- Message: account row "Shared". First-run row: "Already shares your main's addon settings."
- Recover: none needed.
- Auto-test: yes. Evidence: TESTED E5 (old-style print name, empty print name, upper-case
  target with trailing backslash all resolve to the same identity).

**EX-02 Leftover `SavedVariables_backup_*`, `SavedVariables.old`, `.bak`, `- Copy` folders.**
- Detect: siblings of P whose name starts with `SavedVariables` and is not exactly it, and
  not a Linkstone temp name.
- Do: never move, rename, delete or count them as P. List them in History under "Older
  backups made by another tool" with size and date (counted without following links
  inside). Include them in "Copy report".
- Message: "Found 3 older backups of addon settings made by another tool. Linkstone leaves
  them where they are."
- Recover: the user can delete them in Explorer if they want.
- Auto-test: yes. Evidence: old script behaviour in the hub's research notes.

**EX-03 Every other account is shared with account A, and the user picks B as main.**
- Detect: on "Is this your main?", K4 on most accounts with a common target that is not B.
- Do: propose A (DESIGN already does). If the user insists on B, run the main change (MC-01).
- Message: "Your accounts already share WoW1's addon settings. Keep WoW1 as your main?"
  Buttons: "Keep WoW1", "Use WoW3 instead".
- **As built:** the pick list preselects A and shows a note under it when B is picked
  ("Your accounts are already linked to WoW1. Picking WoW3 makes it the main instead.
  ..."). With no journal naming a main, the engine also asks before a plan makes B the main
  (second review N-2). The main of record, once a journal names one, comes from the
  journal (first review H-1).
- Recover: n/a. Auto-test: yes.

**EX-04 Split setup: some accounts shared with A, some with B.**
- Detect: two or more distinct K4 targets inside the version.
- Do: ask which main wins. The loser's real folder goes into a restore point; its sharers
  are re-pointed. Never merge.
- Message: "Your accounts share addon settings from two accounts, WoW1 and WoW3. Pick one
  main. The other's settings are kept and can be brought back."
- Recover: Undo from History. Auto-test: yes.

**EX-05 Shared folder whose target is gone (game moved, drive letter changed, main renamed).**
- Detect: K6. `Directory.Exists`-style checks say the folder exists (TESTED E4: .NET
  returned true) so they must not be used. Writing a file inside fails (TESTED E4:
  "directory not found") and creating the folder fails with 183 because the name is taken
  (TESTED E4). Consequence (inference from the test): the game cannot save that account's
  addon settings and does not say so; every session's addon changes on that account are lost
  until it is fixed.
- Do: status Needs fixing. Fix: remove the link under I-7 (removal of a broken link works,
  TESTED E4, E12), record its old target in the journal and in the restore point notes,
  then share again. If the old target's drive letter is not mounted right now, say so (the
  data may come back when the drive is plugged in); removing the link loses nothing either
  way because a link holds no data.
- Message: "Sharing broke on WoW2. The folder it used has moved or gone. Until it's fixed,
  addon changes made on WoW2 aren't saved." Button "Fix now". With an unplugged drive:
  "WoW2 shared addon settings from drive E:, which isn't connected. Share your main's
  instead?" Buttons "Share your main's", "Not now".
- Recover: Fix now, or plug the drive back in. Auto-test: yes.

**EX-06 Empty real folder where a link used to be (a game update removed it).**
- Detect: K2, and the journal (or an adopted record) says this account was shared.
  Possibly also how an updater removes links: stripping the reparse data leaves an empty
  real folder (TESTED E12 `FSCTL_DELETE_REPARSE_POINT`); how Battle.net does it is
  UNVERIFIED.
- Do: status Needs fixing; home card "A game update undid sharing on 1 account". Fix moves
  the empty folder into the restore point (cheap, keeps the rule "nothing deleted") and
  shares again.
- Message: as DESIGN. Recover: Fix now. Auto-test: yes.

**EX-07 Same as EX-06, but the account has been played since and saved new settings.**
- Detect: K1, journal says shared, and files newer than the last verified time. Usually
  every enabled addon's file is present with that account's in-session state (often
  defaults).
- Do: never merge, never discard. Fix moves the folder into a restore point labelled
  "Addon settings WoW2 saved while sharing was off, <date>", then shares again. The Fix
  screen says so before acting.
- Message: "WoW2 was played while sharing was off, so it saved its own addon settings.
  Fixing replaces them with your main's. WoW2's are kept and can be brought back." Buttons
  "Fix now", "Not now".
- Recover: History, "Bring back". Auto-test: yes.

**EX-08 The main's own folder is a link.**
- Detect: M classified K3-K6 (it is not real).
  - To another account in the same version: propose that account as main.
  - To a folder outside the game, or broken: refuse to use it as main.
- Do: never treat a link as the main's store. Never link others to the main's target.
- Message (outside): "Your main's addon settings are kept in a folder outside the game,
  set up by another tool. Linkstone can't share them safely. Pick another main, or undo
  that setup first." (broken): "Your main's addon settings folder is missing. Pick another
  main or bring back a backup."
- Recover: Pick another; Copy report for help. Auto-test: yes.

**EX-09 The account folder itself is a link (to the main's account folder or elsewhere).**
- Detect: I-2 walk finds a reparse point at `<account>`. Also run on the main's account
  folder.
- Do: leave that account alone, always. Status Not included with the reason in Details.
  This is the most dangerous case in the file (TESTED E20).
- Message (Details): "This account's whole folder is shared with another account by
  another tool. Linkstone leaves it alone."
- Recover: none in v1. Auto-test: yes, mandatory.

**EX-10 `WTF`, `Account` or the version folder is itself a link (moved to another drive or
a cloud folder by the user).**
- Detect: I-2 walk.
- Do: v1 refuses for that version. All drive checks (FS-01 to FS-04, PM-10) must run on
  the final path, never on the path as typed.
- Message: "Retail's settings have been moved to another place by another tool. Linkstone
  can't work there yet."
- Recover: none in v1. Auto-test: yes.

**EX-11 Chain: WoW2 shares with WoW3, which shares with the main.**
- Detect: K4 whose target is itself a link resolving to M. Works (TESTED E6) but breaks if
  the middle account changes.
- Do: status Needs fixing; Fix re-points WoW2 directly at M (remove link, new link; no
  restore point needed because nothing real is replaced, but journal the old target).
- Message: home card "Sharing needs a small fix on 1 account" + "Fix now".
- Auto-test: yes.

**EX-12 Loop or self-reference.**
- Detect: follow-open fails with 1921 (TESTED E6: two links pointing at each other, and a
  link pointing at itself, both settable and both removable).
- Do: as EX-05. Any code that walks folders must also cap depth and keep a visited set of
  identities.
- Auto-test: yes.

**EX-13 A directory symbolic link instead of a junction.**
- Detect: tag `0xA000000C`; flag 1 means relative (TESTED E11).
- Do: classify by target. Remove with I-7 when fixing (TESTED: `RemoveDirectoryW` removed
  only the link). Always replace with a junction: making a symbolic link needs Developer
  Mode or administrator rights (TESTED E11: error 1314 without the unprivileged flag).
- Message: none special. Auto-test: needs Developer Mode on the test machine, or a fixture
  test that mocks the read.

**EX-14 A file named `SavedVariables` (or a file symbolic link).**
- Detect: K7. `RemoveDirectoryW` on a file link fails with 267 (TESTED E11); creating the
  folder fails with 183 (TESTED E18).
- Do: move the file into the restore point (a rename moves a link object, not its target;
  TESTED E18 for a plain file), then share.
- **As built:** a plain file is moved into the restore point, then the account is linked.
  A Windows file symbolic link at P is not moved: the account is left out ("set up by
  another tool", with the stray-file note) and nothing is changed. A junction or directory
  symbolic link that leads to a file is K6 (broken). On macOS and Linux a symlink at P is
  always a link, and one to a file is K6.
- Message (Share screen row): "WoW2 has a stray file where its addon settings belong. It
  will be moved into the backup."
- Auto-test: yes.

**EX-15 Some other reparse point (cloud placeholder, volume mount point, dedup, unknown).**
- Detect: K8.
- Do: never remove, rename or write. Account becomes Not included.
- Message: "WoW2's addon settings folder is managed by another program. Linkstone leaves
  it alone."
- Auto-test: partly (volume-ID junction can be built in a fixture; cloud tags cannot).
- Evidence: SOURCE https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-fscc/c8e77b37-3909-4fe6-a4ea-2b9d423b1ee4
  (reparse tags). Note: a junction may legitimately target a folder through a volume ID
  (`\??\Volume{...}\path`, TESTED E11), so only a target that is a volume root is K8.

**EX-16 Shared with a folder outside this version (old install, another drive, a cloud or
"shared" folder the user made).**
- Detect: K5.
- Do: default leave it. Offer to switch it to the main. Removing the link loses nothing
  (the data stays at the target) but the journal records the target so it can be undone.
- Message: "WoW2 shares addon settings with a folder outside this game. Share your main's
  instead?" Buttons "Share your main's", "Leave it".
- Auto-test: yes.

**EX-17 A real folder whose content equals the main's (a backup tool restored the link as a
real copy, or the user copied it by hand).**
- Detect: K1 with the same file names, sizes and hashes as M.
- Do: as K1 (still backed up first). Status Needs fixing, not Up to date: changes made on
  the main no longer reach it.
- Message: row "Its addon settings are a copy of your main's that no longer updates."
- Auto-test: yes.

**EX-18 Linkstone's own temporary names left by a crash or a second copy of the app.**
- Detect: `SavedVariables.linkstone-<opId>` beside P (TESTED E10: the losing process of a
  race leaves its temporary link behind).
- Do: start-up recovery (section 4) resolves them using the journal. One whose opId is not
  in the journal is moved into a restore point named "Unfinished work found", or removed
  under I-7 if it is a link.
- Auto-test: yes.

**EX-19 Restore points moved or deleted by the user.**
- Detect: at open, each journal entry's restore point is looked up by path and checked
  against its own `manifest.json` (id, file count, bytes).
- Do: History shows the entry with Undo disabled. Never recreate or "repair" a restore
  point.
- Message: "This backup is missing. It may have been moved or deleted, so this change
  can't be undone from here."
- Recover: put the folder back. Auto-test: yes.

**EX-20 Some files inside a restore point are missing.**
- Detect: manifest count or bytes differ.
- Do: allow a partial bring-back only after asking.
- Message: "Part of this backup is missing (12 of 493 files). Bring back what's there?"
  Buttons "Bring back what's there", "Cancel".
- Auto-test: yes.

**EX-21 The restore points folder has been replaced by a link or moved to another drive.**
- Detect: I-2 walk on the restore points folder; volume serial differs from P's.
- Do: refuse new changes for that version until fixed; old restore points stay readable.
- Message: "Linkstone's backup folder for Retail has been moved. Put it back in the game
  folder to make changes."
- Auto-test: yes.

**EX-22 The settings folder was renamed (Blizzard support's "rename WTF" troubleshooting
step), so a fresh one exists.**
- Detect: the journal says accounts were shared, but those accounts are now absent or
  fresh, and a sibling like `WTF_old`, `WTF.old` or `WTF - Copy` exists. The links inside
  the renamed folder are now broken (their absolute targets moved too).
- Do: never act on the renamed folder. Treat the version as Not set up yet.
- Message: "It looks like Retail's settings were reset. Your old ones are still in the game
  folder. Set up sharing again?" Button "Set up".
- Auto-test: yes. Evidence: that Blizzard support gives this advice is UNVERIFIED (widely
  repeated).

**EX-23 The old script also copied private files** (`flagged-cache-account.txt`,
`config-cache.wtf`). Nothing to repair; note only. Linkstone never copies the first and
copies the second only when the user turns game settings on. **As built:** the second is
never copied whole any more; only chosen settings groups (camera, nameplates, chat options,
gameplay options, off by default) are merged into it (`COPY-OPTIONS.md`).

**EX-24 An older install elsewhere has links pointing into this install's main.**
- Detect: not cheaply. Accept that MC-01 will break them.
- Do: Copy report lists hidden old installs and their link targets.

**EX-25 Per-folder case sensitivity is turned on (WSL tooling).**
- Detect: `FILE_CASE_SENSITIVE_INFORMATION` on the account folder. Then `SavedVariables`
  and `savedvariables` can both exist.
- Do: refuse for that account. Message: "WoW2's folder uses a setting Linkstone doesn't
  support." Evidence: SOURCE https://learn.microsoft.com/en-us/windows/wsl/case-sensitivity

**EX-26 Linux: names that differ only in case** (added 2026-12-10, night; `DECISIONS.md`
item 6, `LINUX.md` 5). Linux file systems keep `SavedVariables` and `savedvariables` apart;
the game, through Wine, reads names without case, so the two would be one to it.
- Detect (Linux only, `CASE_BLIND_GAME`): `WTF` or `WTF/Account` spelled otherwise, or
  with a twin that differs only in case; for an account, a twin of its folder name among
  the account folders, two names in its folder or in its real `SavedVariables` that differ
  only in case, or a name Linkstone uses (`SavedVariables`, the copied files) spelled
  otherwise. A folder that cannot be listed counts as a clash. Also (L5-4): the version
  folder (`_retail_` beside `_Retail_`), the install folder, or any folder between them and
  the prefix's `drive_c` has a twin (`case_names::twin_on_path`); a parent that cannot be
  listed hides no twin there, as Wine could not list it either.
- When: when the scan reads the version, when a plan is made, when the engine rebuilds the
  plan under the lock at the start of a run (a changed one is refused as stale), and
  right before each account is changed (`exec`, the settings tree and the folders above it
  and that account's folder; L5-6). A twin another tool makes between that last check and
  the account's own steps is not looked for again: a narrow, recorded gap.
- Do: the version as a whole is refused like a rearranged settings tree (EX-10; scan:
  `SettingsTree::NamesDifferOnlyInCase`, engine: `MovedByAnotherTool`); an account is left
  alone with EX-25's status; a twin found right before an account's change fails that
  account with nothing changed, and the run goes on. Linkstone only writes the usual
  spellings, so it never makes a twin itself.
- Message: EX-10's and EX-25's (`src/text/en.ts`).
- Test (as built): `crates/linkstone-engine/src/case_names.rs` unit tests;
  `crates/linkstone-scan/tests/wine_prefix.rs` (settings folder twin and odd spelling,
  twins inside the settings folder and among copied files, account folder twin, version
  folder, install folder and `Program Files (x86)` twins, none above `drive_c`, a twin made
  during a run, nothing created, the usual spellings untouched). Linux only; run in WSL
  and CI.

### Changing the main (MC)

The invariant is: exactly one real shared folder per version, and it sits in the main's
account folder. Changing the main from A to B therefore moves the real folder.

**MC-01 A is real; B and the others are shared with A (the normal case).**
- Ask: "Which addon settings should everyone use?" Default "The ones your accounts use now"
  (move A's folder to B). Alternative "WoW3's own, from before it was shared" only if a
  restore point or old-script backup for B exists.
- Steps (one journal operation, each step intent/done):
  1. B's link is removed (I-7).
  2. A's real folder is renamed to B's P (same folder tree, so a rename; instant).
  3. A new link at A points at B (built at T, renamed into place).
  4. Each other account is re-pointed from A to B, one by one.
- Why this order: after step 3, every account works (old links reach B through A; a chain
  works, TESTED E6). Only between steps 1 and 3 do the other accounts point at nothing, and
  the game is closed then.
- Recovery: before step 2 is done, roll back (re-create B's link). After step 2, roll
  forward (steps 3 and 4 only create links). See section 4.
- Message (warning before): "WoW3 will become your main. Everyone keeps the same addon
  settings. Keybinds and macros will come from WoW3 from now on." Buttons "Change main",
  "Cancel".
- Auto-test: yes, with a crash at every step.

**MC-02 B is real with its own settings (it was Not included).**
- Ask which wins, no default preselected beyond "The ones your accounts use now".
  - Shared settings win: B's own folder goes to a restore point, then MC-01 from step 2.
  - B's own win: A's real folder (everyone's current settings) goes to a restore point
    labelled "Shared addon settings before WoW3 became main", then A and every other
    account are linked to B.
- Message: "WoW3 has its own addon settings. Which should everyone use?" Buttons "The ones
  your accounts use now", "WoW3's own". Under it: "The other set is kept and can be brought
  back."

**MC-03 B is K0, K2 or K6.** As MC-01; B's empty folder or broken link is cleared first
(empty folder into the restore point, broken link removed).

**MC-04 B is K5, K7, K8 or K9.** Refuse until fixed: "WoW3's addon settings folder needs
fixing before it can be your main."

**MC-05 A is missing or broken (K0, K6).** There is no shared store to move. Offer to make
B the main from B's own folder, or from a restore point of A. Message: "Your main's addon
settings are missing. Use WoW3's own, or bring back a backup?"

**MC-06 Copied files after a change.** The source for keybinds, macros and HUD layout
switches to B. Nothing is copied automatically; if B's copies differ from the others',
Home shows "Update 3 accounts".

**MC-07 A and B are on different volumes.** Only possible through EX-09 or EX-10, which are
refused. If the rename still fails with 17 (`ERROR_NOT_SAME_DEVICE`), stop and roll back;
never fall back to copy-and-delete.

**MC-08 Undo of a main change.** Uses the restore-point model (UN-05): the user brings back
a named set of settings for named accounts; the app does not replay the change backwards.

### Permissions (PM)

**PM-01 Access denied (5) on renaming P into the restore point.**
- Detect: error 5. It is ambiguous: TESTED E1, E3, E22 show the same 5 for a file open
  inside (whatever its sharing), a subfolder held open, and a process whose working folder
  is inside; TESTED E9 shows 5 for a real deny ACL. A handle on P itself held without
  delete-sharing gives 32 instead (TESTED E2).
- Do: (1) retry for up to 3 seconds with backoff (TESTED E16: a reader that let go after
  0.4 s; the rename succeeded on the 5th try). (2) Ask Restart Manager which programs hold
  files under P (TESTED: it named the holding process; it reports nothing for folder
  handles or working folders). (3) Probe permission: open P with `DELETE` and full sharing;
  and open the parent for `FILE_DELETE_CHILD`. If both fail with 5 it is a permission
  problem; else it is "something has it open". (4) Leave the account exactly as it was.
- Message (named holder): "Couldn't change WoW2: CurseForge has one of its files open.
  Close CurseForge and try again." (unnamed holder): DESIGN's "a file was in use" message,
  plus "A folder window or a command window open inside WoW's folder can also cause
  this." (permission): "Windows won't let Linkstone change WoW2's settings. They may belong
  to another Windows user on this PC." Button "Try again".
- Auto-test: yes (hold a file, hold a subfolder, child process with working folder inside,
  deny ACL).

**PM-02 Access denied creating the link.**
- Detect: 5 from creating T (TESTED E9 when creating folders is denied) or from
  `FSCTL_SET_REPARSE_POINT` (TESTED E9 when write is denied on the folder).
- Do: roll back (P's folder returns from the restore point). Message as PM-01 permission.
- Auto-test: yes.

**PM-03 Read-only attribute.**
- On a real P: renaming works and attributes are kept (TESTED E7, a read-only, hidden,
  system folder holding read-only, hidden and system files).
- On a link: removal fails with 5 (TESTED E7); on an empty real folder too (TESTED E7).
  Players set things read-only to stop the game or Blizzard's servers overwriting them.
- Do: when removing a verified link, clear read-only on the link object itself (through
  the I-7 handle, `FileBasicInfo`), journal it, then delete. Never clear attributes on
  anything that is not a verified link or a Linkstone temp item. For copied files see CP-08.
- Auto-test: yes.

**PM-04 Install under `C:\Program Files (x86)`.**
- Detect: write probe when creating the per-install Linkstone folder (needed anyway).
- Evidence: on the test PC Battle.net's own folder carries explicit "Users: Full control"
  and "INTERACTIVE: Full control" entries (TESTED, read-only look). That a WoW folder
  installed there by Battle.net gets the same is UNVERIFIED. Strong argument either way:
  the game itself, run normally, must be able to write these folders, so if the game saves
  settings, Linkstone can too, unless the game is always run as administrator.
- Message on failure: "Windows won't let Linkstone change files in this WoW folder. If you
  always run WoW as administrator, that's why." with "Copy report".
- Auto-test: deny-ACL fixture only.

**PM-05 Files owned by another Windows user, or written by an elevated game.** Same as
PM-01 (permission). Never take ownership or change ACLs.

**PM-06 Linkstone run as administrator, or as a different user.**
- Risk: "Run as administrator" on a standard account runs as the *admin* user, whose
  `%LOCALAPPDATA%` is different; any state kept there vanishes for the normal run. Links
  made elevated in a folder whose inherited ACL gives Users read only cannot be removed
  later without elevation. Elevated processes do not see the user's mapped drives.
- Detect: token elevation, and the token user compared with the owner of the desktop shell.
- Do: manifest `asInvoker`. Keep the journal and restore points per install, in the game
  folder (A-05), so either identity finds them. If elevated as a different user: look
  only, change nothing. If elevated as the same user: allowed, journal records it.
- Message (different user): "Linkstone is running as a different Windows user. Close it and
  open it normally to make changes."
- Auto-test: no (needs two accounts); unit-test the decision.

**PM-07 Controlled Folder Access (Windows ransomware protection).**
- Detect: a write fails under a protected folder (Documents, Desktop, Pictures, ...) while
  the feature is on. The error code is UNVERIFIED (reported as 5 or 2).
  SOURCE https://learn.microsoft.com/en-us/defender-endpoint/controlled-folders
- Message: "Windows security blocked Linkstone from changing your WoW folder. Allow
  Linkstone under Ransomware protection, then try again."
- Auto-test: no.

**PM-08 Antivirus blocks or slows the change.** Behaviour-based protection can deny renames
or reparse writes (5) or hold newly written files briefly. Handle as PM-01 with retry.
UNVERIFIED which products do what.

**PM-09 32-bit build without a manifest.** Writes under Program Files would be silently
redirected into `%LOCALAPPDATA%\VirtualStore` and appear to succeed. Ship 64-bit with an
`asInvoker` manifest. SOURCE (virtualization applies only to 32-bit processes without a
manifest): https://learn.microsoft.com/en-us/windows/security/application-security/application-control/user-account-control/how-it-works

**PM-10 Linux or macOS: Linkstone run as root** (added 2026-12-10, night). Under `sudo` on
Linux the current user and the desktop's user both read as root, and a root-owned folder
says nothing about who plays, so PM-06's check alone would let a root-run app change a game
folder and leave files its player cannot change.
- Detect: the process's user is uid 0 (`checks.rs` `decide_session`).
- Do: look only, never change anything (PM-06's "another user" case).
- Message: PM-06's (different user).
- Test (as built): unit test `root_on_linux_or_macos_looks_only` in
  `crates/linkstone-scan/src/checks.rs`. Not tried under a real `sudo`.

**PM-11 Linux: an immutable file or folder (`chattr +i`)** (added 2026-12-10, night). It
cannot be changed, renamed or removed even by its owner. SOURCE
https://man7.org/linux/man-pages/man1/chattr.1.html
- Detect: not before the change. Linux attributes are not read (`denial.rs` reads flags on
  macOS only), and an immutable file whose write bits are set does not look read-only, so
  CP-08's question is not asked. The change fails with `EPERM`, read as access denied.
- Do: as any refused step: that account is rolled back and left as it was.
- Message: vague. `denial::explain` finds no flag; for an immutable folder `access(2)`
  answers `EPERM` and the general "no permission" text is shown, for an immutable file
  the "unknown" one. Neither says the file is locked. Open: read `FS_IOC_GETFLAGS` and
  say so.
- Test: none of its own; the refusal path is the fault-injected access-denied one.

### Locks (LK)

**LK-01 That version's game is running.** As DESIGN. Match by file identity of the running
image (`QueryFullProcessImageNameW`, then open it and compare volume serial and file ID
with the version's exe), so a `subst` drive, 8.3 path or junctioned game folder still
matches (I-1).

**LK-02 The game starts in the middle of an operation.**
- Detect: check before and after each account's step.
- Do: finish the current account's step (milliseconds; the game reads settings only at
  login, which needs user input), stop before the next account, show the "Close World of
  Warcraft" screen, and carry on when it closes. If the game was already running *before*
  a step that was not yet done, roll that step back.
- Auto-test: yes, with a fake process check.

**LK-03 A process with a game exe name whose path can't be read.**
- Do: treat it as running for every version that uses that exe name (fail safe).
- Message: "Close World of Warcraft to continue." UNVERIFIED whether a non-elevated process
  can read an elevated game's image path (expected yes with
  `PROCESS_QUERY_LIMITED_INFORMATION`).

**LK-04 Battle.net is installing, updating or repairing that version.** Detection
UNVERIFIED (DESIGN "Open"). Until it is reliable: do not block on it, and always run the
post-change check, which catches an update that removed links mid-way. **As built:** no
detection; the app never waits on Battle.net (`battleNetBusy` is always false).

**LK-05 Addon managers and companions (CurseForge, WowUp, Wago, WeakAuras Companion, TSM
app, Raider.IO client), backup tools, search indexer, antivirus reading files.**
Transient locks give 5 (TESTED E1) and clear on retry (TESTED E16). Handle as PM-01 and
name the program. Tools that scan every account's settings will read the same files
several times through the links; harmless.

**LK-06 Explorer windows.** A window on P itself usually opens it with delete-sharing,
which does not block (TESTED E2 share 7: rename OK; without delete-sharing: 32). A window
or preview on a subfolder or a file inside blocks with 5 (TESTED E2).

**LK-07 A command window or other process whose working folder is inside P.** Blocks the
rename with 5 (TESTED E3). Restart Manager cannot see it (TESTED). Message as PM-01
unnamed. Removing a *link* while a process's working folder is inside its target or reached
through it succeeds (TESTED E3).

**LK-08 A folder watcher.** Does not block the rename (TESTED E2), but the watcher now
watches the folder inside the restore point. Harmless; noted.

**LK-09 The game holds a file open for writing with no sharing.** 5 (TESTED E22). Only
possible if the game check failed; treat as LK-02.

**LK-10 Backup tools that follow links** (File History, robocopy without `/XJ`, some cloud
backups). They store the main's settings once per account; restoring such a backup turns
links into real copies (EX-17). Restore points must be excluded from Linkstone's own size
counts and must not contain links (I-11, CP rules).

**LK-11 Linux: a game run through Wine is not seen by file identity** (added 2026-12-10,
night; `DECISIONS.md` item 6, `LINUX.md` 4). Under Wine the running image
(`/proc/<pid>/exe`) is the Wine loader, so LK-01's identity match never finds `Wow.exe`,
and LK-03 never fires (the path can be read). Without another rule the game would look
closed while it runs.
- Detect: Linux's process list also carries each process's short name (`/proc/<pid>/comm`,
  which Wine sets to the program's file name), its threads' short names and the words of
  its command line (review L5-1: any one of them is enough).
  Rule 4 of `checks.rs` `game_running`: a process whose short name, a thread's short
  name, or the last part of a command word after the last `\` or `/`, is one of the version's program names,
  without regard to ASCII case and wherever it runs from, is that version running
  (`RunningBecause::ProgramName`). A 15-byte short name may be the kernel's cut of a longer
  name. The engine's own check (`game.rs`) follows the same rule. A list that cannot be
  read still counts as running.
- Do: as LK-01 and LK-02.
- Message: LK-01's ("Close World of Warcraft").
- Test (as built): `crates/linkstone-core/src/platform/processes.rs` unit tests;
  `crates/linkstone-scan/tests/wine_game.rs` (own version only, the engine's check, nothing
  changes while it runs and everything proceeds after); `crates/linkstone-scan/tests/wine_live.rs`
  against a real Wine process in CI (`scripts/ci-wine-check.sh process`; whether it has
  passed is in `HANDOFF.md`). UNVERIFIED with the real game.

**LK-12 Linux: a second copy of the same version blocks this one** (added 2026-12-10,
night). By name, LK-11 cannot tell where a process runs from: a copy of the same version in
another prefix or folder, Retail and Forever (both `Wow.exe`), or any program named
`Wow.exe` counts as this version running.
- Detect: as LK-11.
- Do: block, on purpose (`DECISIONS.md` item 6): a needless wait is safe, a missed game is
  not.
- Message: LK-01's.
- Test: `wine_game.rs` (a Unix path elsewhere still counts; Battle.net does not; names that
  merely contain the program's name do not).

### File system (FS)

**FS-01 exFAT or FAT32.** `GetVolumeInformationW` lacks `FILE_SUPPORTS_REPARSE_POINTS`
(0x80). Refuse (DESIGN message). Run on the final path of the version folder. TESTED E19
reads the flag on NTFS.

**FS-02 ReFS (including Dev Drive).** Reports the reparse flag; whether junctions behave
identically is UNVERIFIED. Allow only after a self-test: create a junction inside the
per-install Linkstone folder, verify, remove it. **As built:** no self-test exists yet.

**FS-03 Network drive or UNC path.** `GetDriveTypeW` = remote, or the final path starts
`\\?\UNC\`. Refuse.

**FS-04 Removable NTFS drive.** Allowed, with a note: links store a drive letter, so a
letter change breaks them (EX-05 repairs). Option for later: store targets as volume IDs,
which survive letter changes (TESTED E11) but break on disk cloning.

**FS-05 Restore points on a different volume.** Folder renames across volumes fail
(`ERROR_NOT_SAME_DEVICE`, 17; `MOVEFILE_COPY_ALLOWED` does not apply to folders). SOURCE
https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexw . Restore
points live on P's volume (A-05) and the volume serial is checked before every move.

**FS-06 `subst` drive or a game folder reached through a link.** A link written with the
`subst` letter breaks for other sessions and elevated processes. Always store the final
path (`GetFinalPathNameByHandleW`, DOS form) of M as the target.

**FS-07 Paths over 260 characters.** Without `\\?\`, calls fail with 3 even with
`LongPathsEnabled=1` when the exe is not long-path aware (TESTED E8). With it, creating a
link at a long path and to a long target both work (TESTED E8). Rule I-10.

**FS-08 `#`, `[`, `]`, `%`, spaces.** Fine at the API level (TESTED E13). Risks are in the
UI: never put a path in a URL or `file://` link unencoded, never pass one through a shell
(opening a folder uses `SHOpenFolderAndSelectItems` or `ShellExecuteW` with the path as a
single argument).

**FS-09 Trailing dots and spaces in names.** Creatable and listed, but unreachable without
`\\?\` (TESTED E13: error 2). Never trim or normalise enumerated names.

**FS-10 Non-ASCII, emoji and invalid UTF-16.** Accented and emoji names work (TESTED E13).
A name with an unpaired surrogate is creatable and listable (TESTED E13) but cannot be
written as UTF-8 JSON. The journal stores paths losslessly (A-08); display uses a lossy
copy only.

**FS-11 Reserved device names (`CON`, `AUX.txt`).** Creatable only with `\\?\`; without
it, the same path silently opens the console device (TESTED E13: attributes "succeeded").
Rule I-10.

**FS-12 Case and 8.3 names.** Lookups are case-insensitive and a link made with an 8.3 path
resolves to the same folder (TESTED E14). Compare by identity (I-1).

**FS-13 Disk full.** Per step:

| Step | Space needed | On failure (112) |
|---|---|---|
| Journal append | bytes | change nothing; message below |
| Restore point folder and manifest | bytes | change nothing |
| Rename P into the restore point | none | n/a |
| Create T and set the link | one folder record | roll back |
| Copy a file (temp) | file size | remove own temp; target untouched |
| "Stop sharing everything" | main's size per account | pre-checked; refuse before starting |

Message: "Not enough free space on drive C: to do this safely. Free up some space and try
again." Auto-test: inject the error.

**FS-14 Cloud placeholders (OneDrive, Dropbox, Google Drive "files on demand").** Reading a
placeholder may download it or fail offline. Detect cloud tags (K8) and the attributes
`RECALL_ON_DATA_ACCESS`, `PINNED`, `UNPINNED` on any component; plus the known sync roots
(`OneDrive*` environment variables, OneDrive account `UserFolder` registry values). Refuse.
SOURCE https://learn.microsoft.com/en-us/windows/win32/fileio/file-attribute-constants .
Run on the final path (EX-10).

**FS-15 Volume serial changes (disk cloned or replaced).** Journal volume serial no longer
matches. Treat restore points as found if their manifest id matches; links are repaired by
EX-05.

**FS-16 Linux: an NTFS, FAT or FUSE game folder** (added 2026-12-10, night;
`LINUX.md` 6). An NTFS game folder is likely shared with Windows, whose junctions and
records the Linux build cannot read (and the Windows build cannot read Linux symbolic
links); FAT has no links; other FUSE file systems are network or stacked.
- Detect: the type from `/proc/self/mountinfo` for the mount holding the folder's real
  path, else from `statfs`'s magic number (`platform/mounts.rs`). Refused: `msdos`, `vfat`,
  `exfat` and the rest of the FAT family; `ntfs`, `ntfs3`, `ntfs-3g`, `fuseblk`; `fuse` and
  every `fuse.*`. Network types (NFS, SMB/CIFS, 9p, sshfs, Ceph, GlusterFS, AFS, WebDAV)
  are remote (FS-03). Mounts under `/media/` or `/run/media/` are removable (FS-04).
- Do: refuse the version for changes, as FS-01 and FS-03.
- Message: FS-01's and FS-03's.
- Test (as built): `mounts.rs` unit tests; `unix.rs` `fs_supports_links` and
  `linux_volume_names_come_from_mountinfo` (the real machine's mounts).

**FS-17 Linux: a Battle.net path in a Wine prefix that is ambiguous by case** (added
2026-12-10, night; `LINUX.md` 3). Battle.net's list holds Windows paths; Linkstone turns
each into a real one name by name without regard to case, as Wine does. Two folders that
differ only in case (`World of Warcraft`, `world of warcraft`) would both match.
- Detect: `detect/wine.rs` `translate` answers `Unusable::Ambiguous`.
- Do: never guess; that listed install is not used
  (`ScanProblem::ListedRootAmbiguous`, named in "Copy report"). "Find it myself" can still
  pick the right folder.
- Message: none of its own on screen; the version is simply not found.
- Test (as built): `crates/linkstone-scan/tests/wine_prefix.rs`
  (`two_folders_that_differ_only_in_case_make_the_path_unusable`).

### Crashes and the journal (CR)

Section 4 has the full state machine. Cases:

**CR-01 Power loss or crash at any step.** Covered state by state in section 4. NTFS keeps
renames atomic; file *contents* are only safe after `FlushFileBuffers`. Rename with
`MOVEFILE_WRITE_THROUGH`.

**CR-02 Torn last journal line.** Because intent is flushed before acting, a torn last line
means its action never started. Ignore it and continue reconciling from the filesystem.

**CR-03 Bad line that is not the last, or a bad checksum.** Read-only safe mode: show status,
change nothing, offer Copy report and "Check my files", which reconciles from restore point
manifests and the links on disk. **As built:** look-only with "Copy report"; "Check my
files" is not built.
Message: "Linkstone's history file is damaged. Your settings are fine. Nothing will change
until this is sorted out." Button "Copy report".

**CR-04 Journal missing (deleted, or a fresh install of the app).** Rebuild from disk: links
(adopted), restore point manifests (History entries marked "Found on disk"). Never assume
"no journal means nothing was done".

**CR-05 Two copies of the app.** TESTED E10: two processes creating the same link in place
both reported success in part, with one setting the link on a folder the other created;
with build-beside-and-rename, exactly one won and the other got 183 and left its temp link.
Do: single-instance check plus the per-install lock (I-6); a lock handle dies with its
process, so no stale lock after a crash. Message: "Linkstone is already working on Retail
in another window."

**CR-06 Clock jumps.** Order by the journal's sequence number, never by time. Restore point
names carry a random id. "Changed on main" uses content hashes, not times.

**CR-07 App updated between a change and its undo.** Journal and manifests carry a schema
version; newer apps read older formats; an older app finding a newer format goes read-only:
"This history was written by a newer Linkstone. Update Linkstone to make changes."

**CR-08 Shutdown or log-off during a change.** Hold `ShutdownBlockReasonCreate` while an
account's step is running (steps are short) and refuse new steps once a shutdown is
announced. **As built** (`src-tauri/src/close_guard.rs`): while a run's accounts are
changing, and during start-up recovery, a close request is held and the app closes by itself
when the work ends; on Windows a shutdown block reason is registered for exactly that time.
While a run only waits for the game to close, closing cancels the wait at once (nothing has
changed).

### The copy step (CP)

Per file: hash the main's file; if the target exists, copy it into the restore point and
verify; write the new content to `<name>.linkstone-<opId>.tmp` beside the target, flush,
re-read and verify the hash; rename over the target with replace and write-through.

**As built** (first review departures 2 and 3): the old target is *moved* into the restore
point and the verified temp is *moved* into place, so nothing is ever replaced (`replace_file`
is not used by the engine); an account's copies roll back together unless all finished.
The same applies to the chosen settings merged into `config-cache.wtf`: the merged file is
written as a temp, checked, and moved into place, the old file going into the restore
point. A copy whose target already matched is journalled as "confirmed the same" and
nothing is written.

**As built (the wiped-main guard, `IMPROVEMENTS.md` 1.3):** before a copy, if the main's
keybinds, macros or HUD layout hold less than half of what the accounts hold from the last
copy (above a small floor), that thing is left out with a question, and a settings group
whose names all vanished from the main asks the same. On a first copy (third review N3-1,
closed) the main is compared with each account's own file, and only the accounts at risk
are held back (`MainHasFarLess`, `SettingsMissingOnMain`). A main file that is there but
holds none at all always asks when an account holds any (fourth review L4-1). Floors: 10
keybinds, 3 macros, 200 bytes of layout; below them a copy goes ahead without a question.
Keybinds are counted by lines starting `bind `, macros by `MACRO ` or `VER ` lines, after
a UTF-8 byte-order mark (so a first line right after one still counts); the layout by
its bytes as stored.

**CP-01 Main's file missing.** Skip; keep the target. Message (finished screen, one line):
"Your main has no saved macros yet, so other accounts' macros were left as they are."

**CP-02 Main's file is zero bytes.** Skip (probably a half-written save). Same style of
message: "Your main's keybinds file is empty, so it wasn't copied."

**CP-03 Target newer than the main's** (the user changed keybinds on an alt). Show before
acting: "WoW3's keybinds were changed more recently than your main's. They'll be replaced
and kept in the backup."
**As built:** the note is raised when the account's file is newer than the main's and
differs from it. For keybinds and macros it carries how many each side's file holds,
measured as the reset guard measures them (lines starting `bind `; `MACRO ` or `VER `
lines), after a UTF-8 byte-order mark, and only from the content the plan hashed. A count
is left out when a file cannot be read, changed after it was hashed, or counts none but
is not empty (UTF-16, a format Linkstone does not know); the HUD layout never has counts.
The note is not raised for an account keybinds or macros file that is empty in fact (no
bytes, or only blank lines): nothing would be lost. The file is still replaced and kept
in the restore point. Measuring never fails a plan.

**CP-04 Partial copy.** Impossible at the target by construction (temp then rename). A crash
leaves only a temp file, cleaned by recovery (I-11). **As built:** a temp file whose content
matches neither side (a power cut inside the write) is moved into the restore point as an
"unfinished copy", never deleted (first review M-2).

**CP-05 Verify.** Hash of temp equals the main's hash taken at the start, and the main's
file is unchanged at the end (size, time, hash). Otherwise discard the temp and report.

**CP-06 `cache.md5`.** Never copied, never edited, never deleted. Its effect on whether the
copies are kept is UNVERIFIED (the owner's experience says copies are kept).

**CP-07 Character files.** Never touched in v1. Characters with their own keybinds keep
them; say so when found: "12 characters use their own keybinds, so those weren't changed."

**CP-08 Target is read-only** (players lock files to stop the server overwriting them).
Replace fails with 5 (TESTED E15). Never clear it silently. Message: "WoW3's keybinds file
is locked (read-only). Replace it anyway?" Buttons "Replace it", "Skip". Hidden targets
replace fine but lose the hidden flag (TESTED E15).
**As built:** not a blocking question. The file is left alone unless the user presses
"Replace anyway" on that account's review row; the request lists exactly the files agreed
to (`replaceReadOnly`; empty or absent means leave all alone, fourth review L4-3). An
agreed file has its read-only flag (the Locked flag on macOS) cleared on the file itself,
is replaced, and is locked again if the change is rolled back. A read-only account-level
`config-cache.wtf` is never unlocked for the settings merge: its game options are left
alone with a note.
**As built (locked after the review):** what happens to a file locked between the
review and the run depends on the file.
- Keybinds, macros and the HUD layout: the plan built again before the run asks about
  it, so the run is refused as out of date and the review shows the question.
- The account's `config-cache.wtf` (the settings merge): the plan built again asks
  nothing; it leaves the file out with a note, so the run is refused as out of date and
  the review shows the file left alone.
- Locked during the run, after that rebuild: caught when the account's turn starts
  (I-3), or right before the file is moved aside if it happens while that account is
  being changed. That account's change is refused and rolled back, the file left exactly
  as it is and never unlocked; the player sees it as a failed account whose code is
  `planChanged` (review again), the detail naming the file relative to the version
  folder (R5-1). The other accounts go on as usual.
- A lock set in the instant between that last check and the move itself can still get
  through (on Windows and Linux a rename moves a read-only file); the file then goes
  into the restore point as it was, still read-only.
- A file the user agreed to replace behaves as before.

**CP-09 Main's file is read-only.** Windows file copy carries attributes over
(SOURCE https://doc.rust-lang.org/std/fs/fn.copy.html and
https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-copyfileexw), which
would make every copy read-only and block the next update. Write the temp file fresh
(create, write, flush) instead of a system copy, with normal attributes.

**CP-10 Target is a hard link to the main's file.** `nNumberOfLinks > 1`; if its identity
equals the main's file, it already matches: skip. Never write in place (TESTED E15:
in-place write changed the main's file; replace-by-rename left it intact).

**CP-11 Target is a file symbolic link.** The rename replaces the link object, ending that
hand-made sharing. Journal it; the restore point keeps a note of the link's target.

**CP-12 Target open by another program.** Replace fails with 5 even with full sharing
(TESTED E15). Retry, then PM-01.

**CP-13 Copies changed back by Blizzard's servers.** At the next open, if an account's copied
file differs from what Linkstone wrote while the main's did not change, count it. After the
second time: "WoW3's keybinds keep changing back. They may be saved on Blizzard's servers
for that licence." No automatic retry loop. UNVERIFIED how often this happens.

**CP-14 Changed-on-main detection.** By hash. The game rewrites files at logout with the
same content; a time-based check would nag after every session.

### Undo and "Stop sharing everything" (UN)

Undo is a **forward operation**: "bring back restore point X for accounts Y". The current
state of each account is saved into a new restore point first, so every undo is itself
undoable and the order of undos never matters.

**UN-01 The link was replaced by a real folder since** (a game update, EX-06/07). That
folder goes into the new restore point first; then the old settings come back.

**UN-02 Restore point missing.** EX-19.

**UN-03 Not enough space for "Stop sharing everything".** Needs the main's size per other
account. Check free space against that plus 10 % and 100 MB before starting. Message:
"Giving 4 accounts their own copy needs 480 MB. Drive C: has 210 MB free."

**UN-04 Per-account atomic copy-back.** Copy the main's folder into T (real folder),
skipping links inside, verify file count, bytes and hashes, remove P's link (I-7), rename T
onto P. A crash leaves T, which recovery moves into a restore point marked "Unfinished
copy".

**UN-05 Undo in a different order from the changes.** Allowed by construction. History shows
for each entry which accounts it would change now and what each currently has.

**UN-06 The link now points somewhere other than the journal says** (another tool changed
it). Treat as K4/K5: record it, ask before removing.

**UN-07 Undoing copied keybinds and macros.** Local files come back, but anything already
saved to Blizzard's servers at that licence's last logout may return at the next login.
Message: "WoW3's old keybinds are back. If you've logged in on WoW3 since sharing, the game
may bring the shared ones back from Blizzard's servers." UNVERIFIED.

**UN-08 Undo for accounts adopted from the old script.** No Linkstone restore point exists.
Offer "a copy of the shared settings" (UN-04) and list the old tool's backups (EX-02) for
the user to choose from; v1 does not move old-tool folders.

**UN-09 The game folder moved since the change.** Manifests store paths relative to the
version folder plus the install's product code, so restore points are found by install.

### Multi-account safety (MA)

**MA-01 Accounts from a different Battle.net login.** DESIGN starts them Not included. Two
gaps: (1) which number is "this user's" is not defined; a real setup seen during research
shares accounts under two different Battle.net numbers plus a legacy login name, all
belonging to one person; (2) defaults must never undo existing sharing. Do: group accounts
by the number before `#`; the group holding the chosen main is "yours"; other groups start
Not included *unless already shared* (adopted), and are labelled. Message on the
first-run row: "Looks like a different Battle.net login. Only include it if it's yours."

**MA-02 Legacy login-name folders.** Owner unknown. Same as MA-01 other group.

**MA-03 A brand-new licence.** Its folder appears only after the first login, so "a
never-played licence is included" means: when a new account folder appears, Home shows
"New licence found" (DESIGN). Its P is usually K0; share by creating the link directly.

**MA-04 Folders that are not accounts.** `WTF\Account\SavedVariables` (not an account).
Accept only names matching `^\d+#\d+$` or an all-capitals login name without spaces or dots,
that also contain account files. `123#2 - Copy`, `123#2.old` and `Backup` are ignored and
listed in Copy report.

**MA-05 "Last played" fooled by Linkstone's own copies.** Copied files carry the copy time.
Last played comes from files only the game writes (`cache.md5`, character folders), never
from files Linkstone wrote. **Corrected 2026-12-09** (`CHARACTERS.md` section 2): last
played is the newest of the files the game writes at every logout of that character
(`layout-local.txt`, `cache.md5`, `config-cache.wtf` and a few others), never `AddOns.txt`
(written for every character at once); 3 or more characters within 5 seconds are treated
as copied or restored, not played.

**MA-06 Two Windows users sharing one install.** The per-install lock and journal cover
both; MA-01 keeps their accounts apart.

### The app itself (AP)

**AP-01 WebView2 runtime missing** (Windows 10 LTSC, N editions, old images). Ship an
installer that brings it (Tauri's NSIS `embedBootstrapper` or offline mode). A bare exe
without it fails to open; behaviour UNVERIFIED. Resolution (2026-12-09): version 1 ships
the portable exe, which checks for WebView2 before creating a window and explains in a
native message box (`ARCHITECTURE.md` 3.2); the installer comes later. **As built:** the check and the
message box exist; neither has been tried on a PC without WebView2. SOURCE
https://v2.tauri.app/distribute/windows-installer/ and
https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution

**AP-02 App-data folder not writable.** Only preferences and an index of installs live
there (A-05), so the app still works; message "Linkstone can't save its preferences on
this PC. Everything else still works."

**AP-03 Run from inside a zip or a temp folder.** Detect the exe path under `%TEMP%` with a
`Temp*_*.zip` segment. (**As built:** any path segment ending `.zip`.) Message: "Unzip Linkstone first, then open it from there." Nothing
of value lives beside the exe, so other locations (including synced folders) are fine.

**AP-04 Antivirus quarantines the exe mid-run.** The process dies; start-up recovery handles
the rest. If the app never starts again, the user still needs a way back: each restore
point holds a plain `How to put this back.txt` written in player language.

**AP-05 The web view crashes while the core works.** The core never waits for the UI in the
middle of an account's step; progress is read from the core.

**AP-06 Copy report leaks personal data.** Replace the Windows user name, Battle.net numbers
and login names with WoW labels; no email, realm or character names unless the user adds
them.

**AP-07 Linux: the AppImage does not start without FUSE 2** (added 2026-12-10, night).
AppImages mount themselves through FUSE 2, which some distributions no longer install
(Ubuntu 24.04 renamed the package `libfuse2t64`). SOURCE
https://docs.appimage.org/user-guide/troubleshooting/fuse.html
- Detect: nothing Linkstone can do; the AppImage's own runtime fails before the app
  starts.
- Do: the README and the release notes say to install `libfuse2` or `libfuse2t64`, or to
  run with `--appimage-extract-and-run`, or to use the `.deb`.
- Test: `release.yml` `smoke-linux` installs FUSE 2 and starts the AppImage and the
  installed `.deb` on Ubuntu 22.04 and 24.04; a start without FUSE is not tested.

### Full backups (BK)

Added 2026-12-09, night, with the first two steps of the full backups design
(`DECISIONS.md` "full backups"): the record, the backup folder and `back_up_now`. Nothing
here removes a backup; removal is a later step with its own review. A backup never writes
under a game folder (`ARCHITECTURE.md` 6.13), so every case below is about the backup
folder, the record and the timing. **As built** for each, tested on fake installs only
(`src-tauri/tests/backups.rs`, `crates/linkstone-backup/tests/backup.rs`).

**BK-01 The backup folder is missing.** A folder the person chose is gone (an unplugged
drive, renamed, removed). Never made again in its place: the page shows it `missing` and
`back_up_now` is refused (`destinationNotUsable`, `missing`) until the drive is back or
another folder is chosen. The default folder ("Linkstone backups" in the person's
Documents folder, or in the user folder when Documents is not found or is not a plain
folder: nothing there, a file, a link) is different: it is made, one level, by the first
backup that needs it, through the backup's own writer, and only when a version is about to
be backed up (not when the page is looked at, not when every version's game is running).
Its parent must be a plain folder; Documents is only chosen when it is one. A Documents
folder that goes away later only moves the default to the user folder; backups already
made stay listed at their recorded place. When the system refuses to make the default
folder (controlled folder access guards Documents on Windows, PM-07; a "no" to the macOS
Files and Folders prompt, `MAC.md`), `back_up_now` is refused as a whole
(`destinationNotUsable`, detail starting `missing:` with "the backup folder could not be
made", the user name hidden) and nothing is recorded. When the folder is made but what goes
in it is refused, that version's line says the backup stopped: refused before its own
folder exists, nothing is recorded; refused part-way, it is recorded unfinished, never as
kept. Tested by fault injection with access denied (`src-tauri/tests/backups.rs`); the
error codes controlled folder access really returns are still UNVERIFIED (PM-07).

**BK-02 The folder is a game or version folder, or inside one.** Refused when chosen and
again before every backup (`destinationInsideGame`), by identity and by path form against
every install root and version folder the scan knows (the same checks as N3-5), and the
backup crate checks once more from the game's side. The write wrapper refuses any write
inside a game folder whatever the checks said.

**BK-03 The folder is inside Linkstone's own data folder.** Refused (`destinationNotUsable`,
`insideAppData`), by the same identity and path-form checks: backups there would be lost
with the app data and would mix with the record. A folder that merely contains the app data
folder (the user folder) is allowed. The default folder in Documents is never inside it.

**BK-04 The folder itself is a link** (junction, symbolic link, another reparse point).
Refused (`destinationNotUsable`, `isLink`), so the backups' real place is the one the page
shows. A default folder found to be a link after it was made is refused the same way.
"Show in File Explorer" on one backup, a restore point or an attention item opens only a
plain folder: a file, a link or nothing at the recorded path is refused (`backupMissing`),
so a file is never handed to its default program (R6-5).

A folder marked read-only (R6-14): on macOS and Linux it is refused (`destinationNotUsable`,
`readOnly`): there the mark means its write bits are cleared or it is Locked. On Windows it
is not refused: the attribute on a folder does not stop files being written into it, and
shell folders such as Documents and Desktop commonly carry it; a folder that really cannot
be written fails when the backup's folder is made, and that is reported then.

**BK-05 The game is opened, or the app closed, during a backup.** Planning refuses a
backup while the game runs; once it runs, the cancel check also asks, about every two
seconds (the app's game wait), whether that version's game is running (by file identity, a
process list that cannot be read counting as running, LK-03), and if so the backup stops
between files with its folder left "(unfinished)" and recorded. The result says
`gameStarted` (not `cancelled`), so the interface can tell it from the person's cancel.
When the process list cannot be read, the result says `gameStarted` too, though the game
may not have been opened: the check fails safe and cannot tell the two apart. A file
being copied when the game starts is still verified by hash after the copy; one that
changed is copied again or skipped (the backup crate's rule).

Closing the window or quitting the app while a backup copies (R6-3): the close guard sets
the backup's cancel flag, the backup stops between files, its ledger and record are
written (it says `cancelled` and is listed "unfinished"), and then the app closes. Later
versions of a "Back up now" set are not started. The close is held quietly (no "a change
is running" words, no Windows shutdown reason: nothing in a game changes) and for at most
four seconds; after that the app closes whatever the backup is doing, so a slow disk can
never trap the person. A backup cut off by that limit, by the process being killed, or by
a power cut leaves its "(unfinished)" folder with no record and possibly no ledger: safe,
since nothing is ever removed without a ledger, but not listed on the Backups page or in
History. Tested without a window: the guard's decision and the record written before the
close goes ahead (`src-tauri/tests/backups.rs`); the window side (the four-second limit)
is not tested.

**BK-06 The record is missing, damaged, too large or unreadable.** The record of backups is
`backups.json`, apart from the settings, so it can never take the settings with it. Records
still in an older `app-settings.json` are moved once, even from a file over its cap, and
leave it only after `backups.json` is written (tested with a 2 MB file). Damaged or over
32 MiB: moved aside as `backups.json.<stamp>.damaged`, never deleted, and a new record begun
that keeps saying earlier backups are not listed. Missing while ledgers exist: said the
same way. Unreadable (a link at its name, N3-8, or a newer format): never read or written;
backups made now are listed for the session. In every case the backups on disk are not
touched, and nothing can look removable that is not: a record without a ledger (every
moved record, and any whose ledger could not be written) is never removable, and a record
that is lost lists nothing. A ledger never claims a file the run did not make: a name
already taken (someone else's file) is never recorded as the run's part-written file
(R6-6). A record that cannot be saved leaves the backup reported to the caller and listed
for the session. The settings file `app-settings.json` (which holds the remembered backup
folder) is treated the same way (R6-11): damaged, or over its cap for any reason but old
records, it is moved aside as `app-settings.json.<stamp>.damaged` before defaults are
used, so they are never saved over it; if it cannot be moved aside, no preferences are
saved that session. A `howOften` value this build does not know reads as the default
instead of failing the file.

**BK-07 A backup and a change at once.** Every backup holds the `writing` lock and then
`backing_up`, always in that order. A change or an undo started while a backup runs is
refused `busy` before anything is touched; a backup started while a change or another
backup runs is refused `busy`. Start-up recovery runs before the interface can start a
backup; were a backup already holding the lock, `recover_pending` would answer an empty
report without marking recovery as run, so changes stay refused until it is asked again
(to settle when backups can start on their own, with the schedule; R6-10).

**BK-08 Not enough space in the backup folder.** Planned per version: the files plus 64 MiB
or 5 %, whichever is more. Refused with `notEnoughSpace` (drive, needed, free) for that
version before its folder is made; the other versions of the set still run if they fit. A
drive that fills during the copy stops that version "(unfinished)" with the part copy
reported in its ledger.

### macOS outline (MAC)

Another agent owns the details; these are the traps to carry over.

- Directory symbolic links instead of junctions. Detect with `lstat` (`S_ISLNK`), never
  `stat`. Remove with `unlink(path)` on the link; `rmdir` on a link fails, and any
  recursive delete given the path with a trailing slash follows the link (UNVERIFIED on
  current macOS; test it).
- `rename(2)` can atomically replace an existing *symlink*, so "build beside, rename into
  place" is simpler than on Windows; renaming onto a non-empty directory fails.
- Relative symlinks break when the link itself is moved (as TESTED on Windows E11).
  Decided 2026-12-09: macOS uses the relative target `../<main>/SavedVariables` anyway
  (`MAC.md` section 3), because Linkstone never moves a link (links are removed, never put
  in restore points; T is built in the same folder as P, so the relative target resolves
  the same from both), and a relative target survives the user moving the whole game
  folder, which is common on Mac. Always verify by identity (`st_dev`, `st_ino`), which
  also settles `/Applications` vs `/System/Volumes/Data` firmlinks.
- Permissions: standard users may not be able to write in `/Applications/World of
  Warcraft`; privacy prompts (Full Disk Access, App Management) may appear; UNVERIFIED for
  the WoW folder.
- Case-insensitive APFS by default, case-sensitive possible (EX-25 analogue).
- Game-running check by process path; Time Machine does not follow symlinks.
- **As built (Finder's files):** `.DS_Store` and similar files Finder writes never count as
  content: a settings folder holding only one is empty (K2), they never make a plan stale,
  and they are left out of restore point manifests and backups.
- **As built (the Locked flag):** treated as read-only; cleared on the object itself only
  for a file the user agreed to replace, and set again on roll-back.

---

## 4. Journal and recovery state machine

### Where things live (A-05)

- Per install, on the same volume as its settings: `<version>\Linkstone\` holding
  `journal.jsonl`, `lock`, and `restore-points\<yyyymmdd-hhmmss>-<random>\` each with
  `manifest.json` and `How to put this back.txt`. Beside `WTF`, not inside it, so a
  "rename WTF" reset does not carry it off. That Battle.net repair leaves unknown folders in
  the version folder alone is UNVERIFIED (players keep their own folders there).
- App data (`%LOCALAPPDATA%\io.github.egsherlock.linkstone\`; the identifier is
  provisional): preferences and logs only.
- Restore points never contain links. Links being replaced are removed (I-7) and their
  targets written into the manifest. **As built** (second review N-1): links found *inside*
  a settings folder are recorded exactly in the journal and in the restore point's
  `links-taken-out.json` (kind, stored target, print name), taken out before the folder is
  moved in, and re-created exactly from the journal's record when it comes back. A record
  that disagrees with the journal asks before a bring back; a restore point found holding a
  link leaves that account out of a bring back. A folder holding a file symbolic link is left alone. (Between the first
  and second reviews the code briefly kept inner links inside restore points; that was
  reversed.)

### Record format

One JSON object per line: `{v, seq, op, unit, step, phase, ts, data, crc}`. `v` schema
version; `seq` strictly increasing; `op` operation id; `unit` the account (by folder name,
encoded as below); `phase` is `intent` or `done`; `data` holds paths, identities (volume
serial + file ID), counts, bytes, hashes, attributes cleared; `crc` CRC-32 of the line
without it. Paths are stored as arrays of UTF-16 code units, or base64 of UTF-16LE, so
names with unpaired surrogates survive (FS-10). Each append is flushed before the action.

### Share one account (replace P with a link to M)

| State (last `done`) | Next intent | What is on disk if the next step happened | Recovery rule |
|---|---|---|---|
| S0 planned | S1 make restore point R and manifest | R with manifest only | R exists with no data: mark abandoned. Nothing to undo. |
| S1 R ready | S2 move P to R | P absent, R holds P (identity matches snapshot) | **Not moved** (P identity = snapshot, R empty): abandon. **Moved** (P absent, R holds it): roll back by renaming R to P. **Both or neither**: stop, safe mode, Copy report. |
| S2 moved | S3 create T as link to M | T is a link to M | Remove T under I-7 if it is ours (tag, target = M, journal id). Rename R to P. |
| S3 T made | S4 rename T onto P | P is a link to M; T absent | **Not renamed** (T present, P absent): remove T, rename R to P. **Renamed**: go to S5 (roll forward). |
| S4 placed | S5 verify (identity of P = M, list it) | n/a | Verify. Pass: commit. Fail: remove P under I-7, rename R to P. |
| S5 verified | commit | | Done. |

Rule of thumb: **before the link is in place, put back; once it is in place, finish.**
For K0 (nothing to back up) S1-S2 are skipped. For K6 and K4 the "move" is a link removal,
journalled with the old target; rolling back re-creates the old link from the journal.

**As built** (first review departure 1): an old link is parked beside P under a temp name,
the new link placed and verified, then the parked link removed, so a broken old link never
has to be rebuilt for a roll-back. The main's folder is pinned by identity before each link
is made and at each verify; if it changes, the run stops and the account is put back (first
review H-2). Undo judges each step by its source and its own temp names, never by a
destination it does not own (M-1).

### Copy one file

| Last `done` | Next | Recovery |
|---|---|---|
| C0 planned (hashes of source and target) | C1 copy target into R | Partial copy in R: remove it (own file). Abandon. |
| C1 backed up (verified) | C2 write temp | Temp present: remove (own file). Abandon. (As built: C1 is a move of the target into R, see the copy-step note in section 3.) |
| C2 temp verified | C3 rename temp over target | Target hash = new: commit. = old: remove temp, abandon. Neither: put R's copy back via temp-and-rename, then abandon and report. |
| C3 replaced | commit | Done. |

### Undo / bring back (account X from restore point R)

| Last `done` | Next | Recovery |
|---|---|---|
| U0 planned | U1 new restore point R2 for the current state | Abandon. |
| U1 R2 ready | U2 save current: link removal (target recorded) or rename P to R2 | **Not done**: abandon. **Done** (P absent): roll back: re-create the recorded link, or rename R2 back to P. |
| U2 saved | U3 rename R item to P | **Not done**: roll back as above. **Done**: roll forward to verify. |
| U3 restored | U4 verify (identity, counts) | Pass: commit. Fail: stop, safe mode (both copies exist; nothing is lost). |

"Keep a copy of the shared ones" and "Stop sharing everything" replace U3 with UN-04's
copy into T: a T left behind is moved into R2 as "Unfinished copy".

### Change main (MC-01)

Units in order: remove B's link, move A's real folder to B, link A to B, re-point each
other account. **As built:** a main change has no direct bring back; the user changes the
main back, and bring back of an operation older than a main change is refused (first review
departure 6, H-1). The operation-level rule: **if "move A to B" is not done, roll every unit
back; once it is done, roll every unit forward.** Each unit's own table above applies.

### Start-up recovery

1. Take the install lock (I-6). If held: CR-05.
2. Read the journal; apply CR-02, CR-03, CR-07.
3. For every operation without a final commit or abandon, check the game is closed for
   that version (wait if not: "Linkstone was interrupted last time. Close World of
   Warcraft (Retail) so it can tidy up."), then reconcile each unit from what is on disk
   using the tables. Decisions never trust the journal alone; the journal only says where
   to look and what identities to expect.
4. Report in plain words: "Linkstone was interrupted last time. WoW2 was put back as it
   was." or "... WoW2's sharing was finished."
5. Anything that matches no row: safe mode, Copy report, change nothing.

**As built:** recovery checks the game before each account and before the sweep of leftover
temp names, and the sweep removes a temp-named link only when its stored target is the one
the journal recorded (first review L-1, L-2). Anything that matches no row leaves the
version look-only with an "attention" record: a plain headline, "Nothing was lost.", and a
step a person can follow.

---

## 5. Amendments to DESIGN.md and RESEARCH.md

Mandatory before code: A-01 to A-12. The rest before the matching feature.

- **A-01 Settle the platform in every doc.** When this file was written, the docs
  disagreed on the platform; all now say Tauri 2 (done 2026-12-09). Also add the WebView2 requirement
  (AP-01), a 64-bit `asInvoker` manifest (PM-09) and section 7's re-checks.
- **A-02 Identity and path walk (I-1, I-2).** RESEARCH "Replacing a folder with a link"
  step 1-3 compare paths and check only P. Add: every component real; compare by volume
  serial and file ID; refuse when P resolves to M or inside the main's account folder
  (EX-09, TESTED E20).
- **A-03 Replace step 3's three outcomes with the K0-K9 table** (section 2), including
  broken, chain, loop, directory symlink, file, other reparse, outside folder.
- **A-04 Build the link beside P and rename it into place** (I-5). RESEARCH step 7
  ("create the junction" in place; RESEARCH "Create: CreateFile on an empty folder, then
  DeviceIoControl") is racy: TESTED E10 two writers, and E5 shows setting a
  link on an existing link silently re-targets it. Creating T must fail on 183, never
  "already exists, carry on".
- **A-05 Say where restore points and the journal live.** RESEARCH says the move is "a
  rename" but puts the journal in `%LOCALAPPDATA%`, which may be another drive and another
  Windows user (PM-06). `ARCHITECTURE.md` section on data locations keeps the journal in
  `%LOCALAPPDATA%` and leaves the restore point location as an open decision; this
  amendment answers that decision and moves the journal too. Use `<version>\Linkstone\` (section 4); keep only preferences in
  app data. Add to History: "Backups are kept inside the game folder. Uninstalling the game
  removes them." and make "Back up everything now" let the user pick a place.
- **A-06 Link removal (I-7).** RESEARCH "Remove: confirm ... junction tag, then
  RemoveDirectoryW": do it through one handle, also accept `0xA000000C`, refuse volume-root
  targets, and clear read-only on the link first (TESTED E7).
- **A-07 Journal format and recovery rule.** Replace "On start, finish or roll back
  anything not `verified`" with section 4: intent/done pairs, seq, crc, schema version,
  lossless paths, identities, "put back before the link is placed, finish after".
- **A-08 Path encoding.** Journal and manifests must store paths losslessly (FS-10, TESTED
  E13). The Rust core keeps `OsString`/wide strings end to end; never `to_string_lossy()`
  for anything but display.
- **A-09 Undo is a forward "bring back" operation** (section 3 UN). DESIGN History's "Undo"
  per dated line stays as the button, but each undo saves the current state first and works
  in any order. Add the missing-backup and partial-backup states (EX-19, EX-20).
- **A-10 "A file is in use" is not one error.** Add PM-01's classification, retry, Restart
  Manager naming and the three messages. Error 5 covers files open inside, working folders
  and real permission problems (TESTED E1, E3, E9).
- **A-11 Define "change main"** (MC-01 to MC-08): it moves the real folder; it asks which
  settings win only when B has its own; never merges.
- **A-12 Defaults never undo existing sharing.** DESIGN "Defaults that are not settings":
  "a different Battle.net account starts Not included" and "not played for over a year
  starts Not included" must not apply to accounts already shared (MA-01), and "a
  different Battle.net account" needs the grouping rule. "A never-played licence is
  included" should read "a new licence is offered as soon as its folder appears" (MA-03).
- **A-13 Broken sharing loses addon changes silently** (EX-05). Raise "Tell me after a game
  update" (Later) to Version 1 as an opt-in, or at least make Home's message say what is at
  stake.
- **A-14 Drive checks run on final paths** (EX-10, FS-06, FS-14) and include cloud
  attributes and `subst`. DESIGN "Checks before any change" names only drive type and
  cloud folder.
- **A-15 Copy rules** (CP-01 to CP-14): temp-verify-rename; skip missing or empty sources;
  ask on read-only targets; never in place; fresh attributes; hash-based change detection;
  never touch `cache.md5` or character files.
- **A-16 Old-tool leftovers** (EX-01, EX-02, UN-08): adopt healthy links with no restore
  point; list `SavedVariables_backup_*` without touching them.
- **A-17 Game check by file identity** and fail-safe when a path can't be read (LK-01,
  LK-03); re-check after each account too (LK-02). DESIGN says "checked again right before
  each account", add "and after".
- **A-18 New statuses or reasons.** The five statuses stay; Not included gains reasons
  ("set up by another tool", "managed by another program", "different Battle.net login"),
  and Needs fixing gains "played while sharing was off" (EX-07).
- **A-19 Elevation policy** (PM-06).
- **A-20 Restore points carry a plain "How to put this back.txt"** (AP-04).
- **A-21 New messages** to add to DESIGN's table: every quoted message in section 3.
- **A-22 Correct RESEARCH "Links on Windows":** "Both folders sit on the same disk, so a
  junction's limits do not matter" holds only for links Linkstone makes; existing links can
  point at other drives and old installs (EX-16, EX-24). Also note that .NET
  `Directory.Exists` reports true for a broken link (TESTED E4) and that .NET recursive
  listings follow nested links (TESTED E21).
- **A-23 CLAUDE.md "Never recursive-delete ... the only thing the program removes is a
  link"** should also allow Linkstone's own temp files and empty temp folders identified by
  journal id and file ID (I-11); otherwise recovery has to leave clutter in account folders.

## 6. Test list

**As built:** the engine suite is in `crates/linkstone-engine/tests/` (`crash.rs` for items
11, 12 and 15; `link.rs`, `safety.rs`, `props.rs`, `copy_options.rs`,
`rehearsal_findings.rs`; `review.rs` and `review2.rs` for the reviews' scenarios;
`unix.rs` where Unix differs), written to run on Windows, Linux and macOS; classification
and platform tests in `crates/linkstone-core/tests/`, detection in
`crates/linkstone-scan/tests/`, the backup in `crates/linkstone-backup/tests/`, and
end-to-end through the app's commands in `src-tauri/tests/changes.rs`. `REVIEW-ENGINE.md` section 4 lists the cases that had no
engine test at commit `7ae1895`; this list has not been re-audited case by case since.
Items 25-28 remain manual and have not been run.

All against fake install trees built in a temp folder, with a fake process list and
injectable failures (an error code or a crash after any named step). Each test asserts the
final disk state, the journal, and the message key shown.

Classification and existing state
1. Each kind K0-K9 is classified correctly, including a link with an empty print name, an
   upper-case target with a trailing backslash, an 8.3 target, a volume-ID target, a
   relative junction, a link to a file, a loop, a self-link.
2. Account folder that is a link to the main's account folder: no change is made anywhere;
   main untouched (E20 replay).
3. `WTF` or `Account` as a link: version refused.
4. Old-script setup (links + `SavedVariables_backup_*`): adopted, no restore point, backups
   untouched and listed.
5. Split setup, chain, link to an old install, broken link with the target's drive absent.
6. Empty folder after a "game update"; same folder with new files (EX-07): moved to a
   labelled restore point, then shared.
7. Main is a link (to an account; outside; broken).
8. Stray file at P; file symlink at P.
9. Non-account folders ignored (`SavedVariables`, `123#2 - Copy`, `Backup`).
10. Different Battle.net numbers and legacy names: default inclusion, and already-shared
    ones stay shared.

Operations and crashes
11. Share one account: crash after every intent and every done record; restart recovery
    gives either the original state or the finished state, never anything else, and the
    rule "put back before placed, finish after" holds.
12. Same for copy, bring back, stop sharing everything, change main (every unit, every
    step).
13. Torn last journal line; bad middle line (safe mode); missing journal (rebuild); journal
    from a newer schema (read-only).
14. Two app instances at once: lock refuses the second; with the lock disabled in the test
    build, the rename-into-place still leaves exactly one link.
15. Disk full injected at each step.
16. Game process appears before, during and after each account's step.
17. Undo in reverse, forward and random order across three operations; each restores the
    named state and saves the current one.
18. Restore point missing; partly missing; moved to another volume.

Errors and locks
19. File open inside P (each sharing mode), subfolder handle, child process with working
    folder inside, deny ACL on folder and parent: correct message class; account
    unchanged; retry succeeds when the holder lets go within 3 s.
20. Read-only link removal; read-only target file on copy (asks); read-only source file
    (copy not read-only); hidden target.
21. Hard-linked target to the main's file: main unchanged after copy.
22. Long paths (over 260) for P, M and restore points; names with `#`, `[`, `]`, `%`,
    trailing dot, trailing space, emoji, unpaired surrogate, `CON`.
23. Drive checks on fixtures that fake volume flags (no reparse support, remote, cloud
    attributes, `subst` letter).

Copy step
24. Source missing, zero bytes; target newer; verify failure; `cache.md5` never touched;
    character folders never touched; changed-on-main by hash only (rewrite with the same
    bytes is not a change).

Real-machine checks (manual, owner's word required, never automated against a real game)
25. A game patch on a shared install: what exactly is left at P.
26. Battle.net repair with a `<version>\Linkstone` folder present.
27. Program Files (x86) install: ACL and whether a normal user can make the change.
28. Copied keybinds and macros kept after login and logout, on Retail and Forever.

Linux (added 2026-12-10, night; built unless marked)
29. A Wine-run game counts as running for its own version only, by short name or command
    word, any case; names that merely contain the program's name do not (LK-11, LK-12):
    `processes.rs` unit tests, `crates/linkstone-scan/tests/wine_game.rs`.
30. The same against a real Wine process (`wine_live.rs`, run by
    `scripts/ci-wine-check.sh process` in CI only); a Windows program under Wine writing
    through a relative symbolic link (`ci-wine-check.sh link`).
31. Names that differ only in case refused for a version and for an account, nothing
    created (EX-26): `case_names.rs`, `wine_prefix.rs`.
32. Installs found in fake Wine prefixes; an ambiguous path never guessed (FS-17):
    `wine_prefix.rs`.
33. File system refuse and network lists from mountinfo (FS-16): `mounts.rs`, `unix.rs`.
34. Root looks only (PM-10): `checks.rs` unit test.
35. Not built: a test for an immutable file (PM-11); an AppImage start without FUSE (AP-07).
36. Manual, never run: the Linux checklist in `LINUX.md` section 9 on a real Wine install.

## 7. Results to re-check from Rust

**As built:** `crates/linkstone-core/tests/std_behaviour.rs` pins the standard library's
behaviour on Windows, and `windows_links.rs` and `windows_fs.rs` exercise the raw calls
(through `windows-sys`) on real NTFS in CI. Whether every TESTED row of section 8 has a
matching Rust test has not been audited.

- Every TESTED row in section 8, through `windows-sys` raw calls, in CI.
- `std::fs::rename` replaces an existing *file* at the destination (it uses
  `MOVEFILE_REPLACE_EXISTING` or the POSIX-semantics equivalent). SOURCE
  https://doc.rust-lang.org/std/fs/fn.rename.html . Never use it to move things into a
  restore point; use `MoveFileExW` without replace so a name clash fails.
- `std::fs::copy` copies attributes (CP-09). SOURCE above.
- `std::fs::remove_dir_all` no longer follows links since the 2022 fix (SOURCE
  https://blog.rust-lang.org/2022/01/20/cve-2022-21658.html). Linkstone must not call it on
  anything anyway.
- Whether `std::fs::symlink_metadata().file_type().is_symlink()` is true for junctions,
  whether `std::fs::read_link` returns the substitute or print name, and whether std adds
  `\\?\` automatically for long paths: UNVERIFIED; do not rely on any of them, use the raw
  calls. **Pinned since** (`std_behaviour.rs`, on the Windows CI runner): `is_symlink()` is
  true for a junction; `read_link` returns the substitute name without its `\??\` prefix;
  std adds the long-path prefix itself for long absolute paths; without the prefix a
  trailing dot is trimmed. The core still relies on none of them.
- Whether `std::fs::metadata` on a broken link errors with 2 (expected, matches TESTED E4).
  **Pinned since:** it fails with 2 or 3.

## 8. Experiment log

Windows 10 22H2, NTFS, not elevated, Developer Mode on, `LongPathsEnabled=1`, 8.3 names
being created on C:. Raw Win32 through C# P/Invoke (.NET Framework 4.8, exe with no
long-path manifest). All in one temp folder, cleaned up after; no game folder touched.

| ID | Experiment | Result |
|---|---|---|
| E1 | Rename a folder while a file inside is open with share Read / ReadWrite / ReadWrite+Delete; also rename its parent | 5 in every case, folder and parent |
| E2 | Handle on the folder itself, share without delete / with delete; handle on a subfolder; .NET FileSystemWatcher | 32 / OK / 5 / OK |
| E3 | Another process's working folder inside; remove a link while a process's working folder is in its target or reached through it | 5; both removals OK |
| E4 | Broken link: tag and target readable; .NET Directory.Exists true; follow-open 2; listing and writing inside fail; CreateDirectory 183; RemoveDirectoryW | removal OK |
| E5 | Set a link on a non-empty folder; on an empty folder; again on an existing link; empty print name; upper-case target with trailing backslash; relative target | 145; OK; silently re-targeted; works; same identity as main; set OK but open fails 123 |
| E6 | Chain of two links; loop of two; self-link | chain resolves; loop and self 1921; both removable |
| E7 | Rename read-only+hidden+system folder with such files; remove a read-only link; remove an empty read-only folder | OK, attributes kept; 5 until read-only cleared; 5 |
| E8 | 309-character path without and with `\\?\`; link at a long path; link to a long target | 3 without; OK with; both OK |
| E9 | Deny Delete on folder only; plus deny delete-child on parent; deny create in destination; deny create for a link; deny write on an empty folder before setting the link; link with deny Delete | OK; 5; 5; 5; 5; removable (parent allows) |
| E10 | Two processes making the same link at the same instant: in place; build-beside-and-rename | one CreateDirectory 183 then its SetReparse succeeded on the other's folder, the other got 32; exactly one rename won, loser 183, temp link left |
| E11 | Link with a volume-ID target; directory symlink with and without the unprivileged flag; remove it; relative symlink, then moved; file symlink | works; OK / 1314; only link removed; breaks after move (2); not a directory, RemoveDirectoryW 267 |
| E12 | Delete a link through its own handle; move a link; move a broken link; strip reparse data | target untouched; link moves; OK; becomes an empty real folder |
| E13 | Names: `#`, `[x]`, `%TEMP%`, trailing dot, trailing space, accents, emoji, unpaired surrogate, `CON`, `aux.txt` | all creatable with `\\?\`; trailing dot and space unreachable without it (2); `CON` without it opens the device; surrogate name not valid UTF-8 |
| E14 | 8.3 path as a link target; lower-cased path | same identity as the real folder |
| E15 | Replace (rename with replace) a read-only target; a hidden one; one open with read share; open with full share; hard-link in-place write vs rename; rename a folder onto an existing folder | 5; OK (hidden lost); 5; 5; in-place changed main, rename did not; 183 without replace, 5 with |
| E16 | Retry a rename while a reader holds a file for 0.4 s | OK on try 5 after 430 ms, first error 5 |
| E17 | CreateDirectory on a healthy link; .NET Directory.CreateDirectory; .NET Directory.Delete(link, true) | 183; no-op; removed only the link |
| E18 | Link to a file; CreateDirectory where a file has the name; rename that file | set OK, open 267; 183; OK |
| E19 | Volume flags on NTFS | reparse support reported |
| E20 | Account folder that is a link to the main's account folder | reparse check on P says "not a link"; moving P moved the main's settings |
| E21 | Move a folder containing a nested link; .NET recursive listing | nested link moves intact; listing follows it |
| E22 | Rename a folder while a file inside is open for write with no sharing | 5 |
| RM | Restart Manager on a held file; on a folder | names the holder; reports nothing for a folder |
| ACL | Read-only look at Battle.net's own folder under Program Files (x86) | explicit Users and INTERACTIVE full control |
