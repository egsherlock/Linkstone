<h1 align="center">
  <img src="docs/images/banner.jpg" width="100%"
       alt="Linkstone. Set it up once. Play it on every account. Addons, keybinds, macros and UI, linked across all your World of Warcraft accounts.">
</h1>

<div align="center">

[![Tests](https://github.com/egsherlock/Linkstone/actions/workflows/test.yml/badge.svg)](https://github.com/egsherlock/Linkstone/actions/workflows/test.yml)

| [**Download for Windows**](https://github.com/egsherlock/Linkstone/releases/latest) | [**Download for macOS**](https://github.com/egsherlock/Linkstone/releases/latest) | [**Download for Linux**](https://github.com/egsherlock/Linkstone/releases/latest) |
|:-:|:-:|:-:|
| Windows 10 and 11<br>no installer, no administrator rights | macOS 12 or later, preview<br>Apple silicon and Intel | 64-bit, preview<br>the game installed through Wine |

</div>

> [!NOTE]
> **This is Linkstone's first release.** An earlier Windows build was used by its author on
> his own game; the newest screens have not been tried on a real install yet. The Mac and
> Linux versions are previews: they have been built and started on test machines, but never
> yet run on a real World of Warcraft install. Whichever you use, quit the game and press
> **Back up now** before you link anything.

<p align="center">
  <img src="docs/images/home-linked.png" width="820"
       alt="Linkstone's home screen for Retail: WoW1 is the main, and WoW2 to WoW5 are each marked Linked, with their characters in class colours">
</p>

**Linkstone is a small app for World of Warcraft players with more than one account.** It
links every account's addon settings to your main's, copies over your keybinds, macros and
UI layout, and backs up everything it touches first, so you never set the same thing up
twice.

<sub>For the technically minded: it replaces each account's `SavedVariables` folder (inside
`WTF`) with a link to your main's, a junction on Windows and a symbolic link (symlink) on
macOS and Linux, keeps a backup of what was there, and can undo it.</sub>

If you have more than one WoW licence on one Battle.net account (WoW1, WoW2 and so on),
each one keeps its own addon settings, keybinds, macros and HUD layout. Change an addon
setting on one and you have to do it again on every other. Linkstone links your other
accounts to your main, so you set things up once and play on any of them.

## What it does

- **Addon settings follow your main.** A linked account uses your main's addon settings
  directly. Change something once and every linked account has it.
- **Keybinds, macros and HUD layout are copied over** from your main. When they change,
  Linkstone tells you and updates the others in one click.
- **Camera, nameplates, chat and gameplay options** can be copied too, if you switch them
  on (they are off to start with).
- **It finds every WoW version you have installed:** Retail, Classic, Classic Era,
  Burning Crusade Anniversary, Forever and the test realms. Each version is linked on its
  own; nothing is ever linked between versions.
- **It notices when a game update unlinks an account** and fixes it in one click.
- **Full backups whenever you want:** "Back up now" copies the settings of every version
  to a folder you can open, and checks every file.

## How it works

1. **Pick your main.** The account whose setup you want everywhere.
2. **Choose accounts.** Switch on the accounts that should follow your main.
3. **Choose what to copy.** Addon settings always; keybinds, macros, HUD layout and the
   rest as you like. Press **Link now**.

<p align="center">
  <img src="docs/images/link-accounts.png" width="820"
       alt="The Accounts step of linking: WoW2, WoW3 and WoW4 are switched on to link to WoW1, WoW6 is left out, and a progress bar shows Main, Accounts and What to copy">
</p>

## Is it safe?

- **Everything it replaces is backed up first.** Any change can be undone from History.
- **Nothing changes while that version of the game is running.** Linkstone waits for you
  to close it.
- **Nothing changes until you press the button** on a screen that says what will change.
- **It never merges two accounts' settings.** One side is used; the other is kept as a
  backup.
- **It never deletes your backups** by itself.
- **It only touches your own game folders**, its own settings folder and the backup
  folder you choose. It needs no administrator rights.
- **It never asks for your Battle.net login or password**, and has nothing in it that
  sends data anywhere: no account, no analytics.

<p align="center">
  <img src="docs/images/history.png" width="820"
       alt="The History screen: each link and keybind update by version and date, each with an Undo button">
</p>

## Install

Download the file for your system from the
[latest release](https://github.com/egsherlock/Linkstone/releases/latest).

<details>
<summary><b>Windows</b></summary>

<br>

1. **Download** `Linkstone-<version>-windows.exe`.
2. **Put it anywhere you like**, for example your Desktop. There is no installer.
3. **Double-click it.** Windows may say "Windows protected your PC". Click
   **More info**, then **Run anyway**. Windows warns about any new program that isn't signed
   with a paid certificate, and Linkstone isn't signed yet.

**WebView2.** Linkstone draws its window with Microsoft's WebView2, which is already part
of Windows 11 and of an up-to-date Windows 10. If it is missing, Linkstone says so and
offers to open Microsoft's free download page.

**Updating.** Close Linkstone, download the new exe and put it in place of the old one.

**Removing it.** Delete the exe. Its own settings folder is
`%LOCALAPPDATA%\io.github.egsherlock.linkstone` (paste that into the File Explorer address
bar).

</details>

<details>
<summary><b>macOS (preview)</b></summary>

<br>

1. **Download** `Linkstone-<version>-macos.dmg`, open it and drag **Linkstone** to
   **Applications**.
2. **Let it open.** Linkstone isn't notarized by Apple yet (that needs a paid Apple
   developer account), so macOS refuses to open it while it carries its "downloaded from
   the internet" mark. Open Terminal and paste this line, then press Return:

   ```
   xattr -dr com.apple.quarantine "/Applications/Linkstone.app"
   ```

3. **Open Linkstone** from Applications as usual.

Needs macOS 12 or later, on Apple silicon or Intel.

**Updating.** Quit Linkstone, drag the new one to Applications in place of the old, and run
the Terminal line again.

**Removing it.** Drag Linkstone from Applications to the Trash. Its own settings are in
`~/Library/Application Support/io.github.egsherlock.linkstone` and its logs in
`~/Library/Logs/io.github.egsherlock.linkstone` (in Finder: Go > Go to Folder).

</details>

<details>
<summary><b>Linux (preview)</b></summary>

<br>

On Linux, World of Warcraft runs through Wine (for example with Lutris, Bottles or Steam).
Linkstone runs on its own and works on the game's files inside the Wine folder.

**AppImage** (most distributions): in a terminal, in the folder you downloaded it to:

```
chmod +x Linkstone-0.1.0-linux.AppImage
./Linkstone-0.1.0-linux.AppImage
```

(Use the name of the file you downloaded if its version number is different.)

If it does not start, install FUSE 2 (`libfuse2`, or `libfuse2t64` on Ubuntu 24.04 and
later), or run it with `--appimage-extract-and-run` at the end.

**deb** (Debian 12, Ubuntu 22.04 and newer): `sudo apt install ./Linkstone-*.deb`, then
start Linkstone from your app menu.

If Linkstone does not find the game, press **Find it myself** and pick the Wine folder
(the one that holds `drive_c`). Folders starting with a dot are hidden; Ctrl+H shows them.

**Updating.** Put the new AppImage in place of the old one, or install the new deb the same
way.

**Removing it.** Delete the AppImage, or `sudo apt remove linkstone`. Its own settings
folder is `~/.local/share/io.github.egsherlock.linkstone`.

</details>

<details>
<summary><b>Check that your download is the one published</b></summary>

<br>

Each release has a `SHA256SUMS.txt`. The code each line below prints should match the line
for that file in it.

- **Windows** (PowerShell): `Get-FileHash "$HOME\Downloads\Linkstone-*.exe"` (it prints
  capital letters; it is the same code).
- **macOS** (Terminal): `shasum -a 256 ~/Downloads/Linkstone-*.dmg`
- **Linux** (with `SHA256SUMS.txt` in the same folder): `sha256sum --check --ignore-missing SHA256SUMS.txt`,
  which says OK for each file you have.

</details>

**Before removing Linkstone**, if you want your accounts to stop following your main, open
it and use **Unlink all accounts**. Each account keeps its own copy of what it uses now. To
put an account's old settings back instead, use **Undo** in History.

Updating keeps your settings, History and backups. Linkstone's backups stay where they are
until you delete them: a `Linkstone` folder inside each game version's folder (for example
`World of Warcraft/_retail_/Linkstone`), and your full backups, in
`Documents/Linkstone backups` unless you chose another folder. Deleting the first means
those changes can no longer be undone.

<p align="center">
  <img src="docs/images/backups.png" width="820"
       alt="The Backups screen: the last full backup with a Back up now button, the backup folder in Documents, and a list of earlier full backups">
</p>

## Questions

**Is this against Blizzard's rules?**
Linkstone only arranges settings files in your own game folder while the game is closed,
the same thing players do by hand when they copy settings between accounts. It never reads
or changes the running game, doesn't automate play, doesn't start several game windows at
once and doesn't send key presses. Blizzard hasn't reviewed or approved it, so if you're
unsure, read their terms yourself.

**Do I need to keep it running?**
No. Linked accounts stay linked when Linkstone is closed. Open it now and then, especially
after a game patch, to see that everything is still linked.

**Mac and Linux?**
Both are in this release as previews. They pass their tests on GitHub's machines and have
been started there, but nobody has yet run them on a real World of
Warcraft install, and the Mac version has never been opened on a real Mac. Press **Back up
now** first, and please tell us how it goes.

---

<sub>Linkstone is a fan-made tool. It is not affiliated with or endorsed by Blizzard
Entertainment. World of Warcraft and Battle.net are trademarks of Blizzard Entertainment,
Inc.</sub>

<details>
<summary><b>For developers</b></summary>

<br>

**Stack:** Tauri 2, Rust (stable, MSVC on Windows), React 19, TypeScript, Vite and
Tailwind 4. One portable exe; the interface can only call narrow commands, and only the
Rust side touches files.

Needs Node 22 and Rust stable; on Windows the MSVC toolchain and Visual Studio Build Tools
with a Windows SDK; on Linux Tauri's prerequisites (WebKitGTK 4.1). Run everything from
the repo root.

```
npm ci                       install the web dependencies
npm run dev                  the interface in a browser, on sample data (?scenario=<name>)
npm run app:dev              the real app window, look-only: it never changes game files
npm run app:build            the exe people use: target/release/linkstone.exe
npm run app:build:look-only  a look-only exe, in target/look-only/release/
npm run app:build:mac        the universal macOS app and dmg (on a Mac)
npm run app:build:linux      the Linux AppImage and deb (on Linux)

npm run typecheck && npm run lint && npm run test && npm run build
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                                 fake installs in temp folders only
cargo test -p linkstone-app --features changes         the app end to end, on fake installs
LINKSTONE_EXHAUSTIVE=1 cargo test -p linkstone-engine  every crash point (slow)
cargo deny check
```

Tests never touch a real game install. On Linux the whole workspace, the app included, is
tested in CI, along with two checks against a real Wine process
(`scripts/ci-wine-check.sh`, which runs only on GitHub's runners). The part that changes files is the Cargo feature
`changes`, which `npm run app:build` switches on; without it the app only looks.

**Releases** are built only by GitHub Actions (`.github/workflows/release.yml`): pushing a
tag `vX.Y.Z` that matches the version in the root `Cargo.toml` and
`src-tauri/tauri.conf.json` runs each system's tests, builds
`Linkstone-X.Y.Z-windows.exe`, `Linkstone-X.Y.Z-macos.dmg`, `Linkstone-X.Y.Z-linux.AppImage`
and `Linkstone-X.Y.Z-linux.deb`, starts each one once on a fresh machine, writes
`SHA256SUMS.txt` and makes a draft release to publish by hand.

**Docs:** start with `CLAUDE.md` (rules for working in this repo) and `HANDOFF.md` (where
things stand). Then `docs/ARCHITECTURE.md` (how it is built, tested and shipped, and what
is not built yet), `docs/DESIGN.md` and `docs/ux/` (what players see),
`docs/FAILURE-MODES.md` and the four `docs/REVIEW-ENGINE*.md` reviews (safety),
`docs/MAC.md` and `docs/LINUX.md` (each system),
`docs/COPY-OPTIONS.md` (what is copied), `docs/DECISIONS.md` (dated decisions) and
`src/api/CONTRACT.md` (the commands between the interface and Rust).

</details>
