# Linkstone

A small desktop program that links every World of Warcraft licence on one Battle.net
account to the main licence: the others use the main's addon settings through a directory
link, and get copies of its keybinds, macros and HUD layout; everything replaced is backed
up and can be undone. Built for the owner and for friends who are gamers but not
technical, so every screen has to be obvious and every default safe. It is built and
released for Windows, macOS and Linux (where the game runs only through Wine and Linkstone
works on the files inside the Wine prefix); Windows is the one tried for real, macOS and
Linux are previews and say so. The repo is public on GitHub.

Stack: Tauri 2 (pinned to the current 2.x minor), Rust stable (MSVC toolchain on Windows),
web UI in React 19 + TypeScript + Vite + Tailwind 4.

**Status (2026-12-10, night).** The first release, `v0.1.0`, is built only by
`.github/workflows/release.yml` (a download for Windows, a universal dmg for macOS, an
AppImage and a deb for Linux, and `SHA256SUMS.txt`); `HANDOFF.md` says whether it is
published yet and what has run since. Owner's word: `docs/DECISIONS.md` top section. What
follows is the status of 2026-12-09, still true unless HANDOFF says otherwise.

**Status (2026-12-09, night, at `af6b961`).** Detection, the
interface, the app and "Back up everything now" are built. Since 2026-12-09 there is one
exe, `target/release/linkstone.exe` from `npm run app:build`, and it is the app that changes
files (the owner asked for one exe; `docs/DECISIONS.md`). The engine that changes files is
wired in by the Cargo feature `changes`, which that script switches on. Cargo's own default
leaves it off: a look-only app (`npm run app:dev`, a plain `cargo run`,
`npm run app:build:look-only`) reads game folders and refuses every write under them in
code; outside its own app data folder it writes only a backup, when asked, in a folder the
user picks outside the game. The engine is tested on fake installs on Windows and Linux and
reviewed four times; the fourth review found no blocker for the first supervised run on
one real non-main account on Windows, under its conditions. The rehearsal has run on a copy
of a real install with the source left unchanged (the overseer's record). `HANDOFF.md` says
whether a build with `changes` on has yet been run against a real install. On GitHub's macOS runner every Rust test
passes, the app's end-to-end tests included (run by hand at `b1d14fc`); the app has never
been opened on a Mac and nothing has run against the game on a Mac (the Mac build is
ad-hoc signed, not notarized). On Linux the whole workspace's tests, the app included, run
in CI; nothing has run against a real Wine install of the game, and the live Wine checks in
CI are the only evidence for the game check and writes through a link under Wine. What is
not built or not verified is listed in `docs/ARCHITECTURE.md` section 11.

## Every session

- **Start with `HANDOFF.md`:** where the build stands, what is in flight, what needs the
  owner's word, and what to do next. Then read the docs the task touches (table below).
- **Sessions for this project start in this folder.** The session the owner talks to is
  the overseeing session: it plans, gives build work to subagents, reviews what they
  return, runs the gates itself and commits. Give each subagent one crate or area so two
  never edit the same files, and have them build with `cargo -p <crate>`: the crates share
  one build folder, and a crate left broken mid-edit stops everyone else compiling.
- **Verify, don't trust.** A subagent's report is not proof. Re-run the gates, read the
  code that touches files, and check new text for personal details before committing.
- **Before finishing:** update `HANDOFF.md` (state, in flight, next), fix any doc found
  wrong, and commit locally with a plain message. Push only with the owner's word.
- The interface's dev server is in `.claude/launch.json` as `linkstone-ui` (`npm run dev`,
  port 1420). Add `?scenario=<name>` to the address to see a mock scenario.

## Docs: where and when to read

| File | Read before |
|---|---|
| `docs/DESIGN.md` | Changing anything a user sees: what each screen is for, statuses, defaults, checks, messages, icons |
| `docs/ux/DIRECTION.md` | Any interface work. The ruling over `POLISH.md` (the newest layer: look, layout, components, class colours), `FLOW.md` (the base spec), `CLARITY.md` (fixes on top) and `MOTION.md` (motion) |
| `docs/ux/POLISH.md` | Any visual or component change (the interface author keeps it) |
| `src/text/en.ts` | Any wording. Every word on screen lives here |
| `src/api/CONTRACT.md` | Changing a command or a type that crosses between the interface and Rust |
| `docs/ARCHITECTURE.md` | Any code: crates, platform layer, journal, engine, the app, tests, CI, release |
| `docs/FAILURE-MODES.md` | Any engine code or engine test. The authority for every failure case, the journal and recovery state machine, and the test list. Do not copy its cases elsewhere; cite them by ID (EX-05, I-7) |
| `docs/REVIEW-ENGINE.md` to `docs/REVIEW-ENGINE-4.md` | Engine, backup or platform work. Four independent reviews; findings are cited by ID (H-1, N-1, N3-1, L4-2) in code comments. Never edited |
| `docs/COPY-OPTIONS.md` | Anything about what is copied: the settings files, the eight copy switches, the settings merge |
| `docs/IMPROVEMENTS.md` | Product work: the independent product review, with what is built marked |
| `docs/RESEARCH.md` | Anything that touches game files: detection, the link procedure, copy rules, change main, undo |
| `docs/CHARACTERS.md` | Characters, realms, playstyles, last played, class, licence names |
| `docs/MAC.md` | Anything macOS |
| `docs/LINUX.md` | Anything Linux: Wine prefixes, the game check under Wine, file systems, packaging, the tester's checklist |
| `docs/DECISIONS.md` | Questioning a decision, or when docs seem to disagree |

If two docs disagree: the code as committed shows what is built; `DECISIONS.md` (newest
entry first) wins on what was decided; then, for engine, backup and platform behaviour,
`FAILURE-MODES.md` and the four reviews (the newest review over the older); for what is
copied, `COPY-OPTIONS.md`; for what users see, `docs/ux/DIRECTION.md`, then `POLISH.md`
(look and components), then `DESIGN.md`. `IMPROVEMENTS.md` is a review, not a decision:
an item in it stands only once built or decided. Fix the doc that is wrong; don't guess.

The owner's separate WoW Toolkit project holds the original research and install notes
(`docs/account-link-tool.md` there).

## Hard rules

- **Never touch a real WoW install while developing or testing.** All engine tests run
  against fake install trees built by `linkstone-testkit` in a temp folder; the test kit
  panics before it builds or changes anything outside its temp folder. Builder agents
  never read or write a real game folder. Anything that could write to one, including any
  build with the `changes` feature pointed at a real install, needs the owner's say for
  that specific run. The one read-only exception: the overseeing session may run
  `cargo run -p linkstone-scan --example scan_summary`, which only reads and prints counts
  with no names, numbers or paths, to check detection against reality. A Wine prefix
  holding the game is a real install too; the live Wine checks
  (`scripts/ci-wine-check.sh`) run only on GitHub's runners, in a fresh prefix with no
  game, and refuse to run anywhere else. The `rehearsal`
  example is not covered by that exception: without `--fake` it reads the real install
  and copies its settings into a temp folder, so it needs the owner's word for each run.
  `rehearsal --fake` uses a built-in fake and is fine.
- **No shell strings, ever.** Links are created and removed through the OS API by the
  project's own code in `crates/linkstone-core/src/platform/` (on Windows
  `DeviceIoControl` with `FSCTL_SET_REPARSE_POINT` over `windows-sys`, and removal through
  the link's own handle; not the `junction` crate, which trims trailing dots and spaces
  from names; on macOS and Linux a relative symbolic link made by `platform/unix.rs` at a
  temporary name and renamed into place, removed with `unlinkat` relative to its parent
  only after `readlinkat` matches the journal). Moves, copies and writes go through the core's `Fs` wrapper. Nothing
  builds a command line. Opening a folder in File Explorer goes through the opener
  plugin's Rust API with the path as one argument.
- **No recursive delete and no launching programs from Rust, anywhere.** Enforced by
  lint: `clippy.toml` applies to every crate in the workspace (each has
  `[lints] workspace = true`). `std::fs::remove_dir_all`, `std::process::Command::new`
  and the type `std::process::Command` are banned with no `#[allow]` accepted, and a CI
  step fails the build if `remove_dir_all` or `process::Command` appears anywhere under
  `crates/` or `src-tauri/src/`. `std::fs::rename`, `std::fs::copy`,
  `std::fs::remove_file` and `std::fs::remove_dir` are banned too, and allowed only inside
  `linkstone_core::platform`, each use with an `#[allow]` and a reason (today only in
  `platform/unix.rs`; the Windows side calls Win32 directly), plus the test file
  `crates/linkstone-core/tests/std_behaviour.rs`, which calls `rename` and `copy` only to
  pin what the standard library does.
- **Never recursive-delete.** The only things the program removes are a link it has just
  verified is a link (FAILURE-MODES I-7), and its own temp files and empty temp folders
  whose name and file ID the journal says it created (I-11). Old content is moved into a
  restore point, never deleted. The program never deletes a restore point on its own.
- **Restore points never hold links.** A link found inside a settings folder is recorded,
  taken out before the folder goes into the restore point, and re-created exactly when it
  comes back (second engine review, N-1).
- **Never merge two accounts' settings.** One side wins, the other is kept as a backup.
- **Nothing changes while that version of the game is running.** No override.
- **Quote every path.** Folders here and on users' PCs contain spaces and `#`. Build
  output stays inside the repo (`target/`, `dist/`, `node_modules/`, `.dev/`); scripts and
  configs use relative paths only.
- **Builder agents never commit.** The overseeing session reviews their work and commits
  it locally. **Never push, tag, release or change the repo's visibility without the
  owner's word.**
- **No AI attribution anywhere:** commits, code comments, docs, the changelog, the README
  or any release text.
- **Changelog is for players:** plain English, the effect first, no file or function names,
  in the same commit as the change.
- **Wording:** sentence case, plain words, verb-first buttons, "main" and "other accounts".
  The verb is **link** ("Link now", "Linked", "Unlink"); never "share". No "junction",
  "symlink", "SavedVariables" or "WTF" on any normal screen (a test enforces the banned
  words). All UI text lives in `src/text/en.ts`. Never reword a short label the owner has
  approved without asking; new wording he has not reviewed is marked so in `en.ts`.
- **Blizzard's icon files are bundled unaltered** (`src/assets/version-icons/`). Nothing
  is drawn on or around a version icon: no letters, flags, chips or badges. The name
  beside it says which version it is (`docs/ux/DIRECTION.md`). Never use a game icon as
  the app's own icon.
- **No multiboxing features:** nothing that launches several clients at once, tiles
  windows or sends input.
- Installing Build Tools, rustup or anything else system-wide needs the owner's
  permission first.
- Static checks and simulated runs are not proof. Say plainly what has not been run
  against a real install.

## Build and test

Installed on the owner's PC (2026-12-09): Node 22, Rust stable with the MSVC toolchain,
Visual Studio Build Tools with a Windows SDK, and the Linux and macOS Rust targets, which
are there for type-checking only. The macOS and Linux apps are built only in CI. Linux
tests of the crates other than the app run locally in WSL (Ubuntu, with Rust), with the
build output kept in the Linux home, outside the repo (`HANDOFF.md` has the exact line);
the app crate needs WebKitGTK and builds on Linux only in CI.

Web UI (script names as in `package.json`):

```
npm ci                 install, from the lockfile
npm run dev            the UI in a browser against MockBackend (a dev-only scenario switcher)
npm run typecheck
npm run lint
npm run test           Vitest against MockBackend scenarios
npm run build          type-check and build the web UI into dist/ (the mock is left out)
npm run shots          node scripts/screenshots.mjs: every screen, from the running dev server
```

Rust and the app:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                                  fake install trees only
LINKSTONE_EXHAUSTIVE=1 cargo test -p linkstone-engine   every crash point (slow)
cargo test -p linkstone-app --features changes          end-to-end through the commands
LINKSTONE_WRITE_BINDINGS=1 cargo test -p linkstone-app bindings   regenerate src/bindings
npm run app:dev                                         the real app window (look-only)
npm run app:build                                       the exe people use: target/release/linkstone.exe,
                                                        the app that changes game files (an agent never
                                                        launches it without the owner's word for that run)
npm run app:build:look-only                             a look-only exe in its own folder,
                                                        target/look-only/release/, for an agent to see the
                                                        real window start; never copy it over the real one
npm run app:build:mac                                   the universal macOS app and dmg (CI only)
npm run app:build:linux                                 the Linux AppImage and deb (CI only)
bash scripts/ci-wine-check.sh process|link              the live Wine checks (refuses outside GitHub Actions)
cargo deny check
```

Release builds are made only in CI, as drafts; the owner publishes. The workflow is
`.github/workflows/release.yml`: each system's gates, its downloads, a smoke start of every
download on a fresh runner with a screenshot, `SHA256SUMS.txt`, then a draft release.

## Layout

```
package.json  index.html  vite.config.ts  tsconfig*.json  eslint.config.js
src/                      web UI (React)
  api/                    Backend interface, TauriBackend, MockBackend, CONTRACT.md
  bindings/               TypeScript types generated by ts-rs, committed
  screens/ components/ state/ logic/ ui/ text/ dev/ (dev-only) test/
  assets/                 Linkstone's mark; version-icons/ (Blizzard's, unaltered)
scripts/screenshots.mjs   screen captures from the dev server
scripts/ci-wine-check.sh  the live Wine checks, CI only
Cargo.toml                Cargo workspace (src-tauri, crates/*), shared versions and lints
rust-toolchain.toml  clippy.toml  deny.toml
crates/linkstone-core/    platform layer (links, the Fs wrapper, processes, Linux mounts),
                          classification of what is at a path, journal, restore points;
                          pure Rust, no Tauri
crates/linkstone-testkit/ fake installs and fake Wine prefixes, the temp-folder fence,
                          crash and fault injection
crates/linkstone-engine/  plan, run, recover, history, the settings merge, the Linux case
                          rule (case_names.rs)
crates/linkstone-backup/  "Back up everything now": a whole settings folder to a folder
                          the user picks, verified by hash
crates/linkstone-scan/    installs (Wine prefixes on Linux: detect/wine.rs), accounts,
                          characters, link state, checks (the game check), status,
                          proposals, preferences, the report; examples/ scan_summary and
                          rehearsal
src-tauri/                the app (exe linkstone.exe): commands, state, the look-only
                          guard, the close guard, WebView2 check; capabilities/
                          tauri.conf.json tauri.macos.conf.json tauri.linux.conf.json icons/
.github/workflows/        test.yml (every push), mac-app.yml (Mac builds, by hand),
                          release.yml (the release, on a tag or by hand)
docs/                     design, ux/, architecture, research, characters, failure modes,
                          engine reviews, Mac, Linux, decisions
```

The app identifier is `io.github.egsherlock.linkstone`, final (`docs/DECISIONS.md`,
2026-12-10): a build has been given out, so it must never change. It names the web view's
data folder and the app data folder on every system.
