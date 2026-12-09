# Linkstone decisions

A dated log of what was decided and why. Newest decisions override older ones and any
other doc. The owner sets the direction; the overseeing session acts as architect and
fills in the detail. Everything here stands until the owner overturns it. Entries marked
"reconciled" were choices made while making the docs agree.

## 2026-12-08

- **Name: Linkstone.** A private repo was created under that name.
- **Design agreed after an independent review** (`DESIGN.md`): one question per screen, at
  most one main button, safe defaults, plain words ("main", "other accounts", "share"),
  no technical terms on normal screens. Reason: the users are gamers, not technical, and
  will not read a manual.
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
  2026-12-09.)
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
   cannot save that account's addon settings at all.
8. **Test-version markers:** a small colour-coded corner flag in capitals ("PTR", "BETA",
   "ALPHA", "TEST") drawn by the app on the shared icon, and the same word as a chip
   beside the version's name wherever a name is shown. The icon file is never edited.
   Reason: the owner asked for an on-icon marker (and may still switch style). Trade-off:
   Blizzard's trademark guidelines forbid altering a logo beyond resizing, so before any
   public release this is reviewed and may fall back to the chip only.
9. **Where icons appear:** the version list, each version's status card header, the setup
   and review headers, History lines. The app's own window and taskbar icon is Linkstone's
   own mark (not designed yet), never a game icon.
10. **macOS:** built for from day one behind the same platform interface, tested in CI,
    released later; Windows ships first. Labelled "Mac: preview, not tested with the game"
    until a Mac owner has run the `MAC.md` checklist and a link has survived one game
    patch. A Mac release needs Apple Developer ID signing and notarization, which costs
    money: not decided. The top Mac risk: unproven that the Mac client saves addon
    settings through a symlinked folder.
11. **Version icons are bundled, unaltered, under `src/assets/version-icons/`.** Reason:
    the content security policy allows no remote content, and the app must work offline.
12. **The app identifier is not decided:** `<app-id>` everywhere until it is.
13. **Local build needs:** Microsoft C++ Build Tools (MSVC compiler and a Windows SDK) and
    rustup. Not installed on the owner's PC; the owner's permission is needed first. The
    web UI builds and runs in a browser against the mock backend without them.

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
  `junction` crate's `delete` or a plain `remove_dir`.
- **Do not rely on std's `is_symlink()` for junctions** (FAILURE-MODES section 7), over
  `ARCHITECTURE.md`'s "std reports junctions as symlinks".
- **Journal states and recovery rules are FAILURE-MODES section 4's** intent/done records,
  replacing `ARCHITECTURE.md`'s simpler state list.
- **Restore point folder names** `<yyyymmdd-hhmmss>-<random>`; ordering by journal
  sequence number, never by time.
- **App data folder** is Tauri's `%LOCALAPPDATA%\<app-id>\` (and the macOS equivalent),
  not `%LOCALAPPDATA%\Linkstone\`.
- **Fonts:** bundled Inter with the system UI font as fallback on both platforms, over
  `MAC.md`'s "system fonts".
- **User-facing word "Battle.net login"**, not "Battle.net account", because "account"
  already means each licence in the app.
- **Both Retail test realms show "PTR"**; their names tell them apart.
- **The update notice checks at Windows sign-in** (a per-user start entry, check-only,
  no window), registered only while the setting is on (`ARCHITECTURE.md` 6.8).
- **"Back up everything now" asks where to save**, through a save dialog opened by Rust;
  the path never passes through the UI.
- **Retail alpha (`wowdev`, `_alpha_`)** added to the version table from instawow's list,
  so the ALPHA flag has a version to apply to; its exe is unverified.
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
  Progress gained a `blockedByBattleNet` event and a `puttingBack` step; `ApplyResult`
  gained `refused` and `notes`.
- **Wording the UI had to invent** is marked "not in DESIGN.md" in `src/text/en.ts` (undo
  confirmation, History line names, a few Settings hints and messages). The owner has not
  reviewed it; move each into `DESIGN.md` once approved.
- **Known shortfalls:** on Classic icons at 44 px and up the corner flag covers part of
  the word "CLASSIC"; below 40 px the flag shows one letter and the chip carries the word;
  no light theme; the production build still contains the mock backend; the no-WoW screen
  is sparse.
