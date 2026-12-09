# Linkstone

A small desktop program that makes every World of Warcraft licence on one Battle.net
account share the main licence's setup: addon settings shared, keybinds, macros and HUD
layout copied, everything backed up and undoable. Built for the owner and for friends who
are gamers but not technical, so every screen has to be obvious and every default safe.
Windows ships first; macOS is built for from day one and released later as a preview.

Stack: Tauri 2 (pinned to the current 2.x minor), Rust stable (MSVC toolchain on Windows),
web UI in React 19 + TypeScript + Vite + Tailwind 4.

**Status (2026-12-09): design agreed; the web UI is being built against a mock backend in
the browser; no Rust yet.** The Rust toolchain is not installed on the owner's PC (see
Build).

## Docs: where and when to read

| File | Read before |
|---|---|
| `docs/DESIGN.md` | Changing anything a user sees: screens, states, wording, messages, icons |
| `docs/ARCHITECTURE.md` | Any code: layout, crates, commands, security, tests, CI, build plan |
| `docs/RESEARCH.md` | Anything that touches game files: detection, the link algorithm, copy rules, change main, undo, journal |
| `docs/FAILURE-MODES.md` | Any engine code or engine test. The authority for every failure case, the journal and recovery state machine, and the test list. Do not copy its cases elsewhere; cite them by ID (EX-05, I-7) |
| `docs/MAC.md` | Anything macOS |
| `docs/DECISIONS.md` | Questioning a decision, or when docs seem to disagree. Lists what the owner still has to decide |

If two docs disagree, `DECISIONS.md` wins, then `FAILURE-MODES.md` for engine behaviour
and `DESIGN.md` for what users see. Fix the doc that is wrong; don't guess.

The owner's separate WoW Toolkit project holds the original research and install notes
(`docs/account-link-tool.md` there).

## Hard rules

- **Never touch a real WoW install while developing or testing.** All engine tests run
  against fake install trees built by `linkstone-testkit` in a temp folder. Builder agents
  never read or write a real game folder. Anything that could write to one needs the
  owner's say for that specific run. The one read-only exception: the overseeing session
  may run `cargo run -p linkstone-scan --example scan_summary`, which only reads and
  prints counts with no names, numbers or paths, to check detection against reality.
- **No shell strings, ever.** Links are created and removed through the OS API behind the
  core's platform interface (on Windows `DeviceIoControl` with `FSCTL_SET_REPARSE_POINT`,
  and removal through the link's own handle). Moves, copies and writes go through the
  core's `Fs` wrapper. Nothing builds a command line.
- **The core crate never deletes recursively and never launches other programs.** Enforced
  by lint: `clippy.toml` bans `std::fs::remove_dir_all` and `std::process::Command` in
  `linkstone-core` and `linkstone-testkit`, CI fails on any use, and no `#[allow]` is
  accepted for them.
- **Never recursive-delete.** The only things the program removes are a link it has just
  verified is a link (FAILURE-MODES I-7), and its own temp files and empty temp folders
  whose name and file ID the journal says it created (I-11). Old content is moved into a
  restore point, never deleted. The program never deletes a restore point on its own.
- **Never merge two accounts' settings.** One side wins, the other is kept as a backup.
- **Nothing changes while that version of the game is running.** No override.
- **Quote every path.** Folders here and on users' PCs contain spaces and `#`. Build
  output stays inside the repo (`target/`, `dist/`, `node_modules/`); scripts and configs
  use relative paths only.
- **Builder agents never commit.** The overseeing session reviews their work and commits
  it locally. **Never push, tag, release or change the repo's visibility without the
  owner's word.**
- **No AI attribution anywhere:** commits, code comments, docs, the changelog, the README
  or any release text.
- **Changelog is for players:** plain English, the effect first, no file or function names,
  in the same commit as the change.
- **Wording:** sentence case, plain words, verb-first buttons, "main" and "other accounts".
  No "junction", "symlink", "SavedVariables" or "WTF" on any normal screen. All UI text
  lives in `src/text/en.ts`. Never reword a short label the owner has approved without
  asking.
- **Blizzard's icon files are bundled unaltered** (`src/assets/version-icons/`). Test
  versions get a corner flag ("PTR", "BETA", "ALPHA", "TEST") drawn by the app on top of
  the icon and the same word as a chip beside the name; the file itself is never edited
  (DESIGN "Version icons"). Never use a game icon as the app's own icon.
- **No multiboxing features:** nothing that launches several clients at once, tiles
  windows or sends input.
- Installing Build Tools, rustup or anything else system-wide needs the owner's
  permission first.
- Static checks and simulated runs are not proof. Say plainly what has not been run
  against a real install.

## Build and test

Needs Node 22 LTS for everything. For Rust and the app: Microsoft C++ Build Tools (MSVC
x64/x86 tools and a Windows SDK) and rustup with the stable MSVC toolchain
(`ARCHITECTURE.md` section 2). **These are not installed on the owner's PC yet; ask before
installing.** The web UI builds and runs in a browser against the mock backend without
them.

Web UI (Node only; script names as in `package.json`):

```
npm ci                 install, from the lockfile
npm run dev            the UI in a browser against MockBackend (?scenario=firstRun, ...)
npm run build          type-check (tsc -b) and build the web UI into dist/
npm run lint
npm run test           Vitest against MockBackend scenarios
```

Rust and the app (needs the toolchain):

```
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p linkstone-core -p linkstone-testkit     fake install trees only
npx tauri dev                                         the real app window
npx tauri build --no-bundle                           portable exe in target/release/
cargo deny check
```

Release builds are made only in CI, as drafts; the owner publishes.

## Layout

```
package.json  index.html  vite.config.ts  tsconfig*.json  eslint.config.js
src/                      web UI (React)
  api/                    Backend interface, TauriBackend, MockBackend
  bindings/               TypeScript types generated by ts-rs, committed
  screens/ components/ state/ text/
  assets/version-icons/   Blizzard's version icons, unaltered
Cargo.toml                Cargo workspace (src-tauri, crates/*)
rust-toolchain.toml  clippy.toml  deny.toml
crates/linkstone-core/    pure Rust, no Tauri: detection, checks, planner, executor,
                          journal, recovery, bring back, settings, report
crates/linkstone-testkit/ fake installs, product.db writer, fault injection
src-tauri/                thin app crate: commands, state, plugins, WebView2 check
  capabilities/  tauri.conf.json  build.rs  icons/ (Linkstone's own mark)
.github/workflows/        test.yml, release.yml
docs/                     design, architecture, research, failure modes, Mac, decisions
```

The app identifier is the placeholder `<app-id>` until the owner chooses it; it must be
chosen once before the first build and never changed.
