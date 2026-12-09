# Engine review, second pass

Written 2026-12-09 by the same reviewer as `REVIEW-ENGINE.md`. Reviews the repo at `HEAD`
`fffb36b` ("Every engine note, failure cause and recovery step reaches the interface ...").
The working tree was clean.

**How.** Read the changes since `7ae1895` in `linkstone-engine/src` (`steps.rs`,
`plan.rs`, `exec.rs`, `recover.rs`, `history.rs`), `linkstone-core` (`restore.rs`,
`platform/windows.rs` `recreate_dir_link`, `lock_held`, the new `Fs` defaults),
`linkstone-scan/src/history.rs`, `status.rs`, `links.rs`, and `src-tauri` (`core.rs`,
`core/changes.rs`, `guard.rs`, `commands.rs`, `Cargo.toml`). On an export of the commit in a
temp folder: ran `cargo test -p linkstone-engine` (fast suite, all green: 97 tests); re-ran
my ten first-pass experiments (X1 to X10) unchanged; wrote nine new ones (B1 to B9) in a
scratch crate under the system temp folder that uses the engine's own test harness. Every
fixture lived in a temp folder. **Not run:** the exhaustive engine suite
(`LINKSTONE_EXHAUSTIVE=1`), `src-tauri/tests/changes.rs`, and any build of the app itself;
the `changes`-off proof below is from reading.

**Evidence marks.** TESTED: an experiment here showed it. READ: from the code, not run.

**Bottom line.** Every first-pass finding that could damage data is closed, shown by
re-running the experiments that found them. No experiment in either pass lost a byte. The
new surface adds two Medium findings: restore points now hold live links to folders
outside them (N-1), and a wrong main on an install with no journal silently swaps
everyone's settings (N-2). Neither loses data on its own; N-1 can if a user deletes a
restore point with a tool that follows links.

Counts: **High 0, Medium 2, Low 9.**

---

## 1. First-pass findings: closed or not

| Finding | Status | Evidence |
|---|---|---|
| H-1 stale main | **Closed.** `plan.rs` `journal_main` reads the last committed non-sweep header; `survey` adds `Blocker::MainChanged`; `exec` refuses before changing anything; `bring_back` calls `require_main` and refuses an operation older than a main change (`MainChangedSince`); the main's own account is never brought back. | TESTED: X6 with the stale main is now refused (`MainChanged`, `MainIsLink`); with the right main it is correct. X1 bring back after a main change refused. B7: `current_main` matches the disk after a put-back main change, a crash before and after the relocation, and recovery. |
| H-2 main folder swapped mid-run | **Closed for links made after the swap.** `steps.rs` `pinned()` (plain folder, planned identity, fence) before `MakeLink`, at `Verify`, and in `exec.rs` `check_expectations`; the run stops with `main_folder_changed`. Links made *before* the swap follow the main's path, as the author says; the version then shows look-only ("main kept outside"), so the user is told. | TESTED X2 kind 3: no account is linked to the outside folder any more; accounts done before the swap keep the main's path. |
| M-1 destination clash goes look-only | **Closed.** Probe and undo judge `Move` and `Place` by their source; an item that appeared where an old one must go back is moved into the restore point "(appeared during the change)". | TESTED X2 kind 1: no look-only. B4: a file or folder that appears is set aside. A *link* that appears there still ends look-only (N-5). |
| M-2 torn single call | **Closed** in the engine: an empty folder at T is removed (`remove_torn_folder`, empty only), a partial temp is set aside as "unfinished copy". Torn faults added in `tests/review.rs`. `make_mount_point` still returns early without removing the folder when the open after `CreateDirectoryW` fails, but the engine's undo now handles that shape. | TESTED X8, X9: recovery finishes, no look-only. |
| M-3 planning took the lock | **Closed:** `survey` uses `journal::lock_held`. The probe itself can still race (N-7). | READ; B9. |
| M-4 Fix blind to old-script resets | **Closed** with the author's rule (named account, or a `SavedVariables_backup_*` beside an absent or empty folder). | TESTED B5. See N-10. |
| L-1 game checks | Closed: after each account (`exec.rs`), before each account in recovery and before the sweep (`recover.rs`). | READ |
| L-2 sweep by pattern | Closed: the sweep removes a temp-named link only when its stored target equals the one the journal recorded (`recover.rs` `recorded_targets`). | READ |
| L-3 folders before re-plan | Closed (`exec.rs`: plan re-checked before `Store::prepare` when `Linkstone` is absent). | READ |
| L-4 cost | **Open in part:** `Fs::hash_file` and `copy_file_fresh` stream, but the engine still reads whole files in `WriteTemp`, `CopyTree`, `sha_of`, `describe_keeping_links` and `copies` (N-9). | READ |
| L-5 case-sensitive folders | Closed in `survey`. | READ |
| L-6 | Not a bug; unchanged. | — |
| L-7 hidden restore points | Closed: counted in History's stored size (`history.rs`). | READ |
| L-8 `Linkstone` moved mid-run | Closed: `Ctx::linkstone_ok` checks its identity before every restore point move. | READ |

All ten first-pass experiments pass against `fffb36b` (X10: no bad outcome at any of 48
calls times two crash forms, to either end of a chain).

---

## 2. New findings, most severe first

### N-1 (Medium) Restore points now hold live links to other folders

- **What changed.** `describe_keeping_links` and `Store::create_with_links` let a settings
  folder that contains links be moved into a restore point with its links inside. They
  are recorded in `links.json`, but the links themselves are in the restore point,
  pointing at live folders (in B1, another account's outside store with its files). This
  reverses the rule from `FAILURE-MODES.md` section 4: "restore points never contain
  links".
- **Why that matters.** A restore point is the one thing the user is told they may delete
  by hand ("You can delete it yourself", `How to put this back.txt`). Deleting a folder
  that contains a junction with a tool that follows it (older PowerShell builds, some
  cleaners and sync tools, per RESEARCH) deletes the *target's* files: data the restore
  point never held. Backup tools that follow links will also back up the target once per
  restore point. SUSPECTED for specific third-party tools; the mechanism is TESTED in the
  original research (E-series).
- **Gaps found around it (TESTED):**
  - B1 "re-pointed": an inner link inside a restore point re-pointed at the main's folder
    passes bring back's check with no question and comes back into the account's folder
    pointing at the main. `bring_back` uses `Store::check` (sizes: "is it still a link"),
    not `check_with(.., Content)`, which compares the stored target.
  - B4 "folder with a link": an appearing folder that holds a link is set aside into the
    restore point with its link, and is recorded neither in the manifest nor in
    `links.json`, so nothing describes it and `check` cannot see it.
- **Fix.** Restore the invariant, using the core call that now exists: when a folder goes
  into a restore point, remove each inner link through its own handle after recording it
  exactly in `links.json` (kind, stored target, print name), and re-create each one with
  `recreate_dir_link` when the folder comes back. Then a restore point never holds a link,
  and bring back can verify each re-created link exactly. If the author keeps the current
  design instead: use `check_with(.., Content)` for links in bring back and ask when a
  stored target differs, record anything set aside "(appeared during the change)" in a
  manifest, and add a warning to the text file ("this backup contains shared folders;
  delete it with File Explorer only").

### N-2 (Medium) With no journal, a wrong main silently swaps everyone's shared settings

- **Scenario (TESTED B6).** Old-script setup: WoW1 holds the real folder, WoW3 and WoW4
  link to it, WoW2 has its own. No journal yet. The caller names WoW2 as main. The plan has
  no blocker and no question: WoW3 and WoW4 are "re-linked" to WoW2, and WoW1's real folder
  (the settings three accounts used) goes into a restore point and WoW1 is linked to WoW2.
  Afterwards every account runs on WoW2's settings. Nothing is lost (restore point), but
  it is the same damage H-1 described, reached by a different door.
- **Why.** `journal_main` returns `None` without a journal, so any caller main is accepted
  (by design); the engine never compares the caller's main with the account the existing
  links resolve to. Detection proposes the right one (`propose`, `InferredFromLinks`), so
  this needs the user to pick another account, which the design allows (EX-03).
- **Fix.** In `survey`, when no journal names a main and links in the version resolve to
  an account other than the caller's main, add a question ("Your accounts already share
  WoW1's addon settings. Use WoW2's instead? WoW1's will be kept as a backup") that the
  request must answer, as `Winner` is for a main change. This is the condition I set on
  departure 7 in the first pass.

### Low

- **N-3 Exact re-creation of a link whose target changed meaning (TESTED B3).** Bring back
  re-creates an old outside link exactly. If its target has since become a file, the link
  comes back broken and the plan says nothing (`LinkTargetGone` is only set when the
  identity lookup fails, and a file has an identity), so the game silently cannot save that
  account's addon settings. If the outside path now leads into the game (to the main, or to
  another account), the account is silently shared through an outside path. Fix: in
  `bring_back_unit`, say what the target is now and ask when it is not a plain folder, or
  when it resolves inside the version folder or into `Linkstone`.
- **N-4 Bring back of a damaged restore point proceeds silently (TESTED B1).** With
  `links.json` unreadable, missing, or naming another restore point, the check is
  `ManifestDamaged` or complete; `bring_back` sets `any_missing` but still builds and runs
  the unit with no question. The same path takes a restore point whose manifest is from a
  newer Linkstone. Fix: `ManifestDamaged` and `Newer` are a blocker for that account.
- **N-5 A link that appears where the old folder must go back ends look-only (TESTED
  B4).** `undo` for `Move` sets aside only files and folders; a link gives
  `SettingsInTwoPlaces` and recovery stays look-only until it is fixed by hand. The
  attention record gives a person a step to take. Acceptable; listed so it is known.
- **N-6 Two inputs naming one folder by case reach the main's folder (TESTED B8a).** With
  `MAINACCT` as main and `mainacct` also given as an account, linking the alias moved the
  main's real folder into a restore point; the H-2 pin then refused the link and put it
  back. No loss, but only the pin stopped it. Detection cannot produce this from a folder
  listing, but a hand-added folder could. Fix: `survey` refuses two accounts whose folders
  have the same identity. Trailing-dot names (`100#2.`) are distinct folders and were
  handled correctly (B8b).
- **N-7 The lock probe can make a real lock attempt fail (TESTED B9).** In 3,000
  `try_lock` attempts against a thread probing with `lock_held`, 2 were refused: an "another
  window" error for a run that would have been fine. Nothing changes; the user tries
  again. Acceptable.
- **N-8 Detection and engine can disagree about the main (READ).** `linkstone-scan`
  `history.rs` takes `begin.main` from every committed operation, sweeps included; the
  engine's `journal_main` skips sweeps. The app corrects preferences from detection's value
  (`core.rs` `evaluate`) and plans with the engine's (`input_for`). A sweep committed with a
  stale caller main would make the screens and the engine name different mains. Fix: one
  function, used by both.
- **N-9 Streaming not used by the engine (READ).** As L-4: the new streaming calls exist,
  the engine does not call them.
- **N-10 The Fix rule moves a real user's `Blizzard_*` files (TESTED B5).** When the request
  names an account whose folder holds only `Blizzard_*` files, Fix moves it into a restore
  point with the note "reset by a game update". Those files can be the user's own Edit Mode
  and interface choices. Nothing is lost, but the label may be wrong. The code already marks
  which files a client recreates as unverified.
- **N-11 `VerifyLink` accepts any link (READ).** Its second arm returns "fallback" for a link
  with any stored target, even when `RecreateLink` did not fall back. Fix: accept a
  different target only when the step's done record says it fell back.

---

## 3. The `changes`-off build: no write path to a game folder (READ)

- `src-tauri/Cargo.toml`: `default = []`, `changes = []`; `lib.rs`:
  `CHANGES = cfg!(feature = "changes")`.
- `core.rs` `AppCore::new`: the platform every command uses gets `ReadOnlyFs` and
  `ReadOnlyLinks`; `write_platform = CHANGES.then(..)` is `None` when off.
- `guard.rs`: `ReadOnlyFs` refuses `move_exclusive`, `replace_file`, `write_new_file`,
  `append_sync`, `create_dir`, `sync_dir`, `clear_read_only`, `remove_own_file`,
  `remove_own_empty_dir` and `try_lock`. `hash_file` and `copy_file_fresh` are not
  overridden, so they use the trait defaults, which go through the wrapper's own
  `read_file`/`write_new_file` (the write refused). `ReadOnlyLinks` refuses
  `create_dir_link` and `remove_dir_link`; `recreate_dir_link` falls to the trait default,
  which returns `Unsupported` without touching the disk.
- `core/changes.rs`: every changing command goes through `real()`, which returns "not
  available yet" when `CHANGES` is false; `recover_pending` returns at once.
- The only writable `Fs` is `ScopedFs`, limited to the app's own data folder.
  `bindings.rs` writes only in tests.
- Opening folders (`reveal_version_folder`, `open_restore_point`) hands a folder path to
  the shell. Explorer, a separate program the user then drives, is the only thing that
  could change files from there.
- Reads that touch the game folder: `lock_held` opens `Linkstone\lock` for read when it
  exists (never creates it). With Windows' default last-access setting that changes
  nothing.

Conclusion: in the default build, no Linkstone code path can create, change, move or
remove anything in a game folder. Not verified by building and running the app.

---

## 4. Can detection show "Linked" or "Up to date" when the disk says otherwise?

Read `linkstone-scan` `history.rs`, `status.rs`, `links.rs`. Link state comes from the
disk every time (`classify_accounts` by identity against the main's folder); the journal
only decides between "Needs fixing" and "Not linked" for accounts that hold their own
folder, and only through committed, not-put-back units. Copies are compared by hash. I
found no path that shows **Linked** or **Up to date** for an account whose folder does not
reach the main's. Two things worth knowing:

- An account brought back to an old outside link that now leads to the main (B3) shows
  **Linked**. True today, but it depends on a folder outside the game that the screen does
  not mention (N-3 covers the plan side).
- The main used for the screens can differ from the engine's (N-8).

---

## 5. The 14 departures, updated

| # | First-pass verdict | Now |
|---|---|---|
| 1 Park old link, then remove | Sound, sweep condition | **Sound**; condition met (L-2). |
| 2 Copies by move, no replace | Sound | Sound. |
| 3 Copies roll back together | Sound | Sound. |
| 4 Unknown file content goes look-only | Sound, message condition | Sound; attention records now name the file. |
| 5 File-symlink P and folders with links left out | Acceptable | **Changed:** folders with links are now taken, keeping their links. Acceptable only with N-1 fixed. |
| 6 No bring back of a main change | Acceptable once H-1 fixed | **Acceptable** (H-1 closed; older operations refused). |
| 7 No question for a split setup | Acceptable with a review-screen condition | **Still conditional:** N-2. |
| 8 One restore point per unit | Sound | Sound. |
| 9 Bring back takes items out; hidden restore points | Acceptable with conditions | **Acceptable**; hidden ones are counted. |
| 10 "In use" not split | Acceptable only if done before a real install | **Done:** three causes with the program named (`denial::diagnose`). |
| 11 Game starting puts the account back | Sound | Sound. |
| 12 Fix only for accounts the journal knows | Acceptable with M-4 | **Acceptable**; M-4 closed (watch N-10). |
| 13 No copy for adopted accounts | Acceptable | Acceptable. |
| 14 Crashes at call boundaries only | Acceptable, not sufficient | **Acceptable:** torn calls added. |

---

## 6. Experiments (second pass)

| ID | What | Result |
|---|---|---|
| X1-X10 | First-pass experiments, unchanged | All pass; H-1, H-2, M-1, M-2 no longer reproduce |
| B1 | Inner link in a restore point: untouched, re-pointed at the main, removed, replaced by a folder; `links.json` garbage, missing, naming another restore point; then bring back | Removed or replaced: partial-backup question. Re-pointed: brought back silently, pointing at the main (N-1). `links.json` damaged, missing or another's: brought back silently (N-4). Nothing lost; main intact |
| B3 | Old outside link brought back exactly after its target: unchanged, gone, a file, a link to the main, a link to another account | Gone: noted. File: silently broken. Into the game: silently shared through the outside path (N-3) |
| B4 | During put-back, a file, a folder, a folder holding a link, a link to the main, a link outside appears where the old folder goes back | File and folder: set aside. Folder with link: set aside, link unrecorded (N-1). Links: look-only (N-5). Nothing lost |
| B5 | Fix on a folder of only `Blizzard_*` files (named, unnamed), empty with an old-script backup, absent | Named: moved to a restore point as "reset". Empty with backup: linked. Others: left alone |
| B6 | No journal, caller names the wrong main over an old-script setup | Applied with no question; everyone moved onto the wrong main's settings (N-2) |
| B7 | `current_main` after a main change put back, failed at either link, crashed before or after the relocation | Always matches the disk after recovery |
| B8 | Case alias of the main; trailing-dot account | Alias: main's folder moved and put back by the pin (N-6). Trailing dot: handled as its own folder |
| B9 | `lock_held` racing `try_lock` | 2 of 3,000 lock attempts refused (N-7) |

---

## 7. What stands between this and the next two steps

**The supervised rehearsal on a copy of a real settings folder** (a copied `WTF`, on the
same drive, game closed, not the live install): **nothing in the engine blocks it.** Do
first:
- [ ] Run the exhaustive suite once (`LINKSTONE_EXHAUSTIVE=1`) and
      `src-tauri/tests/changes.rs` on Windows, green.
- [ ] Build the app with `changes` on from a clean checkout and confirm it points only at
      the copy.
- [ ] Decide N-1 before the rehearsal if the copy has any links inside a `SavedVariables`
      folder; otherwise the rehearsal will create restore points that hold live links.

**One real non-main account** (with the owner's explicit word for that run):
- [ ] N-1 fixed (preferably: restore points never hold links; inner links removed and
      re-created exactly).
- [ ] N-2 fixed: a question when the chosen main is not where existing links lead.
- [ ] The rehearsal done: link, a simulated game-update reset (empty folders), Fix, change
      main and back, bring back, unlink all, with full before-and-after listings compared
      file by file.
- [ ] Start with one account that is not the main and has no links inside its folder;
      keep a manual copy of the whole `WTF` folder outside the game before the run.
