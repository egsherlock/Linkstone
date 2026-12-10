# Linkstone on Linux

Written 2026-12-10, night, from the code and from sources: no Linux machine with the game
was available, and nothing has been run against a real Wine install of World of Warcraft.
Status (`DECISIONS.md`, 2026-12-10, night): Linux is a release target and a preview. The
build is labelled "Linux: preview, not yet tried on a real install" in Settings
(`src/text/en.ts`, `previewNote`) until a Linux player has walked the checklist in
section 9. `HANDOFF.md` says what has run since this was written.

**Build state.** The Unix half of the platform layer (`MAC.md` 3, `ARCHITECTURE.md` 6.3)
serves Linux as well as macOS. Added for Linux: the process list with each process's short
name, its other threads' short names and its command-line words
(`crates/linkstone-core/src/platform/processes.rs`), file
system names from `/proc/self/mountinfo` (`platform/mounts.rs`), finding installs inside
Wine prefixes (`crates/linkstone-scan/src/detect/wine.rs`), the by-name game check
(`crates/linkstone-scan/src/checks.rs`, `game_running` rule 4), names that differ only in
case (`crates/linkstone-engine/src/case_names.rs`), a root-run app looking only
(`checks.rs`, `decide_session`), a fake Wine prefix for tests
(`crates/linkstone-testkit/src/wine.rs`) and packaging (`src-tauri/tauri.linux.conf.json`).

Every claim is tagged **SOURCE** (where it comes from), **INFERENCE** (reasoned from
sources or code) or **UNVERIFIED** (not confirmed). "The code" means the files named, as
they stand at the time of writing.

## Summary

- The game runs on Linux only through Wine. Linkstone runs natively and works on the
  game's files inside the Wine prefix, exactly as on Windows: same version folders, same
  `WTF` layout (**INFERENCE**: Wine runs the Windows client unchanged).
- The link is a relative symbolic link, `../<main>/SavedVariables`, made by the same code
  as on macOS (**SOURCE** `platform/unix.rs`).
- **The deciding unknown:** whether the game, run through Wine, saves addon settings
  through a symbolic link to a folder. CI checks that a Windows program under Wine writes
  and replaces files through one (`scripts/ci-wine-check.sh link`); the game itself has
  never been tried (**UNVERIFIED**).
- Under Wine the running program is the Wine loader, so the game is found by name, not by
  file identity. That over-blocks on purpose (section 4).

## 1. The game on Linux

- **Wine prefixes.** A prefix is a folder holding `drive_c` (the Windows C: drive) and
  `dosdevices/` (one link per drive letter: `c:` to `../drive_c`, `z:` to `/`).
  **SOURCE** Wine's own layout, mirrored by the test kit's fake prefix
  (`crates/linkstone-testkit/src/wine.rs`); https://wiki.winehq.org/FAQ (prefixes).
- **Where the game folder sits.** Battle.net offers `C:\Program Files (x86)\World of
  Warcraft`, which is `<prefix>/drive_c/Program Files (x86)/World of Warcraft` on disk
  (**INFERENCE**). A player may also install to another drive letter of the prefix.
- **Launchers and where they put prefixes** (the code's search list, `wine.rs`
  `candidate_places`; **UNVERIFIED** against real installs, as the code itself says):

  | Launcher | Prefix |
  |---|---|
  | Plain Wine | `$WINEPREFIX`, else `~/.wine` |
  | Lutris, Heroic | one or two levels under `~/Games`; Heroic also `~/Games/Heroic/Prefixes` |
  | Bottles (native and Flatpak) | `~/.local/share/bottles/bottles/<bottle>`, `~/.var/app/com.usebottles.bottles/data/bottles/bottles/<bottle>` |
  | Steam's Proton (native and Flatpak) | `<steam>/steamapps/compatdata/<id>/pfx` under `~/.steam/steam`, `~/.steam/root`, `~/.local/share/Steam`, `~/.var/app/com.valvesoftware.Steam/.local/share/Steam` |
  | winetricks, PlayOnLinux | `~/.local/share/wineprefixes/<name>`, `~/.PlayOnLinux/wineprefix/<name>` |

- **Battle.net's list** inside a prefix is `drive_c/ProgramData/Battle.net/Agent/product.db`,
  the same file as on Windows; the install paths in it are Windows paths (`C:\...`)
  (**INFERENCE** from Battle.net being the Windows program; the field layout is
  `RESEARCH.md`'s).
- The folders under `~` beginning with a dot are hidden in most file managers; Ctrl+H
  shows them. The "Find it myself" help line says so (`src/text/en.ts`).

## 2. What the link is

- A relative directory symbolic link, `../<main>/SavedVariables`, built beside P and renamed
  into place; checked and removed relative to its parent folder; identity by
  `(st_dev, st_ino)`; moves never replace (`renameat2` with no-replace, with the safe
  fallback where a volume does not support it). **SOURCE** `platform/unix.rs`; details in
  `MAC.md` 3, which apply unchanged.
- Wine shows a Unix symbolic link to a folder as a plain folder to the Windows program
  (**INFERENCE**; this is what `ci-wine-check.sh link` checks with `cmd /c dir` and writes).
- Relative, so it survives moving the whole prefix or game folder (**INFERENCE**, as on
  macOS).

## 3. How installs are found

**SOURCE** `crates/linkstone-scan/src/detect/wine.rs`, `detect/mod.rs`,
`detect/install.rs`; tests `crates/linkstone-scan/tests/wine_prefix.rs`.

- **Prefixes** are looked for in the places of section 1 only, never by a free walk of the
  home folder. Bounded: at most 256 entries of any one folder (`MAX_LISTED_PER_FOLDER`),
  1024 folders looked at for each place (`MAX_LOOKS_PER_PLACE`, so a full `~/Games`
  cannot starve Bottles, Steam and the rest), 8192 in all (`MAX_LOOKS`), 64 prefixes
  (`MAX_PREFIXES`). Reads only; anything unreadable is skipped.
- **In each prefix**, Battle.net's `product.db` is read, and each Windows path in it is
  turned into a real path: the drive letter through `dosdevices/<letter>:` (C: falls back
  to `drive_c`), then name by name, each matched **without regard to ASCII case** against
  the folder's real entries, as Wine does. Links met on the way are followed, so the
  result holds no link and the engine's rule against links on the path (I-2) accepts it.
- **Ambiguous by case:** if a name matches two entries that differ only in case
  (`World of Warcraft` and `world of warcraft`), the path is unusable and is never guessed
  (`ScanProblem::ListedRootAmbiguous`; FAILURE-MODES FS-17). The same holds wherever the
  install was found (listed, the usual folder, or picked by hand): a version whose own
  folder (`_retail_` beside `_Retail_`), install folder, or any folder between them and
  the prefix's `drive_c` (two spellings of `Program Files (x86)`) has a twin is shown and
  refused (section 5). Twins above `drive_c` do not count: Wine reaches those folders
  through the prefix's drive link, which the system resolves with case kept.
- **Without a readable `product.db`**, the prefix's usual folders
  (`drive_c/Program Files (x86)/World of Warcraft`, `drive_c/Program Files/...`) are looked
  at too, as macOS looks in `/Applications`.
- **"Find it myself"** accepts, on top of the usual root, version or `WTF` folder: a prefix,
  its `drive_c`, or a `Program Files` folder; the root is then looked for below it through
  the usual names only (`roots_below_picked`).
- Tested on fake prefixes: forward and back slashes in `product.db`, odd letter case in
  `Program Files` and the game folder, a second drive letter, a `Z:` path, no `Z:` drive,
  the ambiguous case, a listed path that is gone, the usual folder without `product.db`, a
  picked prefix, `drive_c` or `Program Files`, the search caps (a `~/Games` of 1500
  entries does not hide a Bottles or Steam prefix), version and root twins, and a version
  found in a prefix linking and coming back.

## 4. Is the game running?

**SOURCE** `checks.rs` `game_running`, `processes.rs`; the engine's own check
`crates/linkstone-engine/src/game.rs` follows the same rule.

- Under Wine, `/proc/<pid>/exe` is the Wine loader (`wine64-preloader`, `wine`), never
  `Wow.exe`, so the file-identity rule used on Windows and macOS cannot find the game
  (**INFERENCE**, shown for a test program by `ci-wine-check.sh process`, which prints all
  three fields).
- Linux's process list therefore also carries, for each process, three kinds of evidence
  read from `/proc` (L5-1):
  - its short name (`/proc/<pid>/comm`, at most 15 bytes);
  - the short names of its other threads (`/proc/<pid>/task/*/comm`, at most 64 threads
    looked at per process, `THREADS_LOOKED_AT`), because a program that renames its main
    thread may keep its own name only on another thread;
  - every word of its command line (`/proc/<pid>/cmdline` split at its NULs, at most 16
    words from the first 4096 bytes; a word cut by that cap is dropped). On GitHub's
    runner with Wine 10.0, the first word was the path the program was started with (a
    Unix path there), not a Windows path. Older Wine, Proton or a launcher may keep the
    loader as the first word and the program as a later one
    (`wine64-preloader`, `wine64`, `Z:\...\Wow.exe`), so every word is looked at.

  **SOURCE** proc(5) for the fields; on GitHub's runner with Wine 10.0 (2026-12-10), a
  program started as `wine <path>/Wow.exe` showed `Wow.exe` as its short name and its path
  as the first command word, with the Wine loader as the image. What the real game, older
  Wine or Proton show is **UNVERIFIED**.
- **Rule 4:** a process counts as the version running when its short name, any of its
  threads' short names, or the last part of any of its command words (after the last `\`
  or `/`) is one of the version's program names, without regard to ASCII case and
  wherever it runs from. Any one of them is enough. Bytes are compared as the kernel gives
  them, never decoded. A short name of exactly 15 bytes may be the kernel's cut of a
  longer name and matches a program name that starts with it.
- **Cost.** The threads are walked for every process that has a command line. In WSL
  (Ubuntu, 23 processes, about 45 threads) one full listing took about 0.25 ms before the
  thread names were added and about 0.33 ms after; a desktop with a few hundred processes
  and a few thousand threads is expected to take a few milliseconds to a few tens of
  milliseconds (**INFERENCE**, not measured). The status screen reuses a list for 1.5 s;
  the checks made while a change runs read a fresh one each time (L5-5).
- As everywhere: a process list that cannot be read at all counts as running.
- **`/proc` mounted with `hidepid`** (L5-3). With `hidepid=1`/`noaccess` or
  `hidepid=2`/`invisible`, other users' processes are hidden or unreadable, and the list
  quietly lacks them; it does not fail. Chosen on purpose: failing would leave every user
  of such a system unable to link ever. It is safe because the only processes that can
  have this player's game files open run as this player, whom `hidepid` never hides: Wine
  refuses to use a prefix that is not owned by the user running it ("is not owned by
  you"), and Linkstone only changes a game folder when it runs as the desktop's user, not
  as root, and no other person's account owns the settings folder (`decide_session`,
  PM-06/PM-10). The one shape left, a prefix owned by root and played as root, is one
  this user cannot write to in the first place.
  **SOURCE** proc(5) for `hidepid`; Wine's prefix owner check is **INFERENCE** from
  Wine's source (`dlls/ntdll/unix/server.c`), not tried here.
- **Why it over-blocks, on purpose.** By name, a second copy of the same version anywhere
  (another prefix, another game folder) blocks this one. Versions that share a program
  name block each other on Linux: Retail, Forever and the development client (`Wow.exe`);
  Classic, Classic Era, Anniversary and Titan (`WowClassic.exe`); the two Classic test
  realms (`WowClassicT.exe`); the PTRs (`WowT.exe`); the betas (`WowB.exe`). A stray
  program named `Wow.exe` blocks too, and so does any process with an argument that is
  exactly a path ending in a program's name (an editor or `less` given `.../Wow.exe`, a
  shell running it), for as long as that process lives; a document such as
  `notes about Wow.exe.txt` does not. A game that has exited but has not yet been
  collected by its parent (a zombie) keeps its short name and still blocks until it is
  gone. Blocking when not needed costs a wait; not blocking when needed can lose
  settings. The `Battle.net.exe` launcher does not block.
- Tests: `processes.rs` unit tests (names, case, cuts, arguments in one word, every
  command word and thread name, each kind of evidence alone, non-UTF-8 bytes, the read
  caps, Retail and Classic never crossing); `crates/linkstone-scan/tests/wine_game.rs` (a
  Wine game counts as running for its own version only, whatever shape its evidence takes;
  the engine's check follows the same rule; with a Wine game running nothing changes, and
  once it closes everything proceeds); `unix_links_and_mac.rs` (the real list finds the
  test process by its own short name, a named thread and every argument);
  `crates/linkstone-scan/tests/wine_live.rs` (ignored by default; CI runs it against a
  real Wine process, section 8).

## 5. Case and names

**SOURCE** `case_names.rs`, the engine's `plan.rs`, the scan crate's `links.rs` and
`detect/install.rs`.

- Linux file systems keep `SavedVariables` and `savedvariables` apart; Wine reads names
  without case, so to the game they would be one (**INFERENCE**, the decision's reason).
- So on Linux: a version whose `WTF` or `WTF/Account` is spelled otherwise, or has a twin
  that differs only in case, is refused as a whole (`SettingsTree::NamesDifferOnlyInCase`,
  the engine's `MovedByAnotherTool` blocker); an account is left alone when its folder
  name has such a twin, when two names in its folder or in its real `SavedVariables`
  differ only in case, or when a name Linkstone uses (`SavedVariables`,
  `bindings-cache.wtf` and the other copied files) is spelled otherwise. A version is
  refused the same way when its own folder, its install folder, or a folder between them
  and the prefix's `drive_c` has a twin (`case_names::twin_on_path`, L5-4).
  FAILURE-MODES EX-26.
- **When it is checked.** When the scan reads the version, when a plan is made, when the
  run starts (the engine rebuilds the plan under the lock and refuses a stale one), and
  again by the engine right before each account is changed (the settings tree and the
  folders above it, and that account's folder, L5-6). Linkstone only ever writes the usual
  spellings, so it never makes a twin itself; a twin another tool makes between that last
  check and the account's change (a fraction of a second) is not seen.
- ext4's and f2fs's per-folder case folding are not looked at; in such a folder twins
  cannot exist, so looking for them errs safe (`unix.rs`).
- Tests: `case_names.rs` unit tests; `wine_prefix.rs` (twins and odd spellings of the
  settings folder, the account folder and the copied files; version folder, install
  folder and `Program Files (x86)` twins, and none above `drive_c`; a twin made between
  the plan and the run; nothing created; the usual spellings untouched).

## 6. File systems

**SOURCE** `platform/mounts.rs`, `unix.rs` `fs_supports_links` and `linux_volume_facts`.

- The type comes from `/proc/self/mountinfo` (the mount that holds the folder's real path
  most closely, if it is the same device), else from `statfs`'s magic number.
- **Refused:** the FAT family (no links); **NTFS in every form** (`ntfs3`, `ntfs`,
  `ntfs-3g`, `fuseblk`); **every FUSE type** (`fuse`, `fuse.*`). Network file systems
  (NFS, SMB/CIFS, 9p, sshfs, Ceph, GlusterFS, AFS, WebDAV) are refused as remote. A folder
  is marked removable when its mount point, as read from mountinfo, is under `/media/` or
  `/run/media/`; when the type came from `statfs` instead, it never is. The mark changes
  only wording (a warning about a removable disk), never whether anything is allowed.
  Everything else (ext4,
  btrfs, xfs, zfs, f2fs, overlay, ecryptfs, tmpfs ...) is accepted. FAILURE-MODES FS-16.
- **Why NTFS:** a game folder on an NTFS partition is very likely shared with Windows
  (dual boot, one install played from both). The Windows build would find Linux symbolic
  links and a Linux build would find junctions, neither of which the other can read or
  safely remove, and the journal's records would name paths from the other system
  (**INFERENCE**, the decision's reason). `fuseblk` is nearly always ntfs-3g
  (**INFERENCE**). Other FUSE file systems are network or stacked and not safe to reason
  about.
- Cloud folders: the macOS checks do not apply; Linux sync clients' folders (such as
  `~/Dropbox`) are not recognised (`unix.rs` `cloud_by_location`) (**INFERENCE**: a gap).
- Tests: `mounts.rs` unit tests (parsing, escapes such as `\040`, nested and bind mounts,
  the refuse and network lists, removable mounts, magic numbers); `unix.rs`
  `linux_volume_names_come_from_mountinfo` on the real Linux machine.

## 7. Running as root, and locked files

- **Root.** Linkstone run as root (uid 0, as under `sudo`) only looks (`decide_session`,
  PM-06's "another user" status): under `sudo` the current and the desktop user both read
  as root, and a root-run change would leave files the player cannot change.
  FAILURE-MODES PM-10. Unit test `root_on_linux_or_macos_looks_only` in `checks.rs`.
- **Immutable files (`chattr +i`).** A file or folder with the immutable attribute cannot
  be changed, renamed or removed, even by its owner (**SOURCE** chattr(1),
  https://man7.org/linux/man-pages/man1/chattr.1.html ). Linkstone does not read Linux
  attributes (`denial.rs` reads flags on macOS only), so the change fails with "operation
  not permitted" when tried, that account is left as it was, and the message is the
  general "no permission" or "unknown" one, not a specific one. FAILURE-MODES PM-11.

## 8. Packaging, and what CI proves

- **Packages** (`src-tauri/tauri.linux.conf.json`, `npm run app:build:linux`, built with
  the `changes` feature): an AppImage and a `.deb`, x86_64 only, built on Ubuntu 22.04
  (glibc 2.35) so they run on that and newer (`release.yml`; **SOURCE**
  https://v2.tauri.app/distribute/appimage/ ).
- **WebKitGTK 4.1** draws the window. The `.deb` depends on it and apt installs it
  (Ubuntu 22.04, Debian 12 or newer, **INFERENCE** from the release notes in
  `release.yml`); the AppImage carries it.
- **AppImages need FUSE 2.** Where it is missing: `libfuse2` (Ubuntu before 24.04),
  `libfuse2t64` (24.04 and later), or run with `--appimage-extract-and-run` (slower, a last
  resort). **SOURCE** https://docs.appimage.org/user-guide/troubleshooting/fuse.html .
  FAILURE-MODES AP-07.
- **Where its own files go:** `~/.local/share/io.github.egsherlock.linkstone` (or under
  `$XDG_DATA_HOME`), logs in its `logs` folder. **SOURCE**
  https://v2.tauri.app/reference/javascript/api/namespacepath/ (`appLocalDataDir`,
  `appLogDir`); `src-tauri/src/lib.rs` uses `app_local_data_dir`. Journal and restore
  points live in each version's `Linkstone` folder, as everywhere.
- **What CI runs** (`.github/workflows/test.yml` job `linux`, every push; `release.yml` job
  `linux`): fmt, clippy and the whole workspace's tests including the app, look-only and
  with `changes`, on real symlinks on ext4; then two live Wine checks
  (`scripts/ci-wine-check.sh`, which refuses to run outside GitHub Actions):
  - `process`: makes a fresh prefix, starts a copy of Wine's own `notepad.exe` named
    `Wow.exe` under Wine, prints what `/proc` shows for it, and runs `wine_live.rs` with
    the real probe: it must count a fake install's Retail as running, and not after the
    process ends. It prints which evidence matched (the main short name, a thread's short
    name, which command word), and two more tests take the real process and prove each
    kind of evidence is enough alone: with its short names blanked, its command line still
    finds it; with its command line blanked, its short names still do (L5-1). Those two
    were added after the last CI run and have not yet run there;
  - `link`: a Windows program under Wine writes a file through a relative symbolic link,
    replaces it the way a save does (write `.tmp`, `move /y` over), and makes a second;
    checked from Linux: the link is still a link, the files landed in the real folder,
    nothing was left behind.
- `release.yml` also starts the AppImage and the installed `.deb` on fresh Ubuntu 22.04
  and 24.04 machines with no game, takes a screenshot and fails if the app exited within
  20 seconds.
- **A trial run on GitHub** showed the whole workspace's tests, the app included, passing
  on Linux. **The live Wine checks' result** (GitHub's Ubuntu runner, Wine 10.0,
  2026-12-10): a program started by Wine showed its Windows file name (`Wow.exe`) as the
  process's short name and its path as the first command-line word, with the Wine loader
  as the image; and a Windows program under Wine wrote a file through a relative symbolic
  link to a folder, replaced it the way a save does (write a temporary file, then move it
  over), and the link was still a link afterwards. The release run of the same day showed
  the same on Ubuntu 22.04 with Wine 6.0.3 (image `/usr/lib/wine/wine64`), and on both
  Linkstone's own check saw the process by its short names alone and by its command line
  alone (`wine_live.rs`), and no longer once Wine was closed. Every download of `v0.1.0`
  was started on GitHub's Ubuntu 22.04 and 24.04 machines (the AppImage and the installed
  deb) and showed the "not found" screen. Not shown: the real game doing the same, Proton,
  a launcher's own Wine build.
- **What CI cannot prove:** the real game under Wine (its process name, its saving through
  the link, patches); where real launchers put prefixes; real `product.db` contents in a
  prefix; any desktop other than a bare X server; Wayland.
- Locally, the tests of every crate but the app run in WSL (Ubuntu) with the build output
  outside the repo; the app crate needs WebKitGTK and builds on Linux only in CI
  (`CLAUDE.md`).

## 9. Ten-minute checklist for a Linux tester

For a player with World of Warcraft (Retail) installed through Wine (Lutris, Bottles,
Steam or plain Wine) and **at least two WoW licences on one Battle.net login**. They use the
Linux release download: it really changes game folders. Every step can be put back (the
last step). Send a screenshot of every window Linkstone shows. Below, `<WoW>` means your
World of Warcraft folder inside the Wine prefix, for example
`"$HOME/Games/battlenet/drive_c/Program Files (x86)/World of Warcraft"`; type the real one,
inside double quotes as shown. Write `$HOME`, not `~`: inside double quotes the terminal
does not turn `~` into your home folder, and the command would look in the wrong place.

1. Quit World of Warcraft and Battle.net completely.
2. **Make a safety copy.** In a terminal, as one line:

   ```
   [ ! -e "<WoW>/_retail_/WTF copy" ] && cp -a "<WoW>/_retail_/WTF" "<WoW>/_retail_/WTF copy" && echo copied
   ```

   It must print `copied`. If it prints nothing, a `WTF copy` folder is already there
   (from an earlier try) or the path is wrong: stop and tell us; do not go on.

3. **Install.** Download the AppImage, then in the download folder:
   `chmod +x Linkstone-*.AppImage` and `./Linkstone-*.AppImage`. If it does not start, see
   section 8 (FUSE 2). Screenshot anything it says.
4. **Is everything found?** Linkstone should show Retail and your accounts. If it says it
   cannot find the game, press "Find it myself" and pick the Wine folder (the one holding
   `drive_c`). Screenshot.
5. **Link one other account.** Choose your main, include one other account, finish.
   Screenshot the last screen.
6. **Look at the link:**

   ```
   ls -ld "<WoW>/_retail_/WTF/Account/"*/SavedVariables
   ```

7. **Start the clock:** `touch /tmp/linkstone-check`
8. **Play on the other account** (not your main): log into any character, change one addon
   setting you will notice, type `/reload`, log out and quit the game.
9. **The deciding check:**

   ```
   find "<WoW>/_retail_/WTF/Account" -name "*.lua" -newer /tmp/linkstone-check
   ```

   Screenshot it, then run step 6 again and screenshot that.
10. **Game running.** Open Linkstone, then start World of Warcraft (stay at the login
    screen). Try to link or update something. Does Linkstone say to close World of
    Warcraft? Quit the game. Does Linkstone carry on by itself? Screenshot both. Then run
    `ps -eo pid,comm,args | grep -i wow` while the game is open and send the output with
    your user name blanked.
11. **Undo.** In Linkstone, History, undo the link. Run step 6 again.
12. **Put everything back** (always). Quit Linkstone, the game and Battle.net, then, as
    one line:

    ```
    [ -d "<WoW>/_retail_/WTF copy" ] && [ ! -e "<WoW>/_retail_/WTF after test" ] && mv "<WoW>/_retail_/WTF" "<WoW>/_retail_/WTF after test" && mv "<WoW>/_retail_/WTF copy" "<WoW>/_retail_/WTF" && echo restored
    ```

    It must print `restored`. If it prints nothing, nothing was moved, or only the first
    move happened: do not run it again and do not delete anything; check with
    `ls "<WoW>/_retail_"` and tell us what it shows. Keep `WTF after test` and the
    `Linkstone` folder in `_retail_` until we have looked at your screenshots.

| Step | Check | Pass |
|---|---|---|
| 3 | It starts | The window opens. |
| 4 | Installs found | Retail with your accounts, found by itself or through "Find it myself". |
| 5 | Linking | The last screen says the account was linked; no error. |
| 6 | The link | The linked account's line starts with `l` and ends `SavedVariables -> ../<main account>/SavedVariables`; the main's starts with `d`. |
| 9 | **The deciding check: does the game save through the link?** | `find` lists at least one `.lua` file in your **main** account's folder although you played only the other. Nothing listed is a fail: tell us. |
| 9 | The link survived the game | Step 6 still shows the arrow. |
| 10 | Game check | Linkstone refuses while the game runs and carries on after it quits; `ps` shows `Wow.exe` in the `comm` or `args` column. |
| 11 | Undo | The linked account's line starts with `d` again. |
| 12 | Back as before | The game starts normally with your own settings. |

With one licence only, steps 5 to 11 cannot be done: send steps 1 to 4 and step 10's `ps`
line.

## Open

- The game under Wine saving addon settings through a symbolic link (section 9, step 9).
- What Wine really reports for the running game (`comm`, the command line) on real
  launchers, Proton included; the CI check covers a test program only.
- Where Lutris, Bottles, Heroic and Steam really put prefixes for Battle.net, and whether
  `product.db` paths in them translate as expected.
- Whether game patches or Battle.net's Scan and Repair under Wine remove the link.
- Linux sync folders (Dropbox, Nextcloud, Insync) are not recognised as cloud folders.
- The immutable attribute gives a vague message (PM-11).
- Wayland desktops, and distributions other than Ubuntu, never started.
