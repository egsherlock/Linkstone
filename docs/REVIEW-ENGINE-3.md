# Engine review, third pass

Written 2026-12-09 by the same reviewer as `REVIEW-ENGINE.md` and `REVIEW-ENGINE-2.md`.
Reviews commit `b5d0c9b`, exported to a temp folder; the working tree's uncommitted work was
ignored.

**How.** Read: `linkstone-engine/src/settings.rs`, the settings, reset-guard, bring back and
`before_linking` parts of `plan.rs`, `steps.rs`, `history.rs` and `input.rs`;
`linkstone-backup` (all of `lib.rs`, `times.rs`, `names.rs`, `walk.rs`);
`linkstone-core/src/platform/unix.rs`; `src-tauri` `close_guard.rs`, `lib.rs`,
`core/changes.rs`. Ran on the export: `cargo test -p linkstone-engine -p linkstone-backup
-p linkstone-core` on Windows (all green). Re-ran my first- and second-pass experiments
(X1-X10, B1-B9) and wrote new ones: merge attacks (M), engine-level settings (S, R), the
reset guard (C), `before_linking` (D), the backup crate (E), the reworked N-1 (A), and three
Linux experiments in WSL (L1, L2, L4; build folder under the WSL home, fixtures under
`/tmp`). Every fixture lived in a temp folder. **Not run:** the exhaustive engine suite,
`src-tauri/tests/changes.rs`, the app build, the engine's own tests on Linux or macOS,
anything on a Mac.

**Evidence marks.** TESTED: shown by an experiment here. READ: from the code, not run.
UNVERIFIED: depends on something neither shown nor documented (for example how the game
parses a file).

**Bottom line.** Both second-pass Medium findings are closed, shown by experiment. No
experiment in any pass has lost a byte; every damaging outcome below leaves the old state
in a restore point. One new Medium finding: the new reset guard cannot see a wiped main on
the first copy, which is when it matters most. The new settings merge never wrote a
must-not-travel setting in any test, and bring back restored the exact bytes. It has
three Low parsing gaps.

Counts: **High 0, Medium 1, Low 12.**

---

## 1. Second-pass findings

| Finding | Status | Evidence |
|---|---|---|
| N-1 restore points hold live links | **Closed.** Inner links are taken out (`TakeOutLink`), recorded in the journal and `links-taken-out.json`, and re-created exactly from the journal's record at bring back. A restore point found holding a link is refused (`BackupHoldsLinks`), and a record that disagrees with the journal asks `LinkRecordDamaged`. | TESTED A: 0 links in restore points after linking an account whose folder held one. A garbage, removed or emptied record asks the question. A link planted in the backup leaves the account out with a note. The re-created link always matched the journal, never the tampered file. |
| N-2 wrong main with no journal | **Closed:** `OthersUseAnotherMain` question; the plan cannot apply without `replace_shared`. | TESTED B6. |
| N-3 exact re-creation of a changed target | **Partly closed.** A target that became a file is now noted (`LinkTargetNotAFolder`). A target that now leads into the game (to the main or another account) is still silent (N3-13). | TESTED B3. |
| N-4 damaged link list accepted silently | **Closed** for link records (A). A damaged `manifest.json` was not re-tested. | TESTED A. |
| N-5 an appearing link ends look-only | **Closed:** the account is put back and the run carries on. | TESTED B4. |
| N-6 case alias reaches the main | **Closed:** a second account with the same folder identity is not included. | TESTED B8a. |
| N-7 lock probe race | **Closed in effect:** `exec` retries "another window" up to 10 times. The raw race is still there (5 of 3,000 attempts). | TESTED B9; READ `exec.rs`. |
| N-8 sweep names a main | **Closed:** the sweep header carries no main. | READ `recover.rs`. |
| N-9 whole-file reads | **Closed:** `WriteTemp` and `CopyTree` stream through `copy_file_fresh`. | READ `steps.rs`. |
| N-10 `Blizzard_*` folders | Unchanged, by design (named Fix only). | TESTED B5. |
| N-11 `VerifyLink` accepts any link | **Closed:** a different target is accepted only when the step fell back. | READ `steps.rs`. |

All first-pass experiments still pass, including X2 (folder swapped mid-run; no look-only,
no link outside), X6 (stale main and the bring back across a main change), X8 and X9 (torn
calls), and X10 (a chained main change with a crash at every call).

---

## 2. New findings, most severe first

### N3-1 (Medium) The reset guard cannot see a wiped main on the first copy

- **Scenario (TESTED C).** The main's keybinds file holds 2 binds (a game update reset it, or
  it is a fresh licence); the other account holds 200. First link: no question; the plan
  lists the loss as "Keybinds" like any other copy. The 200 binds go into a restore point
  and the account gets 2. Because keybinds and macros are saved to Blizzard's servers at
  that licence's next logout, the wiped set then spreads beyond the PC (RESEARCH, the
  owner's experience). The settings groups behave the same: on a first copy, a main
  `config-cache.wtf` that is missing or empty removes every chosen setting from every
  account (TESTED M "main empty file").
- **Why.** `main_looks_reset` and the settings guard measure "before" only from accounts
  the journal says already hold a copy (`holders`). On the first copy, after a lost
  journal, and for an account never copied before, there is no "before".
- **Fix.** When there are no holders, compare the main against the accounts' current files
  (the largest of them), with the same floors and fraction. For settings, ask when the
  main's file is missing or holds none of a chosen group's names while an account holds
  some. The boundaries themselves are fine: TESTED 9 of 20 binds asks, 10 does not (the
  documented 50 %), and an answer naming something not asked about is ignored.

### Low

- **N3-2 Merge: a main line in a form the parser does not read counts as absent, so the
  account's value is removed (TESTED M).** A byte-order mark on the main file's first
  line, two spaces or a tab after `SET`, a leading space, or a lower-case `set` makes the
  main "not have" the setting, and rule 6 then removes it from the account. The game writes
  the canonical form, so this needs a hand-edited or foreign main file. The old file is in
  the restore point. Fix: strip a leading BOM; treat any line that is a recognisable
  `SET`-like line for a group name, in any spacing or case, as malformed on the main, so the
  name is skipped rather than removed.
- **N3-3 Merge: the same blind spot on the account side (TESTED M).** A BOM or a tab hides
  the account's own line; the main's line is appended, so the file holds two lines for one
  name. Fix as N3-2.
- **N3-4 Merge copies a value holding a lone CR, a NUL or other control bytes verbatim
  (TESTED M).** A main line `SET cameraView "5<CR>SET AllowDangerousScripts "1"` is a valid
  setting to the parser and is copied whole. If the game's own reader treats a lone CR as a
  line end (UNVERIFIED), a must-not-travel setting rides in on a copied value. The game is
  not known to write such values. Fix: a value holding CR, LF, NUL or other control bytes
  is malformed on the main (skipped). In every test with an ordinary main,
  `AllowDangerousScripts` and the main's `flaggedTutorials` never reached the account
  (TESTED S).
- **N3-5 Backup: a UNC path to the game folder passes the "inside the game" check
  (TESTED E).** A destination of `\\localhost\C$\<game>\_retail_\WTF\Account` planned with
  no blocker; junction, lower-case, 8.3, `\\?\` and volume-ID forms were all refused. A run
  would write a new backup folder inside the game's settings folder (new files only;
  nothing replaced). Fix: refuse remote destinations, or compare by identity while walking
  up the destination's ancestors, not by path text.
- **N3-6 Backup: an unfinished backup folder moved into the game mid-run keeps receiving
  files (TESTED E).** With the folder moved into the version folder and a junction left at
  its old path, 31 entries were written inside the game folder before the run stopped
  ("the backup folder changed"). The identity check is on each file's parent reached
  through the path, which follows the junction at the root. New files only; no game file
  changed. Needs someone moving folders during a run. Fix: check that the root path itself
  is still a plain folder with the run's identity before each write.
- **N3-7 Backup: a source file replaced by a link mid-run stops the whole backup (TESTED
  E).** The link is refused, as it should be (the outside file was untouched), but the
  outcome is "Stopped" rather than that file skipped. Robustness only.
- **N3-8 Unix: the lock file and the journal are followed if they are symlinks (TESTED
  L2 on Linux).** A symlink at `Linkstone/lock` to a missing outside path: the run created
  the outside file. A symlink at `Linkstone/journal.jsonl`: every record was appended to
  the outside file. Needs a symlink planted inside `Linkstone`. The same is SUSPECTED on
  Windows with a file symbolic link (std's open follows). Fix: open both with no-follow
  (`O_NOFOLLOW`; `FILE_FLAG_OPEN_REPARSE_POINT` plus a reparse check), and refuse a
  `Linkstone` entry that is not a plain file.
- **N3-9 Unix races (READ).** The platform layer's own comment admits that `remove_dir_link`
  checks (`fstatat`, `readlinkat`) relative to the open parent and then calls `unlinkat`,
  which removes a *regular file* just as readily; a file renamed onto the link's name in
  between would be deleted. `clear_link_lock` and `clear_read_only` use path-based
  `lchflags` and `chmod` (`set_permissions` follows a symlink), so a swap between the
  identity check and the call changes a different object's flags or mode. The
  exclusive-rename fallback (`linkat` then `unlink`) leaves a hard link in a restore point
  if interrupted; a later in-place write to the live file would then change the "backup"
  too. All need a concurrent actor in the account folder, or a file system without an
  exclusive rename. Fix: before unlinking, rename the link exclusively to a unique name in
  the same folder and re-check it there; use `fchmodat`/`fchflags` on a no-follow
  descriptor; after a fallback `linkat`, journal the state so recovery removes the extra
  name.
- **N3-10 `before_linking` silently omits an account whose restore point was moved or
  partly emptied by hand (TESTED D).** Bring back for that account still asks
  `AcceptPartial`, so nothing is lost, but the screen that offers "put back what it had"
  just leaves the account out. Fix: return the reason with the list.
- **N3-11 App: the close guard holds while a run is only waiting for the game (READ).**
  `apply_plan` and `undo` hold the window and register a Windows shutdown reason ("finishing
  a change to your game settings") for the whole run, including the wait for the game to
  close. A user who closes Linkstone while WoW is open is held until they close WoW or press
  "Stop waiting". A shutdown in that state shows a message that sounds urgent but is not.
  Start-up recovery, which does change files, is not under the guard. Fix: hold only while
  an account's steps are running; offer "Stop waiting" in the held notice; put
  `recover_pending` under the guard.
- **N3-12 App: "switched off after unlink" is a per-user preference (READ).** `after_change`
  sets `include = false` in app data, not in the journal. Another Windows user, or lost
  preferences, sees those accounts as waiting to be linked and is invited to link them
  again. Fix: derive it from the journal's last unlink for that account.
- **N3-13 Bring back re-creates an old outside link that now leads into the game, with no
  note (TESTED B3).** As N-3; only the "now a file" case is noted.

---

## 3. What held up (TESTED unless marked)

- **Settings merge.** A value containing a quote, a NUL, a 1 MB line, mixed-case
  duplicates, a name that is a prefix of another, a trailing space after the closing quote
  (skipped as malformed), CRLF and LF mixtures: all handled as the eleven rules say. The
  planned hash is re-checked against the merge recomputed at run time ("the settings files
  changed since the plan"), and the journal records the written file's SHA-256. Bring back
  restored the account's file byte for byte. The retired `game_settings` and `chat_windows`
  switches set by an old caller changed nothing. A target that is a file symbolic link is
  refused at plan time (`SettingsFileRefused`), and a swap to one after the plan makes the
  plan stale; the outside file was untouched either way. Group digests: absent and empty
  differ, a value moved between names differs.
- **Bring back across a main change and back.** With the main of record the same account
  again, `before_linking` offers both accounts, bring back for each alone is accepted, and
  the shared settings stay whole at the main. The author's argument holds against my H-1
  scenario: an operation from a different main is still refused (`MainChangedSince`).
  After unlink-all with copies, `before_linking` still offers what each account had; bring
  back saves the copy into a new restore point first.
- **Backup crate.** No call that changes anything takes a source path. Under the game it
  only lists, inspects, takes facts and opens files for reading. `copy_file_fresh` and
  `hash_file` refuse a link on the source (`open_plain_file`), every write goes to a path
  under the run's own folder after an identity check of its parent, and `set_modified`
  opens with no-follow. READ for the whole crate; TESTED that the game folder gained
  nothing outside the deliberately moved folder (N3-6), and that cancel at any point
  leaves an "(unfinished)" folder and deletes nothing.
- **Unix, as far as Linux goes (TESTED L1, L4).** An account folder that is a symlink to
  the main's folder is left out under link, unlink, take over, and a change of main to
  either account, with the main's content unchanged. Links are relative
  (`../100#1/SavedVariables`); a main change and the bring back refusal work. On a Mac
  nothing has been run by me.

---

## 4. The 14 departures

No change from the second pass, except 5: folders holding links are now taken with their
links taken out and recorded, so the condition I set (N-1) is met: **sound**.

---

## 5. Before the owner's first supervised run on one real non-main account

On Windows, with these conditions, nothing in the engine stands in the way:

- [ ] The exhaustive engine suite and `src-tauri/tests/changes.rs` run green on Windows
      from a clean checkout of the commit used (I ran neither).
- [ ] N3-1: either fixed, or the owner checks before the run that the main's keybinds,
      macros and HUD layout are the full set (the first link is the case the guard cannot
      see).
- [ ] The four settings switches (camera, nameplates, chat options, gameplay options) off
      for the first run, until N3-2 and N3-4 are fixed and the merge has been checked on a
      copy of the owner's real `config-cache.wtf` files.
- [ ] "Back up everything" to a plain local folder on another drive or outside the game
      folder (not a network path, N3-5), and confirmed complete, before the run.
- [ ] The rehearsal steps already done on the copy, repeated on a fresh copy of the
      current files, with before-and-after listings compared.
- [ ] One account, not the main, with no links inside its folder; the game closed;
      Battle.net not updating.

**Not ready: macOS.** The engine's tests have never run on Unix; the Unix layer has the
races in N3-9 and the follow in N3-8. Mac stays labelled as not tested with the game.

---

## 6. Experiments (third pass)

| ID | What | Result |
|---|---|---|
| A | N-1: inner link taken out; record garbage, removed, emptied; a link planted in the backup | 0 links in restore points; questions or exclusion each time; re-creation follows the journal |
| M | Merge with BOM, extra space, tab, leading space, lower-case `set`, trailing space, NUL, lone CR, quote, mixed-case duplicates, prefix name, empty main; account-side BOM, tab, 1 MB line; digests | N3-2, N3-3, N3-4; the rest as specified |
| S | Engine merge with must-not-travel names on the main; journal hash; bring back | Nothing forbidden copied; the journal names the written hash; exact bytes back |
| R | Retired switches; target a symlink at plan and after it | No change; refused or stale; outside file untouched |
| C | Reset guard: first link over a full account; boundaries 0, 9, 10, 11 of 20; unasked answer | N3-1; 50 % boundary as documented; the extra answer is ignored |
| D | `before_linking` after a main change and back, after a partial bring back, with a restore point emptied by hand, after unlink-all | As in section 3; N3-10 |
| E | Backup: junction, case, 8.3, `\\?\`, volume-ID and UNC destinations; the folder moved into the game mid-run; a source replaced by a link mid-run; cancel at 0, 1, 3 files | UNC passes (N3-5); mid-run move writes into the game (N3-6); source link stops the run (N3-7); cancels clean |
| L1, L2, L4 (Linux) | Account folder symlinked to the main under every kind; `lock` and journal as symlinks; link, main change, bring back | L1, L4 hold; L2 follows both symlinks (N3-8) |
| X1-X10, B1-B9 | Earlier passes, re-run | All hold, except where the code changed on purpose (B1 now superseded by A) |

The scratch folder is `linkstone-review3` under the system temp folder (Windows) and
`~/lsr3` in WSL; both can be deleted.
