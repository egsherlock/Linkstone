# Linkstone

A small Windows program that makes every World of Warcraft licence on one Battle.net
account share the main licence's setup: addon settings linked, keybinds, macros and HUD
layout copied, everything backed up and undoable. Built for the owner and for friends who
are gamers but not technical, so every screen has to be obvious and every default safe.

**Status (2026-12-08): design only, no code.** Read `docs/DESIGN.md` before changing
anything a user sees and `docs/RESEARCH.md` before changing anything that touches files.
The WoW Toolkit hub's `docs/account-link-tool.md` holds the original research and the
owner's own install notes.

## Hard rules

- **Never touch a real WoW install while developing or testing.** Tests run against a fake
  install tree built inside this repo's `.dev/` folder or a temp folder. A real game folder
  is read-only unless the owner says so for one specific run.
- **No shell strings, ever.** Links are created and removed through the Windows API
  (`DeviceIoControl` with `FSCTL_SET_REPARSE_POINT`, `RemoveDirectoryW`). File moves and
  copies use the framework's file classes. Nothing builds a command line.
- **Never recursive-delete.** The only thing the program removes is a link it has just
  confirmed is a link. Old content is moved into a restore point, never deleted. The
  program never deletes a restore point on its own.
- **Never merge two accounts' settings.** One side wins, the other is kept as a backup.
- **Nothing changes while that version of the game is running.** No override.
- **Quote every path.** Folders here and on users' PCs contain spaces and `#`. Build
  output stays inside the repo (`bin/`, `obj/`, `dist/`), given as relative paths.
- **No AI attribution** in commits, the changelog, the README or any release text.
- **Never push, tag, release or change the repo's visibility without the owner's word.**
- **Changelog is for players:** plain English, the effect first, no file or function names,
  in the same commit as the change.
- **Wording:** sentence case, plain words, verb-first buttons, "main" and "other accounts".
  No "junction", "symlink", "SavedVariables" or "WTF" on any normal screen. Never reword a
  short label the owner has approved without asking.
- **Blizzard's icons are shown whole and unaltered**, with any "PTR" or "Beta" tag drawn
  beside the icon, never on it. Never use a game icon as the app's own icon.
- **No multiboxing features:** nothing that launches several clients at once, tiles
  windows or sends input.
- Static checks and simulated runs are not proof. Say plainly what has not been run
  against a real install.

## Build

C# WPF on .NET Framework 4.8 (ships with Windows 10 and 11), SDK-style project, one small
exe with no dependencies. Building needs the .NET SDK.

## Layout (planned)

- `src/Linkstone/`: the app.
- `src/Linkstone.Core/`: detection, checks, the link and copy engine, the journal. No UI
  code, so it can be tested on its own.
- `tests/`: engine tests against fake install trees.
- `assets/icons/`: Blizzard's version icons, unaltered.
- `docs/`: design and research.
