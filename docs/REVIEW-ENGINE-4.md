# Engine review, fourth pass (confirming)

Written 2026-12-09 by the reviewer of `REVIEW-ENGINE.md` to `REVIEW-ENGINE-3.md`. A
confirming pass on the fixes to the third review, at commit `f6e6e41`, exported to a temp
folder; the working tree was ignored.

**How.** Re-ran my third-pass experiments against the export and added new ones
(`fourth.rs`, in a scratch crate under the system temp folder, and the same file in this
PC's Ubuntu under the WSL home with fixtures in `/tmp`), plus two app-level experiments
appended to a scratch copy of the export's `src-tauri/tests/changes.rs`. Suites run from
the export, all green: the engine's suite on Windows, the app's `changes` tests on
Windows, and the engine and backup suites on Ubuntu (section 5). Not run: the exhaustive
engine suite, anything on a Mac.

**Evidence marks.** TESTED: shown by an experiment here (W: Windows, L: Ubuntu). READ: from
the code.

## 1. The third-pass findings

| Finding | Now | Evidence |
|---|---|---|
| N3-1 wiped main on a first copy (Medium) | **Closed.** The first-copy guard asks `MainHasFarLess` and leaves out only the accounts that trip; settings ask `SettingsMissingOnMain`. | TESTED W, L: the 2-against-200 first link asks, and the account keeps its 200 binds. In a mixed set (200, 3, 19 and 20 binds against 2), only the 200 is held back (19 is below the floor of 20). It still asks with an answer given only for macros and HUD layout; after a lost journal through Link and Update; with one account copied and one never; after a change of main to a main with 2 binds, through Update and Link; and after unlink-all then link again (asked as `MainLooksReset`). Settings with an empty, missing or unrelated main file ask per group. Residual: see L4-1. |
| N3-2 loosely written main line counted as absent | **Closed.** | TESTED W, L: BOM, two spaces, tab, leading space, lower-case `set`, CR CR LF: each name is skipped as malformed on the main; the account's value stays. |
| N3-3 the account side | **Closed.** | TESTED W: an account BOM or `CAMERAVIEW` spelling is never doubled; the account's spelling is kept. |
| N3-4 unsafe values and the read-back | **Closed.** | TESTED W, L: a lone CR, a quote closing the value early, a form feed, DEL: skipped as unsafe; a strict line plus a tolerant duplicate is skipped; `Set AllowDangerousScripts` on the main is never written; a forbidden name already on the account stays as it was and none is added. In 14 main variants and 3 account variants no must-not-travel name was written and the read-back never had to refuse. I found no route past `composed_ok`: every new line must be a strict setting for a chosen name with a safe value, a forbidden name is refused read strictly or loosely, and the line count must match. High bytes and an empty value are written as they are (both legitimate). |
| N3-5 UNC destination | **Closed.** | TESTED W: `\\localhost\C$\`, `\\127.0.0.1\C$\`, `\\?\UNC\localhost\C$\` and `\\<computer name>\C$\` forms are all refused as inside the game; on Ubuntu a symlink into the game is refused. |
| N3-6 unfinished folder moved into the game | **Closed.** | TESTED W, L: the run stops ("moved away while it was being written") with nothing written after the move (1 file copied; the 5 entries in the moved folder are those made before it). |
| N3-7 a source link stops the whole backup | Not re-tested (robustness only). | |
| N3-8 own files opened through a link | **Closed** for the engine on both platforms. | TESTED W, L: a link at `Linkstone/lock` or `Linkstone/journal.jsonl` is refused ("a folder on the path is a link"); the outside file is neither created nor appended to. The app's preference files: READ (`5711c9c`), not tested. |
| N3-9 Unix races | **Partly closed** (READ). `fchmod`/`fchflags` through a no-follow descriptor; the link's device and inode are re-checked just before `unlinkat`; recovery removes a fallback move's second name (and the engine suite has a test for it). The window between the re-check and `unlinkat` remains, as the code says; Unix has no call that removes a name only if it is a given inode. Needs a concurrent actor. | READ `unix.rs`. |
| N3-10 `before_linking` without reasons | **Closed.** | TESTED W, L: an account whose backup was partly emptied by hand is listed in `not_offered` with `BackupPartial { have: 5, total: 6 }`. |
| N3-11 close guard | **Closed** (READ): `Waiting` and `Holding` states; held only once an account starts; recovery covered. | READ `close_guard.rs`, `core/changes.rs`. |
| N3-12 unlinked by choice per user | **Closed** (READ): `unlinkedByChoice` comes from the install's history (latest done entry for the account is an unlink and it is not linked now). | READ `core.rs`. |
| N3-13 old outside link now into the game | **Closed.** | TESTED W, L: `OldLinkLeadsIntoGame` is asked, and the plan cannot apply unanswered. A link whose path now resolves to the main itself is accepted without a question, by design. On Ubuntu the plan also notes `LinkTargetNotAFolder` for a target that is a link to a folder (L4-4). |
| `links.json` removed (`f1354a6`) | **Confirmed:** no code reads or writes a file of that name; the engine reads `links-taken-out.json` only. Two comments still name `links.json` (`plan.rs` near the `LinkRecordDamaged` check, `steps.rs` near `write_links_taken_out`). | READ (search of the export). |

## 2. New findings

None could lose data. Each would leave the old state in a restore point.

- **L4-1 (Low) Small sets fall under the floors (TESTED W, L).** A main with 2 binds still
  replaces an account's 19 binds (floor 20) and 3 binds; a main with no macros replaces
  an account's 2 macros (floor 3), with no question. The floors are deliberate (small
  files never trip the guard), but a player with few custom binds or macros loses them
  silently on a wiped main. Whether `bindings-cache.wtf` holds every binding or only
  changed ones is not documented (UNVERIFIED); if only changed ones, 19 is a real
  player's whole set. Fix: when the main has none at all (0 binds, 0 macros), ask whatever
  the account holds.
- **L4-2 (Low) A stale plan is rebuilt under the same id with the old answers, and the next
  apply of that id runs it (TESTED W, see section 5).** After "something changed on disk",
  `apply_plan` stores a fresh plan built from the same request, answers included
  (`replace_shared`, `copy_reset_main`, `take_over`, `skip_read_only`), under the same plan
  id. A second `apply_plan(plan_id)` runs it with no new `build_plan`. Every answer stays
  bound to the request it was given for, but the user did not see the plan that runs. Fix:
  give the rebuilt plan a new id (the old id then answers "this plan has expired"), so
  running it always goes through a review the interface has shown.
- **L4-3 (Low) `skipReadOnly` is an opt-out list (TESTED W, see section 5).** A build
  request carrying `skipReadOnly: []` on its first call, before the question was ever
  shown, answers "replace" for every read-only file; the user's deliberately locked
  keybinds are replaced (kept in a restore point). The interface sends the list only after
  the question, but the contract's safe default depends on the client. Fix: make it an
  opt-in list of the accounts to replace, so an empty or absent list means "skip".
- **L4-4 (Low) On Unix, `LinkTargetNotAFolder` is noted for a target that is a link to a
  folder (TESTED L, N3-13 case).** A wrong note, not a wrong action. Fix: follow the
  target before judging it.
- **L4-5 (Low) Undo answers are booleans for a whole request (READ).** `undo` and
  `preview_undo` each rebuild the plan from the answers and accounts given in that call;
  `accept_partial` and `accept_changed_links` are not tied to the counts or accounts shown.
  A preview for one account followed by an undo for two with `acceptPartial: true` accepts
  a partial backup for the second, unseen. Bring back always saves the present state
  first, so nothing is lost. Fix: carry the previewed `have/total` and account list into
  the undo and refuse when they differ.

**Requests and answers, as asked (READ plus the two experiments).** No engine answer
defaults to "yes": every `Answers` field defaults to false or empty, and the app maps only
fields the request carries (`replace_shared` from `replaceShared`, `accept_*` from the undo
call, `copy_reset_main` from `copyResetMain`). A blocking question still open refuses the
run by name (`unanswered_error`, checked in both `apply_plan` and `undo`). A plan's answers
are bound to its id through the cached request, and the engine's own `exec` re-plans from
that request and compares the basis (which includes the request). The two weak points are
L4-2 and L4-3, and L4-5 for undo.

## 3. Counts

**High 0, Medium 0, Low 5** (new), plus the N3-9 residual.

## 4. Verdict and the switches

On Windows, nothing in the engine stands between this commit and the owner's first
supervised run on one real non-main account. Conditions:
- [x] The app's `changes` tests green from this commit (section 5); re-run if the commit
      used for the run is a different one.
- [ ] Back up everything first to a plain local folder.
- [ ] One non-main account, no links inside its folder, game closed, Battle.net idle.
- [ ] The interface creates a new review before running a rebuilt plan (L4-2): either
      fixed, or the owner builds the plan again after any "something changed" message
      rather than pressing the button again.

**The four game-option switches (camera, nameplates, chat options, gameplay options)** may
be offered, **off by default**. The merge resisted every form I tried, never wrote a
must-not-travel name, refuses anything it cannot read back, and bring back restores exact
bytes (third pass). The guard asks when the main holds none of a group. What remains
unverified is game-side (how the client reads an edited `config-cache.wtf` and whether the
server sync keeps it). That is a reason to keep them off by default and to try them on the
rehearsal copy first, not a reason to hide them.

**macOS** is not part of this verdict: nothing has run on a Mac.

## 5. Suites and app experiments

| Run | Result |
|---|---|
| `cargo test -p linkstone-engine`, Windows | 158 passed, 0 failed |
| `cargo test -p linkstone-app --features changes --test changes`, Windows | the project's 49 passed, plus my 2 below |
| `cargo test -p linkstone-engine -p linkstone-backup`, Ubuntu | 196 passed, 0 failed, 1 ignored |
| `fourth.rs`, Windows and Ubuntu | as in sections 1 and 2 |

App experiments (scratch copy of `src-tauri/tests/changes.rs`, Windows):
- **Stale plan:** link with `replaceShared: true`; a file is added to the shared folder
  after the review. The first `apply_plan` is refused ("something changed on disk"); a
  second `apply_plan` with the same id runs with no new build and links 2 accounts (L4-2).
- **`skipReadOnly: []` on the first build:** no question is returned, and the read-only
  keybinds file is replaced (L4-3).
