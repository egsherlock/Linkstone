# Linkstone: where it could be better (independent review, 2026-12-09)

A product review of the interface and its words as committed on 2026-12-09, read from
the code (`src/screens`, `src/components`, `src/logic`, `src/text/en.ts`), the contract, the
design docs and the screenshots in `.dev/screenshots/`. Nothing was built or run for it.
Where a point rests on how the core behaves, the file is named so it can be checked.

Scope stays as it is: a linking app for WoW players with several licences. Nothing here
adds launching, window control or input.

Already decided tonight, and only checked here for consequences (section 2.9): one
combined History with a filter; unlinking per account on each version's page; class
colours on character names; the macOS build-out; "Back up everything now"; holding off
shutdown during a change.

## What is built (checked against the code at `af6b961`, 2026-12-09)

Marked from the code and `src/text/en.ts`; "not checked" means the code was not read for
it. Wording built "tonight" is still marked "owner has not reviewed" in `en.ts`.

| Item | State |
|---|---|
| 1.1 Details switch | **Built:** a linked account shows "Unlink WoW3", an unlinked one "Link WoW3"; unlinking is a real change through the engine |
| 1.2 One-press changes | **Partly:** linking from Home goes through the review; Update and Fix stay one press, with a line saying what the press does ("Copies your main's keybinds to 3 accounts. Backed up first.") and the wiped-main question first |
| 1.3, 3.3 Wiped main | **Built:** the guard asks when the main holds less than half of what the accounts got last time, and on a first copy when it holds far less than an account's own (only the accounts at risk are held back); it always asks when the main holds none at all. Sets under the floors (10 keybinds, 3 macros) are copied without a question |
| 1.4 Card counts | **Built:** counts only the linked others ("3 accounts linked to WoW1") |
| 1.5, 1.6 Settings switches and "always use" | **Built:** one app-wide "What Linkstone copies" group; the line now says copies happen when you link or update |
| 1.7 "Is it safe?" line four | **Built** (wording) |
| 1.8 Accounts another tool linked | **Partly:** the review can bring keybinds, macros and HUD layout into line; History says unlinking gives each its own copy back |
| 1.9 Finished-screen tips | **Built** (the suggested wording) |
| 1.10 Change main | **Partly:** the suggested sentence is built; the pick list's warnings not checked |
| 1.11 Amber dots | **Built:** no dot for a test version or one put off |
| 1.12 Dismiss "main changed" | **Not built:** the card has only "Update N accounts" |
| 1.13 "Copy report" on failure | **Built** |
| 1.14, 1.15 | Not checked |
| 2.6 Look-only reads as broken | **Built:** the update-notice offer and switch are hidden until built, and the look-only build shows no pressable change action |
| 3.6 Characters and realms | **Built in part:** class colours on names (`CHARACTERS.md` 8, `docs/ux/POLISH.md` 3.6) |
| 3.9 Backups under control | **Partly:** storage is shown per version, and "Back up everything now" exists; no "Tidy up backups" |

Top ten (section 5): 1, 2, 3, 4, 5 (wording, for the owner), 6, 7 built; 8, 9 partly; 10
not built. Also built since this review: read-only files are a quiet row line with "Replace
anyway", never a blocking question; a plan that changed after the review is shown again
and needs a fresh press. Outright bugs (end of file): 1 to 4 fixed; 5 changed shape (the whole-file game
settings copy is retired; the four settings groups are watched per group and are off by
default), not re-checked.

---

## 1. Confusions and traps

Ordered by how badly each could mislead. Each item: where, what goes wrong, the smallest
fix, and the replacement words where it is a wording fix.

### 1.1 The "Link this account" switch in Details says an account is unlinked when it is still linked (bug)

- **Where:** Details panel, bottom switch (`Details.tsx`), and the status rule in
  `src/logic/status.ts`.
- **What happens:** turning the switch off on a linked account only saves a preference
  (`set_account_prefs` in `src-tauri/src/core.rs` writes `include` and nothing else). The
  link on disk stays. But `accountStatus` returns "Not linked" whenever `include` is
  false, the row moves into "Not linked (n)", and the hint under the switch reads "Off:
  keeps its own settings." The account is in fact still using the main's addon settings,
  and the panel above still lists "What this account uses from your main" with addon
  settings on. Two screens now disagree, and the user believes an alt is separate when
  any addon change made on it still lands in the main's settings. Update runs then
  skip it, so its keybinds silently drift.
- **Smallest fix tonight:** for an account that is linked on disk, hide the switch (or
  show it disabled) with the line "To stop linking this account, use Unlink on the
  account's page." The per-account Unlink that is being built replaces it. Keep the
  switch only for accounts that are not linked yet, where it really is a preference.
- **Wording, for not-linked accounts only:** "On: Linkstone will offer to link it." and
  "Off: Linkstone leaves it alone." ("On: uses your main's setup" promises something that
  has not happened yet; the card then asks "Link 1 account".)

### 1.2 "Update 3 accounts", "Fix now", "Link it" and "Link 3 accounts" start a change with no review screen

- **Where:** Home card buttons (`App.tsx` `onCardAction`: `run('update')`, `run('repair')`,
  `run('link', ...)` go straight to the Working screen).
- **What happens:** the first link goes through "Here's what will change", but every later
  change goes from a one-line card straight into the run. For "Link it" on a new licence,
  the user never sees "Replaced, and kept in a backup: addon settings, keybinds..." for
  that account, never sees "Looks like a different Battle.net login" if it is a family
  member's licence, and cannot answer a read-only question. For "Update", the user never
  sees which accounts will be overwritten, or that one of them was changed more recently
  than the main. The safety model in the README says nothing changes "until the user
  presses the button on a screen that says what will change"; the card says it in one
  line at most.
- **Smallest fix:** send "Link it" and "Link N accounts" through the existing review screen
  scoped to those accounts (the `scope` path "Let Linkstone manage this" already uses).
  For "Update" and "Fix now", a short confirm with the rows and their "Replaced, and kept
  in a backup" lines is enough. Later, owner's call (it adds a click to the weekly path).

### 1.3 One click on "Update" can spread a wiped or rolled-back main to every alt

- **Where:** the "Your main's keybinds changed" card and its "Update N accounts" button.
- **What happens:** the 12.1.7 patch this month wiped keybinds, Edit Mode layouts and
  macros for some players on login, and Blizzard said it would roll settings back to an
  earlier date (BlizzardWatch, 8 Dec 2026). On a linked setup, a wiped main shows up in
  Linkstone as "Your main's keybinds, macros and HUD layout changed" with an amber dot,
  and the obvious button copies the wiped set over every alt. The alts' good copies go to
  a backup, so nothing is lost, but the user has to know to undo, account by account.
- **Smallest fix:** when the main's file shrank sharply or emptied since the last copy
  (macros from 120 to 3, keybinds to the defaults), the card says so and does not offer
  Update as the main button: "Your main's macros went from 120 to 3. If that wasn't you,
  don't update: a game update may have reset them." with "Update anyway" as the quieter
  button. Needs a size or count from the core. Later, small to medium.

### 1.4 "All 5 accounts linked" sits above "Not linked (1)"

- **Where:** Home card, healthy state (screenshot `20-home-linked.png`), `t.allLinked`.
- **What happens:** "All" is contradicted by the list right under it, and the count
  includes the main, which is never "linked". A user counting four "Linked" rows reads the
  card as wrong.
- **Fix (wording):** "4 accounts linked to WoW1" (count minus the main, with the main's
  display name). One account: "1 account linked to WoW1".

### 1.5 Settings for "this version" holds two switches that apply to every version

- **Where:** Settings, the card headed by the version's icon and name (`Settings.tsx`,
  screenshot `73-settings.png`).
- **What happens:** "Also use your main's: Game settings, Chat windows" sits inside the
  card titled "Retail", but `Settings.link` is one app-wide value. Turning it on while
  Retail is selected also turns it on for Forever. Turning it on also does nothing now:
  it only applies at the next link or update, and nothing says so.
- **Fix:** move the two switches to the "Linkstone" group, or label them so: heading "For
  every game version, also copy your main's", hint under them "Applies the next time
  you link or update."

### 1.6 "Linked accounts always use..." is not true

- **Where:** Settings, `t.alwaysLinked`; the review screen's "Change" switches; accounts
  found linked by an old script.
- **What happens:** Settings says linked accounts "always use your main's addon settings,
  keybinds, macros and HUD layout". The review's "Change" lets the user switch keybinds,
  macros, HUD layout and even addon settings off. Accounts another tool linked use only
  the addon settings (nothing was copied). So the sentence is wrong for some accounts.
- **Fix:** drop "Addon settings" from the review's switches (linking without it is not
  linking; the run would make no link) and reword Settings to what is always true:
  "Linked accounts use your main's addon settings. Keybinds, macros and HUD layout are
  copied when you link or update."

### 1.7 "Is it safe?" promises that every change can be undone

- **Where:** `t.safeLines`, line four; repeated as "You can undo it from History" in the
  review footer.
- **What happens:** a change of main cannot be undone from History; an undo of anything
  older than a change of main is refused; accounts adopted from another tool have no
  "before" to go back to; copied keybinds may come back from Blizzard's servers. A user
  who relies on line four finds three exceptions later.
- **Fix (wording):** "Changes can be undone from History. A change of main is undone by
  changing it back."

### 1.8 Accounts found already linked by an old script look finished but never got keybinds or macros

- **Where:** first open on a PC set up by another tool (`40-home-found-linked.png`), the
  one-time note `t.foundLinked`.
- **What happens:** every row reads "Linked" and the card says all is well, but only the
  addon settings are shared. Linkstone never copied keybinds, macros or HUD layout, and
  because it has no copy on record it will never say "Needs update" for them. The user
  who came for "one setup everywhere" gets half of it and is told it is done.
- **Fix:** the note gains one sentence and one button: "Their keybinds, macros and HUD
  layout weren't copied. Copy them now?" with "Copy now" (an update run through the
  short confirm in 1.2). Later, small; needs the plan kind to accept adopted accounts.

### 1.9 The tips on the finished screen leave out the step that makes copies stick

- **Where:** finished screen tips (`t.tipLogIn`, `t.tipTwoAtOnce`).
- **What happens:** `RESEARCH.md` says copied keybinds and macros are kept only once
  that licence logs out normally, because the server then saves them. The tip says only
  "Log in once". A user who logs in, then alt-F4s or crashes, may find the old binds
  back and decide Linkstone does not work. The two-at-once tip tells the user what to do
  but not why, so it reads like superstition.
- **Fix (wording):**
  - "Log in on each account once, then log out normally, so the game keeps the new
    keybinds and macros."
  - "Playing two at once? The one you close last saves addon settings for all of them.
    Change settings on your main and close it last."

### 1.10 Change main undersells what happens next and has no warnings

- **Where:** Change main confirm (`t.changeMainSimple`), and its pick list.
- **What happens:** the sentence names keybinds and macros but not HUD layout, and does
  not say that nothing is copied now (Home will later ask "Update N accounts"). The pick
  list has none of the first-run warnings: no "looks like a different Battle.net login",
  no "far fewer addon settings". It is also sorted by last played while every other list
  keeps licence order.
- **Fix (wording):** "WoW3 will become your main. Every account keeps the addon settings
  it uses now. From now on, keybinds, macros and HUD layout come from WoW3, and
  Linkstone will offer to update the others." Reuse the pick screen's notes
  (`noteOtherLogin`, `noteFewerSettings`) on this list.

### 1.11 Amber dots nag for versions the user chose to leave

- **Where:** the rail (`versionDot` in `status.ts`), test versions
  (`33-home-test-versions.png`) and any version put off with "Do this later".
- **What happens:** every test realm, beta and Forever test client with two played
  accounts gets an amber dot for "Not linked yet", and so does a version the user just put
  off. A player who logs into the test realm once now has a permanent warning. The dot
  stops meaning "something needs you".
- **Fix:** no dot for `notSetUp` when the version is a test version or `firstRunState` is
  `putOff`. Tonight: interface-only.

### 1.12 The "Your main's ... changed" card cannot be dismissed

- **Where:** Home card `mainChanged`, which has only "Update N accounts".
- **What happens:** a player who wants one alt's keybinds to differ (a healer alt, a
  different keyboard layout) has an amber dot forever. Also likely, and not checked: if
  game settings are switched on, the main's `config-cache.wtf` holds "seen" flags the game
  rewrites often, so the card may come back after nearly every session (`watch.rs`
  compares by hash only). It also keeps watching a thing that was copied once and later
  switched off.
- **Fix:** a "Not now" beside Update that quietens the card until the main changes again,
  and the per-account "Keep its own keybinds" in 3.4. Verify the game-settings case on a
  real install before turning that switch on for anyone.

### 1.13 "Copy report" says "Copied" when nothing was copied (bug)

- **Where:** `CopyReport.tsx`.
- **What happens:** if `copy_report` fails, the code swallows it (`.catch(() => '')`),
  writes an empty string to the clipboard and shows "Copied". The helper then receives a
  blank paste.
- **Fix:** if the report is empty, show "Couldn't copy" (the word exists). Tonight.

### 1.14 The pick screen hides why an account is suggested

- **Where:** "Which account is your main?" (`03-pick-main.png`).
- **What happens:** the preselected account carries no reason. A user whose most played
  account is not the one they think of as "main" (they raid on WoW2) may accept the
  preselection without reading. The consequence is large: the main's addon settings win.
- **Fix:** one quiet line on the preselected card: "Suggested: most characters and played
  most recently" or "Suggested: your accounts are already linked to it". Small.

### 1.15 Smaller wording traps

- `t.programFilesNoPermission`: "usually because WoW is set to run as administrator" is a
  guess, and the more likely cause is WoW installed under Program Files. Say "This WoW
  folder is protected by Windows, which happens when WoW is installed in Program Files."
  only once it is checked (it is on the owner's to-confirm list as test 27).
- `t.previewOnly`: "Linking arrives in the next build." becomes untrue the day a build
  with changes ships to someone running an older look-only copy. "This copy of Linkstone
  can only look. It changes nothing." is true in every build.
- `thingHint.gameSettings` "Camera, nameplates, chat options" sits next to "Chat
  windows". Users will not know which holds what. "Camera, nameplates and other game
  options" avoids the overlap.
- `t.stakeBroke` "addon changes made on WoW2 aren't saved" is right and alarming, but
  the card does not say whether anything already made is lost. Add "What was saved before
  the link broke is safe."

---

## 2. Missing safety nets and honesty gaps

### 2.1 Nothing tells the user that one shared folder means one point of failure

Linking puts every alt's addon settings in one folder. A corrupt save, a bad addon update
or a patch bug like 12.1.7 now hits every account at once, where before it hit one.
Restore points only cover what Linkstone replaced at the time of the link; they do not
protect the shared folder's later state. "Back up everything now" is the answer, and it
should be offered at the moments that matter: once on the finished screen of the first
link ("Keep a spare copy of this setup somewhere else?"), and on the card after a game
update is noticed. Say plainly in "Is it safe?" that linked accounts share one copy.

### 2.2 The undo after a link shows names, not what comes back

The undo dialog says "WoW2 goes back to what it had before 8 Dec". After weeks of play,
"what it had" is weeks-old addon settings, and the main's addon changes made since are
not carried over. Add one line when the backup is older than a week: "Its addon settings
from 8 Dec come back. Changes made since then on your main aren't in them."

### 2.3 History lines do not show what each backup holds or how big it is

Only a total ("Backups use 1.3 GB on drive C:") is shown. With eight alts and weekly
updates this grows, and the user cannot tell which lines are large or whether a line still
holds anything they want. Show size per line (the contract already sends
`restorePointBytes`).

### 2.4 Waiting for the game has no end the user can see if it never closes

The run waits while WoW is open and carries on by itself. If the user leaves the window
and plays, the change happens later, in the background, at an unexpected moment (when
they close the game). Cancel exists, but nothing says "it will carry on as soon as you
close WoW, even if you have stopped watching". Add that sentence to the waiting line.

### 2.5 Recovery messages after a crash are shown once and gone

"WoW2 was put back as it was" is a dismissible banner. If the user closes it without
reading, nothing in History records the tidy-up (the contract says start-up tidying is
not listed). Add a History line for every tidy-up: "Finished an interrupted change: WoW2
was put back."

### 2.6 The look-only build reads as broken in two places

- The "Turn on" offer for update notices, and its Settings switch, answer with "This
  preview can only look. Linking arrives in the next build." `set_update_notice` answers
  `notAvailableYet` in every build, so a build with changes will say this right after a
  successful real link (`Working.tsx`, `actionOutcome`). **Bug.** Hide the offer and the
  switch until the feature exists, as History already does for "Back up everything now"
  (`BACKUP_BUILT`).
- Look-only rows say "Not checked" while the card above may say "A game update unlinked 1
  account" with a red border (`92-look-only-home.png` shows a broken card next to normal
  row statuses because the preview build is not a look-only *version*). Fine for testers;
  check the wording once real users see it.

### 2.7 "Copy report" sends text the user has never seen

The report hides personal parts (`report.rs`), but the user cannot check that before
pasting it into a public Discord. Add "Show report" beside "Copy report" so they can read
it first, and "Save as file" for people who help over email.

### 2.8 Nothing says what happens to the alts if the main is deleted or its licence lapses

A cancelled licence still has its settings folder, so links keep working; a deleted main
folder breaks every link at once. The first case needs no message. The second gets
"mainFolderMissing" today, with "Pick another main" and "Undo from History". Add to that
card: "Your other accounts can't save addon settings until this is sorted out", since it is
the worst state the app can be in.

### 2.9 Consequences of tonight's decisions

- **Combined History:** each line must carry its version's own names (a nickname is per
  version; WoW2 on Retail and WoW2 on Forever are the same licence but may have different
  nicknames). Undo, "Show in File Explorer" and "Change main" from a line must use the
  line's version, not the selected one. The storage line becomes per drive ("Backups use
  1.1 GB on drive C: and 200 MB on drive D:"). Lines for a version that is no longer
  installed (a test realm that went away) must say so, because their backups went with
  the version folder: "This version isn't installed any more, so its backups are gone."
  Default the filter to "All versions"; remember the last choice.
- **Per-account unlink:** after unlinking, set the account's `include` to false, or the
  card immediately asks "1 account isn't linked yet. Link 1 account". "Put back what it
  had before linking" needs the date and an honest warning (2.2). Adopted accounts have no
  "before"; offer only "keep a copy of what it uses now" and say why. The Details switch
  (1.1) goes. Unlinking the last linked account should leave the version calm, not amber.
- **Class colours:** the WoW class palette collides with the app's colour rules. Death
  Knight red reads as "needs fixing", Rogue yellow and Warrior tan read as the amber
  accent and "needs update", Hunter and Monk green read as success. Keep colour to the
  character name text in rows and Details only, never on status or the account title;
  lighten the darkest classes (Death Knight, Warlock, Shaman blue) to pass 4.5:1 on the
  dark surface; keep the class name available to screen readers. Never let colour be the
  only way to tell anything.
- **macOS:** every "Show in File Explorer", "drive" and "PC" goes through the platform
  words already in `en.ts`; check the new unlink and History strings do too. The
  WebView2 and Program Files messages must never appear on a Mac.
- **Back up everything now:** it should copy the whole settings folder of the version,
  including the shared addon settings, to a place the user picks, and the success line
  should name the folder and offer "Show". Also offer to restore from such a copy later
  (3.7), or the backup is only half a safety net.
- **Holding off shutdown:** give Windows a reason string ("Linkstone is finishing a
  change to WoW2"), and say on the next start what happened if shutdown won anyway.

---

## 3. Features within scope

Cost: small (an evening), medium (a few days), large (a week or more). Risk is to the
user's files.

### 3.1 A "what will my alts see" panel

- **Need:** people who play two or more accounts at once lose addon changes and do not
  know why (last save wins: each client rewrites the shared files when it logs out or
  reloads).
- **Looks like:** a "How linking works" link on the finished screen and in Help, opening
  four lines with a small two-window picture: "Linked accounts read the same addon
  settings when they log in. Each one saves them when it logs out or reloads. If two are
  open, the last one to close wins. Change settings on your main and close it last."
- **Cost:** small. **Risk:** none.

### 3.2 After a game patch: say what happened, then fix it

- **Need:** links lost after patches are the most reported problem with this setup since
  8.2.5 (Blizzard forum threads below). Players re-run batch scripts after every patch.
- **Looks like:** the card after a patch names the patch day ("A game update on 9 Dec
  unlinked 3 accounts"), and the fix run's finished screen says "Linked again. Nothing
  your accounts saved was lost" when that is true. The opt-in sign-in notice is already
  designed; ship it as designed when built.
- **Cost:** small (wording) plus what is already planned. **Risk:** none.

### 3.3 Guard against spreading a reset main

As 1.3: compare the main's files with what was last copied, by size or count, and warn
before "Update". **Cost:** small to medium (core sends a count). **Risk:** none (it only
holds a button back).

### 3.4 Per-account exceptions for copies

- **Need:** an alt with its own keybinds (a different role, a different keyboard) or its
  own HUD layout.
- **Looks like:** in Details, under "What this account uses from your main", each copied
  thing gets a small switch: "Keybinds: use your main's / keep its own". Kept-own things
  never show "Needs update".
- **Cost:** medium (a per-account `LinkSet` in preferences and plans). **Risk:** low.

### 3.5 Per-addon exceptions: be honest, offer what can work

Linking shares the whole addon settings folder; the game rewrites each addon's file whole,
so one file cannot be linked on its own (`RESEARCH.md`). Linkstone cannot share "all
addons except one". What it can offer:

- A line in Help: "Linking shares all addon settings. To keep one addon separate on an
  alt, use that addon's own profiles (most addons let each character pick a profile), or
  don't link that account."
- For an account that is not linked: "Copy one addon's settings from your main" as a
  one-time copy of that addon's saved file, backed up like any copy. Owner's call; it
  needs file names shown on screen, which the current rules avoid.
- **Cost:** small (Help line), medium (one-time copy). **Risk:** none, low.

### 3.6 Characters and realms display

- **Need:** with eight alts, "WoW6" means nothing; the characters are the identity.
- **Looks like:** keep three recent characters per row. Add realm filtering in Details for
  big accounts ("Argent Dawn (12)"), and a "Played this week" marker on rows so the user
  can tell which accounts matter right now. Class colours as decided (2.9).
- **Cost:** small. **Risk:** none.

### 3.7 A new PC, or a second PC

- **Need:** players move PCs, or play on a desktop and a laptop. Linking is per PC; the
  install's own history carries the main, so a copied game folder keeps working.
- **Looks like:** "Bring in a backup" next to "Back up everything now": pick a folder made
  by Back up everything now, see what it holds by account, choose which version and
  accounts to fill, review, run. On first open with nothing linked, a quiet "Moving from
  another PC? Bring in a backup" link.
- **Cost:** large. **Risk:** real (it replaces settings), so it must use the normal
  review, restore points and undo. Later, owner's call.

### 3.8 Test realms and betas that come and go

- **Need:** test realms appear for a few weeks before a patch, then are uninstalled.
- **Looks like:** no amber dot for test versions (1.11). When a test version is first
  found, a one-line note on its page: "Test realm found. Link it only if you play it
  often." When one disappears, History lines for it say why their backups are gone.
  "Use Retail's addons on its test realm" (in "Later") is the feature testers ask for most;
  it shares the addon files, not settings, and should stay separate from linking.
- **Cost:** small (dots and notes), medium (the test-realm addons link). **Risk:** none,
  low.

### 3.9 Keeping backups under control

- **Need:** restore points pile up inside the game folder; with weekly updates on eight
  alts they grow, and the only way to clear them today is by hand in File Explorer.
- **Looks like:** History shows size per line, and a "Tidy up backups" action lists
  backups older than three months that a newer backup covers, with their total size;
  "Move to Recycle Bin" moves them there (so Windows can still bring them back) and
  writes a History line. Never the newest backup of any account; never automatic.
- **Cost:** medium. **Risk:** real (it removes the way back for old changes), which is why
  it should go to the Recycle Bin through the OS, ask first, and keep the newest backup.
  The project bans recursive delete; a Recycle Bin move fits that rule only if it goes
  through the shell's own file operation, which needs a decision.

### 3.10 A report for whoever helps

"Copy report" exists. Add "Show report" and "Save as file" (2.7), and put the app version,
the build kind (look-only or not) and the last error at the top. **Cost:** small.
**Risk:** none.

### 3.11 A new licence added later

Already handled ("New account found: WoW5. Link it to your main?"). Two gaps: it should go
through the review (1.2), and if the new licence is on another Battle.net login the card
should say so before the button. **Cost:** small. **Risk:** low.

### 3.12 Accessibility

- **Keyboard:** pick lists support arrows; check every Expander, the Details sheet and the
  dialogs trap and return focus, and that Enter on a disabled "Link now" explains rather
  than nothing happening (it shows the footer note today: good).
- **Screen readers:** the version card has `role="status"`; the progress rows should
  announce each account's result once, not every step. Rail dots have hidden text: good.
- **Reduced motion:** handled in CSS and the linking sequence: good.
- **Contrast:** the quietest text colour (`--p-ink-3`, about 5.9:1 on the surface) passes;
  check `text-ink-3` on `bg-canvas` rows in "Not linking", and the class colours (2.9).
- **Windows High Contrast (forced colours):** no `forced-colors` rules exist. Status dots
  and the amber switch track may vanish. Add a pass. **Cost:** small. **Risk:** none.
- **Text size:** check the layout at 150% Windows scaling and with browser zoom in the
  webview.

### 3.13 Other languages later

Every string is in `en.ts`: good. Before a second language: plural and list helpers
(`plural`, `joinList`) are English-only and should move to `Intl.PluralRules` and
`Intl.ListFormat`; dates are fixed to `en-GB` in `logic/time.ts`; version names should
follow Blizzard's own localised names; the banned-words test needs a list per language;
`index.html` sets `lang="en-GB"`. Start with German and French, the largest EU WoW
audiences. **Cost:** medium per language. **Risk:** none.

---

## 4. Things to cut or simplify

- **"Tell me if a game update breaks a link"**: the finished-screen offer and the Settings
  switch, until the feature exists (2.6).
- **"Addon settings" switch on the review's "Change"**: linking without it does nothing
  the word "link" promises (1.6).
- **"Include old accounts"** in Settings: each old account can already be switched on in
  the review's "Not linking" group and in Details. One global switch that changes what
  the lists offer adds a hidden mode. Cut, or keep only if someone asks.
- **Three tips on the finished screen**: two are enough ("Log in once, then log out" and
  the two-at-once line); the "stay in step" line is the same as the Details text and the
  Update card teaches it when it first appears.
- **"1 old install hidden"** in the rail and "Show hidden versions" in Settings say the
  same thing twice; keep the rail link, and have it open the switch.
- **The look-only notice repeated**: in the look-only build the "This preview can only
  look" notice appears on the pick screen, again on the review, again under Home's card
  and in Change main. Once per session is enough after the first dismissal.

---

## 5. Top ten, ranked

| # | What | When |
|---|---|---|
| 1 | Details "Link this account" switch: stop it claiming an account is unlinked when it is still linked; hide it for linked accounts until per-account Unlink lands (1.1) | Tonight |
| 2 | Hide the update-notice offer and Settings switch until built; today a changes build answers "This preview can only look" after a real link (2.6) | Tonight |
| 3 | Card wording "All 5 accounts linked" to "4 accounts linked to WoW1" (1.4) | Tonight |
| 4 | Settings: move "Also use your main's" out of the version card, say it applies to every version and takes effect at the next link or update; reword "always use"; drop the Addon settings switch from the review (1.5, 1.6) | Tonight |
| 5 | Honest words: "Is it safe?" line four, the two finished-screen tips, the change-main sentence (1.7, 1.9, 1.10) | Tonight (new wording for the owner to review) |
| 6 | No amber dot for test versions or versions put off; "Copy report" says "Couldn't copy" when it got nothing (1.11, 1.13) | Tonight |
| 7 | Warn before "Update" when the main's keybinds, macros or HUD layout shrank or emptied, so a patch reset is not spread to every alt (1.3, 3.3) | Later, owner's call |
| 8 | Send "Link it", "Link N accounts", "Update" and "Fix now" through a review or short confirm that lists what each account loses (1.2) | Later, owner's call |
| 9 | Accounts found linked by another tool: offer to copy keybinds, macros and HUD layout, and say adoption cannot be undone from History (1.8) | Later |
| 10 | Backups under control: size per History line, then "Tidy up backups" to the Recycle Bin, never the newest (2.3, 3.9) | Later, owner's call |

Close runners-up: "Not now" on the main-changed card and per-account "keep its own
keybinds" (1.12, 3.4); the "what will my alts see" panel (3.1); a forced-colours pass
(3.12).

---

## Things that look like outright bugs

1. **Details switch off on a linked account** leaves the link on disk but the row, the
   section and the hint say it is not linked (`Details.tsx`, `logic/status.ts`
   `accountStatus`, `core.rs` `set_account_prefs`). Section 1.1.
2. **Update-notice "Turn on" and the Settings switch** answer with the look-only preview
   sentence in every build, because `set_update_notice` returns `notAvailableYet` and
   `actionOutcome` maps that to "preview" (`Working.tsx`, `Settings.tsx`). Section 2.6.
3. **"Copy report" shows "Copied" when the report failed**, after writing an empty string
   (`CopyReport.tsx`). Section 1.13.
4. **The Settings "Also use your main's" switches** are drawn inside one version's card
   but change a single app-wide value. Section 1.5.
5. **Likely, not verified:** with game settings switched on, the "main changed" check may
   fire after nearly every session, because the game rewrites "seen" flags in that file;
   and things copied once and later switched off keep being watched (`watch.rs`).
   Section 1.12.

## Sources used

- Blizzard forums, sharing addon settings between two accounts with a folder link, and
  the links disappearing: https://us.forums.blizzard.com/en/wow/t/addons-on-2-accounts/158251
- Links removed by the launcher or patches since 8.2.5:
  https://us.forums.blizzard.com/en/wow/t/folder-junctions-overwritten/307287 ,
  https://us.forums.blizzard.com/en/wow/t/why-is-wow-deleting-symlink-folders-now/311108 ,
  https://us.forums.blizzard.com/en/wow/t/8-2-5-related-launcher-breaking-directory-junctions/319178 ,
  https://us.forums.blizzard.com/en/blizzard/t/desktop-app-is-destroying-ntfs-junctions/700
- Copying settings between accounts by hand:
  https://us.forums.blizzard.com/en/wow/t/how-to-copy-settings-between-accounts-toons/1726161
- The 12.1.7 settings wipe and rollback (keybinds, Edit Mode, macros; back up the WTF
  folder): https://blizzardwatch.com/2026/12/03/wow-patch-12-1-7-talebound-ui-bug/
