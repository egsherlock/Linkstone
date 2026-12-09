# Linkstone on macOS

Gathered 2026-12-08/09, from sources only: no Mac was available and nothing was run on one.
Status (decided 2026-12-09): macOS is built for from day one behind the same platform
interface and tested in CI, but released later; Windows ships first. Mac builds are
labelled "Mac: preview, not tested with the game" until a Mac owner has run the checklist
in section 8 and a link has survived one game patch. A Mac release needs Developer ID
signing and notarization, which the owner has not decided to pay for.
**Build state (2026-12-09, later).** The Unix half of the platform layer is built
(`crates/linkstone-core/src/platform/unix.rs`): relative symlinks built beside P and
renamed into place, exclusive renames (`renamex_np` with `RENAME_EXCL` on macOS), identity
by `(st_dev, st_ino)`, `statfs` for the file system. The workspace type-checks for macOS,
and CI runs `cargo check` plus the core, test kit and detection tests on a macOS runner
weekly, on tags and by hand (the engine tests are Windows-only). No Mac app has been built
or run, nothing has run on a real Mac, and the game's behaviour through a symlink is still
the deciding unknown. Notes marked **As built** below say where the code settles or departs
from this file.

Every claim is tagged **SOURCE** (URL given), **INFERENCE** (reasoned from sources) or
**UNVERIFIED** (claimed somewhere, not confirmed). Code references were read at WowUp
`master` (Dec 2026) and instawow (Nov 2026). Placeholders: `<user>`, `<account>`, `<main>`.

## Summary

- The game's layout on Mac mirrors Windows closely enough that the Windows design carries
  over: same version folders, `WTF` beside the game, same file names (**INFERENCE**, strong).
- The link is a relative directory symlink. Rust's standard library is enough to create,
  check and remove one safely.
- **Nobody has publicly confirmed that the current Mac client saves SavedVariables through
  a symlinked folder**, and the newest Mac report about a symlinked folder (AddOns, 11.0.5,
  Oct 2024) is negative. This is the deciding unknown and needs a real Mac.
- Shipping unsigned or ad-hoc signed is not realistic for non-technical users on macOS 15
  and 26: quarantined ad-hoc apps are offered only the Trash on 26.x. A Developer ID
  (99 USD a year) plus notarization is the only path with no Terminal step.
- Everything except the game's own behaviour and real privacy prompts can be built and
  tested on GitHub's macOS runners, with no Mac.

## 1. WoW on macOS

### Install layout

- Default root is `/Applications/World of Warcraft/`, with one folder per version, e.g.
  `/Applications/World of Warcraft/_retail_/`. **SOURCE** CurseForge FAQ,
  https://support.curseforge.com/en/support/solutions/articles/9000198422-addons-faq
- The version folder names are the same as Windows: `_retail_`, `_ptr_`, `_xptr_`,
  `_beta_`, `_classic_`, `_classic_ptr_`, `_classic_beta_`, `_classic_era_`,
  `_classic_era_ptr_`, `_anniversary_`, `_forever_`. **SOURCE** WowUp
  `wowup-electron/src/common/constants.ts`; instawow `src/instawow/wow_installations.py`
  (`PRODUCTS` table, also `wowdev`→`_alpha_`, `wowlivetest`→`_dark_realm_`).
  https://github.com/WowUp/WowUp , https://github.com/layday/instawow
- The user can install anywhere, including an external drive. Battle.net's default install
  path is in `~/Library/Application Support/Battle.net/Battle.net.config`
  (`Client.Install.DefaultInstallPath`), mirroring `%APPDATA%` on Windows. **SOURCE** (a small
  third-party tool's code; low authority) / **INFERENCE**.

### App bundles (inside each version folder)

**SOURCE** WowUp `wowup-electron/app/services/warcraft/warcraft-platform.mac.ts`
(read directly 2026-12-09):

| Bundle | Versions |
|---|---|
| `World of Warcraft.app` | Retail, Forever ("WoW Forever ships the retail binary, it is told apart by its install folder") |
| `World of Warcraft Test.app` | `_ptr_`, `_xptr_` |
| `World of Warcraft Beta.app` | `_beta_` (and Classic beta in some cases) |
| `World of Warcraft Classic.app` | `_classic_`, `_classic_era_`, `_anniversary_` |
| `World of Warcraft Classic Test.app` | `_classic_ptr_`, `_classic_era_ptr_` |
| `World of Warcraft Classic Beta.app` | `_classic_beta_` |

- As on Windows, **only the folder tells versions apart** (Retail vs Forever; Classic vs
  Era vs Anniversary). **SOURCE** same file.
- Executable: `.../_retail_/World of Warcraft.app/Contents/MacOS/World of Warcraft`.
  **SOURCE** a player's system log quoted in
  https://us.forums.blizzard.com/en/wow/t/wow-is-not-launching-on-my-m4-mac-mini/2150418
  The other bundles' inner executable names: **UNVERIFIED** (assume they match the bundle
  name minus `.app`; read `CFBundleExecutable` from `Contents/Info.plist` instead of
  guessing).
- All WoW bundles appear to share the bundle ID `com.blizzard.worldofwarcraft`: instawow
  finds every install with one `mdfind "kMDItemCFBundleIdentifier ==
  'com.blizzard.worldofwarcraft'"` and takes the bundle's parent as the version folder.
  **SOURCE** instawow `wow_installations.py`; the shared-ID reading is **INFERENCE**.

### WTF and its files

- `Interface/AddOns` and `WTF` sit in the version folder, beside the `.app`, not inside
  the bundle. **SOURCE** WowUp `addon-folder.service.ts` (`path.dirname(location)` +
  `Interface/AddOns`); instawow reads `<version>/WTF/Config.wtf`.
- File names in `WTF/Account/<account>/` (`SavedVariables/`, `bindings-cache.wtf`,
  `macros-cache.txt`, `config-cache.wtf`, `edit-mode-cache-account.txt`, per-character
  `chat-cache.txt`, `AddOns.txt` ...) match Windows. **INFERENCE** (same client code; a
  player post listing them is not platform-specific,
  https://us.forums.blizzard.com/en/wow/t/2386497). Needs one look on a real Mac.
- `.build.info` at the root and `.flavor.info` in each version folder: **UNVERIFIED** on
  Mac. instawow reads `<root>/.build.info` on every platform but tolerates it missing;
  WowUp's Mac path does not use either. Design must not depend on them on Mac.

### Apple Silicon and requirements

- Native Apple Silicon since patch 9.0.2. **SOURCE**
  https://warcraft.wiki.gg/wiki/World_of_Warcraft_functionality_on_Macs
- Current minimum is reported as macOS 12 with M2 or 9th-gen Intel; M1 dropped from the
  minimum. **UNVERIFIED** (Blizzard article 380065 is login-gated; search snippets only;
  https://forums.macrumors.com/threads/world-of-warcraft-ends-m1-support.2482912/).
- WoW: Forever runs on Mac: players on macOS 26 and 27 report crashes in a Sept 2026
  thread. **SOURCE** https://us.forums.blizzard.com/en/wow/t/2352584 . WowUp added Forever
  Mac detection in Oct 2026. No Blizzard statement found. **UNVERIFIED** officially.
- Intel Macs still run Retail (9th-gen minimum) **UNVERIFIED**; ship a universal build.

## 2. Battle.net on macOS

- `product.db` is `/Users/Shared/Battle.net/Agent/product.db`. **SOURCE** WowUp
  `warcraft-platform.mac.ts`: `BLIZZARD_AGENT_PATH = "/Users/Shared/Battle.net/Agent"`,
  `BLIZZARD_PRODUCT_DB_NAME = "product.db"`; `getBlizzardAgentPath()` joins them. Same
  protobuf as Windows: WowUp's shared parser `wowup-electron/src/common/wowup/product-db.ts`
  reads field 3.1 (install root), 3.13 (version folder), 4.1.7 (full version), 6 (family).
- Agent logs live at `/Users/Shared/Battle.net/Agent/Agent.<n>/Logs`. **SOURCE**
  https://us.forums.blizzard.com/en/blizzard/t/experience-report-unable-to-install-wow-on-macos/50142
- Processes: users see several `Agent` and `Battle.net Helper` processes. **SOURCE**
  https://us.forums.blizzard.com/en/blizzard/t/macos-multiple-agent-processes-eating-32gb-of-ram/55360
  The launcher's bundle name (`Battle.net.app` in `/Applications`): **UNVERIFIED**.
- How addon managers find WoW on Mac:
  - WowUp: `product.db`, then the bundle names above. **SOURCE**
  - instawow: Spotlight (`mdfind`) on the bundle ID only. **SOURCE**
  - CurseForge: the user points it at the version folder (`.../_retail_/`). **SOURCE** FAQ above.
  - **Recommendation (INFERENCE):** `product.db` first, `mdfind` second, "Find it myself"
    third. Spotlight can be disabled or still indexing an external drive.

### Detecting a mid-update

- A reverse-engineered `product.db` schema has `CachedProductState.base_product_state`
  with `installed`, `playable`, `update_complete`, plus `update_progress`,
  `repair_progress`, and `ProductOperations.active_operation` (`OP_UPDATE=0`,
  `OP_BACKFILL=1`, `OP_REPAIR=2`, `OP_NONE=-1`). **SOURCE** (2019, unofficial)
  https://github.com/bartok765/galaxy_blizzard_plugin `src/product_db.proto`
- WowUp's field numbers still line up with that schema, so it is probably current.
  **INFERENCE**. Wait while that version has `active_operation != OP_NONE`, or
  `playable == false`, or `update_complete == false`. A running `Agent` process alone
  means nothing (it runs whenever Battle.net is open). **INFERENCE**. Same logic on
  Windows; this answers the design's open question for both platforms, pending a test
  that captures `product.db` during a real update.

### Scan and Repair

- Exists on Mac (cog beside Play). **SOURCE** the M4 thread above.
- What it does to `WTF` or to symlinks in it: **UNVERIFIED**. One player report (platform
  unstated) of `WTF` missing after a repair,
  https://us.forums.blizzard.com/en/wow/t/repair-and-scan-bug/819343 . Treat repair like a
  patch: the open-time check must find and repair removed links.

## 3. Links on macOS

### What the link is

- A POSIX directory symlink. Macs have no junctions. Finder aliases are bookmark files the
  game will not follow (the wiki's Mac page says to use a Unix symlink, "not an alias").
  **SOURCE** https://warcraft.wiki.gg/wiki/World_of_Warcraft_functionality_on_Macs ,
  https://eclecticlight.co/2025/07/28/links-and-aliases-which-are-best/
- Finder shows a symlink with kind "Alias", so users cannot tell them apart by looking.
  **SOURCE** Eclectic Light above. Never create an alias.

### Does the Mac client work through one? (the deciding unknown)

- **SavedVariables:** no Mac evidence either way. **UNVERIFIED**.
- **AddOns:** on 2024-10-23 a Mac player reported that after 11.0.5 a symlinked AddOns
  folder (`ln -s` to cloud storage) left the game showing no addons; no resolution in the
  thread. **SOURCE**
  https://us.forums.blizzard.com/en/wow/t/soft-linked-addons-directory-no-longer-working/1990623
  Negative and recent. It may have been the cloud target (Dropbox/iCloud placeholder
  files), not the symlink itself. **INFERENCE**.
- **Older Mac use:** a 2019 forum post by a Mac player says they used symlinks to sync
  setup on macOS, folders not named. **SOURCE**
  https://us.forums.blizzard.com/en/wow/t/sync-addons-and-keybinds-across-multiple-computers/317778
  A Wowhead guide "Two Game Accounts One Folder - Now with Mac" (patch 9.2.0, 2022) is the
  closest match; its body did not load. **SOURCE** (title only)
  https://www.wowhead.com/tbc/cn/guide=934/two-game-accounts-one-folder-now-with-mac
- **Windows precedent:** 8.2.5 updates deleted links on AddOns, `WTF\Account` and
  `SavedVariables`; staff called it a known issue (Oct 2019); community reported links
  working again by Oct 2020. **SOURCE**
  https://us.forums.blizzard.com/en/wow/t/why-is-wow-deleting-symlink-folders-now/311108 ,
  https://eu.forums.blizzard.com/en/wow/t/do-symlinks-to-cloud-storage-work-now-for-addon-sync/197022
  Whether Mac updates do the same: **UNVERIFIED**; assume yes and rely on the repair check.
- **INFERENCE on mechanism:** the client writes SavedVariables as a whole new file plus a
  `.bak` inside the folder. With the folder itself a symlink, the writes land in the
  target folder, as on Windows. A link on a single file would be replaced by the rename.
  The mechanism should work, but only a test can confirm it.

### Absolute or relative target

- A symlink stores only a path. If the path breaks there is no fallback. Relative targets
  survive moving a tree that contains both ends. **SOURCE** Eclectic Light above.
- **Use a relative target, `../<main>/SavedVariables`.** Both ends are under the same
  `WTF/Account/`, so it survives the user moving the whole "World of Warcraft" folder, for
  example to an external drive. An absolute target would break. **INFERENCE**.
- `read_link` returns the stored text. Resolve a relative target against the link's
  parent folder, never against the working directory. **INFERENCE**.
- Windows junctions are always absolute, so journal entries must record the target as
  stored, and the check must compare it by platform. **INFERENCE**.

### Case and Unicode (APFS)

- APFS is case-insensitive by default; a case-sensitive variant exists. It preserves case
  and normalization, and since High Sierra is normalization-insensitive. **SOURCE**
  https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/APFS_Guide/FAQ/FAQ.html
- Never compare paths as strings. To decide two paths are the same folder, compare
  `(st_dev, st_ino)` from `std::os::unix::fs::MetadataExt`. On a case-sensitive volume
  `Account` and `account` are different folders. **INFERENCE**.

### Rust: create, check, remove

- Create: `std::os::unix::fs::symlink(original, link)` (target first). **SOURCE**
  https://doc.rust-lang.org/std/os/unix/fs/fn.symlink.html
- Check without following: `std::fs::symlink_metadata` (lstat) and
  `FileType::is_symlink()`; `metadata()` follows the link and will report a directory.
  **SOURCE** https://doc.rust-lang.org/std/fs/fn.symlink_metadata.html ,
  https://doc.rust-lang.org/std/fs/struct.FileType.html
- Remove: `std::fs::remove_file(link)` maps to `unlink(2)`, which removes the link and
  "shall not affect any file named by the contents". **SOURCE**
  https://doc.rust-lang.org/std/fs/fn.remove_file.html ,
  https://pubs.opengroup.org/onlinepubs/9799919799/functions/unlink.html .
  So on macOS a directory symlink is removed with `remove_file`, not `remove_dir`
  (**INFERENCE** from both; the opposite of Windows, where a directory link needs
  `RemoveDirectoryW`). Prove it in CI. **As built:** removal is `remove_file` after
  `symlink_metadata` and `read_link` checks, in the platform layer only; the Unix platform
  tests (`crates/linkstone-core/tests/unix_platform.rs`) run on Linux in CI on every push
  and on macOS weekly.
- Safe removal recipe: `symlink_metadata` → must be a symlink → `read_link` equals the
  journalled target → `remove_file`. Never `remove_dir_all` on a path that may be a link;
  although since Rust 1.58.1 it "will simply remove the symbolic link itself" (fix for
  CVE-2022-21658), there is no reason to rely on it. **SOURCE**
  https://doc.rust-lang.org/std/fs/fn.remove_dir_all.html ,
  https://blog.rust-lang.org/2022/01/20/cve-2022-21658/
- `canonicalize` (realpath) follows links: use it only for the target, never to identify
  the link. **SOURCE** https://doc.rust-lang.org/std/fs/fn.canonicalize.html
- **As built:** moves never replace: `renamex_np` with `RENAME_EXCL` on macOS (`renameat2`
  with no-replace on Linux), so a name clash fails. Creating a link at T uses `symlink(2)`,
  which fails if T exists (A-04).
- `rename` across volumes fails with `EXDEV`; renaming a symlink renames the link.
  **SOURCE** https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/rename.2.html

## 4. Permissions and privacy prompts

### Ownership

- `/Applications` is `root:admin`, mode 775: admin users can write there. **SOURCE**
  https://developer.apple.com/forums/thread/800574
- The owner and mode Battle.net gives the WoW folder: **UNVERIFIED**. Blizzard has an
  article "Resetting Game Folder & File Permissions (Mac)" (Get Info, unlock, Read &
  Write, "apply to enclosed items"), https://us.support.blizzard.com/ja/article/71962 ,
  and forum users report permissions drifting after updates, fixed with `chmod` or Get
  Info. **SOURCE**
  https://us.forums.blizzard.com/en/wow/t/cannot-update-or-reinstall-on-mac/1707340
- Creating or removing a symlink needs write permission on the parent folder only
  (`WTF/Account/<account>/`). The game itself writes there as the user, so the user can
  too, without sudo. **INFERENCE**. A standard (non-admin) second macOS user on the same
  Mac may not. Never ask for sudo or admin rights; point to Blizzard's permission reset.

### Privacy (TCC)

- **App Management** (macOS 13+) blocks one app modifying another app's bundle.
  **SOURCE** WWDC22 "What's new in privacy",
  https://developer.apple.com/videos/play/wwdc2022/10096/ ;
  https://mjtsai.com/blog/2022/11/07/ventura-app-management/ .
  `WTF` sits beside the `.app`, not inside it, so it should not apply. **INFERENCE**
  (no Apple statement names files outside a bundle). Rule: never write inside any `*.app`.
- **Files and Folders** prompts cover reads of ~/Desktop, ~/Documents, ~/Downloads,
  removable volumes, network volumes, iCloud Drive and cloud storage. `/Applications` is
  not protected. **SOURCE** https://eclecticlight.co/2026/04/07/privacy-protected-folders/
  So the default install gives **no prompt** (**INFERENCE**). A game on an external drive
  gives "would like to access files on a removable volume" with Don't Allow / Allow.
  **INFERENCE**; CurseForge users hit the same,
  https://guided.news/en/guides/wow-forever-install-addons-folder-curseforge/
- **Full Disk Access** is not needed. **INFERENCE**.
- **Error codes**: BSD permissions or ACLs give `EACCES` (13, "Permission denied");
  anything else, including TCC, gives `EPERM` (1, "Operation not permitted"). **SOURCE**
  Apple DTS, https://developer.apple.com/forums/thread/678819
  - `EACCES`: "macOS won't let Linkstone change this folder. Blizzard's 'Reset game folder
    permissions' steps fix this." Link to the article.
  - `EPERM`: "macOS blocked Linkstone. Open System Settings > Privacy & Security > Files
    and Folders (or App Management) and allow Linkstone." Offer a button that opens the
    pane (`x-apple.systempreferences:` URL, **UNVERIFIED** exact anchors per release).
- **Grants and signing**: ad-hoc signed code has no stable designated requirement, so
  macOS treats each build as a new app and re-prompts. **SOURCE**
  https://developer.apple.com/forums/thread/795739 (DTS, citing TN3127).

## 5. Shipping

### Gatekeeper, by macOS release

- **Apple Silicon requires every executable to be signed; ad-hoc is enough to run.**
  **SOURCE** https://developer.apple.com/documentation/macos-release-notes/macos-big-sur-11_0_1-universal-apps-release-notes
  Tauri ad-hoc signs with `bundle > macOS > "signingIdentity": "-"`. **SOURCE**
  https://v2.tauri.app/distribute/sign/macos/
- **macOS 14:** Control-click > Open bypasses Gatekeeper for unnotarized apps.
  **INFERENCE** (long-standing behaviour; the removal notice below implies it).
- **macOS 15:** "users will no longer be able to Control-click to override Gatekeeper
  when opening software that isn't signed correctly or notarized." **SOURCE**
  https://developer.apple.com/news/?id=saqachfa (6 Aug 2024). The route is now System
  Settings > Privacy & Security > Security > **Open Anyway**, available for about an hour
  after the failed launch, then the login password, then **Open**. **SOURCE**
  https://support.apple.com/en-gb/guide/mac-help/mh40616/mac ,
  https://support.apple.com/en-gb/102445 . macOS 15.1 users reported no Open Anyway button
  for unsigned apps, said fixed in 15.2. **UNVERIFIED**
  https://forums.macrumors.com/threads/macos-15-1-completely-removes-ability-to-launch-unsigned-applications.2441792
- **macOS 26 (26.6.1 tests, Aug 2026):** "All executable code must now be signed, even if
  only with an ad hoc signature." Unsigned apps were blocked in every condition. A
  quarantined ad-hoc app was offered only the Trash; it ran only with "Anywhere" enabled
  (needs `sudo spctl --master-disable`) or with quarantine removed. The article does not
  mention Open Anyway. **SOURCE**
  https://eclecticlight.co/2026/08/11/how-can-you-run-code-that-hasnt-been-notarised/
  (read directly 2026-12-09). Tauri's docs still imply Open Anyway works for ad-hoc apps
  (https://v2.tauri.app/distribute/sign/macos/). **Assume it does not on 26.x.**
- Apple's guide already lists "macOS 27"; its behaviour was not checked. **UNVERIFIED**.
- **Quarantine** (`com.apple.quarantine`) is set by browsers and mail; not by `curl`.
  Removing it: `xattr -dr com.apple.quarantine "/Applications/Linkstone.app"`. **SOURCE**
  https://eclecticlight.co/2021/12/11/explainer-quarantine/ ,
  https://developer.apple.com/forums/thread/799110 . Ad-hoc apps downloaded in a browser
  often show "is damaged and can't be opened". **SOURCE** same thread.
- Homebrew disables casks that fail Gatekeeper since Sept 2026, so a cask is no route
  around signing. **SOURCE** https://brew.sh/2026/06/11/homebrew-6.0.0/

### Paying Apple

- Apple Developer Program: 99 USD a year, charged in local currency where available.
  Individuals enrol under their legal name; D-U-N-S is only for organisations. **SOURCE**
  https://developer.apple.com/support/enrollment/ . UK individuals can enrol
  (**INFERENCE** from the same page; the GBP price is shown at enrolment, **UNVERIFIED**).
  Fee waivers exclude individuals. **SOURCE** https://developer.apple.com/support/fee-waiver
- The app's listed developer name would be the enrolee's legal name. **INFERENCE**.
- Developer ID needs notarization; notarization needs the hardened runtime (Tauri's
  `hardenedRuntime` defaults to `true`). Tauri notarizes from CI with `APPLE_ID`,
  `APPLE_PASSWORD` (app-specific), `APPLE_TEAM_ID`, or with an App Store Connect API key
  (`APPLE_API_ISSUER`, `APPLE_API_KEY`, `APPLE_API_KEY_PATH`), plus the certificate as
  `APPLE_CERTIFICATE` / `APPLE_CERTIFICATE_PASSWORD`. **SOURCE**
  https://v2.tauri.app/distribute/sign/macos/ , https://v2.tauri.app/reference/config/
  A GitHub macOS runner does the signing, so no Mac is needed. **INFERENCE**.
- Creating the Developer ID certificate needs a CSR; it can be made with `openssl` on any
  OS. **UNVERIFIED** in Apple docs read here.

### What comparable WoW tools do

| Tool | Mac release (late 2026) | Signed? |
|---|---|---|
| WowUp-CF 2.25.5 | arm64 + x64 DMG and zip | Homebrew cask still enabled, so it passes Gatekeeper: Developer ID + notarized (**INFERENCE**) |
| WeakAuras Companion 5.3.1 | universal DMG | Homebrew cask disabled 2026-09-01, `fails_gatekeeper_check` (**SOURCE** https://formulae.brew.sh/api/cask/weakauras-companion.json): not notarized |
| instawow 7.3.1 | GUI DMG + CLI zips | **UNVERIFIED** |
| CurseForge | Mac app | **UNVERIFIED** |

**SOURCE** releases: https://api.github.com/repos/WowUp/WowUp.CF/releases/latest ,
https://api.github.com/repos/WeakAuras/WeakAuras-Companion/releases/latest ,
https://api.github.com/repos/layday/instawow/releases/latest ,
https://formulae.brew.sh/api/cask/wowup-cf.json

### What a friend clicks on first run

**Ad-hoc signed, downloaded in Safari, macOS 15** (**INFERENCE** from the sources above):

1. Open the DMG, drag Linkstone to Applications.
2. Double-click it. "Apple could not verify 'Linkstone' is free of malware..." Click
   **Done** (not Move to Trash). Or "'Linkstone' is damaged and can't be opened": go to 4.
3. Within an hour: Apple menu > System Settings > Privacy & Security, scroll to Security,
   click **Open Anyway**, enter the login password, click **Open**.
4. If "damaged", or no Open Anyway button: Terminal,
   `xattr -dr com.apple.quarantine "/Applications/Linkstone.app"`, then open again.

**Ad-hoc signed, macOS 26:** step 2 offers the Trash only; step 4 (Terminal) is the only
practical route. Every update repeats it, and any privacy grant is asked for again.

**Developer ID + notarized, any of 14/15/26:**

1. Open the DMG, drag Linkstone to Applications.
2. Double-click it, click **Open** on "'Linkstone' is an app downloaded from the
   Internet. Are you sure you want to open it?" Once only. Updates keep any grants.

## 6. Tauri 2 on macOS

- Minimum macOS: `bundle.macOS.minimumSystemVersion`, default `"10.13"`. **SOURCE**
  https://v2.tauri.app/reference/config/ . Set it to `"12.0"`: WoW itself needs 12
  (**UNVERIFIED**, see 1) and WKWebView follows the installed Safari, so a higher floor
  avoids old-WebKit gaps (**INFERENCE**).
- Universal build: `tauri build --target universal-apple-darwin` with rustup targets
  `aarch64-apple-darwin` and `x86_64-apple-darwin`; Tauri joins them with `lipo`.
  **SOURCE** https://v2.tauri.app/reference/cli ,
  https://dev.to/hiyoyok/building-a-universal-binary-with-tauri-v2-its-easier-than-you-think-1b53 .
  The official `tauri-apps/tauri-action@v1` example builds two per-arch jobs on
  `macos-latest`. **SOURCE** https://v2.tauri.app/distribute/pipelines/github/ .
  Keep dependencies pure Rust (rustls, not OpenSSL) so the Intel half cross-builds.
  **INFERENCE**.
- **Ship a `.dmg`** (drag to Applications). A zipped `.app` invites running it from
  Downloads, which triggers App Translocation (Gatekeeper runs it from a random read-only
  path). **INFERENCE** (translocation is long-documented; not re-checked here).
- WKWebView: devtools only in debug builds unless the `devtools` feature is on; avoid
  `alert`/`confirm`/`prompt` and use in-page dialogs or the Dialog plugin. **SOURCE**
  https://v2.tauri.app/develop/debug/ ; `prompt` behaviour **UNVERIFIED**. No
  WebView2-only CSS. Fonts (**corrected**, as built): the system UI font (`-apple-system`
  on Mac), with Cinzel bundled for the wordmark only (`ARCHITECTURE.md` section 9); no
  bundled Inter.
- App data: `appDataDir`, `appLocalDataDir` and `appConfigDir` are all
  `~/Library/Application Support/<identifier>`; logs `~/Library/Logs/<identifier>`; cache
  `~/Library/Caches/<identifier>`. **SOURCE**
  https://v2.tauri.app/reference/javascript/api/namespacepath/ .
  App data holds preferences only; the journal, lock and restore points live in
  `<version folder>/Linkstone/` on both platforms (decided 2026-12-09, `DECISIONS.md`).
  The identifier is now `io.github.egsherlock.linkstone` (provisional; the owner has not
  confirmed it), so the folders are `~/Library/Application Support/io.github.egsherlock.linkstone`
  and so on. Changing it later orphans preferences and privacy grants. **INFERENCE**.
- **As built:** `tauri.conf.json` has no macOS bundle settings yet (no
  `minimumSystemVersion`, no signing identity); the bundle is switched off.
- A non-sandboxed app that lists processes and writes under `/Applications` needs no
  entitlements or Info.plist usage strings. **INFERENCE**. `macOSPrivateApi` is not needed
  (and is a no-op from Tauri 2.12.1). **SOURCE** https://v2.tauri.app/reference/config/

## 7. Detecting the game and Battle.net

- `sysinfo` on macOS reads each process's `exe` from `KERN_PROCARGS2`, falling back to
  `proc_pidpath`; `name()` is the exe's file name, so the 16-character kernel name limit
  does not bite. Processes it cannot read are dropped from the list. **SOURCE**
  https://docs.rs/crate/sysinfo/latest/source/src/unix/apple/macos/process.rs
- Match on the full `exe()` path: it must start with
  `<version folder>/<bundle>.app/Contents/MacOS/`. Compare by `(st_dev, st_ino)` of the
  version folder or a canonicalized prefix, not by name ("World of Warcraft" is both
  Retail and Forever). **INFERENCE**. `libproc::proc_pid::pidpath` is a lighter
  alternative.
- Same-user, non-sandboxed processes need no entitlement. **INFERENCE**; prove on CI by
  launching a dummy `.app` and finding it.
- Mid-update: `product.db` state, see section 2. **INFERENCE**.

## 8. Testing without a Mac

### What GitHub Actions macOS runners prove

- Runners (Dec 2026): Apple Silicon `macos-latest` (= macOS 26), `macos-26`, `macos-15`;
  Intel `macos-26-intel`, `macos-15-intel`. `macos-13`/`macos-14` no longer listed.
  **SOURCE** https://docs.github.com/en/actions/reference/runners/github-hosted-runners ,
  https://github.com/actions/runner-images
- Cost: public repos free on standard runners. Private repos on GitHub Free get 12 USD of
  compute a month; macOS is 0.062 USD/min vs 0.006 for Linux (about 10x), so about **190
  macOS minutes a month**. Prices fell up to 39% on 2026-01-01. **SOURCE**
  https://docs.github.com/en/billing/reference/actions-runner-pricing ,
  https://docs.github.com/en/billing/concepts/product-billing/github-actions ,
  https://blog.github.com/changelog/2026-01-01-reduced-pricing-for-github-hosted-runners-usage/
  (190 is **INFERENCE** from those). A full universal build plus tests is perhaps 15-25
  minutes, so about 8-12 runs a month. Run macOS only on tags or by hand.
- Can prove:
  - The app builds, signs (ad-hoc or Developer ID) and notarizes; `codesign -dv`,
    `spctl -a -vv` and `xcrun stapler validate` report on it.
  - The Rust core against a **fake WoW tree** on real APFS: create a relative symlink,
    read it back, write through it, remove it with `remove_file` and assert the target's
    files are untouched; `rename` with `EXDEV` (make a second volume with
    `hdiutil create -fs APFS` and `-fs ExFAT`, attach it, run the same tests, and assert
    the exFAT refusal); case-insensitivity (create `a`, look up `A`, assert); a
    case-sensitive APFS disk image for the other case.
  - `EACCES` handling: `chmod 555` a fake account folder (runner jobs run as a non-root
    user; skip the test if `id -u` is 0).
  - Process detection: build a dummy `World of Warcraft.app` whose binary sleeps, put it
    in a fake `_retail_` and `_forever_`, `open` one, assert only that version reads as
    running.
  - Launch the real Linkstone bundle with `open` and grab a window with `screencapture`:
    the runner image pre-grants screen recording to `bash`. **SOURCE**
    https://github.com/actions/runner-images/blob/main/images/macos/scripts/build/configure-tccdb-macos.sh
    That a desktop session exists is **INFERENCE**; one green-screen recording issue,
    https://github.com/actions/runner-images/issues/9047 .
  - Quarantine path: download the built DMG with `curl`, add the attribute with
    `xattr -w com.apple.quarantine "0081;$(printf %x $(date +%s));Safari;" <app>`, then
    `spctl -a -vv` shows what Gatekeeper decides. **INFERENCE** (the dialog itself cannot
    be seen headless).
- Cannot prove:
  - The real game client saving through the link, patches and Scan and Repair.
  - Real `product.db` contents and Battle.net updating.
  - Real TCC prompts (the runner's TCC database is pre-seeded) and what a user sees.
  - The Gatekeeper dialogs and Open Anyway flow on a fresh Mac.

### Ten-minute checklist for a friend with a Mac and WoW

Give them a signed build (or ad-hoc plus the `xattr` line), and ask for screenshots.

1. Open the DMG, drag Linkstone to Applications, open it. Screenshot every dialog.
2. Terminal: `ls -la "/Applications/World of Warcraft" "/Applications/World of Warcraft/_retail_"`
   and `ls -la "/Applications/World of Warcraft/_retail_/WTF/Account"`. Send the output
   (account folder names can be blurred).
3. `ls -la "/Applications/World of Warcraft/.build.info" "/Applications/World of Warcraft/_retail_/.flavor.info"`.
4. `ls -la "/Users/Shared/Battle.net/Agent/"` (is `product.db` there).
5. Does Linkstone find the install and name the right versions? Screenshot.
6. **The key test** (needs two WoW licences; otherwise use the manual check below): link
   one other account. Log into a character on that account, change any addon
   setting, `/reload`, log out. Check the main account's
   `WTF/Account/<main>/SavedVariables/<Addon>.lua` changed time
   (`ls -la` before and after), and that `ls -la` on the other account shows
   `SavedVariables -> ../<main>/SavedVariables`.
   Manual check with one licence: rename `WTF/Account/<account>/SavedVariables` to
   `SavedVariables.real`, move it to `WTF/Account/<account>/../SV-test`, run
   `ln -s ../SV-test "WTF/Account/<account>/SavedVariables"` from the `Account` folder,
   log in, change a setting, `/reload`, log out, confirm `SV-test` changed, then undo.
7. Start WoW: does Linkstone say "Close World of Warcraft (Retail)"? Quit WoW: does it
   carry on?
8. Click Undo. Is the account's old folder back and the link gone?
9. After the next game patch: is the link still there (`ls -la`)?

## 9. Mac things that change the design

- **Restore points must stay on the game's volume** so moving a folder is a rename, not
  in `~/Library/Application Support`, which is usually a different volume when WoW is on
  an external drive. **INFERENCE**. Decided 2026-12-09 for both platforms: journal, lock
  and restore points in `<version folder>/Linkstone/`, beside `WTF`. On `EXDEV` the
  operation stops and rolls back; it is never retried as copy-then-delete
  (FAILURE-MODES MC-07, FS-05).
- **Allowed filesystems:** read `statfs().f_fstypename`; allow only `apfs` and `hfs`.
  **As built:** a refuse list instead: `msdos`, `exfat`, `vfat` and `fat32` are refused as
  not supporting links, and any mount without `MNT_LOCAL` as remote; anything else is
  allowed. Whether to switch to the allow list is an open question.
  exFAT/FAT (`exfat`, `msdos`) store symlinks as small Minshall-French placeholder files
  that other systems see as plain files; SMB (`smbfs`) is unreliable. **SOURCE**
  https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/statfs.2.html ,
  https://gist.github.com/zhangyoufu/825e14d69c82464a16688977f791a3c8 . Whether the game
  follows an exFAT placeholder link: **UNVERIFIED**; refuse anyway. exFAT external drives
  are common for Mac gamers, so the "unsupported drive" message will be seen on Mac.
  `nix::sys::statfs` or `libc::statfs` both work. **INFERENCE**.
- **Removable-volume prompt:** expect "Linkstone would like to access files on a
  removable volume" when WoW is on an external drive; say so in the UI before it
  appears. **INFERENCE**.
- **iCloud Desktop & Documents:** symlinks there are reported replaced by real folders.
  **SOURCE** https://developer.apple.com/forums/thread/122804 . Refuse if the root is under
  `~/Desktop`, `~/Documents` or `~/Library/Mobile Documents`, and under any
  `~/Library/CloudStorage/` (Dropbox, OneDrive, Google Drive; Dropbox no longer follows
  symlinks on Mac, https://www.dropboxforum.com/discussions/101001014/how-can-i-keep-my-symlinks-in-the-dropbox-folder-on-my-mac-os/372339 ).
  **INFERENCE**. **As built:** `~/Library/Mobile Documents`, `~/Library/CloudStorage`, a
  Dropbox folder named in its `info.json` and Google Drive's default folders are treated
  as cloud folders; `~/Desktop` and `~/Documents` (iCloud Desktop & Documents) are not
  checked yet.
- **Time Machine** stores the link, not what it points to (**INFERENCE**; a 2012 report,
  https://regex.info/blog/2012-11-20/2144 , no Apple doc). The main's real folder is backed
  up once, which is what we want. `/Applications` is backed up by default **UNVERIFIED**.
- **Trash:** moving a symlink to the Trash moves only the link. **SOURCE** (community)
  https://discussions.apple.com/thread/3454342 . A user who trashes a linked account's
  `SavedVariables` in Finder loses only the link; the repair check restores it. Linkstone
  itself never uses the Trash for links; for user-deleted restore points, moving to the
  Trash is the gentle default. **INFERENCE**.
- **App Translocation:** if Linkstone runs from the DMG or Downloads, its own path is
  random and read-only. Store nothing beside the app. **INFERENCE**.
- **Wording:** the Mac UI should say "Mac" and "folder", not "PC" and "drive"
  ("Couldn't find World of Warcraft on this Mac."). **INFERENCE**.
- **The `Linkstone` folder moved mid-run:** on Windows the held lock file stops it being
  renamed; on macOS a held `flock` does not (first engine review L-8). **As built:** the
  engine checks the `Linkstone` folder's identity before every restore point move, on both
  platforms.
- **Multiple macOS users:** `/Users/Shared/Battle.net` is shared, but each macOS user
  plays as themselves; a folder created by another macOS user may be unwritable
  (`EACCES`). **INFERENCE**.

## Open

- Allow-list (`apfs`, `hfs`) or the built refuse-list for Mac file systems; whether to
  refuse iCloud Desktop & Documents folders.
- The Mac client saving SavedVariables through a symlinked folder (checklist step 6).
- Whether Mac patches or Scan and Repair remove the link.
- Owner and mode of a Battle.net install, `.build.info`/`.flavor.info` on Mac.
- `product.db` operation fields during a real update (both platforms).
- Open Anyway for quarantined ad-hoc apps on macOS 26 and 27.
- Current UK price of the Apple Developer Program.
