<h1 align="center">
  <img src="docs/images/banner.jpg" width="100%"
       alt="Linkstone. Set it up once. Play it on every account. Addons, keybinds, macros and UI, linked across all your World of Warcraft accounts.">
</h1>

<div align="center">

[![Tests](https://github.com/egsherlock/Linkstone/actions/workflows/test.yml/badge.svg)](https://github.com/egsherlock/Linkstone/actions/workflows/test.yml)

### [Download for Windows](https://github.com/egsherlock/Linkstone/releases/latest)

Windows 10 and 11 · no installer · no administrator rights

</div>

> [!NOTE]
> **Linkstone is in early testing, and there is no download yet.** So far only its author
> has used it on a real game install. The first download will appear on the
> [Releases page](https://github.com/egsherlock/Linkstone/releases).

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

1. **Download** `Linkstone-<version>.exe` from the
   [latest release](https://github.com/egsherlock/Linkstone/releases/latest).
2. **Put it anywhere you like**, for example your Desktop. There is no installer.
3. **Double-click it.** Windows may say "Windows protected your PC". Click
   **More info**, then **Run anyway**.

<details>
<summary><b>Why does Windows warn me, and how can I check the download?</b></summary>

<br>

Windows warns about any new program that isn't signed with a paid certificate, and
Linkstone isn't signed yet. To check that your copy is exactly the one published, open
PowerShell (right-click Start, then Terminal) and paste:

```powershell
Get-FileHash "$HOME\Downloads\Linkstone-*.exe"
```

The long code it prints should match the SHA-256 shown on the release page.

</details>

**WebView2.** Linkstone draws its window with Microsoft's WebView2, which is already part
of Windows 11 and of an up-to-date Windows 10. If it is missing, Linkstone says so and
offers to open Microsoft's free download page.

**Updating.** Close Linkstone, download the new exe and put it in place of the old one.
Your settings, History and backups are kept.

**Removing it.**

1. If you want your accounts to stop following your main, open Linkstone and use
   **Unlink all accounts** first. Each account keeps its own copy of what it uses now. To
   put an account's old settings back instead, use **Undo** in History.
2. Delete the exe.
3. If you like, delete Linkstone's own settings folder too: paste
   `%LOCALAPPDATA%\io.github.egsherlock.linkstone` into the File Explorer address bar.

Linkstone's backups stay where they are until you delete them: a `Linkstone` folder inside
each game version's folder (for example `World of Warcraft\_retail_\Linkstone`), and your
full backups, in `Documents\Linkstone backups` unless you chose another folder. Deleting
the first means those changes can no longer be undone.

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

**Is there a Mac version?**
Linkstone is built for macOS too, but it has not been released and has never been tried on
a Mac. Windows comes first.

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

Needs Node 22, Rust stable with the MSVC toolchain, and Visual Studio Build Tools with a
Windows SDK. Run everything from the repo root.

```
npm ci                       install the web dependencies
npm run dev                  the interface in a browser, on sample data (?scenario=<name>)
npm run app:dev              the real app window, look-only: it never changes game files
npm run app:build            the exe people use: target/release/linkstone.exe
npm run app:build:look-only  a look-only exe, in target/look-only/release/

npm run typecheck && npm run lint && npm run test && npm run build
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                                 fake installs in temp folders only
cargo test -p linkstone-app --features changes         the app end to end, on fake installs
LINKSTONE_EXHAUSTIVE=1 cargo test -p linkstone-engine  every crash point (slow)
cargo deny check
```

Tests never touch a real game install. The part that changes files is the Cargo feature
`changes`, which `npm run app:build` switches on; without it the app only looks.

**Releases** are built only by GitHub Actions (`.github/workflows/release.yml`): pushing a
tag `vX.Y.Z` that matches the version in the root `Cargo.toml` and
`src-tauri/tauri.conf.json` runs every test, builds `Linkstone-X.Y.Z.exe` with its SHA-256, and makes a
draft release to publish by hand.

**Docs:** start with `CLAUDE.md` (rules for working in this repo) and `HANDOFF.md` (where
things stand). Then `docs/ARCHITECTURE.md` (how it is built, tested and shipped, and what
is not built yet), `docs/DESIGN.md` and `docs/ux/` (what players see),
`docs/FAILURE-MODES.md` and the four `docs/REVIEW-ENGINE*.md` reviews (safety),
`docs/COPY-OPTIONS.md` (what is copied), `docs/DECISIONS.md` (dated decisions) and
`src/api/CONTRACT.md` (the commands between the interface and Rust).

</details>
