# Linkstone architecture

How Linkstone is built, tested and shipped. Written 2026-12-09 for Tauri 2 (Rust core, web
UI), Windows first, macOS second, and brought into line with the code the same day (commit
`061f5c8`). `DESIGN.md` and `docs/ux/` say what the user sees; `RESEARCH.md` and
`CHARACTERS.md` hold the file facts; `FAILURE-MODES.md` is the authority for every failure
case, the journal and recovery state machine, and the engine test list;
`REVIEW-ENGINE.md` and `REVIEW-ENGINE-2.md` are the two independent engine reviews;
`MAC.md` holds the macOS facts; `DECISIONS.md` records why.

**Where things stand.** Five Rust crates and a React interface are built. The default
build is look-only: it reads game folders and refuses every write in code. The engine that
changes files is built and tested on fake installs, and is wired into the app only with the
Cargo feature `changes`. No build with `changes` on has been run against a real install.
Section 11 lists what is not built and not verified.

Status words: **verified** (read in source code, a registry or official docs on the date
above), **built** (in the code as committed), **estimate** (reasoned, not measured), **to
test** (must be measured or tried on a real machine). Section numbers are cited from code
comments (for example "ARCHITECTURE 6.5"); keep them stable.

---

## 1. Tauri today

| Item | State on 2026-12-09 |
|---|---|
| Latest stable | `tauri` 2.13.0, `tauri-build` 2.8.0, `@tauri-apps/cli` and `@tauri-apps/api` 2.13.0, all released 2026-11-28 (verified). The workspace pins `tauri = "~2.13.0"` |
| Next major | `tauri` 3.0.0-alpha.6 (2026-11-06). Alpha only, no published roadmap or date |
| Rust | Stable 1.100.1 (2026-11-27). The workspace's minimum is 1.89; the app crate needs 1.94 (Tauri 2.13 needs 1.92, the dialog plugin 1.94) |
| CI action for releases | `tauri-apps/tauri-action` v1.0.0 (2026-06-29). Not used yet |

Options in use (all built, in `src-tauri/tauri.conf.json`): `removeUnusedCommands` (drops
every command not granted in a capability file), `browserAcceleratorKeys: false` (no F5,
Ctrl+R, Ctrl+F or Ctrl+P), `freezePrototype: true`, `withGlobalTauri: false`,
`dragDropEnabled: false`, and a window created hidden (`visible: false`) and shown once the
first screen has painted. `staticVCRuntime` keeps its default (`true`), so the exe needs no
Visual C++ runtime DLLs. Tauri's own audit output flags `chrono` as unmaintained
(RUSTSEC-2026-0543); Linkstone uses `jiff` instead.

**Stay on 2.x.** 3.0 is an alpha with no date; 2.x gets regular releases, and Linkstone
uses a small part of the API (one window, commands, channels, four plugins), so a later
move is small. Move up deliberately.

---

## 2. Local toolchain on Windows

**Installed on the owner's PC (2026-12-09):** Node 22, Rust stable with the MSVC toolchain
(`x86_64-pc-windows-msvc`, clippy and rustfmt), Visual Studio Build Tools with the MSVC
x64/x86 tools and a Windows 11 SDK, and the Linux and macOS Rust targets for type-checking
only. `rust-toolchain.toml` pins the stable channel with clippy and rustfmt, so every
machine and CI use the same compiler. Installing anything system-wide needs the owner's
permission first.

For a new machine, in this order:

| # | What | Source | Admin |
|---|---|---|---|
| 1 | Node.js 22 LTS (22.12 or later) | nodejs.org or `winget install OpenJS.NodeJS.LTS` | Yes for the MSI |
| 2 | Visual Studio Build Tools 2026: MSVC x64/x86 tools and a Windows 11 SDK (about 4-6 GB, estimate) | the command below | **Yes** |
| 3 | rustup and the stable MSVC toolchain (about 0.7-1.2 GB) | rustup.rs or `winget install --id Rustlang.Rustup` | No |
| 4 | Tauri CLI | npm `@tauri-apps/cli` 2.13.0, a dev dependency pinned in `package-lock.json` | No |
| 5 | WebView2 Runtime | part of Windows 11, and of Windows 10 since 1803 | No |

```
winget install --id Microsoft.VisualStudio.BuildTools --override "--quiet --wait --norestart --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.26100"
```

The Cargo `target/` folder grows to several GB (estimate); it stays inside the repo.
**Tauri CLI from npm, not cargo:** prebuilt, pinned by the lockfile, and what
`tauri-action` detects. **Verify:** `rustc -vV` (host ends `-msvc`), `npx tauri info`.

### 2.1 The GNU toolchain

Not used. The windows-gnu targets are unmaintained (Rust's platform page), Tauri names only
MSVC, and a GNU build links `WebView2Loader.dll` beside the exe instead of statically,
which breaks the one-file goal (verified in `webview2-com-sys` and `tauri-build`).

### 2.2 Building only in GitHub Actions

Not the working model: an agent that has to push and wait for every compile error cannot
run `cargo test` between edits, and there is no live window. CI is the check on every push
and will be the only place release builds are made (section 8).

---

## 3. Shipping on Windows

### 3.1 One portable exe

`npm run app:build` (`tauri build --no-bundle`) writes `target/release/linkstone.exe`, one
self-contained file: the front end is embedded, the WebView2 loader is linked statically,
the Visual C++ runtime is static. **Measured 2026-12-09: 3.4 MB** for the look-only build
(release profile: `codegen-units = 1`, `lto = true`, `opt-level = "s"`,
`panic = "abort"`, `strip = true`). `panic = "abort"` is fine: the core reports failures as
`Result`s, and the journal makes an abort recoverable.

It needs only the WebView2 Runtime. It writes: its app data folder (preferences and logs;
section 6.10), the WebView2 user-data folder, and, only in the `changes` build and only
inside each game version it changes, that version's `Linkstone` folder (journal, lock,
restore points). No admin rights and no registry writes (the sign-in entry for the update
notice is designed, not built; 6.8).

**App identifier:** `io.github.egsherlock.linkstone` (in `tauri.conf.json`; provisional,
the owner has not confirmed it). Once a build has been given to anyone it must not change:
it names the WebView2 data folder and the app data folder on both platforms.

**Windows manifest** (built, `src-tauri/windows/linkstone.exe.manifest`, embedded by
`build.rs`): 64-bit, `asInvoker`, long-path aware, per-monitor DPI aware. A 32-bit build
without a manifest would have writes under Program Files silently redirected
(FAILURE-MODES PM-09). Releases are x64 (and later ARM64), never 32-bit.

**Run from a zip** (built): Explorer runs an exe opened inside a zip from a temporary copy;
the app detects a path segment ending `.zip` and says "Unzip Linkstone first, then open it
from there." (FAILURE-MODES AP-03).

### 3.2 PCs without WebView2

Built (`src-tauri/src/webview.rs`): before any window is created the app checks for the
runtime; without it, it logs the error with the Windows version and shows a native message
box (`MessageBoxW`) explaining the free Microsoft component, with Yes opening Microsoft's
WebView2 page (a fixed address) through the opener plugin's Rust API. **Not tried** on a
PC without WebView2, nor with the planned simulation (`WEBVIEW2_BROWSER_EXECUTABLE_FOLDER`
pointing at an empty folder). An installer that brings WebView2 can come later (3.4).

### 3.3 Size and startup

The window is created hidden and shown from the front end two animation frames after the
first render (with a short timer as a fallback, and the Rust side showing it after a few
seconds if neither runs), so there is no white flash. Startup time has not been measured
(estimate 0.3-1 s warm, slower on the very first run while WebView2 creates its data
folder).

### 3.4 Installer later

If an installer is offered: Tauri's NSIS, per-user (no admin), with WebView2's
`embedBootstrapper` (about 1.8 MB). The Tauri updater plugin installs updates through an
installer, so automatic updates mean shipping one; the portable exe can only say "a new
version is out".

### 3.5 SmartScreen and antivirus

Not tried. Expected: an unsigned exe downloaded through a browser gets SmartScreen's
"Windows protected your PC" with "Unknown publisher" until it builds reputation, and
Defender's machine-learning detections have flagged unsigned Rust and Tauri builds before.
Mitigations, in order: release builds only in CI from a tagged commit; publish SHA-256
hashes; submit each release to Microsoft's WDSI portal before announcing it; sign when
possible (options in `DESIGN.md` "For the owner to confirm"); never pack the exe with UPX
or similar.

---

## 4. Security model

The interface is untrusted presentation code. The Rust side is the only thing that touches
the disk, and only for the specific things Linkstone needs.

### 4.1 Capabilities and permissions

Built:

- One window, label `main`; one capability file `src-tauri/capabilities/main.json`
  granting exactly `core:event:allow-listen`, `core:event:allow-unlisten`,
  `core:window:allow-show` and one `allow-<command>` permission per Linkstone command.
  No `core:default`, no plugin permissions.
- `build.rs` declares the commands from one list (`src-tauri/src/command_names.rs`), so
  Tauri generates one permission per command; with `removeUnusedCommands`, a command not
  granted is not even compiled in. A test checks the capability file against the list.
- **No plugin exposes anything to JavaScript.** The four plugins (single-instance, log,
  opener, dialog) are called from Rust only.
- **Never add** `tauri-plugin-fs`, `-shell`, `-process`, `-http`, the asset protocol, or
  `withGlobalTauri`.

### 4.2 Narrow commands

Every command that touches files has a narrow meaning ("apply plan 7"), never a general one
("move this path"). Requests carry IDs, not paths; the core works out paths from its own
scan and re-validates them before acting (I-1, I-2, the version fence in 6.11). One path
comes from the user: "Find it myself", a folder picker opened by Rust, whose result is only
ever read. The planned save dialog for "Back up everything now" is not built.

Command handlers run on a blocking thread; the core is synchronous. One change at a time
across the whole app: a second `apply_plan` or `undo` while one runs is refused with
`busy`.

### 4.3 Content security policy

As built in `tauri.conf.json`:

```
default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:;
font-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none';
base-uri 'none'; form-action 'none'; frame-ancestors 'none'
```

A looser `devCsp` allows the Vite dev server in development only.

### 4.4 No remote content

Everything is bundled: the Cinzel font for the wordmark, Linkstone's mark, Blizzard's
version icons (unaltered, `src/assets/version-icons/`), no analytics. The only network
actions are fixed addresses opened in the user's browser through the opener plugin's Rust
API (Microsoft's WebView2 page). The app also opens fixed local targets: a version folder
or a backup folder in File Explorer, and Windows Security's ransomware protection page.

### 4.5 Progress to the interface

A **Tauri channel** per long operation, not global events (channels deliver in order). The
command takes a `Channel<ProgressEvent>`; its return value is the final result. Events as
built (`src-tauri/src/wire.rs`): `started`, `accountStep`, `accountDone`, `accountFailed`,
`blockedByGame`, `blockedByBattleNet` (never sent yet: there is no Battle.net signal),
`unblocked`, `finished`. Progress counts accounts, never files.

---

## 5. Rust crates and dependencies

Versions in the root `Cargo.toml` (`[workspace.dependencies]`, crates.io on 2026-12-09);
every crate inherits them with `workspace = true`.

### 5.1 The workspace

| Crate | Does | Depends on (Linkstone crates) |
|---|---|---|
| `linkstone-core` | The platform layer (links, the `Fs` wrapper, identity, volumes, processes, sessions, why a change was refused), classification of what is at a path, the journal, restore points, the folder walker, shared model types. Pure Rust, no Tauri | none |
| `linkstone-testkit` | Fake WoW installs in temp folders, the fence that stops tests writing outside their temp folder, a fault-injecting platform (failures, crashes, torn calls), fake clock and processes, tree snapshots | `linkstone-core` |
| `linkstone-engine` | Plan, run, recover, history, bring back | `linkstone-core` |
| `linkstone-scan` | Finding installs, versions, accounts, characters, last played, licence names; link state; checks; status; the main proposal; preferences; the plain-text report; the types the interface reads. Reads game files only; reads the journal through the engine's record definitions | `linkstone-core`, `linkstone-engine` |
| `src-tauri` (package `linkstone-app`, exe `linkstone.exe`) | The app: the window, the commands, their state, the look-only guard, the WebView2 check. Thin: detection is the scan crate, changes are the engine | `linkstone-core`, `linkstone-scan`, `linkstone-engine` |

`linkstone-testkit` is a dev-dependency of every other crate. No crate depends on the app.

### 5.2 External crates in use

| Job | Crate | Used by |
|---|---|---|
| Win32 calls (links, identity, volumes, Restart Manager, sessions, message box) | `windows-sys` 0.101 | core, testkit, app; engine tests (memory measurement) |
| Unix calls (`statfs`, `renamex_np`/`renameat2`) | `libc` | core |
| Processes with full exe path | `sysinfo` 0.40 (`system` feature only) | scan, app |
| Battle.net's `product.db` | `prost` 0.14, hand-written message structs for the known fields only; no `.proto`, no `build.rs` | scan |
| Serialisation | `serde`, `serde_json` | all |
| Time | `jiff` 1.1 (not `chrono`) | all |
| Hashing (copies, "changed on main", restore point checks) | `sha2` 0.11 (built optimised even in test builds: a 120 MB folder hashes in 0.5 s instead of 10 s) | core, engine, scan, testkit |
| IDs | `uuid` (v4, v7) | core, engine, app |
| Errors | `thiserror` 2 | core, engine, scan |
| Logging | `log`; `tauri-plugin-log` in the app | scan, app |
| TypeScript types | `ts-rs` 12 | scan, app |
| Tests | `tempfile`, `proptest`, `insta`, `rstest` | testkit and dev-dependencies |

Declared in the workspace but used by no crate yet: `zip` (for "Back up everything now")
and `dunce`.

**Links are the project's own code**, not the `junction` crate: `junction::create` passes
the target through `GetFullPathNameW`, which trims trailing dots and spaces from names, so
the link would point at a different name (I-10, FS-09). Creation, reading and removal are
written over `windows-sys` in `crates/linkstone-core/src/platform/windows.rs` (6.3).

### 5.3 Tauri plugins

| Plugin | Version | Use |
|---|---|---|
| `tauri-plugin-single-instance` | 2.5.5 | A second launch focuses the first window |
| `tauri-plugin-log` | 2.10.2 | Rotating log file in the app's log folder; "Copy report" reads the tail |
| `tauri-plugin-opener` | 2.7.3 | Open a folder in File Explorer, a fixed URL, Windows Security's page; from Rust only |
| `tauri-plugin-dialog` | 2.9.0 | "Find it myself" folder picker, from a Rust command |

Planned, not added: `tauri-plugin-autostart` and `tauri-plugin-notification` for the
update notice (6.8); `tauri-plugin-updater` only with an installer and a signing key.
Avoid: `fs`, `shell`, `process`, `http`, `store`, `sql`, `global-shortcut`, `deep-link`.

**Supply chain:** `cargo deny check` (`deny.toml`: advisories, yanked crates denied,
licence allow-list, crates.io only) runs in CI; `Cargo.lock` is committed.

---

## 6. How it is built

### 6.1 Layout

```
/                       repo root
  package.json          front end and Tauri CLI (npm)
  vite.config.ts  index.html  tsconfig*.json  eslint.config.js
  src/                  web UI (React)
    api/                Backend interface, TauriBackend, MockBackend (dev only), CONTRACT.md
    bindings/           TypeScript types generated by ts-rs, committed
    screens/ components/ state/ logic/ ui/ text/ test/
    dev/                scenario switcher, development builds only
    assets/             Linkstone's mark; version-icons/ (Blizzard's, unaltered)
  scripts/screenshots.mjs
  Cargo.toml            workspace: members ["src-tauri", "crates/*"]; versions; lints
  rust-toolchain.toml  clippy.toml  deny.toml
  crates/linkstone-core/  linkstone-testkit/  linkstone-engine/  linkstone-scan/
  src-tauri/            the app: src/, tests/, capabilities/, windows/ (manifest),
                        icons/ (Linkstone's mark), tauri.conf.json, build.rs, dev-server.mjs
  .github/workflows/    test.yml
  target/  dist/  node_modules/  .dev/   build output and local scratch, git-ignored
```

All build output stays inside the repo. Scripts and configs use relative paths only.
`src-tauri/dev-server.mjs` starts or reuses the Vite dev server through Vite's own API, with
no shell and no child process.

### 6.2 Inside the crates

`linkstone-core`:

| Module | Does |
|---|---|
| `platform` | The traits of 6.3, with `windows` and `unix` implementations; `denial` (why a change was refused: a file open with the program named through Restart Manager, the folder itself held, or no permission); `session` (elevated, another Windows user) |
| `classify` | What is at a path: K0-K9 of FAILURE-MODES section 2, by identity against the main |
| `journal` | The write-ahead journal and the per-install lock (6.10) |
| `restore` | Restore point folders, `manifest.json`, `links.json`, `How to put this back.txt`, checks by size or content (6.10) |
| `walk` | A folder walker that never descends into a link |
| `model`, `error` | IDs, lossless paths (`EncodedPath`, UTF-16 units), errors |

`linkstone-engine`: `input` (what the caller gives: the version, its accounts, the request
kind), `plan` (survey and planner), `steps` (the primitive steps, how each is done, probed
and put back), `runner` (journals every step), `exec` (runs a plan), `recover`,
`history`, `fence` (the version fence), `game` (the game check), `content` (folder
descriptions without reading file contents), `attention` (what a person must look at),
`progress`, `records` (the journal record names the scan crate also reads), `error`.

`linkstone-scan`: `product_db`, `detect` (installs, versions, accounts, licence names,
characters, last played), `links` (each account's link state against the main), `history`
(what the journal says, read without the lock), `propose` (the suggested main, its
warnings, each account's default), `checks` (game running, drives, cloud folders,
session, lock: the blockers), `watch` (the main's copied files by hash), `status` (every
account's status and the version card from one evaluation), `settings` (the preferences
file, its only write, in the folder the caller gives), `report` ("Copy report"), `view`
(the types the interface reads), `codes` (version codes, expansions), `disk`.

`src-tauri`: `commands` (the Tauri commands), `core` (everything the commands do, without
Tauri, so tests run the same handlers; `core/changes.rs` holds the commands that change
game files), `guard` (the look-only wrappers, 6.9), `wire` (types on the wire), `engine_map`
(engine results to wire types), `history`, `probes` (cached process and session probes),
`app_prefs`, `webview`, `bindings`, `command_names`.

### 6.3 The platform layer

Everything that differs between Windows and macOS, or that tests must fake, sits behind
traits in `linkstone_core::platform`. Code outside that module never calls `windows-sys` or
`libc` directly, and never moves, writes or removes anything except through `Fs` and
`LinkOps`, so the test kit can fail or "crash" any call.

| Trait | Calls |
|---|---|
| `LinkOps` | `create_dir_link(temp, target)` (at a temporary name; fails if it exists, A-04), `inspect(path)` (what is there, read without following the last component), `remove_dir_link` (a verified link, through its own handle, I-7), `recreate_dir_link` (put a link back exactly as it was stored, even a broken one) |
| `Identity` | `identity` (volume serial and file ID, following links), `identity_no_follow`, `require_real_components` (I-2), `final_path` |
| `VolumeProbe` | `volume` (file system, link support, remote), `free_space`, `cloud_sync`, `case_sensitive_dir` |
| `ProcessProbe` | `running_processes` (full exe paths) |
| `Clock` | `now` |
| `Fs` | `move_exclusive` (fails if the destination exists), `replace_file` (the one deliberate replace, for a verified temp file; the engine does not use it), `write_new_file`, `append_sync`, `create_dir`, `read_file`, `read_dir`, `file_info`, `sync_dir`, `clear_read_only`, `remove_own_file`, `remove_own_empty_dir` (both by identity, I-11), `try_lock`, `lock_held` (probes without taking the lock), `hash_file` and `copy_file_fresh` (streamed) |

**Windows** (`platform/windows.rs`): every path carries the `\\?\` prefix and is built from
names as enumerated, never trimmed (I-10). Links are NTFS junctions made at T by
`CreateDirectoryW` plus `DeviceIoControl` with `FSCTL_SET_REPARSE_POINT`; the stored target
is the final path of the main's folder (`GetFinalPathNameByHandleW`), never a `subst`
letter (FS-06); the new link is read back and must resolve to the target's identity.
Removal opens the link with `FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS` and
`DELETE`, checks tag and stored target from that handle, clears read-only on the link
object if set, and deletes through the same handle (`FileDispositionInfo`). Identity is the
128-bit `FILE_ID_INFO` (so ReFS works too). Moves are `MoveFileExW` with write-through and
without replace or copy-allowed, so a name clash or a cross-volume move fails.

**Unix** (`platform/unix.rs`, macOS and Linux): relative symlinks
(`../<main>/SavedVariables`) built beside P and renamed into place, exclusive renames
(`renamex_np` with `RENAME_EXCL` on macOS, `renameat2` with no-replace on Linux), identity
`(st_dev, st_ino)`, `statfs` for the file system. It compiles for all three targets and its
tests run on Linux in CI and on macOS weekly; it has never run on a real Mac with the game.

**Files are copied fresh** (create, write, flush; normal attributes), never with a system
copy call that would carry a read-only flag over (CP-09). Hashing and copying stream; the
engine plans without reading file contents (a 120 MB main plans in about half a second).

### 6.4 Commands

The full list, request and response shapes are `src/api/CONTRACT.md`; the names are
`src-tauri/src/command_names.rs`. Rust is the source of every shape (6.6). In short:

| Group | Commands |
|---|---|
| Start and look | `app_info`, `recover_pending`, `scan`, `version_detail`, `list_characters`, `propose_main`, `blockers`, `history`, `copy_report` |
| Choices that write only preferences | `set_main`, `put_off_first_run`, `get_settings`, `set_settings`, `set_account_prefs`, `dismiss_question`, `dismiss_found_linked` |
| Changing game files (6.9) | `build_plan`, `apply_plan`, `cancel_waiting`, `preview_undo`, `undo`; `recover_pending` acts only in the `changes` build |
| Not built | `backup_everything` (answers `notBuiltYet` in every build), `set_update_notice` (answers `notAvailableYet` in every build) |
| Opening things, from Rust | `pick_folder`, `reveal_version_folder`, `open_restore_point`, `open_system_settings` |

Errors are a `UiError` with a code the interface maps to words in `en.ts`; detail is shown
only inside "Copy report". The core never sends display text except names. Status is not
sent: the interface works it out from the account and card data, so card, rail and rows
cannot disagree (`CONTRACT.md` "Status rules").

### 6.5 Rules enforced by tooling

- The root `Cargo.toml` sets `[workspace.lints]` and every crate has
  `[lints] workspace = true`, so `clippy.toml`'s bans apply to the whole workspace:
  - **Banned, no `#[allow]` accepted anywhere:** `std::fs::remove_dir_all` (recursive
    delete), `std::process::Command::new` and the type `std::process::Command` (launching
    other programs). A CI step also fails the build if `remove_dir_all` or
    `process::Command` appears anywhere under `crates/` or `src-tauri/src/`.
  - **Banned except inside `linkstone_core::platform`**, each use with an `#[allow]` and a
    reason: `std::fs::rename` (replaces an existing file; moves use `move_exclusive`),
    `std::fs::copy` (carries attributes over, CP-09), `std::fs::remove_file` and
    `std::fs::remove_dir` (I-7, I-11). Today the only uses are four in
    `platform/unix.rs`: removing a verified symlink, the one deliberate replace of a
    verified temp file, removing an own temp file, removing an own empty temp folder. The
    Windows implementation calls Win32 directly. The test file
    `crates/linkstone-core/tests/std_behaviour.rs` calls `rename` and `copy` under
    `#[allow]` only to pin what the standard library does (FAILURE-MODES section 7).
- `unsafe_op_in_unsafe_fn` is denied workspace-wide; `linkstone-core` and the app deny
  `unsafe_code` except where a module or function allows it with a reason (the Win32
  layer, the message box); `linkstone-scan` forbids it.
- `clippy -D warnings`, `cargo fmt --check` and `cargo deny check` run in CI.
- No recursive delete exists anywhere. Old content is only ever moved into a restore point.
- All tests run against fake install trees in temp folders. The test kit's `Guard` panics
  before building or changing anything outside its temp folder. No test, script or CI job
  points at a real game folder.

### 6.6 Keeping TypeScript in step

`ts-rs` derives every type that crosses the boundary from `crates/linkstone-scan/src/view.rs`
(detection views) and `src-tauri/src/wire.rs` (everything else) into `src/bindings/`, which
is committed. A Rust test fails while `src/bindings/` is stale; regenerate with
`LINKSTONE_WRITE_BINDINGS=1 cargo test -p linkstone-app bindings`. CI also runs
`git diff --exit-code src/bindings`. The command names are generated into
`src/bindings/commands.ts` from the same list `build.rs` uses, and `src/api/tauri.ts` holds
one typed wrapper per command. `tauri-specta` was not used (still a release candidate).

### 6.7 Mock backend

`src/api/backend.ts` defines a `Backend` interface (one method per command), implemented by
`TauriBackend` (the real commands, with a `Channel` for progress) and `MockBackend`
(in-memory scenarios with simulated delays, chosen in the dev-only scenario switcher). The
app picks `TauriBackend` inside Tauri; in a development browser it loads the mock on
demand. A production build drops the mock and the switcher (`import.meta.env.DEV`). The
mock's scenarios feed the front-end tests and `scripts/screenshots.mjs`, and are typed by
the generated bindings, so they cannot drift from the real shapes.

### 6.8 The opt-in update notice (designed, not built)

"Tell me if a game update breaks a link" is off by default. Designed: when on, the app
registers a per-user sign-in entry (`tauri-plugin-autostart`) that starts Linkstone with a
`--check` argument; in that mode it opens no window and changes nothing (no lock, no
recovery, no journal), reads each linked version's build number and every linked account's
link state, and shows one system notification (`tauri-plugin-notification`) if a version's
build changed and an account is no longer linked. Turning it off removes the entry. A
`--check` launch while Linkstone is open exits silently. **Not built:**
`set_update_notice` answers `notAvailableYet`, and neither plugin is in the app. Whether to
also watch while signed in is open (`DESIGN.md` "For the owner to confirm").

### 6.9 The look-only build and the `changes` feature

The app crate has one Cargo feature, `changes`, **off by default**. `crate::CHANGES` is
`cfg!(feature = "changes")`, the one constant the code reads.

- **Without it (the default, the build that has been run):** every platform handle the app
  uses to read game folders is wrapped in `ReadOnlyFs` and `ReadOnlyLinks`
  (`src-tauri/src/guard.rs`), which refuse every move, write, removal, link change, lock
  and directory sync before it reaches the operating system; the only writable `Fs` is
  `ScopedFs`, which passes writes through only inside Linkstone's own app data folder
  (preferences). The commands that would change game files answer `notAvailableYet` and
  `recover_pending` answers an empty report. `AppInfo.lookOnly` is true and the interface
  says it is a preview. The second engine review read this path and found no way for the
  default build to change a game folder (`REVIEW-ENGINE-2.md` section 3; read, not run).
- **With it:** the core keeps the real platform as well and uses it only inside the
  commands in `src-tauri/src/core/changes.rs`, one change at a time. The engine is wired
  in only here. This build has been tested end to end on fake installs
  (`src-tauri/tests/changes.rs`). **It has never been run against a real install.**

### 6.10 Where state lives: journal and restore points

Decided 2026-12-09 (FAILURE-MODES A-05), built:

- **Per game version, beside `WTF`:** `<version folder>\Linkstone\` holds `journal.jsonl`,
  `lock` and `restore-points\<yyyymmdd-hhmmss>-<random>\`. Same drive as the settings, so
  every move is an instant rename; found the same way whichever Windows user (or elevated
  run) opens the app; beside `WTF`, so a "rename WTF" reset does not carry it off.
  Uninstalling the version takes its restore points with it; History says so. Whether
  Battle.net's "Scan and Repair" leaves the folder alone is unverified.
- **App data** (Tauri's app local data folder: `%LOCALAPPDATA%\io.github.egsherlock.linkstone\`
  on Windows): preferences and logs only. Losing it loses nothing that matters (AP-02).

**The journal** (`linkstone_core::journal`): one JSON object per line,
`{v, seq, op, unit, step, phase, ts, data, crc}`; `phase` is intent or done; `seq` strictly
increasing; `crc` a CRC-32 of the line without its own field; paths stored losslessly
(A-08); each append flushed before it returns. A damaged last run of lines is a torn tail
and is ignored (and acknowledged with a `torn_tail` record by the next writer); a damaged
line elsewhere, a non-increasing `seq` or a bad checksum means the version goes look-only
(CR-03); a newer `v` means look-only too (CR-07). The lock file is held open with no
sharing for every change and every recovery (I-6); planning only probes it
(`lock_held`), so it never makes another window's run fail (first review M-3).

**Restore points** (`linkstone_core::restore`): each holds `manifest.json` (what came from
where, relative to the version folder, with counts, sizes and hashes), `How to put this
back.txt` in player language, a `files` folder mirroring the version folder, and, when
needed, `links.json`. **A restore point never holds a link** (second review N-1): a link
being replaced is removed and its stored target written into the manifest; links found
*inside* a settings folder are recorded exactly in `links.json` (kind, stored target, print
name), taken out before the folder is moved in, and re-created exactly with
`recreate_dir_link` when the folder comes back. A folder holding a file symbolic link is
left alone. Nothing in the code deletes a restore point. Ordering always comes from the
journal's sequence number, never from times (CR-06).

### 6.11 The engine: plan and run

The app calls, per version: `recover` at start, `plan` for the review screen (changes
nothing), `exec` to apply a plan, `history` for History. Request kinds: link, fix, update,
change main, unlink all, take over (another tool's setup), bring back (an earlier
operation).

- **Survey, then plan.** The planner classifies every account folder (K0-K9) by identity
  against the main, walks every component without following links (I-2), checks the game,
  the drive, the lock, case-sensitive folders and accounts that are the same folder
  (second review N-6), and produces per account an ordered list of steps (make restore
  point, move, make link at T, place, verify, take out or re-create an inner link, adopt,
  write temp, copy tree, and so on), what each account loses, notes, **questions** the
  user must answer (which settings win, replace a read-only file, accept a partial backup,
  a damaged link record, an old link that now leads into the game, a main other than the
  one existing links lead to) and **blockers**.
- **The main of record comes from the install.** The main is the one named by the last
  committed operation in the version's own journal (sweeps excluded), not the app's
  preferences (first review H-1). A caller whose main disagrees gets a blocker; the app
  corrects its preferences. With no journal, if existing links lead to another account
  than the chosen main, the plan asks first (second review N-2).
- **The plan shown is the plan run.** A plan carries a hash of everything it was built
  from; `exec` takes the lock, rebuilds the plan and refuses a stale one with the fresh
  plan to show (I-3).
- **Account by account.** Every step is journalled with an intent before and a done after
  (I-4), through the version fence: nothing outside the version folder is changed, checked
  by walking up by handle without following links. The game is checked before and after
  each account. A failure puts that account back and the others stay done. Refused changes
  are retried briefly, then diagnosed into three causes (a file open, with the program
  named; the folder itself held; no permission).
- **The main's folder is pinned by identity for the whole run** (first review H-2): before
  each link is made and at each verify, it must be the same plain folder inside the version
  folder; otherwise the run stops with `main_folder_changed` and the current account is put
  back.
- **Departures from FAILURE-MODES' tables**, all reviewed (`REVIEW-ENGINE.md` section 2,
  updated in `REVIEW-ENGINE-2.md` section 5): an old link is parked beside P, the new one
  placed and verified, then the old one removed; copies move the old file into the restore
  point and move the verified temp into place, so `replace_file` is never used; an
  account's copies roll back together; a change of main has no direct bring back (the user
  changes the main back, and bring back of an older operation is refused); crashes are
  simulated at call boundaries and as torn single calls.

### 6.12 Recovery and history

At start, per version and before anything else: take the lock, read the journal, reconcile
every unfinished operation from what is on disk ("before the link is in place, put back;
once it is in place, finish"), then tidy Linkstone's own leftover temp names (EX-18), only
those whose stored target matches the journal. Recovery is itself journalled, so it can be
interrupted and run again; it checks the game before each account. Anything that matches no
expected state is left alone: the version goes look-only with a precise reason and a step a
person can follow ("attention"). `history` reads the journal and the restore points
(including ones the journal does not name, "Found on disk", CR-04) for the History screen.

The scan crate reads the same journal without the lock to tell "Needs fixing" from "Not
linked" for accounts that hold their own folder; link state itself always comes from the
disk. It takes its record names from the engine's `records` module so the two cannot
drift.

---

## 7. Testing

### 7.1 Rust tests

Run with `cargo test --workspace`. Every fixture is a fake install built by
`linkstone-testkit` in a temp folder.

| Crate | Tests |
|---|---|
| `linkstone-core` | `classify`, `journal`, `restore`, `windows_fs`, `windows_links` (real junctions), `unix_platform`, `streaming`, `session_and_probes`, `engine_support`, `std_behaviour` (pins what the standard library does on Windows) |
| `linkstone-testkit` | `kit` (the kit itself, including the fence) |
| `linkstone-engine` | `link`, `safety`, `crash` (7.2), `props` (property tests), `review` and `review2` (the reviews' scenarios). All Windows-only: they make real junctions |
| `linkstone-scan` | `detect`, `propose`, `status`, `view_and_report` (`insta` snapshots in `tests/snapshots/`) |
| `linkstone-app` | `commands` (every command's result against `CONTRACT.md`, and nothing in the fake game folder changed); `changes` (7.4) |

### 7.2 Crash recovery

The journal states and recovery rules are FAILURE-MODES section 4's, and its section 6 test
list is the authority for what must be tested. The machinery (`crates/linkstone-engine/tests/crash.rs`):

- The test kit's `FaultyPlatform` wraps the real `Fs` and `LinkOps` with call counting and
  injects a failure (access denied, disk full, sharing violation, destination exists), a
  crash before or after call N (it panics out without cleanup, leaving disk and journal as
  a power cut would), or a torn single call (an empty folder or a partial file at the
  step's own temp name).
- For each request kind: count the calls of a clean run, crash at each, run recovery,
  assert the invariants; crash inside recovery too, and recover again.
- **Two depths.** `cargo test -p linkstone-engine` runs a representative sample (about two
  minutes for the engine suite). `LINKSTONE_EXHAUSTIVE=1 cargo test -p linkstone-engine`
  runs every crash point in both forms and more property cases (build with `--release` to
  measure the large-folder cost).
- **Invariants:** every account folder is either as before or a verified link to the main;
  no file is lost (everything is in place or in a restore point the journal names);
  recovery run twice changes nothing the second time; the main's folder is never modified.

Not built: a real process kill (`TerminateProcess` / `SIGKILL`) test.

### 7.3 Front end

`npm run typecheck`, `npm run lint`, `npm run test` (Vitest with jsdom and Testing Library
against `MockBackend` scenarios: the right sentence and main button per card, progress
rows, the status rule for every scenario, banned words never rendered), `npm run build`.
`TauriBackend` is tested with Tauri's IPC mocks for command names and argument shapes.
`node scripts/screenshots.mjs [filter]` (or `npm run shots`) captures every scenario and
screen with headless Edge from the running dev server at 980 x 680 and 860 x 600 into
`.dev/screenshots/`.

### 7.4 End to end

`cargo test -p linkstone-app --features changes` runs `src-tauri/tests/changes.rs`: the
same command handlers the window calls, with the engine on, on fake installs: every request
kind, waiting for the game and cancelling, the game opening mid-run, stale plans, a crash
and recovery at the next start, `busy`, read-only files, a look-only version, the main's
folder replaced mid-run, links inside a settings folder, undo across a main change. After
every step the disk and what `version_detail` reports are both checked. Windows only.

There are no WebDriver tests of the real window. The plan, if wanted: a few smoke tests on
Windows CI with WebdriverIO's Tauri service, compiled only with an `e2e` feature that
release builds never enable.

### 7.5 Examples that read the real install

In `crates/linkstone-scan/examples/`. Both are run only as `CLAUDE.md` allows.

- `scan_summary` (`cargo run -p linkstone-scan --example scan_summary`): scans the real
  default locations read-only and prints an anonymised summary: counts only, no names,
  numbers or paths. Writes nothing.
- `rehearsal` (`cargo run --release -p linkstone-scan --example rehearsal`): copies each real
  version's settings tree into one fresh temp folder, reading the source only (no handle
  with write or delete access to a source path exists in the program, and detection reads
  it through a platform that refuses and counts every change), then runs the whole life
  cycle on the copy through the app's own calls (link, a simulated game-update reset, fix,
  change main and back, bring back, unlink all, with crash checks) and compares listings
  after every step. Every change passes the test kit's fence first. The report is
  anonymised. `--fake` builds its own fake source instead of reading the real install.

### 7.6 By hand on a real install (the owner, per run, with permission)

Never automated. Each run needs the owner's say for that specific run. Order agreed in
`REVIEW-ENGINE-2.md` section 7: the rehearsal on a copy first; then a build with `changes`
on, from a clean checkout, on one real account that is not the main and has no links
inside its folder, with a manual copy of the whole `WTF` folder kept outside the game. Then
FAILURE-MODES section 6 items 25-28 (a game patch on a linked install, Battle.net "Scan and
Repair" with a `Linkstone` folder present, a Program Files install, copied keybinds and
macros kept after login and logout); Forever and one Classic version; a test realm; an
unsigned exe downloaded through a browser (SmartScreen, Defender); a PC without WebView2
(or the simulation); a Windows 10 PC. Mac: the checklist in `MAC.md` section 8, run by a
Mac owner.

---

## 8. CI on GitHub Actions

### 8.1 `test.yml` (every push and pull request; built)

Actions are pinned by commit. Jobs:

| Job | Runner | Runs |
|---|---|---|
| `windows` | `windows-latest` | `npm ci`; the ban grep (`remove_dir_all`, `process::Command` under `crates/` and `src-tauri/src/`); `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` (real junctions); `git diff --exit-code src/bindings`; `npm run typecheck`, `lint`, `test`, `build`; `npm run app:build` and the exe uploaded as an artifact for 7 days |
| `linux` | `ubuntu-latest` | `cargo fmt`; clippy on the workspace without the app crate (it needs WebKitGTK); `cargo test -p linkstone-core -p linkstone-testkit -p linkstone-scan` (real symlinks) |
| `deny` | `ubuntu-latest` | `cargo deny check` |
| `macos` | `macos-latest`, weekly, on tags and by hand only | `cargo check --workspace --all-targets`; the core, test kit and scan tests |

**Not run in CI:** the app's end-to-end tests (`--features changes`), the exhaustive engine
suite, the engine tests on Linux or macOS (they are Windows-only), and any build with
`changes` on. The repo's first GitHub runs were on 2026-12-09; the first failed on a
Linux-only lint and a comment the ban grep read as code, both fixed in `061f5c8`.

### 8.2 Releases (not written yet)

Planned `release.yml` (manual dispatch or a `v*` tag; never publishes on its own): Windows
`tauri build --no-bundle`, the exe renamed `Linkstone-<version>.exe` with its SHA-256,
uploaded to a **draft** release. macOS: a universal `.dmg` as a workflow artifact for
testers, ad-hoc signed; no Mac release until Developer ID signing and notarisation are paid
for and a Mac owner has run the `MAC.md` checklist. The owner publishes the draft by hand.
No tag, push or release happens without the owner's word.

### 8.3 Minutes and money (private repo)

GitHub states included Actions usage as money (docs read on 2026-12-09): $12 a month on
GitHub Free, $18 on Pro. Per-minute rates for standard runners: Linux $0.006, Windows
$0.010, macOS $0.062, so roughly 190 macOS minutes a month on Free. Public repositories use
standard runners free. That is why the macOS job runs weekly, on tags and by hand only.
Keep a spending limit of $0, and `concurrency` cancels superseded runs (built).

---

## 9. Front end

| Part | As built |
|---|---|
| Build | Vite 8.4 and `@vitejs/plugin-react` 6.3, Node 22 |
| Framework | React 19 |
| Language | TypeScript 6.0 (not 7: `typescript-eslint` supports below 6.1 only) |
| Styling | Tailwind CSS 4.3 via `@tailwindcss/vite`; design tokens as CSS variables in `src/index.css`. **Dark theme only**; a light theme is one more block of palette values |
| State | React state and context; the real state lives in Rust. No router: screens are states |
| Icons | `lucide-react` (tree-shaken) |
| Fonts | The system UI font (Segoe UI Variable on Windows, `-apple-system` on Mac); Cinzel (bundled, `@fontsource-variable/cinzel`) for the wordmark only |
| Motion | `motion` 15 and CSS, per `docs/ux/MOTION.md`; loops pause while the window is hidden |
| Tests | Vitest 5.1, jsdom, Testing Library |
| Lint | ESLint 9 with `typescript-eslint` and react-hooks |

All user-facing text lives in `src/text/en.ts`. Wording the owner has not reviewed is
marked there.

---

## 10. Risks

| Risk | Mitigation |
|---|---|
| **The engine has never touched a real install** | The look-only default build; the rehearsal on a copy; then one real non-main account with the owner's word and a manual copy of `WTF` (`REVIEW-ENGINE-2.md` section 7) |
| **WebView2 missing or broken** on some Windows 10 PCs (AP-01) | Checked before the window with a native message box (built, not tried). Later, an installer with `embedBootstrapper` |
| **Antivirus and SmartScreen** on an unsigned exe | CI-only release builds, hashes, WDSI submission, signing when possible, no packers (3.5). Not tried yet |
| **Unsafe Win32 code** (links, identity, Restart Manager, message box) | Confined to the platform layer and the WebView2 check; `unsafe_code` denied elsewhere; real-NTFS tests on every push |
| **Two languages and an IPC boundary** can drift | ts-rs generated types, the command-name and capability tests, mocks typed by the bindings, the CI diff check |
| **Destructive file code** | Workspace-wide clippy bans, no recursive delete anywhere, a walker that never follows links, the version fence, crash and link tests (6.5, 7.2) |
| **Detection and engine naming different mains** after a stale sweep (second review N-8) | Open: the scan crate still takes the main from every committed operation, sweeps included; the engine skips sweeps (section 11) |
| **macOS** without an Apple Developer account, and the unproven Mac client behaviour through a symlink | No Mac release without Developer ID and notarisation and the `MAC.md` checklist on a real Mac |
| **Tauri 3 churn** | Stay on 2.x; pin the minor |
| **Dependency tree** of several hundred crates | `cargo deny` in CI, committed lockfile, minimal features |

---

## 11. Build plan and where things stand

Milestones, as planned on 2026-12-09, and their state at `061f5c8`:

0. **Toolchain and skeleton.** Done: workspace, toolchain pin, release profile, capability
   file, CSP, hidden-until-rendered window, WebView2 check, single instance, log, CI.
   Measured: exe size 3.4 MB. Not measured: startup time, what Defender and SmartScreen do.
1. **Detection.** Done: installs, versions, accounts, licence names, characters, last
   played (`CHARACTERS.md`), old installs, hand-added folders, the main proposal, login
   groups, preferences, the report. The look-only app has shown the owner's own installs,
   accounts and characters (commit `4e4c282`), and the character rules were checked on his
   install read-only (`CHARACTERS.md`).
2. **Checks.** Done: game running by file identity, drives on final paths, cloud folders
   and placeholders, elevation and other-user starts, case-sensitive folders, the lock
   probe. Not done: Battle.net busy (no signal; `battleNetBusy` is always false), ReFS
   self-test (FAILURE-MODES FS-02).
3. **Engine.** Done: journal, restore points, planner, executor, recovery, bring back,
   history, with the crash suite. Reviewed twice; every High and Medium finding is
   addressed in the code (second revision, `57b7ff6`). Not done: blocking Windows shutdown
   mid-run (CR-08).
4. **Commands and interface.** Done, in the look-only build; with `changes` on, tested on
   fake installs only.
5. **Ongoing care.** Done: open-time check, changed-on-main detection, new-licence
   detection, change main, History and bring back, Settings, unlink all, "Copy report",
   take over another tool's setup. Not built: "Back up everything now", the opt-in update
   notice (6.8).
6. **Windows release.** Not started: `release.yml`, code signing, the by-hand list of 7.6.
7. **macOS.** The Unix platform layer compiles for macOS and Linux and its tests run in CI
   (Linux on every push, macOS weekly). Nothing has run on a real Mac; no Mac build is
   made.

**Not verified** (say so whenever it matters): any run of a `changes` build against a real
install; any run on macOS or Linux beyond compiling and the core, test kit and scan tests
in CI; the exhaustive engine suite and the app's end-to-end tests outside a developer
machine (not in CI; whether and when they last ran green is not recorded); Windows code
signing; SmartScreen behaviour; the missing-WebView2 path.

**Open findings from the second review** that the code does not settle yet: N-8 (detection
reads the main from every committed operation, sweeps included; the engine skips sweeps),
N-10 (Fix may label a user's own `Blizzard_*` files "reset by a game update"), and the
accepted ones (N-5 a link appearing where an old folder goes back ends look-only, N-7 the
lock probe can rarely make a real lock attempt fail).

**Next, in order** (`REVIEW-ENGINE-2.md` section 7): run the exhaustive suite and
`src-tauri/tests/changes.rs` green on Windows; the rehearsal on a copy of a real settings
folder; then, with the owner's word for that run, a build with `changes` on one real
non-main account.

---

## Sources

- Tauri: https://v2.tauri.app/start/prerequisites/ ,
  https://v2.tauri.app/concept/size/ , https://v2.tauri.app/distribute/windows-installer/ ,
  https://v2.tauri.app/develop/calling-frontend/ ,
  https://v2.tauri.app/develop/tests/webdriver/ ,
  https://github.com/tauri-apps/tauri/releases (2.13.0, 3.0.0-alpha.6),
  https://github.com/tauri-apps/tauri-action/releases (v1.0.0)
- Source read on crates.io: `tauri-build` 2.8.0, `tauri-utils`, `webview2-com-sys` 0.39.1,
  `tauri` 2.13.0 and `wry` 0.58.2, `junction` 2.1.0 (why it is not used)
- Rust: https://doc.rust-lang.org/beta/rustc/platform-support/windows-gnu.html
- Microsoft: https://learn.microsoft.com/en-us/visualstudio/install/workload-component-id-vs-build-tools ,
  https://learn.microsoft.com/microsoft-edge/webview2/how-to/static ,
  https://textslashplain.com/2024/11/15/best-practices-for-smartscreen-apprep/
- GitHub: https://docs.github.com/en/billing/concepts/product-billing/github-actions
- Registries: crates.io and npm, read 2026-12-09
