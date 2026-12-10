# Linkstone architecture

How Linkstone is built, tested and shipped. Written 2026-12-09 for Tauri 2 (Rust core, web
UI), Windows first, macOS second, and brought into line with the code twice the same day
(last at commit `af6b961`). `DESIGN.md` and `docs/ux/` say what the user sees;
`RESEARCH.md`, `CHARACTERS.md` and `COPY-OPTIONS.md` hold the file facts;
`FAILURE-MODES.md` is the authority for every failure case, the journal and recovery state
machine, and the engine test list; `REVIEW-ENGINE.md`, `REVIEW-ENGINE-2.md` and
`REVIEW-ENGINE-3.md` and `REVIEW-ENGINE-4.md` are the four independent reviews (a later one
over an earlier one); `MAC.md` holds the macOS facts;
`DECISIONS.md` records why; `LINUX.md` holds the Linux facts.

**Since 2026-12-10, night** (`DECISIONS.md` top section) Windows, macOS and Linux are all
release targets, built by `release.yml` (8.2); macOS and Linux are previews that have never
been run against a real install. On Linux the game runs through Wine and Linkstone works on
the files inside the Wine prefix. Sections marked "(2026-12-10)" were brought into line
then; elsewhere "Windows" in a heading means what it says.

**Where things stand.** Six Rust crates and a React interface are built. Built without the
Cargo feature `changes` the app is look-only: it refuses every write under a game folder in code; it can still make a
backup ("Back up everything now") in a folder the user picks outside the game. The engine
that changes files is built and tested on fake installs, and is wired into the app only
with the Cargo feature `changes`, which `npm run app:build` (the exe people use) has
switched on since 2026-12-09. When this was written no build with `changes` on had been run against a real
install. Section 11 lists what is not built and not verified.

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

It needs only the WebView2 Runtime. It writes: its app data folder (`preferences.json`,
`app-settings.json` with the remembered backup folder among the backup settings,
`backups.json`, the list of backups made, `backup-ledgers/` with one ledger per backup of
what its run created, any damaged or too large one of those files kept beside itself as
`<name>.<stamp>.damaged`, and logs; section 6.10), the WebView2 user-data folder, the
backup folder: the one the person chose and Linkstone remembers, or by default
"Linkstone backups" in their Documents folder (in their user folder when Documents is not
found or not a plain folder), made by the first backup that needs it (6.13; never under a
game folder), a folder picked each time for "Back up everything now", and,
only in the `changes` build and only inside each game version it changes, that version's
`Linkstone` folder (journal, lock, restore points). No admin rights and no registry writes (the
sign-in entry for the update notice is designed, not built; 6.8).

`npm run app:build` builds the exe people use, `target/release/linkstone.exe`, with the
`changes` feature. `npm run app:build:look-only` builds a look-only exe into its own
folder, `target/look-only`, so it can never overwrite the real one or be mistaken for it;
it is for seeing the real window start without a build that can change files
(`DECISIONS.md`, 2026-12-09 afternoon, "one exe").

**App identifier:** `io.github.egsherlock.linkstone` (in `tauri.conf.json`; final since
2026-12-10, `DECISIONS.md`). A build has been given out, so it never changes: it names the
web view's data folder and the app data folder on every system (Windows
`%LOCALAPPDATA%\io.github.egsherlock.linkstone`, macOS `~/Library/Application Support/...`,
Linux `~/.local/share/...` or under `$XDG_DATA_HOME`; Tauri's `app_local_data_dir`).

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

### 3.6 macOS (2026-12-10)

`npm run app:build:mac` (`tauri build --target universal-apple-darwin --bundles app,dmg
--features changes`) makes one universal app (Apple silicon and Intel) in a `.dmg`, with
the settings in `src-tauri/tauri.macos.conf.json`: minimum macOS 12, ad-hoc signed
(`signingIdentity` `-`), hardened runtime, **not notarized** (no Apple developer account;
`DECISIONS.md` item 5). A downloaded copy opens only after its quarantine mark is removed
(`MAC.md` 5). Built only on a macOS runner (`release.yml`); never run on a real Mac.

### 3.7 Linux (2026-12-10)

`npm run app:build:linux` (`tauri build --bundles appimage,deb --features changes`) makes
an AppImage and a `.deb`, x86_64 only, with the settings in
`src-tauri/tauri.linux.conf.json` (Tauri merges it only when building on Linux). Built on
Ubuntu 22.04 (glibc 2.35) so it runs there and on newer systems. The window is WebKitGTK
4.1: the `.deb` depends on it, the AppImage carries it. AppImages need FUSE 2 on the
machine (`libfuse2`, `libfuse2t64` on Ubuntu 24.04 and later) or
`--appimage-extract-and-run` (FAILURE-MODES AP-07). Built only on a Linux runner; the
game side has never been run (`LINUX.md`).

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
scan and re-validates them before acting (I-1, I-2, the version fence in 6.11). Two paths
come from the user, both through a folder picker opened by Rust, never from JavaScript:
"Find it myself", whose result is only ever read, and the destination of "Back up
everything now", which is checked to be outside every game folder before anything is
written there (6.13).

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
`unblocked`, `finished`, and `backupProgress` (files and bytes done of the total). Progress
counts accounts, never files, except for a backup.

---

## 5. Rust crates and dependencies

Versions in the root `Cargo.toml` (`[workspace.dependencies]`, crates.io on 2026-12-09);
every crate inherits them with `workspace = true`.

### 5.1 The workspace

| Crate | Does | Depends on (Linkstone crates) |
|---|---|---|
| `linkstone-core` | The platform layer (links, the `Fs` wrapper, identity, volumes, processes, sessions, where the app runs from, why a change was refused), classification of what is at a path, the journal, restore points, the folder walker, shared model types. Pure Rust, no Tauri | none |
| `linkstone-testkit` | Fake WoW installs in temp folders, the fence that stops tests writing outside their temp folder, a fault-injecting platform (failures, crashes, torn calls), fixtures that mean the same on every OS, fake clock and processes, tree snapshots | `linkstone-core` |
| `linkstone-engine` | Plan, run, recover, history, bring back, the settings merge | `linkstone-core` |
| `linkstone-backup` | "Back up everything now": a version's whole settings folder copied to a folder the user picks, verified by hash. Reads game files only | `linkstone-core` |
| `linkstone-scan` | Finding installs, versions, accounts, characters (with class), last played, licence names; link state; checks; status; the main proposal; preferences; the plain-text report; the types the interface reads. Reads game files only; reads the journal through the engine's own record names and copy-history reader | `linkstone-core`, `linkstone-engine` |
| `src-tauri` (package `linkstone-app`, exe `linkstone.exe`) | The app: the window, the commands, their state, the look-only guard, the close guard, the WebView2 check. Thin: detection is the scan crate, changes are the engine, backups the backup crate | `linkstone-core`, `linkstone-scan`, `linkstone-engine`, `linkstone-backup` |

`linkstone-testkit` is a dev-dependency of the other crates. No crate depends on the app.

### 5.2 External crates in use

| Job | Crate | Used by |
|---|---|---|
| Win32 calls (links, identity, volumes, Restart Manager, sessions, message box, shutdown reason) | `windows-sys` 0.101 | core, testkit, app; engine tests (memory measurement) |
| Unix calls (`statfs`, `renamex_np`/`renameat2`, `fcntl`, `*at` calls, libproc on macOS) | `libc` | core, testkit |
| Processes with full exe path | `sysinfo` 0.40 (`system` feature only). Windows only in the scan crate since 2026-12-10: Linux reads `/proc` and macOS libproc through the core's `NativeProcesses` | scan (Windows), app (the OS version line) |
| Battle.net's `product.db` | `prost` 0.14, hand-written message structs for the known fields only; no `.proto`, no `build.rs` | scan |
| Serialisation | `serde`, `serde_json` | all |
| Time | `jiff` 1.1 (not `chrono`) | all |
| Hashing (copies, "changed on main", restore points, backups) | `sha2` 0.11 (built optimised even in test builds: a 120 MB folder hashes in 0.5 s instead of 10 s) | core, engine, scan, testkit |
| IDs | `uuid` (v4, v7) | core, engine, app |
| Errors | `thiserror` 2 | core, engine, scan, backup |
| Logging | `log`; `tauri-plugin-log` in the app | scan, app |
| TypeScript types | `ts-rs` 12 | scan, app |
| Tests | `tempfile`, `proptest`, `insta`, `rstest` | testkit and dev-dependencies |

`zip` and `dunce` were removed from the workspace (`b5d0c9b`): the backup is a browsable
folder, not a zip.

**Links are the project's own code**, not the `junction` crate: `junction::create` passes
the target through `GetFullPathNameW`, which trims trailing dots and spaces from names, so
the link would point at a different name (I-10, FS-09). Creation, reading and removal are
written over `windows-sys` in `crates/linkstone-core/src/platform/windows.rs` (6.3).

### 5.3 Tauri plugins

| Plugin | Version | Use |
|---|---|---|
| `tauri-plugin-single-instance` | 2.5.5 | A second launch focuses the first window |
| `tauri-plugin-log` | 2.10.2 | Rotating log file in the app's log folder; "Copy report" does not read it today (the report is built from the scan, the cards and the switches, and the interface adds the last error shown) |
| `tauri-plugin-opener` | 2.7.3 | Open a folder in File Explorer or Finder, a fixed URL, Windows Security's page; from Rust only |
| `tauri-plugin-dialog` | 2.9.0 | The folder pickers ("Find it myself", the backup destination), from Rust commands |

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
  scripts/screenshots.mjs  scripts/ci-wine-check.sh (CI only: the live Wine checks)
  Cargo.toml            workspace: members ["src-tauri", "crates/*"]; versions; lints
  rust-toolchain.toml  clippy.toml  deny.toml
  crates/linkstone-core/  linkstone-testkit/  linkstone-engine/  linkstone-backup/
         linkstone-scan/
  src-tauri/            the app: src/, tests/, capabilities/, windows/ (manifest),
                        icons/, tauri.conf.json, tauri.macos.conf.json,
                        tauri.linux.conf.json, Info.plist, build.rs, dev-server.mjs
  .github/workflows/    test.yml, mac-app.yml, release.yml
  target/  dist/  node_modules/  .dev/   build output and local scratch, git-ignored
```

All build output stays inside the repo. Scripts and configs use relative paths only.
`src-tauri/dev-server.mjs` starts or reuses the Vite dev server through Vite's own API, with
no shell and no child process.

### 6.2 Inside the crates

`linkstone-core`:

| Module | Does |
|---|---|
| `platform` | The traits of 6.3, with `windows` and `unix` implementations; `denial` (why a change was refused: a file open with the program named, the folder itself held, or no permission); `session` (elevated, another user); `processes` (running images matched to a version by identity, including inside a macOS `.app`; on Linux also by short name and command word, for a game run through Wine; the native probe over `/proc` and libproc); `mounts` (Linux file system types from `/proc/self/mountinfo`, the refuse and network lists); `location` (run from a zip, or from App Translocation on macOS) |
| `classify` | What is at a path: K0-K9 of FAILURE-MODES section 2, by identity against the main |
| `journal` | The write-ahead journal and the per-install lock (6.10) |
| `restore` | Restore point folders, `manifest.json`, `How to put this back.txt`, checks by size or content (6.10) |
| `walk` | A folder walker that never descends into a link |
| `model`, `error` | IDs, temp names, lossless paths (`EncodedPath`, UTF-16 units), errors |

`linkstone-engine`: `input` (what the caller gives: the version, its accounts, the request,
the answers to questions), `plan` (survey and planner), `steps` (the primitive steps, how
each is done, probed and put back), `runner` (journals every step), `exec` (runs a plan),
`recover`, `history` (History and what each account had before linking), `records` (the
journal's record names and the one shared reader of copy history), `settings` (the
settings merge, 6.11), `fence` (the version fence), `game` (the game check),
`case_names` (Linux: names that differ only in case, FAILURE-MODES EX-26), `content`
(folder descriptions without reading file contents), `attention`, `progress`, `error`.

`linkstone-backup`: `plan` and `run` in `lib.rs`, `walk` (reads the source: list, facts,
inspect; never follows a link), `names` (the backup folder's name), `times` (carrying
modified times over), `describe` (the manifest and the note).

`linkstone-scan`: `product_db`, `detect` (installs, versions, accounts, licence names,
characters, class, last played; `detect/wine` finds Wine prefixes on Linux and turns
Battle.net's Windows paths into real ones, `LINUX.md` 3), `links` (each account's link state against the main),
`history` (what the journal says, read without the lock), `propose` (the suggested main,
its warnings, each account's default), `checks` (game running, drives, cloud folders,
session, lock: the blockers), `watch` (the main's copied files and settings groups by
digest), `status` (every account's status and the version card from one evaluation),
`settings` (the preferences file, its only write, in the folder the caller gives),
`report` ("Copy report"), `view` (the types the interface reads), `codes`, `disk`.

`src-tauri`: `commands` (the Tauri commands), `core` (everything the commands do, without
Tauri, so tests run the same handlers; `core/changes.rs` holds the commands that change
game files, `core/backup.rs` the backup), `guard` (the look-only wrappers and the backup's
narrow writer, 6.9), `close_guard` (6.14), `wire` (types on the wire), `engine_map`,
`history`, `probes`, `app_prefs`, `webview`, `bindings`, `command_names`.

### 6.3 The platform layer

Everything that differs between Windows, macOS and Linux, or that tests must fake, sits behind
traits in `linkstone_core::platform`. Code outside that module never calls `windows-sys` or
`libc` directly for file work, and never moves, writes or removes anything except through
`Fs` and `LinkOps`, so the test kit can fail or "crash" any call.

| Trait | Calls |
|---|---|
| `LinkOps` | `create_dir_link(temp, target)` (at a temporary name; fails if it exists, A-04), `inspect(path)` (what is there, read without following the last component), `remove_dir_link` (a verified link, I-7), `recreate_dir_link` (put a link back exactly as it was stored, even a broken one) |
| `Identity` | `identity` (volume serial and file ID, following links), `identity_no_follow`, `require_real_components` (I-2), `final_path` |
| `VolumeProbe` | `volume` (file system, link support, remote), `free_space`, `cloud_sync`, `case_sensitive_dir` |
| `ProcessProbe` | `running_processes` (full exe paths; on Linux also each process's short name, its threads' short names and the words of its command line, as raw bytes), `running_processes_now` (a fresh list, which the engine's checks during a run use; L5-5) |
| `Clock` | `now` |
| `Fs` | `move_exclusive` (fails if the destination exists), `replace_file` (the one deliberate replace, for a verified temp file; the engine does not use it), `write_new_file`, `append_sync`, `create_dir`, `read_file`, `read_own_file` (Linkstone's own files, never through a link), `read_dir`, `file_info`, `sync_dir`, `clear_read_only` and `restore_read_only` (unlock a file the user agreed to replace, lock it again on roll-back), `is_system_litter` (Finder's `.DS_Store` and the like, never counted), `remove_own_file`, `remove_own_empty_dir` (both by identity, I-11), `try_lock`, `lock_held` (probes without taking the lock), `hash_file` and `copy_file_fresh` (streamed) |

**No default methods.** The `Fs` and `LinkOps` traits have no default bodies: every
implementation, including every wrapper (the look-only guard, the backup's writer, the test
kit's fault injector), must implement every call or name a shared fallback from
`linkstone_core::platform::fallback` explicitly. Reason: three calls with default bodies
had silently gone around the app's wrapper (commit `af6b961`). Linkstone's own files (the
journal, the lock, manifests, the app's preference files) are never opened through a link,
on either platform.

**Windows** (`platform/windows.rs`): every path carries the `\\?\` prefix and is built from
names as enumerated, never trimmed (I-10). Links are NTFS junctions made at T by
`CreateDirectoryW` plus `DeviceIoControl` with `FSCTL_SET_REPARSE_POINT`; the stored target
is the final path of the main's folder, never a `subst` letter (FS-06); the new link is read
back and must resolve to the target's identity. Removal opens the link with
`FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS` and `DELETE`, checks tag and
stored target from that handle, clears read-only on the link object if set, and deletes
through the same handle. Identity is the 128-bit `FILE_ID_INFO`. Moves are `MoveFileExW`
with write-through and without replace or copy-allowed, so a name clash or a cross-volume
move fails. A Windows file symbolic link at a settings path is seen as a file link (K7)
and that account is left out (FAILURE-MODES EX-14).

**Unix** (`platform/unix.rs`, macOS and Linux): relative symlinks (`../<main>/SavedVariables`)
built beside P and renamed into place; identity `(st_dev, st_ino)`; `statfs` for the file
system. Moves never replace: `renamex_np` with `RENAME_EXCL` on macOS, `renameat2` with
no-replace on Linux; where a volume does not support that, a safe fallback (a hard link
then removal for a file or link; a checked-absent rename for a folder). Every symlink is a
link whatever it points at: one to a file, to nothing, to itself, in a loop, or with empty
text is broken (K6) and is never re-created with empty text. Removal works relative to the
link's parent folder (`fstatat` without following, `readlinkat` compared with the journal
byte for byte, `unlinkat`). On macOS every flush is `F_FULLFSYNC`, the Locked flag counts as
read-only, Finder's `.DS_Store` never counts as a game file, and App Translocation is
detected. Details and what is unverified: `MAC.md`.

**Linux** (same `platform/unix.rs`, 2026-12-10): the file system type comes from
`/proc/self/mountinfo` (`platform/mounts.rs`), else `statfs`'s magic number; the FAT
family, NTFS in every form and every FUSE type are refused, network types are remote, and
mounts under `/media/` and `/run/media/` are removable (FAILURE-MODES FS-16). The process
probe reads `/proc` and keeps each process's short name and command word, so a game run
through Wine is found by name (6.15). Names that differ only in case are refused in the
engine and the scan (EX-26). Details and what is unverified: `LINUX.md`.

**Files are copied fresh** (create, write, flush; normal attributes), never with a system
copy call that would carry a read-only flag over (CP-09). Hashing and copying stream; the
engine plans without reading file contents (a 120 MB main plans in about half a second).

### 6.4 Commands

The full list, request and response shapes are `src/api/CONTRACT.md`; the names are
`src-tauri/src/command_names.rs`. Rust is the source of every shape (6.6). In short:

| Group | Commands |
|---|---|
| Start and look | `app_info`, `recover_pending`, `scan`, `version_detail`, `list_characters`, `propose_main`, `blockers`, `history`, `copy_report` |
| Choices that write only preferences | `set_main`, `put_off_first_run`, `get_settings`, `set_settings`, `set_account_prefs`, `dismiss_question`, `dismiss_found_linked`, `set_version_hidden`, `set_version_removed` |
| Changing game files (6.9) | `build_plan` (link, repair, update, change main, unlink all, unlink chosen accounts), `apply_plan`, `cancel_waiting`, `preview_undo` and `undo` (optionally for chosen accounts); `recover_pending` acts only in the `changes` build |
| Backup, in every build (6.13) | `backup_everything`, `cancel_backup` |
| Not built | `set_update_notice` (answers `notAvailableYet` in every build) |
| Opening things, from Rust | `pick_folder`, `reveal_version_folder`, `open_restore_point`, `open_system_settings` |

Errors are a `UiError` with a code the interface maps to words in `en.ts`; detail is shown
only inside "Copy report". A detail from an engine, core or platform error never holds a
full path (it would carry the Windows user name): a path in its message is relative to
the version folder where that is known (`linkstone_core::model::shown_path`), otherwise its
last two names (`short_path`). Both go through one function (`shown_names`), worked out on
the whole path before it is shortened, that shows as `*`:

- the user name: the name directly after a `Users` folder (Windows and macOS, any case)
  or a `home` folder (Linux), so a picked `Desktop` shows as `*\Desktop` and the default
  backup folder in the user folder as `*\Linkstone backups`. The default in Documents shows
  as `Documents\Linkstone backups` (its last two names), wherever Documents is:
  `...\Users\<name>\Documents`, `...\Users\<name>\OneDrive\Documents`, or redirected where
  no `Users` or `home` folder is above it (`D:\Sam\Documents`), so the user name never
  reaches a detail;
- the account folder (the Battle.net account number): the name after an `Account` folder
  that directly follows `WTF` (any case), or that starts a path relative to `WTF`;
- when the path goes on into a realm and a character folder, those two. The account's
  own `SavedVariables` is not a realm, nor is a last name that is a file Linkstone knows
  at account level (by extension: `.wtf`, `.txt`, `.md5`, `.old`, `.bak`, `.tmp`,
  `.lua`); any other last name there is hidden as a realm.

So: `WTF\Account\*\bindings-cache.wtf` (FAILURE-MODES AP-06). What this guarantees: every
detail built from a path by the engine, the core, the backup crate or the app goes
through it. Account ids (which are folder names) never appear in a detail: a refused plan
names its blockers and questions by kind only, an unknown account is refused without its
id, and recovery's `needsAttention` lines name accounts by the name the interface shows
(nickname, else licence name). Two things are outside it: the attention card's own step
(`Attention.help`, the real place, so it can be found by hand; shown on screen only and
never put in an error detail or `needsAttention`), and the fields that are not details
(`Attention.path`, `accountId` on every row, a backup's `savedTo`), which carry real names
because the interface needs them. Any of those the interface copies into "Copy report" is
the interface's to mask. The error's fields, the journal and restore point records keep
the full paths.

`scan` sends every version found, old installs, hidden and removed versions included, each
marked (`oldInstall`, `hidden`, `removed`), old installs after the others; where each sits
is the interface's. Which versions are hidden is stored per version in `app-settings.json`
(`hiddenVersions`, set only by `set_version_hidden`, never by `set_settings`; ids of
versions no longer found are kept, up to 64 in all; past that, ids of versions no longer
found are dropped first, in id order). Which old installs were removed from the list is
stored beside it the same way (`removedVersions`, set only by `set_version_removed`, the
same cap), independent of hiding; an older file without it reads as none removed. A
removed id counts only while its version is an old install: `removed` is sent false for
any other, and detection drops the stored id of a version Battle.net lists again
(reinstalled), so a later uninstall shows it rather than hiding it on its own; a stored id
whose version is not found (a drive unplugged) or whose Battle.net list cannot be read is
kept. A version that needs the person is sent neither hidden nor removed, whatever is
stored (R7-1): its evaluation says something is broken or unfinished
(`linkstone_scan::view::needs_you`: a run unfinished, history or restore points damaged or
moved, the main missing, a broken link or a `needsFixing` row; not an update available,
accounts to link, `outsideFolder` or the other look-only reasons), or the app knows of an
attention item from recovery or a run (a leftover temporary item aside), a recovery that
left it look-only, or a change running on it. The stored sets are not changed by this: once
settled it is hidden or removed again. The list is never empty: when no version found
would be shown, the hidden ones are shown, and only if every one is removed are the
removed ones shown too; the next `set_version_hidden` or `set_version_removed` that is not
refused stores that (a refused one changes nothing, in memory or on disk). All of this is
worked out in one place, `Hiding` in `src-tauri/src/core.rs`, used by `scan`,
`version_detail`, `back_up_now` and both commands' refusals, so every one counts what is
really sent. Hiding and removing leave a version out of `back_up_now`
with no list and of `nextVersion`, and nothing else in Rust: start-up recovery, the game
check, plans, runs, Undo and History ignore both (DECISIONS 2026-12-09, late, and
2026-12-10). The core never sends display text except names. Status is not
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
    `std::fs::remove_dir` (I-7, I-11). Today the only uses are in `platform/unix.rs` (the
    one deliberate replace of a verified temp file, an own temp file, an own empty temp
    folder); link removal there uses `unlinkat`, and the Windows side calls Win32 directly.
    The test file `crates/linkstone-core/tests/std_behaviour.rs` calls `rename` and `copy`
    under `#[allow]` only to pin what the standard library does (FAILURE-MODES section 7).
- `unsafe_op_in_unsafe_fn` is denied workspace-wide; `linkstone-core` and the app deny
  `unsafe_code` except where a module or function allows it with a reason (the Win32 and
  Unix layers, the message box, the shutdown reason); `linkstone-scan` forbids it.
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
one typed wrapper per command.

### 6.7 Mock backend

`src/api/backend.ts` defines a `Backend` interface (one method per command), implemented by
`TauriBackend` (the real commands, with a `Channel` for progress) and `MockBackend`
(in-memory scenarios with simulated delays, chosen in the dev-only scenario switcher or
with `?scenario=<name>`). A production build drops the mock and the switcher
(`import.meta.env.DEV`). The scenarios feed the front-end tests and
`scripts/screenshots.mjs`, and are typed by the generated bindings.

### 6.8 The opt-in update notice (designed, not built)

"Tell me if a game update breaks a link" is off by default. Designed: when on, the app
registers a per-user sign-in entry that starts Linkstone with a `--check` argument; in that
mode it opens no window and changes nothing, reads each linked version's build number and
every linked account's link state, and shows one system notification if a version's build
changed and an account is no longer linked. **Not built:** `set_update_notice` answers
`notAvailableYet`, neither plugin is in the app, and the interface hides both the offer and
the Settings switch (`src/logic/features.ts`).

### 6.9 The look-only build and the `changes` feature

The app crate has one Cargo feature, `changes`, **off in Cargo's default and on in the exe
people use** (`npm run app:build` passes it; `DECISIONS.md`, 2026-12-09 afternoon).
`crate::CHANGES` is
`cfg!(feature = "changes")`, the one constant the code reads.

- **Without it (`npm run app:dev`, a plain `cargo run`, `npm run app:build:look-only`):** every platform handle the app uses to read game
  folders is wrapped in `ReadOnlyFs` and `ReadOnlyLinks` (`src-tauri/src/guard.rs`), which
  refuse every move, write, removal, link change, lock and directory sync before it reaches
  the operating system. Two narrow writers exist: `ScopedFs`, only inside Linkstone's own
  app data folder (preferences), and the backup's `BackupFs` and `BackupTimes`, only inside
  the folder the user picked and never inside a game install (6.13). The commands that
  would change game files answer `notAvailableYet`, `recover_pending` answers an empty
  report, `AppInfo.lookOnly` is true, and the interface shows no pressable change action.
  The second review read this path and found no way for it to change a game folder
  (`REVIEW-ENGINE-2.md` section 3; read, not run).
- **With it (`npm run app:build`):** the core keeps the real platform as well and
  uses it only inside the commands in `src-tauri/src/core/changes.rs`, one change at a time.
  The engine is wired in only here. Tested end to end on fake installs
  (`src-tauri/tests/changes.rs`). **It has never been run against a real install.**

### 6.10 Where state lives: journal and restore points

Decided 2026-12-09 (FAILURE-MODES A-05), built:

- **Per game version, beside `WTF`:** `<version folder>\Linkstone\` holds `journal.jsonl`,
  `lock` and `restore-points\<yyyymmdd-hhmmss>-<random>\`. Same drive as the settings, so
  every move is an instant rename; found the same way whichever user opens the app; beside
  `WTF`, so a "rename WTF" reset does not carry it off. Uninstalling the version takes its
  restore points with it; History says so. Whether Battle.net's "Scan and Repair" leaves
  the folder alone is unverified.
- **App data** (Tauri's app local data folder, named after the identifier): preferences
  (`preferences.json`, `app-settings.json`, which also holds the full backups' settings and
  the hidden and removed versions; an older one's `showHiddenVersions` is read and dropped),
  the record of full backups (`backups.json`), one ledger per backup
  (`backup-ledgers/<backup id>.json`), and logs. Losing it loses nothing that matters to the
  game (AP-02); the backups themselves stay where they were saved. The record used to sit in
  `app-settings.json`, whose 1 MiB cap would one day have thrown away the settings with it;
  records found there are moved to `backups.json` once (an over-cap file is still read for
  that, up to 64 MiB) and leave `app-settings.json` only after `backups.json` is written.
  `backups.json` is written atomically through the scoped writer; a ledger is written once
  as a fresh file moved to its name without replacing anything. A `backups.json` that is
  damaged or over 32 MiB is moved aside (`backups.json.<stamp>.damaged`) and a new one begun
  that remembers it; one that is missing while ledgers exist, or cannot be read (a link),
  is said on the Backups page (FAILURE-MODES BK-06). None of this touches a backup.

**The journal** (`linkstone_core::journal`): one JSON object per line,
`{v, seq, op, unit, step, phase, ts, data, crc}`; `phase` is intent or done; `seq` strictly
increasing; `crc` a CRC-32 of the line without its own field; paths stored losslessly
(A-08); each append flushed before it returns. A damaged last run of lines is a torn tail
and is ignored (and acknowledged with a `torn_tail` record by the next writer); a damaged
line elsewhere, a non-increasing `seq` or a bad checksum means the version goes look-only
(CR-03); a newer `v` means look-only too (CR-07). The lock file is held open with no
sharing for every change and every recovery (I-6); planning only probes it. Linkstone's own
files (journal, lock, manifests) are never opened through a link.

Record kinds added during the build (`linkstone_engine::records`): a copy **confirmed the
same** (`Csame`: the account's file already matched the main's, nothing written; it counts
as a copy when asking "has the main changed since"); a copied file **set aside by a bring
back** (`UfileAside`), which, with the bring back's other records, voids that operation's
copies of the file so the account reads against the copy before; and the sweep's header
carries no main. Detection and the planner read copy history through one function,
`records::copy_history`, so they cannot disagree.

**Restore points** (`linkstone_core::restore`): each holds `manifest.json` (what came from
where, relative to the version folder, with counts, sizes and hashes), `How to put this
back.txt` in player language, and a `files` folder mirroring the version folder. **A
restore point never holds a link** (second review N-1): a link being replaced is removed
and its stored target written into the manifest; links found *inside* a settings folder are
recorded exactly in the journal and in the restore point's `links-taken-out.json` (kind,
stored target, print name), taken out before the folder is moved in, and re-created
exactly from the journal's record when the folder comes back. A record that disagrees with
the journal asks a question; a restore point found holding a link is refused for bring
back. A folder holding a file symbolic link is left alone. Nothing in the code deletes a
restore point. Ordering always comes from the journal's sequence number.

### 6.11 The engine: plan and run

The app calls, per version: `recover` at start, `plan` for the review screen (changes
nothing), `exec` to apply a plan, `history` and `before_linking` for History and the unlink
choices. Request kinds: link, fix, update, change main, unlink all (or the chosen
accounts), take over (another tool's setup), bring back (an earlier operation, for all its
accounts or the chosen ones).

- **Survey, then plan.** The planner classifies every account folder (K0-K9) by identity
  against the main, walks every component without following links (I-2), checks the game,
  the drive, the lock, case-sensitive folders and accounts that are the same folder, and
  produces per account an ordered list of steps, what each account loses, notes,
  **questions** the user must answer, and **blockers**.
- **What is copied** (`COPY-OPTIONS.md` section 6). Eight things: addon settings (the link
  itself), keybinds, macros and HUD layout (whole files, on by default), and camera,
  nameplates, chat options and gameplay options (off by default). Those four are never a
  whole-file copy: the main's values for a fixed list of setting names are merged into the
  other account's own account-level `config-cache.wtf` (`linkstone_engine::settings`),
  leaving every other line exactly as it was; names that must not travel are in no group.
  The file is handled as bytes, never decoded as text. The merged file is written fresh,
  checked, and moved into place, the old one going into the restore point. The old
  whole-file copies of game settings and chat windows are retired. These four stay off by
  default until an in-game test shows a merged file is accepted at login.
- **The settings merge's safety** (third review N3-2 to N3-4, closed in the fourth): a main
  line written in a form the parser does not read strictly (a BOM, extra spaces, a tab,
  lower-case `set`) is skipped, never treated as missing, so the account keeps its value; a
  value holding a quote or a control byte is never written; the composed file is read back
  and checked (every new line a strict setting of a chosen name with a safe value, no
  must-not-travel name, the line count right) before it replaces anything. A read-only
  `config-cache.wtf` on an account is left alone with a note: nothing is unlocked and
  nothing is asked.
- **The wiped-main guards.** Before copying keybinds, macros or HUD layout:
  - *After an earlier copy* (`MainLooksReset`): the main's file is compared with what the
    accounts hold from the last copy; when that was at least a floor (10 binds, 3 macros,
    200 bytes of layout) and the main now has less than half, that thing is left out for
    every account and the rest proceeds. For a settings group, every name of the group gone
    from the main asks `SettingsLookReset`.
  - *On a first copy* (`MainHasFarLess`, third review N3-1): the main is compared with each
    account's own file, with the same floors and fraction; only the accounts at risk are
    left out (each with a "held back" note), the others get the copy.
    `SettingsMissingOnMain` does the same for a settings group the main's file lacks.
  - Whenever the main's file is there but holds none at all (0 binds, 0 macros) while an
    account holds any, it asks, whatever the floor (fourth review L4-1). A main file that
    is missing or empty is never copied, so it needs no question.
  - Unanswered, the thing stays left out; the answer "Copy anyway" names the things it
    answers.
- **The main of record comes from the install.** The main is the one named by the last
  committed operation in the version's own journal, not the app's preferences (first review
  H-1). A caller whose main disagrees gets a blocker; the app corrects its preferences.
  With no journal, if existing links lead to another account than the chosen main, the plan
  asks first (second review N-2).
- **The plan shown is the plan run.** A plan carries a hash of everything it was built
  from; `exec` takes the lock, rebuilds the plan and refuses a stale one with the fresh
  plan to show (I-3). In the app a plan's id is derived from the version, the whole
  request (kind, accounts, switches, every answer) and the disk fingerprint of each engine
  plan, so a rebuilt plan always has a new id and must be shown and pressed again (fourth
  review L4-2). Read-only files are replaced only when listed in `replaceReadOnly` (empty
  or absent means leave them alone, L4-3), and undo answers name the accounts and the
  `have/total` counts they were shown for, and are refused if the question has changed
  (L4-5).
- **Every question reaches the interface.** Each engine question, note, blocker and cause
  maps to its own kind in the app with no catch-all, so a new engine variant does not
  build until it is mapped. A must-answer question still open refuses the run by name,
  in `apply_plan` and in `undo`.
- **Account by account.** Every step is journalled with an intent before and a done after
  (I-4), through the version fence. The game is checked before and after each account. A
  failure puts that account back and the others stay done. Refused writes are retried
  briefly, then diagnosed into three causes (a file open, with the program named; the
  folder itself held; no permission).
- **The main's folder is pinned by identity for the whole run** (first review H-2).
- **Unlinking.** Unlink all, or the chosen accounts: each gets its own folder holding a
  copy of the main's addon settings as they are now. "Put back what it had before linking"
  is a bring back of the operation that first linked that account, for that account only;
  `before_linking` names that operation only when the bring back would be accepted now.
  An account unlinked by choice is recorded in the install's history, so it is not offered
  again whoever opens the app.
- **Departures from FAILURE-MODES' tables**, all reviewed (`REVIEW-ENGINE.md` section 2,
  updated in the later reviews): an old link is parked beside P, the new one placed and
  verified, then the old one removed; copies move the old file into the restore point and
  move the verified temp into place, so `replace_file` is never used; an account's copies
  roll back together; a change of main has no direct bring back (the user changes the main
  back, and bring back of an older operation is refused until then); crashes are simulated
  at call boundaries and as torn single calls.

### 6.12 Recovery and history

At start, per version and before anything else: take the lock, read the journal, reconcile
every unfinished operation from what is on disk ("before the link is in place, put back;
once it is in place, finish"), then tidy Linkstone's own leftover temp names, only those
whose stored target matches the journal. Recovery is itself journalled, so it can be
interrupted and run again; it checks the game before each account. Anything that matches no
expected state is left alone: the version goes look-only with a precise reason and a step a
person can follow.

**History** is one list across every game version, merged by time, newest first, with a
filter by version. Each entry says whether it can be undone and, if not, why
(`notUndoable`: not finished, nothing to bring back, the main has changed since, the backup
is missing); undo is offered only when it would be accepted, and can be limited to chosen
accounts. Backups made with "Back up everything now" are listed as entries of kind
`backup` (never undoable; "Show in File Explorer"). Storage is shown per version. The scan
crate reads the same journal without the lock to tell "Needs fixing" from "Not linked";
link state itself always comes from the disk.

### 6.13 "Back up everything now" (`linkstone-backup`)

Built, and available in both builds, because it never writes under a game folder.

- **What:** the whole `<version>\WTF` folder, copied as plain folders and files into one new
  folder in a place the user picks, with a `manifest` and a plain "How to put this back"
  note. A link met at any depth is never followed or copied: it is recorded in the manifest
  and described in the note. Modified times are carried over.
- **How:** `plan` reads source and destination and changes nothing (what would be copied,
  the links met, what would be skipped, blockers). `run` copies into a folder named
  "... (unfinished)", verifies every file by hash against what was read, writes the
  manifest and note, and only then renames the folder to its final name. On an error or a
  cancel the unfinished folder stays, is reported and is listed in History as unfinished;
  a later run never reuses it. Nothing is ever replaced, and nothing is deleted except a
  copy this run made itself, by identity, when its source changed while being copied.
- **Not inside the game:** the destination is refused when it is the game folder or inside
  it, checked three ways: by identity (the destination and each of its ancestors against
  the version and game folders, which catches junctions, short names, other spellings and
  drive letters), by path form (the path as given and its final path, so network-style
  spellings are caught), and from the game's side once the new folder exists. A backup
  folder moved mid-run stops the run. Every path written is built below the new folder and
  its parent's identity is checked first.
- **In the app** (`src-tauri/src/core/backup.rs`): the picker is opened from Rust; writes go
  through `BackupFs` and `BackupTimes` only. Progress (`backupProgress`) and `cancel_backup`
  stop between files. The game must be closed and the destination must have room.
- **The ledger and the manifest** (built 2026-12-09, night; `docs/DECISIONS.md` "full
  backups", step 1): every run returns a ledger of what it created inside its folder (the
  folder's own identity and name, each folder and file by relative path and identity, each
  whole file's length and SHA-256, the part-written file if it stopped mid-file), on every
  way it ends; and the SHA-256 of the manifest it wrote. The manifest is format version 2,
  with `backupId` and `reason`; version 1 manifests still read. The ledger is what a later
  removal of automatic backups will check against; nothing removes a backup yet.
- **Full backups in the app** (step 2; `src-tauri/src/core/backup.rs`,
  `src-tauri/src/core/backup_page.rs`, `src-tauri/src/backups.rs`): `back_up_now` backs up
  one version or every version on the rail into **the backup folder** with no picker, as one
  set; the default folder is "Linkstone backups" in the person's Documents folder, made by
  the first backup that needs it through the backup's own writer. Documents is what Tauri's
  path resolver gives at start-up (`document_dir`, from the `dirs` crate already in the
  tree; no program is run): on Windows the Documents known folder (`FOLDERID_Documents`,
  so a folder redirected into OneDrive or onto another drive is followed), on macOS
  `~/Documents`, on Linux `XDG_DOCUMENTS_DIR` from `user-dirs.dirs`. It is passed in as
  `CoreConfig.documents` beside `user_profile` (tests set both to temp folders) and looked
  at each time the default is worked out (`backup_page::default_folder_in`): not found,
  not absolute, or not a plain folder now (nothing there, a file, a link), and the default
  is "Linkstone backups" in the user folder instead; with neither there is no default
  (`notChosen`). Backups already made keep the place their record names (`root`,
  `folder`), so a change of default moves nothing and they stay listed, under
  "elsewhere" when not in the current folder. A folder is refused when it is
  a game or version folder or inside one, inside the app data folder, a link, or not a
  plain, writable, readable folder; it is warned about (never refused) when cloud-synced,
  removable, on a network, or on a game's drive. Changing it moves nothing. Each backup is
  recorded (root and its identity, the folder's name and identity, the manifest's SHA-256,
  reason, set id, label, first complete backup of that version) with its ledger beside the
  record; a record without a ledger can never be removed. Every backup holds the `writing`
  lock and then `backing_up`, always in that order, so a backup and a change never overlap;
  and its cancel check asks about every 2 s whether that version's game was opened, and
  stops it (`gameStarted`). The settings block (`beforeChange`, `scheduled`, `howOften`,
  `keep`, `folder`, `background`) is kept apart from `Settings`; only `folder` is acted on.
  Not built yet: the backup before a change, the schedule, keeping and removing, the
  background start and tray, and the page itself.

### 6.14 Closing while files change (`src-tauri/src/close_guard.rs`)

Built (FAILURE-MODES CR-08). The window is held only while files are changing: from the
moment a run's first account starts until it ends, and during start-up recovery. A close
request then waits, the interface says "Linkstone is finishing a change. It will close
when it is done.", and the app closes by itself when the work ends. On Windows a shutdown
block reason is registered for exactly that time, so a restart or sign-out also waits with
its own reason. While a run is only waiting for the game to close, a close request cancels
the wait and closes at once: nothing has changed.

### 6.15 Is the game running? (2026-12-10)

One rule, `linkstone_scan::checks::game_running`, answers for the plan, every re-check
during a run, undo, recovery, backups and the blockers; the engine's own `game.rs` follows
it. In order: (1) a process list that cannot be read counts as running (LK-03); (2) a
running image is one of the version's executables by file identity, or on macOS any image
inside one of the version's `.app` bundles, the bundle by identity (LK-01); (3) a process
carrying one of the version's program names whose path cannot be read counts (LK-03); (4)
on Linux only, a process whose short name, any of whose threads' short names, or the last
part of any word of whose command line is one of the version's program names (L5-1), without regard to case and wherever it runs from,
counts: under Wine the running image is the loader, so identity cannot see the game
(LK-11). Rule 4 over-blocks a second copy of the same version, and Retail and Forever
there, on purpose (LK-12). The probes: Windows `sysinfo`; macOS and Linux the core's
`NativeProcesses` (libproc; `/proc`).

---

## 7. Testing

Counts change daily; run the commands rather than trusting a number here.

### 7.1 Rust tests

Run with `cargo test --workspace`. Every fixture is a fake install built by
`linkstone-testkit` in a temp folder.

| Crate | Tests |
|---|---|
| `linkstone-core` | classification, journal, restore points, own files, streaming, sessions and probes, engine support; `windows_fs`, `windows_links` (real junctions) and `std_behaviour` on Windows; `unix_platform` and `unix_links_and_mac` on Unix |
| `linkstone-testkit` | the kit itself, including the fence and the fake Wine prefix (`src/wine.rs`) |
| `linkstone-engine` | `link`, `safety`, `crash` (7.2), `props` (property tests), `copy_options`, `rehearsal_findings`, `review` and `review2` (the reviews' scenarios), `unix` (where Unix differs). The suite is written to run on Windows, Linux and macOS through the test kit's portable fixtures |
| `linkstone-backup` | `backup`, on Windows, Linux and macOS (cases that exist on one platform only are gated one by one) |
| `linkstone-scan` | detection, proposals, status, settings watch, engine findings, view and report (`insta` snapshots); `wine_game` (a Wine-run game, on every OS through fake process lists), `wine_prefix` (installs in fake Wine prefixes and the case rule, Linux only), `wine_live` (ignored; CI runs it against a real Wine process, 8.1) |
| `linkstone-app` | `commands` (every command's result against `CONTRACT.md`, and nothing in the fake game folder changed); `changes` (7.4) |

### 7.2 Crash recovery

The journal states and recovery rules are FAILURE-MODES section 4's, and its section 6 test
list is the authority for what must be tested. The machinery
(`crates/linkstone-engine/tests/crash.rs`):

- The test kit's `FaultyPlatform` wraps the real `Fs` and `LinkOps` with call counting and
  injects a failure (access denied, disk full, sharing violation, destination exists), a
  crash before or after call N, or a torn single call.
- For each request kind: count the calls of a clean run, crash at each, run recovery,
  assert the invariants; crash inside recovery too, and recover again. On Unix the suites
  also run on a volume without an exclusive rename, to exercise the fallback.
- **Two depths.** `cargo test -p linkstone-engine` runs a representative sample.
  `LINKSTONE_EXHAUSTIVE=1 cargo test -p linkstone-engine` runs every crash point in both
  forms and more property cases.
- **Invariants:** every account folder is either as before or a verified link to the main;
  no file is lost; recovery run twice changes nothing the second time; the main's folder is
  never modified.

Not built: a real process kill (`TerminateProcess` / `SIGKILL`) test.

### 7.3 Front end

`npm run typecheck`, `npm run lint`, `npm run test` (Vitest with jsdom and Testing Library
against `MockBackend` scenarios), `npm run build`. `node scripts/screenshots.mjs [filter]`
(or `npm run shots`) captures every scenario and screen with headless Edge from the running
dev server at 980 x 680 and 860 x 600 into `.dev/screenshots/`.

### 7.4 End to end

`cargo test -p linkstone-app --features changes` runs `src-tauri/tests/changes.rs`: the
same command handlers the window calls, with the engine on, on fake installs: every request
kind including unlinking chosen accounts and undo for chosen accounts, waiting for the game
and cancelling, the game opening mid-run, stale plans, a crash and recovery at the next
start, `busy`, read-only files, a look-only version, the main's folder replaced mid-run,
links inside a settings folder, undo across a main change, the close guard. After every
step the disk and what `version_detail` reports are both checked. Written to run on Windows,
macOS and Linux; it runs in the Windows and Linux CI jobs on every push and passed on the
macOS runner at `b1d14fc`. There are
no WebDriver tests of the real window.

### 7.5 Examples that read the real install

In `crates/linkstone-scan/examples/`. Run only as `CLAUDE.md` allows.

- `scan_summary`: scans the real default locations read-only and prints an anonymised
  summary (counts only). Writes nothing.
- `rehearsal` (`cargo run --release -p linkstone-scan --example rehearsal [-- --fake]`):
  copies each version's settings tree into one fresh temp folder, reading the source only
  (no handle with write or delete access to a source path exists in the program), proves
  the copy matches, then takes it through 16 steps with the app's own calls and checks
  after each: linking, a simulated game-update reset and Fix, updates, the settings merge,
  change main and back, bring back, putting back what an account had before linking,
  unlinking one account and all, a backup compared entry by entry, and crash checks. It
  then lists the source again to prove it unchanged. Every change passes the test kit's
  fence first; the report is anonymised. `--fake` builds its own source and may be run by
  anyone; the real mode only by the overseeing session with the owner's word. The overseer
  records that it has passed on a copy of a real install with the source unchanged; the
  fixes from an earlier run are commit `c48f2ee`.

### 7.6 By hand on a real install (the owner, per run, with permission)

Never automated. Each run needs the owner's say for that specific run. Before the first
supervised run on one real non-main account, `REVIEW-ENGINE-4.md` section 4 gives the
verdict: on Windows nothing in the engine stands in the way, with these conditions: the
app's `changes` tests green from the commit used; "Back up everything" first, to a plain
local folder; one account, not the main, with no links inside its folder, the game closed
and Battle.net idle. (Its fourth condition, a rebuilt plan reviewed again, is met by
L4-2's fix.) The four game-option switches may be offered, off by default, and tried on
the rehearsal copy first. Then FAILURE-MODES section 6 items 25-28, Forever and one Classic
version, a test realm, an unsigned exe downloaded through a browser, a PC without
WebView2, a Windows 10 PC. Mac: the checklist in `MAC.md` section 8, run by a Mac
tester.

---

## 8. CI on GitHub Actions

### 8.1 `test.yml` (every push and pull request; built)

Actions are pinned by commit. Jobs:

| Job | Runner | Runs |
|---|---|---|
| `windows` | `windows-latest` | `npm ci`; the ban grep; `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` (real junctions); `git diff --exit-code src/bindings`; `npm run typecheck`, `lint`, `test`, `build`; `cargo test -p linkstone-app --features changes` (the full app's end-to-end tests); `npm run app:build` (the exe people use, built with `changes`) and the exe uploaded as an artifact for 7 days |
| `linux` | `ubuntu-latest` | Tauri's Linux prerequisites (WebKitGTK 4.1), Wine and Xvfb; `cargo fmt`; clippy on the whole workspace; `cargo test --workspace` (real symlinks), the app included; clippy and tests of the app with `changes`; the bindings diff; the two live Wine checks (`scripts/ci-wine-check.sh process`, then `link`; `LINUX.md` 8); `npm ci`, typecheck, lint, test, build (on a case-sensitive file system) |
| `deny` | `ubuntu-latest` | `cargo deny check` |
| `macos` | `macos-latest`, **only weekly, on tags and when run by hand** | clippy without the app crate; the tests of the core, test kit, detection, engine and backup on APFS; then the app crate's tests, look-only and with `changes` (end to end on fake installs). No web or app build |

**Not run in CI:** the exhaustive engine suite. (The Windows job builds the exe with
`changes` on every push, and `release.yml` builds every system's download with it.)

**Linux, 2026-12-10:** a first trial run on GitHub showed the whole workspace's tests, the
app included, passing on Linux. The live Wine checks had not passed at the time of writing;
`HANDOFF.md` has the latest result.

**What has run (as recorded on GitHub, `gh run view 48285156420`):** on 2026-12-09 the
workflow was started by hand on `b1d14fc` and all four jobs passed. The macOS job ran 427
tests across the core, test kit, detection, engine and backup crates (one ignored), 56
tests of the look-only app and 108 end-to-end tests of the app that can change files, on
fake installs, all passing. Earlier macOS runs, for the record: at `f3c530f` one failure (an
empty-text link, fixed in `dfae105`); at `df0e7ee` four engine failures (the Locked flag and
Finder's `.DS_Store`, fixed in `4e2437b` and `af6b961`, and passing at `b1d14fc`); at
`45b1f16` every non-app step passed and one app unit test failed on a Windows-style path,
corrected in `b1d14fc`.

### 8.2 `mac-app.yml` and releases

`mac-app.yml` (built, by hand only): on `macos-latest`, builds an Apple silicon look-only
app and, clearly named, an Apple silicon build with `changes` for a Mac tester's own Mac
(never handed on), each ad-hoc signed and never notarised, as a zipped `.app` (made with
`ditto`, which keeps the signature) and a `.dmg`, kept 5 days; a universal look-only build
is an option. The macOS bundle settings are in `src-tauri/tauri.macos.conf.json`, merged
only when building on macOS. It has not been run as of this writing (no run is listed).

Releases: `release.yml` (rewritten 2026-12-10, night, for three systems; `DECISIONS.md`
top section), on a pushed `v*` tag or by hand. Whether it has run, and how, is in
`HANDOFF.md`. Jobs:

1. `version` (`ubuntu-latest`, seconds): reads the version from the root `Cargo.toml`
   (`[workspace.package]`, inherited by every crate) and `src-tauri/tauri.conf.json`, fails
   if they differ, and on a tag push fails unless the tag is `v` plus that version.
   `package.json` stays `0.0.0` (private) and is not checked.
2. Builds, one per system, each running its system's gates first so a release never comes
   from a failing tree; the Rust cache is read, never saved:
   - `windows` (`windows-latest`): every gate of `test.yml`'s Windows job, then
     `npm run app:build`, copied to `Linkstone-<version>-windows.exe`. A marked place for
     code signing sits before the copy.
   - `macos` (`macos-latest`): clippy and `cargo test --workspace`, the app with `changes`,
     then `npm run app:build:mac`; the signature (`codesign --verify`) and both
     architectures (`lipo`) are checked; `Linkstone-<version>-macos.dmg`. A marked place for
     notarization.
   - `linux` (`ubuntu-22.04`, the oldest image, for glibc): Tauri's prerequisites and Wine,
     clippy and `cargo test --workspace`, the app with `changes`, the two live Wine checks,
     then `npm run app:build:linux`; the `.deb`'s control, contents and `.desktop` entry
     and the highest glibc symbol are printed; `Linkstone-<version>-linux.AppImage` and
     `Linkstone-<version>-linux.deb`.
3. Smoke starts: a fresh machine with no build tools and no game fetches the download,
   starts it, takes a screenshot (uploaded even on failure) and fails if the app has exited
   after 20 seconds, then closes it. `smoke-windows`; `smoke-macos` (the app copied out of
   the dmg); `smoke-linux` on Ubuntu 22.04 and 24.04 (the AppImage under Xvfb with FUSE 2
   installed, then the `.deb` installed with apt). With no game the app can only show its
   "not found" screen; nothing can be changed.
4. `release` (`ubuntu-latest`, the only job with `contents: write`, plus `actions: read`;
   runs no project code), only when every build and smoke start passed: fetches the four
   downloads with `gh run download`, writes `SHA256SUMS.txt` (the `sha256sum` format),
   refuses if a release or draft for the tag already exists, and runs
   `gh release create --draft` with the four files, `SHA256SUMS.txt` and notes: a table of
   downloads, the macOS quarantine line, the Linux commands, the checksums and how to check
   them on each system. Run by hand, the draft names the tag on the built commit; GitHub
   makes the tag only when the draft is published.

No action beyond those `test.yml` already pins; no secret beyond `GITHUB_TOKEN`. Not
added yet: build provenance attestation (possible now the repo is public). The owner
publishes the draft by hand, or gives his word for one release (he did for `v0.1.0`). No
tag, push or release happens without the owner's word.

### 8.3 Minutes and money

GitHub states included Actions usage as money (docs read on 2026-12-09): $12 a month on
GitHub Free, $18 on Pro. Per-minute rates for standard runners: Linux $0.006, Windows
$0.010, macOS $0.062, so roughly 190 macOS minutes a month on Free. That is why the macOS
test job runs only weekly, on tags and by hand, and the Mac app build only by hand. Keep a
spending limit of $0; `concurrency` cancels superseded runs. Since 2026-12-10 the repo is
public, and GitHub's standard runners are free for public repos (`MAC.md` 8), so the
private-repo limits above no longer bite; the schedule is kept as it is.

---

## 9. Front end

| Part | As built |
|---|---|
| Build | Vite 8.4 and `@vitejs/plugin-react` 6.3, Node 22 |
| Framework | React 19 |
| Language | TypeScript 6.0 |
| Styling | Tailwind CSS 4.3; design tokens in `src/index.css` following `docs/ux/POLISH.md` (six type sizes, four radii, graphite neutrals). **Dark theme only** |
| Class colours | `src/ui/classColours.ts`, by game version, values that pass contrast on every surface (`POLISH.md` 3.6) |
| State | React state and context; the real state lives in Rust. No router: screens are states |
| Icons | `lucide-react` (tree-shaken) |
| Fonts | The system UI font; Cinzel (bundled) for the wordmark only |
| Motion | `motion` 15 and CSS, per `docs/ux/MOTION.md` |
| Tests | Vitest, jsdom, Testing Library |
| Lint | ESLint 9 with `typescript-eslint` and react-hooks |

All user-facing text lives in `src/text/en.ts`. Wording the owner has not reviewed is
marked there.

---

## 10. Risks

| Risk | Mitigation |
|---|---|
| **The engine has never touched a real install** | A look-only build for testing; the rehearsal on a copy; then one real non-main account under `REVIEW-ENGINE-3.md` section 5's conditions |
| **A wiped main spread to every account** | The guards for later and first copies, asking whenever the main holds none at all; small sets under the floors (fewer than 10 binds, 3 macros) are still copied without a question, by design |
| **The settings merge and the game** | The merge resisted every form the reviews tried; the four game-option switches stay off by default until an in-game test shows the game accepts a merged file |
| **WebView2 missing or broken** (AP-01) | Checked before the window with a native message box (built, not tried) |
| **Antivirus and SmartScreen** on an unsigned exe | CI-only release builds, hashes, WDSI submission, signing when possible, no packers (3.5). Not tried yet |
| **Unsafe platform code** | Confined to the platform layer, the WebView2 check and the close guard; real-NTFS tests on every push, real symlinks on Linux |
| **Two languages and an IPC boundary** can drift | ts-rs generated types, the command-name and capability tests, mocks typed by the bindings, the CI diff check |
| **Destructive file code** | Workspace-wide clippy bans, no recursive delete, a walker that never follows links, the version fence, crash and link tests |
| **macOS**: every test passes on GitHub's macOS runner, but the app has never been opened on a Mac and nothing has run against the game there; a Unix race window the reviews accept (N3-9, no call removes a name only if it is a given inode); no Apple signing | Labelled "Mac: preview, not tested with the game"; released as a preview that says so, ad-hoc signed and not notarized, by the owner's decision of 2026-12-10 (`DECISIONS.md`); the `MAC.md` checklist is still to be run by someone with a Mac |
| **Linux**: the game runs through Wine; nothing has run against a real Wine install; the game check is by name, and what Wine really reports for the game is checked only with a test program in CI; whether the game saves through a symbolic link under Wine is unproven | Released as a preview and labelled so in Settings; game check fails safe and over-blocks (6.15); NTFS and FUSE refused; the `LINUX.md` checklist for a tester |
| **Dependency tree** | `cargo deny` in CI, committed lockfile, minimal features |

---

## 11. Where things stand (2026-12-09, at `af6b961`; Linux and releases added 2026-12-10)

**Built:** detection (installs, versions, accounts, licence names, characters with class
where the game records one, last played, old installs, hand-added folders, login groups);
checks (game running by identity, drives on final paths, cloud folders and placeholders,
elevation and other-user starts, case-sensitive folders, the lock probe, App Translocation
on macOS); the engine (journal, restore points without links, planner, executor, recovery,
bring back and unlink for chosen accounts, change main, take over, the eight copy things
with the settings merge and its read-back check, the wiped-main guards for later and first
copies, what each account had before linking); "Back up everything now"; the app in two
builds, with plan ids bound to request, answers and disk, every engine question mapped,
the close guard and the Windows shutdown reason; one combined History; the interface after
the polish pass, with class colours and screens for every must-answer question; the Unix
platform layer; CI on Windows, Linux and (weekly or by hand) macOS; the Mac packaging
workflow. **Added 2026-12-10, night:** Linux as a target (Wine prefixes, the by-name game
check, the case rule, the mountinfo file system check, a root-run app looking only), the
native process list on macOS, the Files and Folders settings page on macOS, wording by system, packaging for macOS and Linux (3.6, 3.7) and the
three-system release workflow with smoke starts (8.2).

**Reviews:** four independent reviews. The fourth (`REVIEW-ENGINE-4.md`, at `f6e6e41`)
confirmed the third's findings closed by experiment and found five Lows, none able to lose
data, fixed in `4961e8e`, `30055c9` and `4e2437b`; its verdict is that on Windows nothing in
the engine stands between the code and the first supervised run on one real non-main
account, under the conditions in 7.6. The Unix race residual (N3-9) stays, as the code
says.

**Not built:** the opt-in update notice (6.8); waiting for the Battle.net app while it
updates a version (`battleNetBusy` is always false); a ReFS self-test (FAILURE-MODES
FS-02); "Check my files" for a damaged history (CR-03); code signing; a real process kill
test.

**Not verified:** any run of a `changes` build against a real install other than the owner's own on Windows (below); the four game-option
copies being accepted by the game at login; the app opened on a Mac, anything against the
game on a Mac, and whether the Mac game saves addon settings through a symlinked folder;
`mac-app.yml` (never run); the exhaustive engine suite in CI; Windows code signing; SmartScreen; the missing-WebView2
path; startup time. Windows: the owner's own run on 2026-12-09 is the only real one
(`HANDOFF.md` says exactly what). Linux: never run against a real Wine install of the game;
what Wine reports for the running game, where launchers put prefixes, and whether the game
saves through a symbolic link under Wine are verified only as far as the CI Wine checks go
(`HANDOFF.md` has their latest result); an immutable file's vague message (FAILURE-MODES
PM-11). macOS: ad-hoc signed, not notarized. `release.yml`'s runs and the published
release: see `HANDOFF.md`.

**Next, in order:** run the exhaustive suite and `src-tauri/tests/changes.rs` green on
Windows from a clean checkout of the commit to be used; repeat the
rehearsal on a fresh copy; then, with the owner's word for that run, a `changes` build on
one real non-main account under 7.6's conditions.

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
- Linux (read 2026-12-10): https://v2.tauri.app/distribute/appimage/ ,
  https://v2.tauri.app/reference/javascript/api/namespacepath/ ,
  https://docs.appimage.org/user-guide/troubleshooting/fuse.html ; the rest in `LINUX.md`
