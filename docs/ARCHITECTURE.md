# Linkstone architecture and build plan

Written 2026-12-09 for Tauri 2 (Rust core, web UI), Windows first, macOS second.
`DESIGN.md` says what the app does and how it reads; `RESEARCH.md` holds the file-system
facts and the link algorithm; `FAILURE-MODES.md` is the authority for every failure case,
the journal and recovery state machine, and the engine test list; `MAC.md` holds the macOS
facts; `DECISIONS.md` records why. This file says how it is built, tested and shipped.
Versions were checked on crates.io, npm and GitHub on the date above; recheck anything
older than three months before relying on it.

Status words: **verified** (read in source code, a registry or official docs on the date
above), **estimate** (reasoned, not measured), **to test** (must be measured or tried on a
real machine in milestone 0 or later).

---

## 1. Tauri today

| Item | State on 2026-12-09 |
|---|---|
| Latest stable | `tauri` 2.13.0, `tauri-build` 2.8.0, `@tauri-apps/cli` and `@tauri-apps/api` 2.13.0, all released 2026-11-28 (verified) |
| Release rhythm | 2.12.6, 2.12.7 and 2.13.0 within two weeks in November 2026. 2.x is actively maintained |
| Next major | `tauri` 3.0.0-alpha.6 (2026-11-06). Alpha only, no published roadmap or date. Its notes show runtime reshuffles (a CEF/Chromium runtime option beside the default system webview, Android bindings moved) |
| Rust | Stable 1.100.1 (2026-11-27) |
| CI action | `tauri-apps/tauri-action` v1.0.0 (2026-06-29). v1 dropped Tauri v1 and unstable v2 support and renamed several inputs (`assetNamePattern` is now `releaseAssetNamePattern`, `includeUpdaterJson` is now `uploadUpdaterJson`) |

Recent changes that matter here:

- **`build > removeUnusedCommands`** (since 2.4): drops every command not granted in a
  capability file from the binary. Turn it on.
- **`browserAcceleratorKeys`** window option (2.13.0): turns off browser shortcuts such as
  F5, Ctrl+R, Ctrl+F and Ctrl+P on Windows. Set it to `false` so the app never reloads or
  prints like a web page.
- **`build > windows > staticVCRuntime`** replaces the deprecated `STATIC_VCRUNTIME`
  environment variable. It defaults to `true` (verified in `tauri-utils`), which keeps the
  exe free of the Visual C++ runtime DLLs.
- **`tauri::command_metadata!`** (2.13.0) can introspect commands. Useful for a contract
  test (section 6.6).
- Tauri's own `cargo audit` output (2.13.0 release notes) shows **`chrono` flagged as
  unmaintained** (RUSTSEC-2026-0543). Linkstone should not use `chrono` directly.

**Should we wait for 3.0?** No. 3.0 is an alpha with no date. 2.x gets regular releases,
and Linkstone uses a small part of the API (one window, commands, channels, a few
plugins), so a later move to 3.x is small. Pin `tauri = "~2.13"` (minor-locked) and move
up deliberately.

---

## 2. Local toolchain on Windows ("day 1")

**State on the owner's PC (2026-12-09):** Build Tools (item 2) and rustup (item 3) are not
installed. Installing either needs the owner's permission first. Until then, the web UI is
built and run in a browser against the mock backend (6.7), which needs only Node.

Install in this order. Everything is per-user except item 2.

| # | What | Publisher | Source | Download | Installed | Admin |
|---|---|---|---|---|---|---|
| 1 | Node.js 22 LTS (22.12 or later) and npm | OpenJS Foundation | nodejs.org or `winget install OpenJS.NodeJS.LTS` | ~30 MB | ~100 MB | Yes for the MSI; no for a zip or nvm-style install |
| 2 | Visual Studio Build Tools 2026 (18.x): MSVC x64/x86 tools and a Windows 11 SDK | Microsoft | `winget install --id Microsoft.VisualStudio.BuildTools` (18.12.x on the date above) with the override below, or the installer from visualstudio.microsoft.com/downloads | ~4 MB bootstrapper, then ~1.5-2.5 GB of packages (estimate) | ~4-6 GB minimal, 6-8 GB with the whole recommended workload (estimate; the installer shows the exact figure before it starts) | **Yes** |
| 3 | rustup and the stable MSVC toolchain | Rust project | rustup.rs (`rustup-init.exe`, 12.8 MB, verified) or `winget install --id Rustlang.Rustup` (1.29.3) | 12.8 MB + ~110 MB toolchain (rustc 74 MB, rust-std 22 MB, cargo 9 MB, plus clippy and rustfmt; verified sizes of the compressed parts) | ~0.7-1.2 GB (estimate) in `%USERPROFILE%\.rustup` and `.cargo` | No |
| 4 | Tauri CLI | Tauri project | npm `@tauri-apps/cli` 2.13.0 as a dev dependency (prebuilt native binary, pinned in `package-lock.json`) | ~15 MB (estimate) | inside `node_modules` | No |
| 5 | WebView2 Runtime (Evergreen) | Microsoft | Already part of Windows 11 and of Windows 10 since 1803 per Tauri's docs; otherwise the Evergreen Bootstrapper from developer.microsoft.com/microsoft-edge/webview2 | ~2 MB bootstrapper | ~500 MB (estimate) | No for per-user |
| 6 | Git and GitHub CLI | Git project, GitHub | git-scm.com, `winget install GitHub.cli` | | | |

Build output on top of this: the Cargo `target/` folder of a Tauri app grows to roughly
3-6 GB across debug and release builds (estimate). It stays inside the repo.

**Build Tools, minimal command** (run once, elevated; component IDs verified on Microsoft's
Build Tools workload page for 18.x):

```
winget install --id Microsoft.VisualStudio.BuildTools --override "--quiet --wait --norestart --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.26100"
```

`VC.Tools.x86.x64` is "MSVC Build Tools for x64/x86 (Latest)" (MSVC 14.50 in VS 2026).
`Windows11SDK.26100` is the Windows 11 SDK 10.0.26100.x; it supplies `kernel32.lib`,
`rc.exe` and the other import libraries the Rust MSVC linker and Tauri's resource step
need. The full "Desktop development with C++" workload (`Microsoft.VisualStudio.Workload.VCTools`
with recommended components) also works and is what Tauri's prerequisites page names; it
adds CMake, vcpkg, AddressSanitizer and test tools that Linkstone does not need. A
separate Windows SDK install (`Microsoft.WindowsSDK.10.0.26100`) is not needed when the
SDK component is added as above.

**rustup:** accept the default host triple `x86_64-pc-windows-msvc` and the default
profile, then `rustup component add clippy rustfmt`. The repo pins the toolchain in
`rust-toolchain.toml` so every machine and CI use the same compiler.

**Tauri CLI: npm, not cargo.** `@tauri-apps/cli` ships a prebuilt binary per platform, is
pinned by the lockfile with the front end, and is what `tauri-action` detects. `cargo
install tauri-cli` compiles for several minutes and is pinned nowhere.

**Verify:** `rustc -vV` (host must end `-msvc`), `cargo --version`, `npx tauri info`
(lists WebView2, MSVC and SDK it found).

### 2.1 The GNU toolchain (`x86_64-pc-windows-gnu`) as a way round Build Tools

Not recommended. The facts:

- Rust's own platform page says the windows-gnu targets "do not have any maintainers and
  are not properly maintained" and "may be demoted in the future" (verified).
- Tauri's prerequisites page names only MSVC and says nothing about GNU (verified).
- `webview2-com-sys` links the **static** WebView2 loader only on MSVC; on any other
  target it links `WebView2Loader.dll`, and `tauri-build` copies that DLL next to the exe
  (verified in both crates' source). A GNU build is therefore **two files**, which breaks
  the one-file goal.
- Tauri's resource step (icon, version info, manifest) and any crate with C code need a
  full MinGW-w64 toolchain (MSYS2, roughly 1 GB), not just rustup's bundled linker.

Where GNU can help: pure-Rust crates (`linkstone-core` and its tests) build and link with
rustup's self-contained MinGW linker alone. That is a stopgap for running core tests on a
PC without Build Tools, not a way to build or ship the app. Releases are MSVC only.

### 2.2 Building only in GitHub Actions

Workable for releases, not for day-to-day work by coding agents:

- One Windows Tauri build in CI takes ~8-15 minutes cold, ~4-6 cached (estimate). An agent
  that has to push and wait for every compile error works ten to fifty times slower and
  cannot run `cargo test` between edits.
- No `tauri dev`: no live window, no WebView devtools, no screenshots of the real app.
- Every push of private code consumes included minutes (section 8).

The workable split: the web UI is built and designed in a normal browser against the mock
backend (section 6.7) and needs only Node; `linkstone-core` is tested locally; CI is the
source of truth for release builds. Local Build Tools remain the recommended setup, and
everything Windows-specific in core (junctions, volume checks) must be run on Windows,
which CI covers too.

---

## 3. Shipping on Windows

### 3.1 One portable exe

Yes. `npx tauri build --no-bundle` writes `target/release/linkstone.exe`, and that file is
self-contained:

- The front end (HTML, JS, CSS, fonts, icons) is embedded in the binary at compile time.
- The WebView2 loader is linked statically on MSVC (`WebView2LoaderStatic.lib`; verified
  in `webview2-com-sys` 0.39.1).
- The Visual C++ runtime is linked statically by default (`staticVCRuntime: true`;
  verified).

It needs only the WebView2 Runtime on the PC. It writes its preferences folder (6.2), the
WebView2 user-data folder under `%LOCALAPPDATA%\<app-id>`, and, inside each game version it
changes, that version's `Linkstone` folder (journal, lock, restore points; 6.2). No admin
rights. The only registry write is the per-user sign-in entry for the opt-in update notice
(6.8), made only when the user turns that on.

The bundle identifier is `<app-id>`, a placeholder: it is not decided (`DECISIONS.md`,
open decisions). It must be chosen once before the first build and never changed: it names
the WebView2 data folder and the macOS app support folder.

The exe carries a 64-bit `asInvoker` manifest (Tauri's default manifest is `asInvoker`;
confirm in milestone 0). A 32-bit build without a manifest would have writes under Program
Files silently redirected (FAILURE-MODES PM-09). Releases are x64 (and later ARM64), never
32-bit.

### 3.2 PCs without WebView2

Windows 11 includes it, and Windows 10 has had it since 1803. It can still be missing or
broken on Windows 10 LTSC and N editions, on PCs run through "debloat" scripts, or when an
admin policy blocks Edge components.

Without it, `wry` fails to create the webview and a bare Tauri app shows nothing or a raw
error. Linkstone checks first:

1. In `main`, before building any window, call `tauri::webview_version()` (re-exported
   from `wry`; verified in 2.13.0). An `Err` means no usable runtime.
2. Show a native Windows message box (`MessageBoxW` through `windows-sys`), not a web
   page: "Linkstone needs a free Microsoft component called WebView2 to show its window.
   Most PCs already have it. Get it from Microsoft, then open Linkstone again." Buttons:
   "Get WebView2" (opens Microsoft's WebView2 download page, a fixed URL, through the
   opener plugin's Rust API) and "Close".
3. Log the error and the Windows version.

Test it without uninstalling anything: run the exe with the environment variable
`WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` pointing at an empty folder, which makes the loader
fail the same way (to test in milestone 0).

### 3.3 Size and startup

Release profile (Tauri's recommended settings, verified):

```toml
[profile.release]
codegen-units = 1
lto = true
opt-level = "s"
panic = "abort"
strip = true
```

`panic = "abort"` is fine: the core reports failures as `Result`s, and the journal makes an
abort recoverable. Expected size **4-8 MB** for the exe (estimate: a minimal Tauri 2 app is
about 3-5 MB; `zip`, `sysinfo`, `prost` and the UI add about 1-2 MB). Budget: 10 MB.
Measure in milestone 0 and record it here.

Startup: WebView2 starts a browser process group per app. Expect the window in roughly
0.3-1 s on a warm PC, slower on the very first run while WebView2 creates its user-data
folder (estimate, to measure). Create the window with `visible: false` and show it from the
front end once the first screen has rendered, so there is no white flash.

### 3.4 Installer later

Tauri builds NSIS (`-setup.exe`) and MSI (WiX v3; Windows only; needs the VBSCRIPT
optional feature on newer Windows). The NSIS default is a per-user install into
`%LOCALAPPDATA%` that needs no admin rights (verified). WebView2 modes:
`downloadBootstrapper` (default, 0 MB extra, needs internet), `embedBootstrapper` (~1.8
MB), `offlineInstaller` (~127 MB), `fixedVersion` (~180 MB), `skip`. If an installer is
offered, use NSIS, per-user, `embedBootstrapper`: it fixes the missing-WebView2 case for
the users who hit it. The Tauri updater plugin installs updates through these installers,
so automatic updates mean shipping the installer; the portable exe can only say "a new
version is out" and open the release page.

### 3.5 SmartScreen and antivirus

- Unsigned and downloaded (with the "mark of the web"), the exe gets SmartScreen's "Windows
  protected your PC" with "Unknown publisher" until it builds reputation. Signing helps,
  but a new certificate also starts with no reputation.
- Defender's machine-learning detections (names ending `!ml`, for example
  `Wacatac.B!ml`) have flagged unsigned Rust and Tauri builds before. Usually only one
  engine flags a false positive; VirusTotal shows that.
- Mitigations, in order: build releases only in CI from a tagged commit; publish SHA-256
  hashes; submit each release to Microsoft's WDSI portal as "software developer" before
  announcing it; sign when possible (SignPath Foundation if the repo becomes open source
  with a public CI build, or a Certum open-source certificate; see `RESEARCH.md`). Never
  pack the exe with UPX or similar, which multiplies detections.

---

## 4. Security model

The UI is untrusted presentation code. The Rust side is the only thing that touches the
disk, and it only does the specific things Linkstone needs.

### 4.1 Capabilities and permissions

- One window, label `main`; one capability file `src-tauri/capabilities/main.json`
  granting that window exactly: `core:event:allow-listen`, `core:event:allow-unlisten`,
  `core:window:allow-show` (for the no-flash start) and one `allow-<command>` permission
  per Linkstone command. No `core:default`; add core permissions one by one if needed.
- Declare the app's commands in `build.rs` with
  `tauri_build::Attributes::new().app_manifest(AppManifest::new().commands(&[...]))`. Tauri
  then generates an `allow-` permission per command, and a command not granted in the
  capability cannot be called. With `removeUnusedCommands`, it is not even compiled in.
- **No plugin exposes anything to JavaScript.** Plugins used (section 5) are called from
  Rust only, and no plugin permission appears in the capability file.
- **Never add** `tauri-plugin-fs`, `tauri-plugin-shell`, `tauri-plugin-process`,
  `tauri-plugin-http`, the asset protocol, or `withGlobalTauri`.

### 4.2 Narrow commands

Every file operation is a Rust command with a narrow meaning ("apply plan 7"), never a
general one ("move this path"). Paths in requests are IDs or come from a scan, and the
core re-validates every path before acting: walking it component by component without
following links (FAILURE-MODES I-2) and comparing folders by identity (volume serial and
file ID, I-1), it must be `<a detected version>\WTF\Account\<account>\...`, that version's
`<version>\Linkstone\` folder, or the preferences folder. Two paths come from the user,
both through native dialogs opened by Rust, never from JavaScript: "Find it myself" (a
folder picker; only ever read until it is confirmed as a WoW root) and the destination of
"Back up everything now" (a save dialog; the only write there is one new file, written to
a temp name and renamed into place, never replacing an existing file).

Command handlers run on a blocking thread (`tauri::async_runtime::spawn_blocking`); the
core is synchronous. One write operation at a time: a mutex in app state; a second
"apply" while one runs gets `Busy`.

### 4.3 Content security policy

```
default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:;
font-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none';
base-uri 'none'; form-action 'none'; frame-ancestors 'none'
```

Tauri adds hashes and nonces for its own scripts at build time. React's `style={{...}}`
sets styles through the DOM, which `style-src 'self'` allows; avoid literal `<style>`
blocks and `style="..."` strings in HTML. Also set `app > security > freezePrototype:
true`, leave `dangerousDisableAssetCspModification` off, keep devtools out of release
builds (the default), and `browserAcceleratorKeys: false`.

### 4.4 No remote content

Everything is bundled: fonts, icons, Blizzard's version icons (unaltered, under
`src/assets/version-icons/`; the test-version flags of `DESIGN.md` are drawn by the UI on
top, never baked into the files), and no analytics. The only network actions are opening fixed URLs in the
user's browser through the opener plugin's Rust API (the WebView2 download page, the
release page).

### 4.5 Progress to the UI

Use a **Tauri channel** per long operation, not global events. Tauri's docs describe
channels as "designed to be fast and deliver ordered data", while events may be handled
out of order and are meant for small, occasional messages (verified). The command takes a
`Channel<ProgressEvent>` argument; the UI creates `new Channel<ProgressEvent>()`, sets
`onmessage`, and passes it with the call. The command's return value is the final result.

```rust
#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProgressEvent {
    Started { total_accounts: u32 },
    AccountStep { account_id: AccountId, step: AccountStep }, // waiting, savingBackup, sharing, checking
    AccountDone { account_id: AccountId },
    AccountFailed { account_id: AccountId, error: UiError, rolled_back: bool },
    BlockedByGame { version_id: VersionId },   // game started mid-run; waits, then continues
    Finished { done: u32, failed: u32 },
}
```

Progress counts accounts, never files (`DESIGN.md`). Copying a large folder for a full
backup may add a `Bytes { done, total }` variant for that one screen.

---

## 5. Rust crates

Versions and dates from crates.io on 2026-12-09.

| Job | Choice | Version, date | Notes |
|---|---|---|---|
| NTFS junction create, read, detect | **`junction`** | 2.1.0, 2026-09-24 | Small, focused, uses `windows-sys`. `create` makes the folder then sets the mount-point reparse data; `exists` checks the tag is `IO_REPARSE_TAG_MOUNT_POINT`; `get_target` reads it; `delete` removes only the reparse data and leaves an empty folder (verified in source). Use `create` only on the temporary name T beside P, never on P itself, then rename T onto P (FAILURE-MODES I-5). Do **not** use its `delete`: removal follows FAILURE-MODES I-7 (one handle opened with `FILE_FLAG_OPEN_REPARSE_POINT \| FILE_FLAG_BACKUP_SEMANTICS` and `DELETE`, tag and target read and checked from that handle, read-only cleared on the link object if set, then `SetFileInformationByHandle` with `FileDispositionInfo`), written directly over `windows-sys`. Classification of P (K0-K9) also uses raw calls (`GetFileAttributesW`, `FSCTL_GET_REPARSE_POINT`, a following open for identity). If the crate ever stalls, create is ~150 lines over `windows-sys` |
| Other Win32 calls | **`windows-sys`** | 0.101.0, 2026-11-30 | Raw bindings, no runtime cost: `GetVolumeInformationByHandleW` (`FILE_SUPPORTS_REPARSE_POINTS`, file system name, serial), `GetDriveTypeW` (`DRIVE_REMOTE`), `MessageBoxW`. Prefer it over `windows` (same version) to keep compile times down. `junction` pins `windows-sys` 0.59-0.61, so two versions compile; acceptable |
| macOS directory link | `std::os::unix::fs::symlink`, `std::fs::read_link`, `symlink_metadata`, `std::fs::remove_file` on the link | std | Relative target `../<main>/SavedVariables` (`MAC.md` section 3), built at T beside P and renamed into place. Removing a symlink to a folder uses `remove_file` (unlink) after `symlink_metadata` and `read_link` checks, never `remove_dir_all` |
| Volume checks on macOS | **`libc`** (`statfs`: `f_fstypename`, `MNT_LOCAL`) | current | Refuse `msdos`, `exfat`, non-local mounts |
| Processes with full exe path | **`sysinfo`** | 0.40.5, 2026-11-30 | Refresh only exe paths (`ProcessRefreshKind::nothing().with_exe(UpdateKind::Always)`). WoW runs as the same user, so the path is readable. Fallback if it misbehaves: `CreateToolhelp32Snapshot` + `QueryFullProcessImageNameW` via `windows-sys` |
| `product.db` protobuf | **`prost`** with hand-written `#[derive(prost::Message)]` structs | 0.14.6, 2026-11-12 | No `.proto` file, no `protoc`, no `build.rs`: declare only the known fields (1, 2, 3.1, 3.13, 4.1.7, 6); prost skips unknown ones. A manual varint reader (~120 lines) is the fallback; `quick-protobuf` is stale (2022) |
| Paths | std (`std::path::absolute`, `canonicalize`), **`dunce`** 1.0.5 for display | 2024-08-04 | std handles `\\?\` long paths on Windows; `dunce` strips the prefix for display only. Stable and finished, not abandoned |
| Atomic file writes | **`tempfile`** `NamedTempFile::new_in(dir)` + `persist` | 3.27.0, 2026-03-11 | Write beside the target, `sync_all`, rename over it (`MoveFileExW` with replace). `atomic-write-file` 0.3.1 is an alternative; one crate is enough |
| Same-volume moves | `MoveFileExW` with `MOVEFILE_WRITE_THROUGH` and **without** `MOVEFILE_REPLACE_EXISTING` or `MOVEFILE_COPY_ALLOWED` (Windows); an exclusive rename that fails if the destination exists (macOS: `renamex_np` with `RENAME_EXCL`, to test) | `windows-sys`, `libc` | Not `std::fs::rename`: it replaces an existing file at the destination (FAILURE-MODES section 7), so a name clash would overwrite instead of failing. A cross-volume move fails (17 / `EXDEV`) and is never retried as copy-and-delete. The planner checks volume serials first. The one deliberate replace (a verified temp file over a copied target, CP rules) is its own `Fs` call |
| Journal | `serde_json` 1.0.157 lines, `OpenOptions::append`, `File::sync_all` per record | 2026-12-07 | One journal per game version, in `<version>\Linkstone\journal.jsonl`; record format, CRC, schema version and lossless path encoding as FAILURE-MODES section 4 (paths as UTF-16 code units, never `to_string_lossy()`). `sync_all` is `FlushFileBuffers` on Windows and `F_FULLFSYNC` on macOS. A per-install lock file `<version>\Linkstone\lock`, held open with no sharing (std `File::try_lock`, stable since Rust 1.89), for every change and every recovery |
| Serialisation | **`serde`** 1.0.230 | 2026-12-08 | |
| IDs | **`uuid`** with `v7` | 1.29.3, 2026-11-17 | Operation IDs. Restore point folders are named `<yyyymmdd-hhmmss>-<random>` (FAILURE-MODES section 4); ordering always comes from the journal's sequence number, never from times (CR-06) |
| Time | **`jiff`** | 1.1.0, 2026-12-02 | Stable 1.x; timestamps stored as UTC RFC 3339. Not `chrono` (flagged unmaintained) |
| Full backup zip | **`zip`** with `default-features = false, features = ["deflate"]` | 9.9.0, 2026-11-28 | Defaults pull in bzip2, zstd, lzma and AES; Linkstone needs none. Write through a temp name, rename when complete |
| Walking folders | own small walker over `std::fs::read_dir`, asking the platform layer whether each entry is a reparse point / symlink | std + platform | Must never descend into a link, caps depth and keeps a visited set of identities (EX-12). Do not rely on std's `is_symlink()` for junctions or on `read_link`'s choice of name: FAILURE-MODES section 7 lists both as unverified; the platform layer reads the reparse attribute directly. A test pins whatever std does. `walkdir` 3.0.0 came out on 2026-12-08: too new to adopt now |
| Change detection | **`sha2`** (SHA-256) | 0.11.3, 2026-11-30 | Pure Rust. The files are small (keybinds, macros, layouts). "Changed on main" is decided by hash only: the game rewrites files at logout with the same bytes, so size and time may only be used to skip re-hashing an unchanged file, never to report a change (CP-14) |
| Errors | **`thiserror`** 2.0.21 in core | 2026-09-23 | One `CoreError` enum with variants that map to `DESIGN.md` messages. `anyhow` 1.0.105 only in the app crate's setup code, if at all |
| Logging | **`log`** 0.4.35 facade in core; **`tauri-plugin-log`** 2.10.2 in the app | 2026-10-30, 2026-11-10 | File target in the app's log folder with rotation; "Copy report" reads the tail |
| Test helpers | **`tempfile`**, **`proptest`** 1.12.0, **`insta`** 1.49.0 (snapshots of plans and reports), **`rstest`** 0.29.1 | | dev-dependencies only |
| TypeScript types | **`ts-rs`** | 12.0.1, 2026-01-31 | Section 6.6 |

Tauri plugins:

| Plugin | Version | Use | JS permission |
|---|---|---|---|
| `tauri-plugin-single-instance` | 2.5.5 | A second launch focuses the first window. Register it first. Also a guard: two copies must never run plans at once (the journal lock is the hard guarantee) | none |
| `tauri-plugin-log` | 2.10.2 | Log file | none |
| `tauri-plugin-opener` | 2.7.3 | Open a restore point in Explorer/Finder, open fixed URLs | none, called from Rust |
| `tauri-plugin-dialog` | 2.9.0 | "Find it myself" folder picker, called from a Rust command | none |
| `tauri-plugin-window-state` | 2.5.1 | Optional. The window is small and fixed-size; skip it unless the window becomes resizable | none |
| `tauri-plugin-notification` | current 2.x | The opt-in update notice (6.8): one system notification from the sign-in check | none, called from Rust |
| `tauri-plugin-autostart` | current 2.x | The opt-in update notice (6.8): registers the per-user sign-in check (Run key on Windows, LaunchAgent on macOS) only while the setting is on, and removes it when turned off | none, called from Rust |
| `tauri-plugin-updater` | 2.14.1 | Later, only with an installer and a signing key | later |
| `tauri-plugin-clipboard-manager` | 2.5.0 | Not needed: "Copy report" uses `navigator.clipboard.writeText` on a click | |

Avoid: `fs`, `shell`, `process`, `http`, `store` (Linkstone writes its own settings
atomically), `sql`, `global-shortcut`, `deep-link`. Versions of the two new plugins are
to be checked on crates.io when they are added.

Supply chain: a Tauri app pulls in several hundred crates. Run `cargo deny check`
(advisories, licences, duplicate versions) in CI and commit `Cargo.lock`.

---

## 6. Workspace and command surface

### 6.1 Layout

```
/                       repo root
  package.json          front end and Tauri CLI (npm)
  vite.config.ts  index.html  tsconfig*.json  eslint.config.js
  src/                  web UI (React)
    api/                backend interface, Tauri adapter, mock backend
    bindings/           generated TypeScript types (ts-rs), committed
    screens/ components/ state/ text/
    assets/version-icons/  Blizzard's version icons, unaltered (flags drawn by the UI)
  Cargo.toml            Cargo workspace: members = ["src-tauri", "crates/*"]
  rust-toolchain.toml   pinned stable + clippy + rustfmt
  clippy.toml           disallowed methods (6.5)
  deny.toml             cargo-deny config
  crates/
    linkstone-core/     pure Rust, no Tauri: detection, checks, planner, executor,
                        journal, recovery, undo, history, settings, report
    linkstone-testkit/  fake install builder, product.db writer, fault injection
  src-tauri/            thin app crate: commands, state, plugins, WebView2 check
    capabilities/main.json  tauri.conf.json  build.rs
    icons/              Linkstone's own app mark (window, taskbar); never a game icon
  .github/workflows/    test.yml, release.yml
  target/  dist/  node_modules/   build output, git-ignored
```

All build output stays inside the repo. Scripts and configs use relative paths only.

### 6.2 Core modules

| Module | Does |
|---|---|
| `model` | `VersionId`, `AccountId`, `Version`, `Account`, `Character`, `ShareSet` (the six toggles), `Status` |
| `detect` | Finds install roots (product.db on every drive, `.build.info`, `.flavor.info`, hand-added folders), versions, accounts (by content, skipping `WTF\Account\SavedVariables`), characters, last played; marks old installs |
| `checks` | Game running for a version (by file identity of the running image, fail-safe when a path can't be read; LK-01, LK-03), Battle.net busy (open question), elevation and token user (PM-06), volume supports links, not remote, not cloud-synced, no `subst`; every drive check on the final path (FS-01 to FS-06, FS-14). Classification of each P into K0-K9 (FAILURE-MODES section 2) and the I-2 component walk |
| `propose` | The main proposal, the "this account looks wrong" warning, and the default Include per account (grouping by Battle.net number; already-shared accounts always included; MA-01) |
| `plan` | Turns a request and a scan into a `Plan`: per account an ordered list of `Action`s (`MoveToRestore`, `CreateLinkAtTemp`, `RenameIntoPlace`, `RemoveVerifiedLink`, `CopyFile`, `Verify`), what it will lose, blockers |
| `exec` | Runs a plan account by account, journalling an intent before and a done after every step, checking the game before and after each account, rolling an account back on any failure |
| `journal` | Per-install append-only JSON lines with `seq`, intent/done phases, CRC and schema version, fsynced, locked; reader that ignores a torn last line and goes to safe mode on a bad middle line (CR-02, CR-03) |
| `recover` | At start, per install: reconciles every operation without a final commit or abandon from what is on disk, using FAILURE-MODES section 4 ("put back before the link is placed, finish after"), before anything else is allowed |
| `undo` | "Bring back": a forward operation that saves the current state into a new restore point, then brings back the chosen restore point for the chosen accounts (FAILURE-MODES section 3 UN) |
| `restore` | Restore point folders, their `manifest.json` (what came from where, relative to the version folder, file counts, bytes, hashes, targets of removed links) and `How to put this back.txt` |
| `watch` | Records hashes of the main's copied files; reports "keybinds changed"; counts copies changed back by the servers (CP-13) |
| `settings` | Atomic JSON preferences, nicknames, include flags, main per version, update-notice flag |
| `report` | Plain-text report for "Copy report", with the user-profile part of paths replaced by `%USERPROFILE%` or `~`, and Battle.net numbers and login names replaced by WoW labels (AP-06) |
| `platform` | The trait below, with `windows` and `unix` implementations |

Data locations (decided 2026-12-09, FAILURE-MODES A-05):

- **Per game version, beside `WTF`:** `<version folder>\Linkstone\` holds `journal.jsonl`,
  `lock` and `restore-points\<yyyymmdd-hhmmss>-<random>\`. Same drive as the settings, so
  every move is an instant rename; found the same way whichever Windows user (or elevated
  run) opens the app. Beside `WTF`, not inside it, so a "rename WTF" reset does not carry it
  off. On the owner's PC an unrelated user-made folder and loose files inside a Retail
  version folder have survived years of game patches; whether Battle.net's "Scan and
  Repair" leaves such a folder alone is unverified (FAILURE-MODES test 26). Uninstalling
  that version takes its restore points with it; History says so.
- **App data** (Tauri's app local data folder: `%LOCALAPPDATA%\<app-id>\` on Windows,
  `~/Library/Application Support/<app-id>/` on macOS): preferences and a list of known
  installs only, plus logs. Losing it loses nothing that matters (AP-02).
- The journal records each restore point by path relative to the version folder, plus the
  install's product code and the volume serial (UN-09, FS-15).

### 6.3 The platform seam

Everything that differs between Windows and macOS, or that tests need to fake, sits behind
traits. Core code never calls `junction`, `windows-sys`, `libc` or `sysinfo` directly.

```rust
pub trait LinkOps: Send + Sync {
    /// Create a directory link at the temporary name `temp` pointing at `target`.
    /// `temp` must not exist; "already exists" is an error, never "carry on" (A-04).
    fn create_dir_link(&self, temp: &Path, target: &Path) -> Result<(), PlatformError>;
    /// Classify what is at `path` into K0-K9 (FAILURE-MODES section 2), with the stored
    /// target and the identity (volume serial + file ID) it resolves to, if any.
    fn classify(&self, path: &Path) -> Result<Classified, PlatformError>;
    /// Remove a link only through its own handle, after confirming the tag and that it
    /// points at `expected_target` (FAILURE-MODES I-7).
    fn remove_dir_link(&self, link: &Path, expected_target: &Path) -> Result<(), PlatformError>;
}

pub trait Identity: Send + Sync {
    /// Volume serial + file ID (Windows) or (st_dev, st_ino) (macOS), following links.
    fn identity(&self, path: &Path) -> Result<FileIdentity, PlatformError>;
    /// Walk each component without following links; Err if any is not a plain folder (I-2).
    fn require_real_components(&self, path: &Path, from: &Path) -> Result<(), PlatformError>;
}

pub trait VolumeProbe: Send + Sync {
    fn volume(&self, path: &Path) -> Result<VolumeInfo, PlatformError>; // serial, fs name, supports_links, is_remote
    fn cloud_sync(&self, path: &Path) -> Option<CloudProvider>;          // OneDrive, Dropbox, iCloud, Google Drive...
}

pub trait ProcessProbe: Send + Sync {
    fn running_executables(&self) -> Result<Vec<PathBuf>, PlatformError>;
}

pub trait Clock: Send + Sync { fn now(&self) -> jiff::Timestamp; }

pub struct Platform { pub links: Box<dyn LinkOps>, pub identity: Box<dyn Identity>,
                      pub volumes: Box<dyn VolumeProbe>,
                      pub processes: Box<dyn ProcessProbe>, pub clock: Box<dyn Clock>,
                      pub locations: Locations /* product.db paths, preferences dir */ }
```

- `WindowsLinks` uses junctions (absolute targets, the final path of M; FS-06); `UnixLinks`
  uses symlinks with a relative target (macOS, and Linux so core tests run on cheap Linux
  CI runners).
- File moves, copies and writes go through a small `Fs` wrapper (exclusive rename, the one
  replace-rename for verified temp files, write a fresh file, sync, read dir) so the
  testkit can inject failures at any call (6.5, 7.2). Copies are written fresh (create,
  write, flush) with normal attributes, never with a system copy call (CP-09). Every raw
  Windows path carries the `\\?\` prefix and is built from names as enumerated (I-10).
- macOS facts, sources and the unverified points are in `MAC.md`. The top Mac risk is
  unproven: whether the Mac game client saves addon settings through a symlinked
  `SavedVariables` folder.

### 6.4 Commands

All commands return `Result<T, UiError>`. `UiError` is `{ code: ErrorCode, detail:
Option<String> }`; the UI maps each `code` to the plain message in `DESIGN.md` and shows
`detail` only inside "Copy report".

| Command | Request | Response |
|---|---|---|
| `app_info` | | `{ version, platform, webviewVersion }` |
| `recover_pending` | | `RecoveryReport { finished: [...], rolledBack: [...], needsAttention: [...], safeMode: VersionId[] }`. Called once at start before anything else, for every install with a journal; every write command refuses until it has run. A version in safe mode (CR-03, CR-07, unmatched state) is look-only |
| `scan` | `{ force: bool }` | `ScanResult { versions: VersionSummary[], hiddenOldInstalls: number, notFound: bool }` |
| `version_detail` | `{ versionId }` | `VersionDetail { version, main?: AccountId, accounts: AccountView[], card: VersionCard }` where `card` is one of the home-card states in `DESIGN.md` (`upToDate`, `patchUndidSharing{count}`, `smallFix{count}`, `mainChanged{things, count}`, `newLicence{accountId}`, `notSetUp`, `neverPlayed`, `settingsReset`, `lookOnly{reason}`). Accounts carry their Battle.net group (`yours`, `other{n}`, `legacy`), status and status reason |
| `propose_main` | `{ versionId }` | `{ accountId, reason, warning?: "noCharacters" \| "littleAddonData" \| "othersShareAnother" }` |
| `set_main` | `{ versionId, accountId, acceptWarning: bool }` | `()`. First-run only; once sharing exists, a new main goes through `build_plan` with kind `changeMain` |
| `build_plan` | `{ versionId, kind: "share" \| "repair" \| "update" \| "changeMain" \| "stopSharing", include: AccountId[], share: ShareSet, newMain?: AccountId, winner?: "current" \| "newMainsOwn" }` | `Plan { planId, accounts: AccountPlan[] /* name, include, loses: "addonSettingsAndMacros" \| "nothing" \| ..., notes: [...] */, questions: [...], blockers: Blocker[] }`. `questions` carries what the user must answer first (which settings win, replace a read-only file) |
| `blockers` | `{ versionId }` | `Blocker[]` (`gameRunning`, `battleNetUpdating`, `unsupportedDrive`, `cloudFolder`, `movedByAnotherTool`, `restorePointsMoved`, `otherWindowsUser`, `otherWindow`, `notEnoughSpace`). The UI polls this every 2 s on the waiting screen and carries on by itself |
| `apply_plan` | `{ planId, onProgress: Channel<ProgressEvent> }` | `ApplyResult { historyId, done, failed: [{ accountId, error }] }`. Re-checks everything; a plan older than its scan is rebuilt |
| `history` | `{ versionId? }` | `HistoryEntry[] { id, when, summary, undoable, backup: "ok" \| "missing" \| "partial{have,total}", restorePointBytes }` plus `olderBackups` found from other tools (EX-02) |
| `preview_undo` | `{ historyId }` | `UndoPreview { comesBack: [...], keptCopyOf: [...], perAccountNow: [...] }` |
| `undo` | `{ historyId, accounts?, acceptPartial: bool, onProgress }` | `ApplyResult`. A forward "bring back" (6.2 `undo`) |
| `backup_everything` | `{ versionId, onProgress }` | `{ path?, bytes }`. Rust opens a save dialog for the destination (4.2); cancelled returns no path |
| `get_settings` / `set_settings` | `Settings` | `Settings` |
| `set_account_prefs` | `{ versionId, accountId, nickname?, include? }` | `()` |
| `pick_folder` | | `{ path?: string, result: "root" \| "notWow" \| "cancelled" }` (Rust opens the dialog) |
| `open_restore_point` | `{ restorePointId }` | `()` (opener, Rust side) |
| `copy_report` | | `string` |
| `set_update_notice` | `{ on: bool }` | `()`. Registers or removes the sign-in check (6.8) |

The UI never sends a free path. `pick_folder`'s result is a scan input, not a write
target; the backup destination never passes through JavaScript.

### 6.8 The opt-in update notice

"Tell me after a game update" is off by default. When on, the app registers a per-user
sign-in entry (`tauri-plugin-autostart`) that starts Linkstone with a `--check` argument.
In that mode it opens no window and changes nothing: it takes no lock, runs no recovery
and writes no journal; it reads each set-up version's build number and checks every
shared account's classification. If a version's build changed since the last check and
any account there is no longer shared, it shows one system notification (DESIGN
"Messages") and exits; clicking it opens Linkstone normally. Turning the setting off
removes the entry. If Linkstone is already open, a `--check` launch exits silently
instead of focusing the window (the single-instance callback sees the argument). A check
only at sign-in misses an update that lands while the PC stays
on; whether to also watch while signed in is an open decision (`DECISIONS.md`).

### 6.5 Rules enforced by tooling (for coding agents)

- `#![forbid(unsafe_code)]` in `linkstone-core` except the `platform::windows` module,
  which gets `#![deny(unsafe_op_in_unsafe_fn)]` and a comment per `unsafe` block.
- `clippy.toml` `disallowed-methods` for `linkstone-core` and `linkstone-testkit`:
  - banned everywhere, no `#[allow]` accepted: `std::fs::remove_dir_all` (recursive
    delete) and `std::process::Command` (launching other programs). The core never deletes
    recursively and never starts another program; opening URLs and folders happens only in
    the app crate through the opener plugin's Rust API.
  - allowed only inside `platform` and the journalled `Fs` wrapper, with an `#[allow]` and
    a reason: `std::fs::remove_dir`, `std::fs::remove_file` (a verified link, or a temp
    file or empty temp folder whose name and file ID the journal says Linkstone created;
    I-11), `std::fs::rename`, `std::fs::copy` (CP-09: prefer a fresh write).
  CI runs `cargo clippy --workspace --all-targets -- -D warnings`, and a CI grep fails the
  build if `remove_dir_all` or `process::Command` appears anywhere under `crates/`.
- No recursive delete exists anywhere in the code base. Old content is only ever renamed
  into a restore point.
- All engine tests run against fake install trees built by `linkstone-testkit` in temp
  folders. No test, script or CI job ever points at a real game folder; a real one is
  touched only by the owner's by-hand runs (7.5), with the owner's say for that run.
- Every public core function that changes the disk takes a `&Journal` and is covered by
  a crash test (7.2).

### 6.6 Keeping TypeScript in step

**`ts-rs` 12.0.1** (stable, maintained): `#[derive(TS)] #[ts(export)]` on every type that
crosses the boundary; `cargo test` writes `src/bindings/*.ts`; CI regenerates and fails on
`git diff --exit-code src/bindings`. Serde attributes (`rename_all = "camelCase"`, tagged
enums) are honoured.

`tauri-specta` would also generate typed command wrappers, but it has been a release
candidate for over two years (2.0.0-rc.29, 2026-11-13; `specta` 2.0.0-rc.29,
2026-12-08). Not worth an RC dependency for ~18 commands. Instead `src/api/tauri.ts` holds
one typed wrapper per command (`invoke<VersionDetail>("version_detail", {...})`), and a
Rust test lists the registered command names and compares them with the names in a
generated `src/bindings/commands.ts`, so a renamed or missing command fails CI.

### 6.7 Mock backend for browser design work

`src/api/backend.ts` defines a `Backend` interface (one method per command). Two
implementations:

- `TauriBackend`: the wrappers above, with `Channel` for progress.
- `MockBackend`: in-memory fixtures with simulated delays and progress, chosen by URL
  (`?scenario=firstRun`, `oneAccount`, `gameRunning`, `patchUndid`, `mainChanged`,
  `oneFails`, `noWow`, `twoVersions`, `noWebView2Message`, `otherLogin`,
  `alreadyShared`, `brokenShare`, `playedWhileOff`, `changeMain`, `fileInUse`,
  `backupMissing`, `safeMode`, `testRealms`, `macPreview`...). Each user-visible state
  and message in `DESIGN.md` should be reachable by some scenario.

`main.tsx` picks `TauriBackend` when `isTauri()` (from `@tauri-apps/api/core`) is true,
else `MockBackend`. `npm run dev` in a normal browser then shows every screen and state
with no Rust at all, which is how the UI is designed and screenshot-reviewed. The same
fixtures feed the front-end tests, and the fixture shapes are the generated ts-rs types,
so mocks cannot drift from the real API.

---

## 7. Testing

### 7.1 Rust unit and integration tests

- `linkstone-testkit` builds fake installs in temp folders: product.db (encoded with the
  same prost structs), `.build.info`, `.flavor.info`, exe placeholders, `WTF\Account\...`
  with characters, addon files of chosen sizes, links in various states, names with
  spaces, `#`, `[x]` and non-ASCII characters.
- Detection, proposal, planner and status: table tests and `insta` snapshots of plans and
  reports against many fake trees.
- Executor with the real platform: on Windows, real junctions in a temp folder on NTFS;
  on macOS and Linux, real symlinks. Includes: removing a link never touches the target's
  files; the walker never descends a link; a cross-volume move is refused.
- Checks with fake probes: exFAT, network drive, cloud folder, game running, game starting
  mid-run.
- **CI matrix:** Linux (fast, every push: core with the unix platform), Windows (every
  push: core plus the app crate builds), macOS (release tags, weekly, and manual runs, to
  save minutes; see 8.3).

### 7.2 Crash recovery

The journal states, record format and recovery rules are those of FAILURE-MODES section 4
(intent/done pairs per step; "before the link is in place, put back; once it is in place,
finish"; change main rolls back until A's folder has moved to B, then forward). The test
list in FAILURE-MODES section 6 is the authority for what must be tested; the machinery
below is how.

- **Fault injection:** the testkit's `Fs` and `LinkOps` wrappers take a "fail at call N"
  or "stop the world at call N" setting. "Stop the world" panics out of the executor
  without running cleanup, leaving disk and journal exactly as a power cut would
  (records already fsynced, later ones not).
- **Exhaustive scenario test:** for a fixed set of plans (one account, four accounts, one
  already linked, one with an empty folder left by a patch, copy, bring back, stop sharing
  everything, change main), run once to count the calls
  N, then for every k in 1..=N: fresh tree, crash at k, run `recover`, and assert the
  invariants.
- **Property test (`proptest`):** random trees, random plans, random crash point, random
  torn last journal line.
- **Invariants:** every account folder is either exactly as before (same file list, sizes
  and hashes) or a verified link to the main; no file has been lost (everything is either
  in place or in a restore point named in the journal); recovery run twice changes
  nothing the second time; the main's folder is never modified.
- **Real process kill:** one Windows and one macOS test spawn a test binary that applies a
  plan and is killed with `TerminateProcess` / `SIGKILL` at a step chosen by an
  environment variable read only in that binary, then recovery runs in the test process.

### 7.3 Front end

`vitest` 5.1 with `jsdom` and `@testing-library/react` 16 and `user-event` 14. Screens
are tested against `MockBackend` scenarios: the right sentence and single main button per
card, progress rows, failure rows with "Try again", wording rules (a test fails if
"junction", "symlink", "SavedVariables" or "WTF" appears in any rendered normal screen).
`TauriBackend` is tested with `mockIPC` from `@tauri-apps/api/mocks` to check command
names and argument shapes.

### 7.4 End to end

- `tauri-driver` 2.2.0 (2026-11-28) works on Windows and Linux only; on Windows it needs
  `msedgedriver` matching the installed WebView2 version (verified on Tauri's WebDriver
  page). A 3.0 alpha exists.
- WebdriverIO's `@wdio/tauri-service` (1.5.1, 2026-12-03) supports Windows, Linux and
  macOS through an embedded WebDriver server plugin (`tauri-plugin-wdio-webdriver`) built
  into the app (verified on Tauri's WebDriver page).
- Plan: a handful of smoke tests on Windows CI only (start, first run against a fake
  install, share, undo), using the WebdriverIO service. The plugin and the fake-install
  override are compiled only with a `e2e` Cargo feature that release builds never enable;
  a CI step checks the release exe does not contain the feature's marker string.
- Most confidence comes from core tests and front-end tests; E2E only proves the wiring.

### 7.5 By hand on a real install (the owner, per run, with permission)

Never automated. Each run needs the owner's say for that specific run. FAILURE-MODES
section 6 items 25-28 are part of this list, including a Battle.net "Scan and Repair" with
a `<version>\Linkstone` folder present.

- A real Retail install with several licences: first run, proposal, share, log in on each
  licence (keybinds and macros picked up, addon settings shared), undo, share again.
- Game running blocks and resumes; Battle.net open and idle does not block; Battle.net
  updating a version (the open question in `DESIGN.md`).
- After a real game patch: does sharing break, and does "Fix now" repair it?
- Forever and one Classic version; a test realm.
- Unsigned exe downloaded through a browser: what SmartScreen and Defender show.
- A Windows 10 PC; a PC without WebView2 (or the environment-variable simulation).
- Mac: the ten-minute checklist in `MAC.md` section 8, run by a Mac owner. Until it has
  been run and a link has survived one game patch, Mac builds are labelled "Mac: preview,
  not tested with the game".

---

## 8. CI on GitHub Actions

### 8.1 `test.yml` (every push and pull request)

```yaml
jobs:
  core-linux:      # ubuntu-latest
    steps: checkout@v7, dtolnay/rust-toolchain@stable (clippy, rustfmt),
           Swatinem/rust-cache@v2,
           cargo fmt --check, cargo clippy --workspace --exclude linkstone-app -D warnings,
           cargo test -p linkstone-core -p linkstone-testkit,
           git diff --exit-code src/bindings
  web:             # ubuntu-latest
    steps: checkout@v7, setup-node@v7 (node 22, cache npm), npm ci,
           npm run typecheck, npm run lint, npm run test
  windows:         # windows-latest
    steps: checkout, rust-toolchain, rust-cache, setup-node, npm ci,
           cargo test -p linkstone-core -p linkstone-testkit (real junctions),
           npx tauri build --no-bundle  (proves the app builds; upload exe as artifact, 7 days)
  deny:            # ubuntu-latest, EmbarkStudios cargo-deny action or taiki-e/install-action
  macos:           # macos-latest, only on schedule (weekly), tags and workflow_dispatch
    steps: core tests with real symlinks
```

Action versions on 2026-12-09: `actions/checkout@v7` (7.0.1), `actions/setup-node@v7`
(7.2.0), `actions/upload-artifact@v7` (7.0.2), `Swatinem/rust-cache@v2` (2.9.3),
`dtolnay/rust-toolchain@stable`, `taiki-e/install-action@v2`. Pin by commit SHA in the
real files.

### 8.2 `release.yml` (manual dispatch or a `v*` tag; never publishes on its own)

- **Windows** (`windows-latest`): `npx tauri build --no-bundle`, upload
  `target/release/linkstone.exe` (renamed `Linkstone-<version>.exe`) and its SHA-256 to a
  **draft** release with `gh release upload`. When an installer is wanted, add the NSIS
  bundle through `tauri-apps/tauri-action@v1`.
- **macOS** (`macos-latest`): `rustup target add aarch64-apple-darwin x86_64-apple-darwin`,
  then `tauri-apps/tauri-action@v1` with `args: --target universal-apple-darwin`, producing
  a `.dmg` as a workflow artifact for testers. Ad-hoc signed (`signingIdentity: "-"`) so it
  runs on Apple Silicon. **No Mac release** until: Developer ID signing and notarisation
  are paid for and set up (the owner has not decided; `MAC.md` section 5), and a Mac owner
  has run the `MAC.md` checklist and a link has survived one game patch. Windows ships
  first.
- The owner publishes the draft by hand. No tag, push or release happens without the
  owner's word (repo rule).

### 8.3 Minutes and money (private repo)

GitHub now states the included Actions usage as money, not minutes (docs read on
2026-12-09): **$12 a month on GitHub Free, $18 on Pro**. Per-minute rates for standard
hosted runners: Linux 2-core $0.006, Windows 2-core $0.010, macOS $0.062. That is roughly
2,000 Linux, 1,200 Windows or 190 macOS minutes a month on Free (3,000 / 1,800 / 290 on
Pro). Public repositories use standard runners free.

Estimated use: a push costs ~3 min Linux + ~2 min web + ~6-10 min Windows (cached), about
$0.08-0.12; 60 pushes a month is ~$6. A macOS universal release build is ~15-25 min
(~$1-1.50), so keep macOS off the per-push path. Turn on a spending limit of $0 so the
account never pays by surprise. Use `concurrency` groups to cancel superseded runs.

---

## 9. Front end

Matches the owner's existing boilerplate (Vite, React, TypeScript, Tailwind 4, ESLint),
with fewer dependencies:

| Part | Choice (version on 2026-12-09) | Why |
|---|---|---|
| Build | Vite 8.4 (needs Node 20.19+ or 22.12+) and `@vitejs/plugin-react` 6.3 | The owner's usual tool; Tauri's default |
| Framework | React 19 | The owner's usual; Testing Library supports it |
| Language | TypeScript 6.0.x | `typescript-eslint` supports TypeScript below 6.1 only, so not TypeScript 7 (the new native compiler, 7.0.2) yet. The owner's boilerplate's 5.9 also works |
| Styling | Tailwind CSS 4.3 via `@tailwindcss/vite` | The owner's usual. Design tokens (colours, radii, spacing) as CSS variables in one theme file; light and dark from `prefers-color-scheme` |
| State | React `useReducer` + context, one store for screen and data | The real state lives in Rust; the UI holds a screen machine and the last scan. No Redux, no TanStack Query. `zustand` 5.1 only if this grows |
| Routing | None | Screens are states of the machine (`finding`, `isThisYourMain`, `whatWillHappen`, `working`, `finished`, `home`, `history`, `settings`, `waitingForGame`) |
| Icons | `lucide-react` (tree-shaken; only imported icons ship) | Clean, consistent, no font |
| Fonts | `@fontsource-variable/inter`, Latin subset, bundled | Same look on Windows and macOS; no CDN. Falls back to the system UI font |
| Motion | CSS transitions first; `motion` (15.x, the owner's usual) only where a list animates | Keeps the bundle small |
| Tests | Vitest 5.1, jsdom, Testing Library | 7.3 |
| Lint | ESLint 9 or 10 with `typescript-eslint`, react-hooks | The owner's usual |

All user-facing text lives in `src/text/en.ts`, one entry per sentence from `DESIGN.md`,
so wording reviews touch one file and approved labels are easy to protect.

---

## 10. Risks of Tauri for this app

| Risk | Mitigation |
|---|---|
| **WebView2 missing or broken** on some Windows 10 PCs (FAILURE-MODES AP-01) | Check `tauri::webview_version()` before the window, explain with a native message box and a link (3.2). Later, an NSIS installer with `embedBootstrapper` |
| **Antivirus and SmartScreen** on an unsigned 5 MB Rust exe; ML detections hit new unsigned binaries | CI-only release builds, hashes, WDSI submission per release, VirusTotal check in the release list, signing when possible, no packers (3.5) |
| **Heavy dev setup**: ~5-7 GB of Build Tools and Rust, an admin install (needs the owner's permission) | One-time; the web UI needs only Node meanwhile; exact commands in section 2. CI builds releases, so a broken local setup never blocks a release |
| **Unsafe Win32 code written by agents** (junction, volume, message box) | Use the `junction` crate; confine `unsafe` to one module; `forbid(unsafe_code)` elsewhere; real-NTFS tests in CI |
| **Two languages and an IPC boundary** can drift | ts-rs generated types, the command-name contract test, mocks typed by the generated types, CI diff check |
| **Destructive file code with a different standard library** (`remove_dir_all`, following links) | Clippy `disallowed-methods`, no recursive delete anywhere, a walker that never follows links, crash and link tests (6.5, 7.2) |
| **Exe size** (4-8 MB, estimate) | Accepted; still one small file. Release profile and `removeUnusedCommands` keep it down |
| **macOS without an Apple Developer account**: since macOS 15 the Control-click way round Gatekeeper is gone, and on macOS 26 a quarantined ad-hoc app is offered only the Trash (`MAC.md` section 5). Not workable for non-technical gamers | No Mac release without Developer ID signing and notarisation, which costs money and is not decided. Until then Mac builds are CI artifacts for testers with written steps, labelled "Mac: preview, not tested with the game" |
| **Mac game client and symlinks**: unproven that the Mac client saves addon settings through a symlinked folder; the newest related Mac report is negative (`MAC.md` section 3). The top Mac risk | The `MAC.md` checklist on a real Mac before any Mac release |
| **Tauri 3 churn** | Stay on 2.x (actively released); pin the minor; upgrade on purpose |
| **Dependency tree** of several hundred crates | `cargo deny` in CI, committed lockfile, minimal features (`zip` without defaults), avoid `chrono` |
| **Startup** of a web view | Hidden window until the first render; measure in milestone 0 |

---

## 11. Build plan

Each milestone ends with tests green in CI and a short note in the changelog if a player
would notice.

**Where things stand (2026-12-09):** design agreed; the web UI is being built now, in the
browser against `MockBackend`, ahead of milestone 0, because it needs only Node. No Rust
exists yet. Milestone 4's UI work therefore starts early; its wiring to Tauri waits for
milestones 0-3.

0. **Toolchain and skeleton.** Install section 2 (Build Tools and rustup only with the
   owner's permission). Workspace layout, `rust-toolchain.toml`,
   release profile, capability file, CSP, `browserAcceleratorKeys: false`, hidden-until-
   rendered window, WebView2 check with the simulated failure, single-instance, log.
   CI `test.yml` running. **Measure** exe size, cold and warm startup, and what Defender
   and SmartScreen do with a CI-built, browser-downloaded exe. Record the numbers here.
1. **Detection.** testkit fake installs and product.db writer; `detect`, accounts,
   characters, last played, old installs, hand-added folders. Snapshot tests for every
   version code in `RESEARCH.md`. A read-only run against a real install with the owner's
   permission.
2. **Checks.** Process probe, volume probe, cloud-folder detection, folder states.
3. **Engine.** Journal, restore points, planner, executor, recovery, undo, with the crash
   suite of 7.2. No UI yet. This is the milestone that matters most.
4. **Commands and UI.** Commands of 6.4, ts-rs bindings, `MockBackend` scenarios, every
   screen of `DESIGN.md` designed in the browser first, then wired to Tauri. Front-end
   tests.
5. **Ongoing care.** Open-time check and repair, keybinds-changed detection, new-licence
   detection, change main, History and bring back, "Back up everything now", Settings,
   the opt-in update notice (6.8), "Stop sharing everything", "Copy report".
6. **Windows release.** `release.yml`, draft release, the by-hand list of 7.5 on a real
   install, then the owner decides on publishing.
7. **macOS.** Built and core-tested in CI from milestone 0 behind the same platform
   interface (`UnixLinks` runs on Linux and macOS runners). This milestone is the Mac
   release gate: a Mac owner runs the `MAC.md` checklist, a link survives one game patch,
   and the owner decides on Apple signing. Until then: "Mac: preview, not tested with the
   game".

---

## Sources

- Tauri: https://v2.tauri.app/start/prerequisites/ ,
  https://v2.tauri.app/concept/size/ , https://v2.tauri.app/distribute/windows-installer/ ,
  https://v2.tauri.app/develop/calling-frontend/ ,
  https://v2.tauri.app/develop/tests/webdriver/ ,
  https://github.com/tauri-apps/tauri/releases (2.13.0, 3.0.0-alpha.6),
  https://github.com/tauri-apps/tauri-action/releases (v1.0.0)
- Source read on crates.io: `tauri-build` 2.8.0 (`staticVCRuntime`, WebView2Loader copy
  for non-MSVC), `tauri-utils` (default `static_vc_runtime: true`), `webview2-com-sys`
  0.39.1 (static loader on MSVC), `tauri` 2.13.0 and `wry` 0.58.2 (`webview_version`),
  `junction` 2.1.0
- Rust: https://doc.rust-lang.org/beta/rustc/platform-support/windows-gnu.html ,
  https://static.rust-lang.org/dist/channel-rust-stable.toml
- Microsoft: https://learn.microsoft.com/en-us/visualstudio/install/workload-component-id-vs-build-tools ,
  https://learn.microsoft.com/microsoft-edge/webview2/how-to/static ,
  https://textslashplain.com/2024/11/15/best-practices-for-smartscreen-apprep/
- GitHub: https://docs.github.com/en/billing/concepts/product-billing/github-actions
- Apple: https://developer.apple.com/news/?id=saqachfa
- Registries: crates.io and npm, read 2026-12-09
