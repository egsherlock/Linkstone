# Engine review against FAILURE-MODES.md

Written 2026-12-09 by the risk owner who wrote `FAILURE-MODES.md`. Independent review of
the committed engine (commit `7ae1895`, "Rust engine: plans a change ..."). Uncommitted
core work that was in progress in the working tree during the review (links inside restore
points, `recreate_dir_link`, an in-use probe) was **not** reviewed; see N-9.

**How.** Read line by line: `linkstone-core` `platform/windows.rs`, `platform/mod.rs`,
`classify.rs`, `journal.rs`, `restore.rs`, `walk.rs`; all of `linkstone-engine/src`
(`steps.rs`, `runner.rs`, `exec.rs`, `recover.rs`, `plan.rs`, `fence.rs`, `history.rs`,
`records.rs`, `game.rs`); the engine tests, the test kit and the shared harness. Ran
`cargo test -p linkstone-core -p linkstone-testkit` on an export of the commit: all pass.
The 15-minute engine suite was not run. Wrote ten adversarial experiments (X1 to X10) in
a scratch crate under the system temp folder that depends on an export of the commit by
path and reuses the engine's own test harness; every fixture lived in a temp folder.

**Evidence marks.** TESTED: an experiment here showed it. READ: from the code, not run.
SUSPECTED: plausible from the code, not shown.

**Bottom line.** No path was found that deletes or overwrites the content of a settings
folder or a copied file: every experiment, including two engines racing with the lock
disabled, kept every byte somewhere (`assert_nothing_lost` held throughout). The original
worst case (an account folder that is a link to the main's folder, EX-09) is refused under
every request kind (TESTED X1). Two findings can still **damage** a user's setup without
losing bytes: everyone's shared settings silently swapped for one account's old ones (H-1),
and accounts linked to a folder outside the game (H-2). Three findings leave a version
stuck in look-only for good after a plausible event (M-1 to M-3).

Counts: **High 2, Medium 4, Low 8.**

---

## 1. Findings, most severe first

### H-1 The engine trusts the caller's idea of the main; a stale main makes "bring back" swap everyone's settings

- **Scenario (TESTED X6).** Link all accounts (op 1: each account's own settings go into
  a restore point). Change the main from WoW1 to WoW2 (op 2: the shared folder moves to
  WoW2). The main recorded by the app is not updated (preferences write failed, the app
  closed between the run and the save, or the change was made by another Windows user,
  whose preferences are separate). Bring back op 1. The plan applies with no blocker:
  WoW2's real folder, which every account now uses, is moved into a new restore point and
  WoW2's old pre-sharing settings are put in its place. Every account now silently runs on
  WoW2's months-old addon settings. Result printed: "account 2 still holds the shared
  settings = false; account 1 resolves to account 2 = true". With the main recorded
  correctly the same bring back leaves WoW2 alone ("NotIncluded") and is correct.
- **Why.** `VersionInput::main` comes from app preferences (`src-tauri/src/core.rs`), not
  from the install; the journal's `begin` header records the main after every operation
  (`OpHeader.main_path`) but nothing reads it back. `Builder::bring_back` (`plan.rs`) never
  calls `require_main`, so it does not notice that the caller's main is now a link. This
  also contradicts A-05 and DECISIONS 3 ("state lives with the install so it survives a
  different user"): the most important piece of state, which account is the main, does
  not.
- **Fix.** The engine derives the main from the last committed operation header that names
  one, and the plan gets a blocker when the caller's main disagrees with it or with the
  disk (the caller's main is a link, another account holds the only real folder that
  others resolve to). `bring_back` calls `require_main` like every other kind. The app
  takes the main from the engine after a run, not from its own record. Add a test: change
  main, keep the old main in `VersionInput`, plan every request kind.

### H-2 The main's folder is checked at plan time only; accounts can be linked to whatever it has become, including a folder outside the game

- **Scenario (TESTED X2, kind 3).** During a run, between two accounts, the main's
  `SavedVariables` is replaced by a link to a folder outside the game (another tool, a
  sync client or a user moving it). Exec carries on and reports success: every later
  account is linked to the outside folder; the stored target is the outside path. With
  the swap before the second account, all three accounts were linked outside and the run
  reported three accounts done.
- **Why.** `Step::MakeLink` (`steps.rs`) passes `Target::Rel(<main P>)` to
  `create_dir_link`, which follows every link to the final path and stores that
  (`windows.rs` `create_dir_link`, by design for FS-06). `Step::Verify` then compares
  identity of P with identity of the target, both followed, so it passes.
  `check_expectations` (`exec.rs`) re-checks only the identities of things being moved,
  never the link target. EX-08 ("never link others to the main's target") and the fence's
  promise that nothing escapes the version folder are both broken by a change the plan
  never saw. The same gap lets a different real folder that appears at the main's path be
  linked to without notice.
- **Fix.** Put the main's planned identity in `MakeLink`/`Verify` (and in the unit basis),
  and before `MakeLink` and in `Verify` require, without following, that the target is a
  plain directory with exactly that identity and that its final path lies inside the
  version folder (through the fence). `create_dir_link` should refuse a target that is
  itself a reparse point unless the caller asks for it (bring back of an old outside link
  is the one case). Add X2 to the suite.

### M-1 A real "already exists" (or any failure that leaves the destination occupied) turns a clean roll-back into permanent look-only

- **Scenario (TESTED X2, kind 1).** An account with no `SavedVariables` (K0) is planned for
  linking; before its turn the folder appears (the user started and quit the game in
  between, or another tool created it). `Place` (rename T onto P) fails with 183, which is
  correct and overwrites nothing. The runner then tries to undo `Place`, finds "T is our
  link, P is a real folder", which matches no arm of `undo` (`steps.rs` `Step::Place`), and
  returns `Unknown`: the unit is Stuck, the version goes look-only, and recovery hits the
  same `Unknown` on every start, so it stays look-only until someone fixes the folders by
  hand. Seen at four different points of the run.
- **Why.** `undo` judges only from disk shapes. For the step that has just failed live, the
  platform call's own error already proves it did not happen (`MoveFileExW` without
  replace never moves on 183). The crash suite injects `AlreadyExists` at every call but the
  injected error leaves no real item at the destination, so it cannot see this.
- **Fix.** In `Runner::advance`, when `steps::run` returns `Failed` for step i, record that
  step i did not happen and start putting back from i-1. In `undo` for `Place` and `Move`,
  treat "the source still holds the expected item" as not done whatever is at the
  destination (the destination is never ours to touch). Add a test that creates the
  destination for real.

### M-2 A power cut inside one platform call leaves a state recovery never accepts

- **Scenario (TESTED X8, X9).** (a) A power cut between `CreateDirectoryW` and
  `FSCTL_SET_REPARSE_POINT` in `make_mount_point` leaves an empty real folder at T. Recovery
  says "T is not a link", Stuck, look-only for good, and every later plan shows "recovery
  needed". The same state arises without a power cut when `open_raw` fails with 5 right
  after `CreateDirectoryW` (antivirus): the function returns early without removing the
  folder, the retry then fails with 183, and the undo finds a real folder. (b) A power cut
  in `write_new_file` leaves a partly written temp file; recovery says "not the temp file
  Linkstone wrote" (its hash does not match the main's), Stuck, look-only for good.
- **Why.** The crash model (test kit) stops at call boundaries only (departure 14), so a
  half-done single call is never produced; `undo` for `MakeLink` and `WriteTemp` accepts
  only the finished shapes.
- **Fix.** In `make_mount_point`, open the new folder with `DELETE` before anything else can
  fail and delete it through that handle on every failure path. In `undo`, accept at the
  step's own unique temp name (it carries the operation ID and creation never reuses a
  name, A-04): an empty plain folder (remove it with `remove_own_empty_dir`, which fails on
  content) and a file of any content (move it into the restore point as "Unfinished copy";
  never delete it). Add both shapes to the test kit as "torn call" faults.

### M-3 The lock is the only thing keeping the journal sound; planning briefly takes it

- **Scenario (TESTED X7).** Two engines on one install with `try_lock` disabled: no byte was
  lost and the main was never touched in 12 rounds, but every round that ran two writers to
  the end left the journal with non-increasing sequence numbers (recovery: "history
  damaged", look-only) and a leftover temp link. So I-6 is load-bearing for availability,
  not for content. Separately, `survey` (`plan.rs`) probes the lock with `try_lock`, which
  takes it for an instant; a second window's `exec` at that instant fails with "another
  window" (documented in `platform/mod.rs`).
- **Fix.** Keep both the single-instance plugin and the lock; add a test that a second
  `Journal::open` while one is held is refused, on the real platform. Use `lock_held`
  (which never takes the lock) in `survey` instead of `try_lock`.

### M-4 "Fix" cannot see an account that was linked before the journal existed or after it was lost

- **Scenario (READ).** Departure 12: `Fix` touches K0, K2, K1 and K7 only when
  `linked_before` (committed `Place`/`Adopt` in the journal) says so. An old-script setup
  that a game update reset before Linkstone ever ran, or any setup after the `Linkstone`
  folder was deleted (CR-04), shows "nothing to fix" while the game silently fails to save
  that account's addon settings (EX-05). Safe, but the user is told everything is fine.
- **Fix.** Treat "empty real folder with `SavedVariables_backup_*` beside it" (old-script
  pattern) as linked before; when the journal is missing, the review screen should offer
  Link (which acts on every kind) rather than Fix.

### Low

- **L-1 I-9 is half done.** `exec` checks the game before each account and right before
  the pivot (`runner.rs` `advance`), never after an account; recovery checks once at the
  start and then runs forward steps with no game check (`advance(..., None, ...)`); the
  start-up sweep (`recover.rs` `sweep`) has no game check at all. Low because the sweep
  touches only Linkstone-named items. Fix: pass the game check into recovery's forward
  steps and the sweep.
- **L-2 The sweep removes temp-named links by what they point at now**, not by the target
  the journal recorded for that operation (`recover.rs` `sweep`, author's own concern). A
  link only matches by Linkstone's naming pattern, so a foreign one is very unlikely, and
  its target is written into the sweep's restore point. Fix: when the operation is in the
  journal, require the stored target its `Park` or `MakeLink` record holds.
- **L-3 Exec creates the `Linkstone` folders before re-checking the plan**
  (`exec.rs`: `store.prepare` runs before the rebuild and the basis comparison). Own empty
  folders only, unjournalled. Fix: prepare after the rebuilt plan is accepted.
- **L-4 Cost on large addon folders is unmeasured.** Every K1 account and the main are read
  and hashed while planning (`describe`, `kind_notes`), again inside `exec`'s re-plan, and
  every file's hash is written into the unit record. On a 120 MB, 500-file main this is
  probably seconds, but it is not measured and memory holds whole files (`read_file`).
  Fix: measure on a large fixture; hash once per run and pass it down.
- **L-5 The engine does not refuse a case-sensitive account folder itself** (EX-25 is only
  in `linkstone-scan/src/links.rs`). The engine works on the exact name, so the risk is
  confusion, not loss. Fix: check in `survey`.
- **L-6 A swapped account folder mid-run goes look-only** (TESTED X2 kind 0 at one point):
  the account folder became a link to the main's folder after the link was made at T; the
  fence refused, the undo found no expected shape, Stuck. Correct ("never guess") and
  the main was untouched; listed only so it is not mistaken for a bug.
- **L-7 Restore points left by rolled-back units are on disk but hidden** (departure 9).
  Fix: count them in History's "size of what is stored" so space is never unexplained.
- **L-8 Moving the `Linkstone` folder is impossible mid-run on Windows** because the lock
  file is open with no sharing (TESTED X3/X4: the rename failed with 5). Good, but it is
  Windows behaviour: on macOS a held `flock` does not stop a rename, so the Mac platform
  needs its own check before each restore point move.

---

## 2. The 14 departures

| # | Departure | Verdict |
|---|---|---|
| 1 | Old link parked beside P, new link placed and verified, then the old one removed | **Sound.** Better than the spec: a broken link cannot be rebuilt for roll-back, and the park is a same-folder rename of the link object (`MoveFileExW` does not follow). Condition: the sweep must verify a parked link against its journal record (L-2). |
| 2 | Copies: move old target into the restore point, move verified temp into place; `replace_file` never used | **Sound.** Nothing is ever replaced; a name clash fails. The target is briefly absent between the two moves, which recovery handles. |
| 3 | An account's file copies roll back together unless all finished | **Sound.** Simpler and stricter than per-file commit. |
| 4 | A copied file matching neither old nor new content sends the version look-only | **Sound.** Never restoring over unknown content is right. Condition: the message must say which file and that nothing was lost. |
| 5 | File-symlink P and real folders containing links left out as not included | **Acceptable** for version 1: nothing is touched. The in-flight change that keeps links inside restore points reverses the invariant "restore points never contain links" and needs its own review (N-9). |
| 6 | Change main has no bring back; the user changes the main back | **Acceptable with a condition:** H-1 must be fixed first, because after a main change "bring back" of earlier operations depends on the main being known correctly. |
| 7 | No question for a missing main or a split setup; linking re-points the others and backs up the other real folder | **Acceptable with a condition:** the review screen must say, for the other real folder, that it is the settings N other accounts use now (DESIGN's per-account "will lose" line is not enough). Missing main as a blocker is right. |
| 8 | One restore point per account unit, one per main change | **Sound.** |
| 9 | Bring back moves items out of the old restore point; rolled-back units' restore points stay hidden | **Acceptable.** Condition: History says "moved back on <date>" rather than "partly missing" for items bring back took, and counts hidden ones (L-7). |
| 10 | "In use" not split by cause yet | **Acceptable before release only if** it lands before any real install: users will otherwise be told to close programs when the real cause is permissions (PM-01). |
| 11 | Game starting right before the link puts that account back, no automatic retry | **Sound.** |
| 12 | Fix touches empty, absent or real folders only if the journal shows the account was linked | **Acceptable with a condition:** M-4. |
| 13 | Adopted accounts get no "copy of the shared settings" at bring back | **Acceptable:** "Unlink all" gives the copy. History should say so for adopted entries. |
| 14 | Crashes simulated at every `Fs` call; recovery crashes sampled at about 16 points | **Acceptable as the main suite, not sufficient:** it cannot produce a half-done call (M-2) or a real destination clash (M-1). X10 below ran every exec crash point for a chained main change with no bad outcome, which supports the sampling. |

The author's own risk list: "chain case untested in change main" is now covered by X10
(no bad outcome at any of 48 calls times two crash forms, either end of the chain). The
others are confirmed open: detection reading rolled-back units (not reviewed, scan crate),
recovery-crash coverage (departure 14), cost (L-4), old-script account reset by a game
update (M-4), sweep by pattern (L-2).

---

## 3. Invariants and mandatory amendments: where each is enforced

| Rule | Where | State |
|---|---|---|
| I-1 identity by handle | `windows.rs` `handle_identity` (128-bit `FILE_ID_INFO`); `classify.rs`; `steps.rs` `Move` (identity at `from` before every move), `Verify`; `exec.rs` `check_expectations`; `fence.rs` | Enforced for everything moved. **Not** for link targets (H-2). |
| I-2 every component real | `plan.rs` `survey` (`require_real_components` for `WTF\Account` and each account folder); `fence.rs` `check` on every path a step changes; `restore.rs` `Store::prepare` | Enforced. TESTED X1 (every kind), X2 kind 0, X3. |
| I-3 classify, then act | `survey` + `classify`; `exec` re-plans under the lock and compares a basis hash; `check_expectations` per unit | Enforced for moved items; K0 targets and link targets are not re-checked per unit (M-1, H-2). |
| I-4 write-ahead journal | `runner.rs` `advance`: intent, action, done; `journal.rs` `append_sync` with `sync_all` | Enforced. Exception: `Store::prepare` folders (L-3). |
| I-5 build beside, rename in | `MakeLink` at T then `Place`; `WriteTemp` then `Move Install`; `CopyTree` at T | Enforced; T can be left as an empty folder (M-2). |
| I-6 one writer | `Journal::open` (`try_lock`, no sharing) held for exec and recovery | Enforced; load-bearing (M-3). |
| I-7 remove a verified link through its handle | `windows.rs` `remove_dir_link`: one handle, reparse attribute, tag, volume root, stored target, read-only cleared on the link | Enforced. The sweep's expected target comes from disk, not the journal (L-2). |
| I-8 never write in place | `write_new_file` (`create_new`); moves never replace | Enforced. |
| I-9 game before and after each account | `exec` before each unit and at the pivot | Partial (L-1). |
| I-10 `\\?\` everywhere | `windows.rs` `verbatim_units`, every call | Enforced; refuses `.`/`..` and relative paths. |
| I-11 only own items deleted | `remove_own_file` and `remove_own_empty_dir` check identity; `make_mount_point` deletes its own new folder | Enforced, except the early return in `make_mount_point` (M-2). |
| A-01 platform settled | DECISIONS 1, workspace | Done. |
| A-02 identity and walk | as I-1, I-2 | Done except H-2. |
| A-03 K0-K9 | `classify.rs` | Done; K4 is tested before K3 so a chain is seen. |
| A-04 build beside | as I-5; `create_dir_link` fails on an existing name | Done. TESTED X7: a raced T name fails rather than carrying on. |
| A-05 state with the install | journal, lock, restore points in `<version>\Linkstone` | Done, except the main itself, kept in app preferences (H-1). |
| A-06 link removal | as I-7 | Done. |
| A-07 journal format and recovery rule | `journal.rs` (v, seq, crc, torn tail acknowledged, newer refused); `runner.rs` `reconcile` (put back before the pivot, finish after) | Done. |
| A-08 lossless paths | `model.rs` `EncodedPath` (UTF-16 units in the journal) | Done. |
| A-09 bring back as a forward operation | `plan.rs` `bring_back` (current state saved first) | Done; order-independent (existing test); H-1 applies. |
| A-10 "in use" split | `exec.rs` `classify_failure` maps all to in use | Not done (departure 10). |
| A-11 change main | `plan.rs` `change_main` (MC-01, MC-02, MC-03, MC-04; MC-05 as a blocker) | Done. TESTED X5, X10. |
| A-12 defaults never undo sharing | the engine never undoes sharing on its own; inclusion defaults live in the scan crate | Not reviewed in the scan crate. |

---

## 4. Cases from FAILURE-MODES with no engine test

- H-1 and H-2 scenarios (stale main; main replaced mid-run) and M-1 (a real destination
  clash) and M-2 (half-done single call).
- EX-22 settings folder renamed (`WTF_old`) is tested in the scan crate only, not through
  plan and exec.
- EX-24 links from an older install into this main, before and after a main change.
- EX-25 case-sensitive account folder through the engine (L-5).
- CP-03 target newer than the main's (`Note::NewerThanMain` never asserted).
- CP-07 characters with their own keybinds (`Note::CharactersKeepOwn` never asserted).
- CP-11 target file is a file symbolic link (`TargetNotAFile`), CP-13 copies changed back.
- `Note::BackupMissing` in bring back (a single file missing from a restore point).
- PM-04 to PM-07 (Program Files ACLs, other Windows user, elevation, Controlled Folder
  Access): none can run in the fake tree; PM-06's decision code is untested in the engine.
- LK-02 game starting after an account (only "before the next" and "right before the
  link" are tested).
- FS-02 ReFS self-test; FS-04 removable drive; FS-15 volume serial change.
- MA-01 different Battle.net login, MA-05 last-played (scan crate, not reviewed).
- CR-08 shutdown during a step.
- Recovery crashes at every point (sampled only, departure 14).

---

## 5. Experiments (scratch crate under the system temp folder; export of the commit)

| ID | What | Result |
|---|---|---|
| X1 | Account folder linked to the main's folder, with a K3, a K1 and a K5 account, under link, link naming only that account, fix, update, unlink all, take over, change main to it, change main to another, then bring back of every operation | Refused or left out every time; main content identical; nothing lost |
| X2 | A hooked game check changes the disk at each of the first 8 checks of a link run: account folder becomes a link to the main's; an absent P appears with data; a real P becomes a link to the main's P; the main's P becomes a link outside | Nothing lost and main content intact in all 32 runs. Kind 3: accounts linked outside and reported done (H-2). Kind 1: four runs stuck look-only (M-1). Kind 0: one run stuck (L-6) |
| X3/X4 | `restore-points` or `Linkstone` replaced by a link before planning and mid-run | Refused before; mid-run `restore-points`: accounts put back, decoy untouched; mid-run `Linkstone`: cannot be moved while the lock is held (L-8) |
| X5 | Main change crashed before and after the main's folder moved; plan before recovery; recovery while the game "runs" and the user gives up; recovery again | Plan blocked ("recovery needed"); recovery cancelled cleanly, then put back (before) or finished (after); content intact |
| X6 | Bring back after a main change, main recorded correctly and stale | Correct: new main left alone. Stale: shared settings replaced by the new main's old own (H-1) |
| X7 | Two engines at once with the lock disabled, link and unlink all, 12 rounds | Nothing lost, main intact; journal damaged and temp leftovers whenever both ran (M-3) |
| X8 | Empty real folder at T after a crash at link creation | Recovery look-only, permanently (M-2) |
| X9 | Partly written temp copy after a crash in the write | Recovery look-only, permanently (M-2) |
| X10 | Main change with a chain (C to B to main), to B and to C, crash before and after each of 48 calls, then recover | No bad outcome: nothing lost, every account reaches one main |

---

## 6. Before this touches a real install

- [ ] H-1 fixed: the engine knows the main from the install, and every request kind,
      bring back included, refuses when the caller's main disagrees.
- [ ] H-2 fixed: link targets pinned by identity, plain-folder and inside-the-version
      checks at link time and at verify.
- [ ] M-1 and M-2 fixed, with real-destination and torn-call tests in the suite, so no
      plausible event leaves a version look-only for good.
- [ ] A way out of look-only that a non-technical user can follow (Copy report plus a
      written recovery step), since look-only is the designed answer to the unknown.
- [ ] "In use" split by cause (departure 10).
- [ ] The full engine suite and the X-experiments run green on Windows in CI; the in-flight
      core work (links inside restore points) reviewed on its own.
- [ ] One supervised run on a copy of a real `WTF` folder on the same drive (not the live
      one) with the game closed: link, game patch simulation (empty folders), fix, change
      main, bring back, unlink all, with `assert_nothing_lost`-style before and after
      listings.
- [ ] Then, with the owner's explicit word for that run, one real install, starting with
      a single non-main account.
