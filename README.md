# Linkstone

One setup for every World of Warcraft licence on your account.

If you own more than one WoW licence on a Battle.net account, each licence keeps its own
addon settings, keybinds, macros and HUD layout. Linkstone links your other accounts to
your main:

- **Addon settings follow your main by themselves.** A linked account uses your main's
  addon settings directly, so a change made once shows up everywhere.
- **Keybinds, macros and HUD layout are brought over** from your main, and Linkstone tells
  you when they have changed and offers to update the others.
- **Everything it replaces is backed up first.** Any change can be undone from History.
- **It finds every installed WoW version** by itself: Retail, Classic, Classic Era,
  Burning Crusade Anniversary, Forever and the test realms. Each version is linked on its
  own; nothing is ever linked between versions.
- **It notices when a game update unlinks an account** and fixes it in one click.

It is one small program that needs no administrator rights and no installer. Windows comes
first; a Mac version may follow later as a preview.

## State of the build (2026-12-09)

Built, not released. The Windows app runs and, in its default form, only looks: it finds
this PC's installs, accounts and characters and shows what it would do, but it cannot
change a game file (every write is refused in code). The part that changes files (the
engine) is built and is switched on only in a separate build made with the Cargo feature
`changes`; it has been tested on fake installs in temp folders, including crashes at every
step, and reviewed twice. No build with `changes` on has been run against a real install.
Not built yet: "Back up everything now", the opt-in notice after a game update, holding off
Windows shutdown during a change, and noticing when the Battle.net app is busy updating a
version. Nothing has been run on macOS or Linux beyond compiling and the core tests in CI.
The exe is not code-signed, and what SmartScreen does with it, and what happens on a PC
without WebView2, have not been tried.

## Build, test and run

Needs Node 22, Rust stable with the MSVC toolchain, and Visual Studio Build Tools with a
Windows SDK (`docs/ARCHITECTURE.md` section 2). Run everything from the repo root.

```
npm ci                                        install the web dependencies
npm run dev                                   the interface in a browser, on sample data
npm run app:dev                               the real app window (look-only)
npm run app:build                             portable exe: target/release/linkstone.exe (look-only)
npm run app:build:full                                  the app that can change game files: target/release/linkstone-full.exe
                                                        (never launch it against a real install without the owner's word for that run)

cargo test --workspace                        Rust tests, fake installs in temp folders only
LINKSTONE_EXHAUSTIVE=1 cargo test -p linkstone-engine     every crash point (slow)
cargo test -p linkstone-app --features changes            the app's end-to-end tests
npm run typecheck && npm run lint && npm run test && npm run build
```

`node scripts/screenshots.mjs` captures every screen from the running dev server. Two
example programs live in `crates/linkstone-scan/examples/`; both read the real install,
so they are run only with the owner's word (`CLAUDE.md`).

## Safety model

1. Nothing changes while that version of the game is running, and nothing changes until
   the user presses the button on a screen that says what will change.
2. Everything replaced is moved into a restore point inside that game version's folder;
   nothing is deleted except a verified link or Linkstone's own temporary items.
3. Every step is written to a journal before and after it happens, so a crash is finished
   or put back at the next start.
4. Links are made and removed by the program's own code through the operating system,
   never through a shell; recursive delete and starting other programs are banned by lint.
5. The interface can only call narrow commands; it has no file access of its own.

## Docs

- `CLAUDE.md`: rules for anyone working in this repo.
- `docs/DESIGN.md`: what the user sees and why; the list of things for the owner to confirm.
- `docs/ux/`: the interface direction and its three specs (flow, clarity, motion).
- `docs/ARCHITECTURE.md`: how it is built, tested and shipped.
- `docs/FAILURE-MODES.md`: every failure case, the journal and recovery rules, the test list.
- `docs/REVIEW-ENGINE.md`, `docs/REVIEW-ENGINE-2.md`: the two independent engine reviews.
- `docs/RESEARCH.md`, `docs/CHARACTERS.md`, `docs/MAC.md`: the facts the design rests on.
- `docs/DECISIONS.md`: dated decisions.
- `src/api/CONTRACT.md`: the commands between the interface and the Rust core.

## What it will never do

Linkstone only arranges settings files on your own PC while the game is closed. It does
not send key presses, control game windows, start several clients at once or automate
anything in the game.

## Credits

World of Warcraft is a trademark of Blizzard Entertainment, Inc. Linkstone is a fan-made
tool and is not affiliated with or endorsed by Blizzard.
