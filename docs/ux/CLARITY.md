# Linkstone clarity review

Written 2026-12-09 against the mock-backed web UI (68 screenshots in `.dev/screenshots/`,
the text in `src/text/en.ts`, `docs/DESIGN.md`, `docs/DECISIONS.md`, and the running app at
`?scenario=firstRun`, `?scenario=upToDate`). Nothing here has been checked against a real
install.

Method: one reviewer, single context (the screenshots had to be read by the same reviewer
who walked the three users, so the design review and the evidence pass were not split).
The automated design detector was run over `src/` and found one issue only (the progress
bar animates `width`, `src/index.css:121`; that belongs to the motion work). Everything else
below is judgement from walking the screens as the three users.

The owner's standard is the yardstick: nothing confusing, super simple, easy to understand,
looks great. The owner's settled feedback (cleaner first open, no flags or chips on icons
when the name is beside them, "Link now" with one verb, buttons bottom right with the main
one rightmost and Back to its left, clearer characters per account) is taken as given;
where this review finds further instances of the same problems it lists them.

The users:

- **U1, the nervous friend.** Two licences, has never heard of a junction, nervous about
  game files, skims.
- **U2, the veteran.** Eight licences, 200 characters, an old home-made script that linked
  folders years ago. Impatient, wants state at a glance.
- **U3, three months later.** Has ADHD. Addons "reset" on one account after a patch. Wants
  to know what is wrong and fix it in one click.

---

## 1. The twenty most important fixes

Ordered by how much damage the problem does to trust or to finishing the task.

### 1. The account statuses contradict the card above them

- **Screens:** every look-only screen (`90-look-*`), `21`, `26`, `27`, `29`, `32`, `13`,
  `70`, `71`.
- **Problem:** the card and the rows disagree, so the user cannot tell what is true.
  - `90-look-mainFolderMissing`: red card "Your main's addon settings folder is missing",
    while the main row says **Main** and every other row says **Up to date** in green. If
    the main's folder is gone, every linked account is broken.
  - `90-look-twoMains`: "Your accounts share addon settings from two accounts, WoW1 and
    WoW3", yet WoW3's row says **Up to date** and only WoW1 says Main.
  - `90-look-cloudFolder`, `-unsupportedDrive`, `-safeMode`, `-historyDamaged`: red card
    saying Linkstone can't work here, then four green "Up to date" dots. Green says "all
    fine"; red says "stop". The user believes whichever they looked at last.
  - `26` (folder outside the game): the card is an amber, optional question with "Leave
    it", but WoW3's row says red **Needs fixing / Sharing broke**. "Broke" is false here.
  - `27` (settings reset): the main row says **Up to date** instead of **Main**; the
    others say **Needs update**, but the button says "Set up".
  - `29` (new licence): the new account says **Needs update** although it has never been
    linked. It should say it is new and not linked yet.
  - `32` (test realm "Not set up yet"): the rows say **Up to date** and **Needs update**.
    Nothing can be up to date on a version that is not set up. No row is marked Main.
  - `13` (only one account): the only account says **Up to date** rather than **Main**.
  - `70`: "WoW2 was put back as it was" (so it is not linked), yet WoW2 says **Up to date**.
  - `71`: "Linkstone was interrupted ... Close World of Warcraft so it can tidy up", while
    the card says "All 4 accounts up to date, checked just now".
- **Change:** one source of truth. The card's colour and sentence are derived from the
  worst row, and the rows never claim more than the app knows.
  - In look-only states, rows show a grey "Not checked" (no dot colour), and the card
    explains why.
  - The main row always says **Main**, in every state.
  - A version that is not set up shows rows as "Not linked yet" in grey.
  - A new licence shows "New, not linked yet".
  - An optional question (outside folder, unplugged drive) uses amber on both the card and
    the row, with the row reason matching the card ("Uses a folder outside the game").
  - While a tidy-up is pending, the card says "Waiting to finish last time's change" and
    not "All up to date".
- **Helps:** all three, U3 most (they come to find out what is wrong).

### 2. Cards that tell the user to act, with no button to act

- **Screens:** `90-look-twoMains` ("Pick one main."), `90-look-mainFolderMissing` ("Pick
  another main or bring back a backup."), `90-look-mainKeptOutside` ("Pick another main,
  or undo that setup first."), `90-look-restorePointsMoved` ("Put it back in the game
  folder"), `90-look-safeMode` and `-historyDamaged` ("until this is sorted out"),
  `90-look-cloudFolder`, `-unsupportedDrive`, `68` ("needs fixing before it can be your
  main"), `42` ("keep changing back"), `73` (run from zip), `90-look-newerHistory`.
- **Problem:** each of these is a dead end. The sentence gives an instruction and there is
  nothing to press. "Sorted out" does not say by whom or how. A skimmer reads the red icon,
  finds no button, and closes the app.
- **Change:** every card that asks for an action carries the button for it, or a short
  numbered how-to when the action is outside Linkstone.
  - twoMains: buttons "Keep WoW1" and "Keep WoW3" (the same pattern as `10`).
  - mainFolderMissing: "Pick another main" and "Bring back a backup" (opens History
    filtered to the main).
  - mainKeptOutside: "Pick another main", plus a line saying what "undo that setup" means
    ("remove the folder link your other tool made, then press Check again").
  - restorePointsMoved: "Show where it should go" (reveals the game folder) and "Check
    again".
  - safeMode and historyDamaged: "Copy report" plus one sentence on what to do with it
    ("Send it to whoever gave you Linkstone"). If there is nothing the user can do, say so:
    "Nothing you need to do now. Your game works as normal."
  - cloudFolder and unsupportedDrive: name the cause and the way out ("WoW is inside your
    OneDrive folder" / "WoW is on a USB drive formatted as exFAT"; "Move WoW to another
    folder with Battle.net's Settings > Game install, then press Check again").
  - `68`: say what is wrong with WoW4's folder and offer "Fix WoW4 first".
  - `42`: say what to do: "Log in on WoW3, change the keybinds back once, then log out
    normally" (if that is the real remedy; verify first).
  - `73`: "In File Explorer, right-click the zip, choose Extract All, then open Linkstone
    from the new folder." Add a Close button.
  - newerHistory: name the version needed and how to get it.
- **Helps:** U3 above all; U1.

### 3. The first open never says what Linkstone does or that it is safe

- **Screens:** `01` (blank), live `?scenario=firstRun` (a small "Finding WoW..." spinner,
  then straight to `02`).
- **Problem:** U1 opens a tool that will "touch game files" and the first question is "Is
  this your main?". Nothing says what a main is, what will happen to it, that the game must
  be closed, that nothing changes until they press the button, or that everything is backed
  up. The safety line only appears on the third screen, in small grey type in the footer.
- **Change:** keep the first open clean, but give the first screen one subtitle and one
  reassurance, both short:
  - Heading: "Which account do you play most?"
  - Subtitle: "Linkstone makes your other accounts use this one's addon settings,
    keybinds, macros and HUD layout."
  - Small line: "Nothing changes until you press Link now. Everything replaced is backed
    up first."
  - The spinner screen shows the app mark and "Looking for World of Warcraft..." centred,
    not a tiny line.
- **Helps:** U1 most, U2 (who wants to confirm it is not going to fight their script).

### 4. Everything that should be one verb, and isn't

- **Screens:** all.
- **Problem:** the settled decision is "Link". The interface still uses "share" in at
  least 25 strings, plus "Set up", "Fix now", "Update", "Bring back", "Undo",
  "Share your main's", "Put back", "Brought back", "Not changed". Several are the same
  action under different names (Undo = Bring back; Set up = Share = Link; Put back = Bring
  back). `DESIGN.md`'s "Words" table still bans "link"; it needs changing with the owner's
  decision or the next build will drift back.
- **Change:** one verb per action, used on the button, the heading, the progress label, the
  result and the History line:

  | Action | Button | In progress | Result / History |
  |---|---|---|---|
  | Make accounts use the main | Link now / Link 3 accounts | Linking | Linked / "Linked 3 accounts" |
  | Repair a broken one | Fix now | Fixing | Fixed / "Fixed WoW3" |
  | Re-copy changed keybinds etc. | Update 3 accounts | Updating | Updated |
  | Reverse a past change | Undo | Undoing | Undone / "Undid: Linked 3 accounts" |
  | Turn it all off | Unlink all | Unlinking | Unlinked |

  "Bring back", "Put back", "Set up", "Share" and "Not changed" disappear. The full list of
  strings is in section 3.
- **Helps:** all three.

### 5. Every row carries a number nobody needs (and that leaks the Battle.net account ID)

- **Screens:** every account list (`02`-`04`, `20`-`35`, `40`-`43`, `66`-`69`).
- **Problem:** each row shows "WoW1" and under it "123456789#1". The second line is the
  folder name, which is the user's Battle.net account number. U1 does not know what it is
  and wonders if it is a password or a code; U2 already knows it; nobody uses it to decide
  anything. It also makes screenshots people post for help reveal their account number. In
  `34` two different accounts are both "WoW1", told apart only by that number.
- **Change:** remove the folder line from all rows. Show it only in Details, under a
  "Where it lives" disclosure with a "Show in File Explorer" button. Disambiguate repeated
  licence names by group: "WoW1 (other login)". Let a nickname replace "WoW1", never the
  characters.
- **Helps:** U1 (less noise, less worry), U2 (scanning), privacy.

### 6. The colours mean different things on different screens

- **Screens:** `23`, `26`, `27`, `29`, `32`, `33`, `90-look-*`, `50`/`51`.
- **Problem:**
  - "Sharing needs a small fix" shows an amber triangle on the card and red **Needs
    fixing** on the rows (`23`).
  - Amber is at once: "Needs update" (fine, optional), warning cards, the waiting banner,
    the PTR tag colour (`--color-tag-ptr: #f0a43a` is nearly `--color-warn: #f0a13c`), and
    close to the gold primary button. A PTR version in the rail looks like it has a
    problem.
  - Red is used both for "your data is not being saved" (`22`) and for "another Linkstone
    window is open" (`90-look-otherWindow`) or "written by a newer Linkstone", which are not
    errors.
  - The rail dots have no meaning on screen: green, red, amber, hollow grey. Nothing says
    what hollow means (`30`, `32`, `33`: "not set up", "never played" and "no icon" all
    look the same).
- **Change:** four meanings, used everywhere, never for anything else:
  - Red: something is broken and is losing changes now (Needs fixing).
  - Amber: something to do when convenient (Needs update, New account, a question).
  - Green: linked and up to date.
  - Grey: not included or not linked.

  Look-only states that are not damage (another window, newer history, different Windows
  user) use a neutral info style. The PTR/BETA/ALPHA/TEST tags (if any survive) get colours
  outside that set. The rail dot gets a tooltip and an accessible name ("Retail: 1 account
  needs fixing").
- **Helps:** U2 (glance), U3 (where to click).

### 7. Waiting screens trap the user

- **Screens:** `50` (game running), `51` (Battle.net updating).
- **Problem:** no button at all. The heading says "0 of 2 accounts", which reads like a
  failure count, over an empty progress bar. U3 opened the app mid-session with the game
  running and now cannot leave without closing the window, and does not know whether
  closing it is safe.
- **Change:** add "Cancel" (bottom right). Heading: "Waiting for World of Warcraft to
  close". Body: "Nothing has changed yet. Linking starts by itself when the game is
  closed. You can cancel and come back later." Hide the progress bar until work starts.
- **Helps:** U3, U1.

### 8. Refusal screens say what is wrong but not that nothing happened, or how to fix it

- **Screens:** `54` (ransomware), `55` (space), `53` (access), `64` (space to unlink).
- **Problem:**
  - The rows under the refusal still say **Waiting** with an empty circle, as if
    something will happen.
  - "Allow Linkstone under Ransomware protection": U1 has no idea where that is.
  - "Not enough free space on drive C:" does not say how much is needed (the unlink version
    does: "needs 480 MB ... 210 MB free").
  - `53` "They may belong to another Windows user on this PC" offers "Try again", which
    will fail the same way.
- **Change:**
  - Remove the rows, or mark them "Not changed" in grey.
  - Lead with the reassurance: "Nothing was changed."
  - Ransomware: "Windows Security is blocking Linkstone. Open Windows Security > Virus &
    threat protection > Ransomware protection > Allow an app, add Linkstone, then press
    Try again." Add a button "Open Windows Security".
  - Space: "Linkstone needs 120 MB free on drive C: and there is 40 MB. Free up some space,
    then press Try again."
  - Access: replace "Try again" with "Copy report" and say who can fix it ("Sign in to
    Windows as the person who installed WoW").
- **Helps:** U1, U3.

### 9. The same account has a different name in the row and in the message

- **Screens:** `08`, `52`, `53`, `21`, `22`, `24`, `25`, `41`, `61`.
- **Problem:** rows name accounts by characters ("Kordrak, Sablethorn and 4 more"); the
  card or error names the same account "WoW2". On progress screens the WoW name is not shown
  at all, so in `52` "Couldn't change WoW2" sits under a row that never says WoW2. `08` says
  "Couldn't change this account". History says "WoW2, WoW3 and WoW4" with no characters.
- **Change:** pick one display name per account and use it everywhere: the nickname if set,
  else the first character ("Kordrak's account") or "WoW2 (Kordrak)". Put the same label in
  rows, cards, errors, Details headers and History. Never "this account".
- **Helps:** U3 (which one is broken?), U2.

### 10. Settings is one "Advanced" pile that mixes harmless, global and destructive

- **Screens:** `63`, `64`, `65`, `74`.
- **Problem:**
  - The only heading is "Advanced", so the whole page reads as dangerous.
  - App-wide items (Show hidden versions, Tell me after a game update) sit with per-version
    items ("For Retail" in tiny grey).
  - A disabled "Share addons between Retail and its test realm [Later]" row is a promise,
    not a setting.
  - "Stop sharing everything" is red and one click from "Copy report"; its warning
    ("Every other account on Retail gets its own copy of what it shares now") does not say
    the effect in player terms.
  - "Add a folder by hand / Find it myself" repeats the no-WoW screen's button text in a
    different context.
  - "Include old accounts" duplicates the per-account Include toggle without saying which
    wins.
- **Change:** two groups and a danger zone:
  - **"Retail"** (follows the rail): Also link (Game settings, Chat windows), Change main.
  - **"Linkstone"**: Tell me after a game update, Show old installs, Add a WoW folder,
    Copy report.
  - A separate, spaced **"Unlink all accounts on Retail"** row at the bottom with the
    effect: "Each account keeps a copy of the settings it uses now and stops following your
    main. Nothing is deleted." Confirmation names the version and the number of accounts.
  - Remove the "Later" row.
  - Rename "Include old accounts" to "Offer accounts not played for a year".
- **Helps:** U1 (safety), U2 (speed).

### 11. History lines don't say what changed, and Undo doesn't say what it costs

- **Screens:** `60`, `61`, `62`.
- **Problem:**
  - "Shared with 3 accounts, 8 Dec": which accounts? Which things? What time?
  - Undo is on every line, including old ones, with no hint that undoing an old change
    after newer ones might undo the newer ones' effects for those accounts.
  - The confirmation says "Brings back what WoW2, WoW3 and WoW4 had before this change"
    and the button says "Bring back": a second verb for the same act.
  - "Stored: 1.2 GB" and "Uninstalling the game removes them" are alarming without a reason
    (U1 reads "1.2 GB" as Linkstone eating their drive; "removes them" as "you could lose
    everything").
  - A version icon repeats on every row although the page header already names the
    version.
  - "Backed up everything" doesn't say where the copy went.
- **Change:**
  - Lines: "Linked WoW2, WoW3 and WoW4 · addon settings, keybinds, macros, HUD layout ·
    8 Dec, 21:14".
  - Undo confirmation: heading "Undo this change?", then per account "WoW2: goes back to its
    own addon settings and macros from 8 Dec", then "Your current setup is backed up first,
    so you can undo this too." Buttons: Cancel, Undo.
  - Show "Newer changes to these accounts will also be undone" when true.
  - "Backed up everything to D:\Backups\... (Show)".
  - Storage line: "Backups use 1.2 GB on drive C:. They stay until you delete them. If you
    uninstall WoW, they go with it: use Back up everything now to keep a copy elsewhere."
  - Drop the per-row icon when one version is shown.
- **Helps:** U1 (trust), U2.

### 12. The Details panel misreports and hides the fix

- **Screens:** `40`, `41`, `42`, `43`.
- **Problem:**
  - `41`: Needs fixing, "a game update undid sharing", yet "Shared with this account" shows
    four green dots as if all four are working.
  - There is no Fix button in Details, so U3, who clicked the broken row to fix it, must
    close the panel and find the card.
  - The Include switch at the bottom changes what happens to this account's settings with
    no explanation of on or off and no confirmation.
  - "Nickname: Shown instead of the character names" would hide the single most
    recognisable thing about the account.
  - Nickname needs a separate "Save".
  - `40`: "Not included / Different Battle.net login / Looks like a different Battle.net
    login. Only include it if it's yours." says the same thing three times.
- **Change:**
  - The status block gets the action: "Fix now" (or "Link this account") right there.
  - "Linked here" lists what is actually working now: green for working, red with "broken"
    for what isn't, grey for off.
  - Nickname: "Shown instead of WoW3", saved on blur or Enter.
  - Include becomes "Link this account" with a sentence under each state ("On: uses your
    main's setup." / "Off: keeps its own settings.").
  - One reason line, never three.
- **Helps:** U3, U2.

### 13. Two different app shells, and buttons that move

- **Screens:** `13`, `28`, `42`, `64` (top bar with History and Settings at top right, and
  a "< Back" at top left in `64`) versus the rail layout everywhere else; full-page flows
  (`02`-`12`, `50`-`55`, `66`-`69`) with no way back to Home except their own buttons.
- **Problem:** History and Settings jump from bottom left to top right depending on how
  many versions are installed. U1 (one version) and U2 (eight) see different apps, and a
  help screenshot from one does not match the other. Button order is primary-left on every
  footer (settled; instances: `02`, `03`, `04`, `05`, `07`, `08`, `09`, `10`, `11`, `12`,
  `52`, `53`, `54`, `55`, `61` inline Bring back/Cancel, `64` inline, `65` inline, `66`,
  `67`, `68`, `69`). `69` has three buttons where the third, "Cancel", is a bare text link.
- **Change:**
  - Always show the rail, even with one version. It costs one row and keeps History and
    Settings in one place.
  - Footers: right-aligned to the content column's right edge, primary rightmost, "Back" or
    "Cancel" to its left, always a real button.
  - Inline confirmations (`61`, `64`, `65`) follow the same order.
- **Helps:** all.

### 14. "Answer the question above first" when the question is off screen

- **Screen:** `09`.
- **Problem:** "Link now" is disabled and the footer says "Answer the question above
  first." The question (read-only file: Replace it / Skip) is below the fold. The visible
  amber text above is not the question. U1 scrolls up, finds nothing, and gives up.
- **Change:** footer text "1 question about WoW3 needs an answer" as a link that scrolls to
  and focuses it. Better: show questions at the top of the list, before the rows.
- **Helps:** U1, U3.

### 15. The finished screen buries the one thing to do next

- **Screens:** `07`, `11`, `08`.
- **Problem:** after the headline there are two tip lines with icons, then up to three
  notes, then the update offer card, then the list. "Log in once on each account to pick up
  keybinds and macros" is the one instruction that matters and it looks like a footnote.
  "Your main's keybinds file is empty, so it wasn't copied" (`11`) worries U1 ("is my main
  broken?"). "12 characters use their own keybinds" is a number with no consequence.
- **Change:**
  - Headline "Done. 3 accounts now use WoW1's setup."
  - One emphasised next step: "Next time you log in on each account, its keybinds and
    macros will match WoW1's."
  - Notes collapse under "2 things were left alone (details)".
  - Move the "Playing two at once?" tip to Details or help; it is not about this moment.
  - Undo becomes "Undo all" so it is clear it is not "undo the last click".
- **Helps:** U1, U3.

### 16. U3's own case: the card names WoW3; the list names Fennwick

- **Screens:** `21`, `27`, notification text.
- **Problem:** U3 arrives saying "my addons reset on my alt". `21` is good: a clear
  headline, a stake and "Fix now". But:
  - "WoW3" in the card has to be matched by eye to "Fennwick and Lunarae" in the list.
  - The stake sentence says "Changes made there won't reach your other accounts", but U3's
    worry is the opposite ("will fixing throw away what I set up since?").
  - Nothing says the fix takes seconds and is undoable.
  - `27` ("It looks like Retail's settings were reset. Your old ones are still in the game
    folder. Set up sharing again?") is the other way U3 may land here. "Retail's settings"
    is vague (game settings? addon settings? all accounts?), "still in the game folder" is
    unexplained, and "Set up" doesn't read as "fix".
- **Change:**
  - `21` card: "A game update unlinked Fennwick's account (WoW3). Its addons are using
    fresh settings, not your main's." Second line: "Fix now relinks it. Anything changed
    there since is kept in a backup." Button "Fix now".
  - `27` card: "Retail's settings folder was reset, maybe by a reinstall or a 'reset UI'
    step. Your old settings are safe in a renamed folder. Link again to use your main's
    setup on every account." Button "Fix now".
  - Also see feature 1 below: offer the update heads-up here.
- **Helps:** U3.

### 17. "Main" looks like a button, and the main can't be found when changing it

- **Screens:** `04`, `20`-`35`, `66`-`69`.
- **Problem:** "Main" is a bordered chip that looks pressable, unlike every other status
  (dot plus words). In Change main (`66`), the current main is not shown at all, so the
  user can't see what they are moving away from. "The ones your accounts use now" doesn't
  say whose.
- **Change:** "Main" uses the same status style as the others (a distinct icon is fine, not
  a bordered chip). Change main shows "Now: WoW1 (Thunderhoof)" above the choices. Options:
  "Keep the addon settings everyone uses now (from WoW1)" / "Use WoW3's own addon settings".
- **Helps:** U2, U1.

### 18. Truncated reasons overlap the folder number

- **Screens:** `23` ("A copy of your main's that no lon..." over "123456789#4"), `35`
  ("Uses a folder setting Linkstone do..." over "123456789#6"), `03` ("Thunderhoof,
  Mistweave and 12 ...").
- **Problem:** the reason is the most important text on the row and it is the part that
  gets cut, and it collides with other text.
- **Change:** removing the folder line (fix 5) frees the room. Reasons wrap to two lines
  rather than truncate. Shorten the reasons (section 3). In `03`, wrap the character line
  or show "Thunderhoof and 13 more".
- **Helps:** U2 (eight rows of reasons).

### 19. Picking another main keeps asking "Is this your main?"

- **Screens:** `03`, `10`.
- **Problem:** after "Pick another", the heading is still "Is this your main?" over a grid
  of four. There is no Back. An account with "No characters yet · Never played" can be
  picked, and the warning only comes after. `10` asks two questions at once: the heading
  "Is this your main?" and the box "Keep WoW1 as your main?", while offering "Use WoW3
  instead" without saying who WoW3 is. "Played in May" on the proposed main (it is the one
  already shared, not the one played most) is not explained.
- **Change:**
  - `03` heading "Pick your main", subtitle "Usually the account you play most." Footer:
    Back, Continue.
  - Accounts with no characters sit last and greyed, with "No characters" as the reason.
  - `10` heading "Keep WoW1 as your main?" with "Your accounts already use WoW1's addon
    settings." Buttons: "Use WoW3 (Fennwick) instead", "Keep WoW1".
- **Helps:** U1, U2.

### 20. The review screen's first sentence is the wrong way round, and every row sounds like a loss

- **Screens:** `04`, `05`, `09`.
- **Problem:**
  - "Shared with these accounts: addon settings, keybinds, macros and HUD layout." lists
    things after "accounts:", then shows accounts. Skimmers read it as a list of accounts.
  - Each row says "Its addon settings, keybinds, macros and HUD layout will be replaced by
    your main's", which to U1 reads as "will be destroyed". The backup line that answers
    that fear is in the footer, far away, in small grey.
  - "Include" under each switch is the only label, and it is under rather than beside.
  - The "Change" control (a disclosure arrow plus a word) reads like "change this sentence".
- **Change:**
  - Sentence: "Your other accounts will use WoW1's addon settings, keybinds, macros and HUD
    layout." Control: "Choose what to link".
  - Rows: "Its own addon settings and macros are backed up, then replaced." No row for
    accounts with nothing to replace beyond "Nothing to replace."
  - Footer: the backup line in normal ink next to the shield, not grey.
- **Helps:** U1.

---

## 2. Screen-by-screen notes

Each screen lists: what the user thinks it is for, what they would click, what they misread
or don't understand, what makes them hesitate, what does no work, and what is missing.

### First run

**`01` Finding WoW (blank in the screenshot; live: small "Finding WoW..." line)**
- U1: thinks the app froze or is scanning their PC ("finding" what?). Would wait or close
  it.
- Does no work: nothing. Missing: the app mark, one line of purpose.
- Fix: centred mark, "Looking for World of Warcraft on this PC...". Fix 3.

**`02` Is this your main?**
- U1: "main" is a WoW word for your main character, not your main licence, so they look
  for their main character among the names. Thunderhoof in large type suggests the
  question is about that character. "WoW1" and "123456789#1" at top right look like codes.
- U2: fine, but wants to see all accounts at once; "Pick another" is the only way.
- Misread: "Argent Dawn · Played yesterday" applies to which character? (Only the first
  one; the others may be on other realms.)
- Hesitates: nothing says what choosing does.
- Does no work: the folder number, the version header card (one version, already obvious).
- Missing: why this account was proposed ("You played it most recently and it has the most
  characters"); what main means.
- Fix: heading "Which account do you play most?", subtitle per fix 3, characters grouped
  under their realm ("Argent Dawn: Thunderhoof, Mistweave, Embervale and 11 more").

**`03` Pick another**
- See fix 19. Also: the selected card's check sits where the radio is on the others; fine.
  There is no Back. The bottom of the window is empty; the grid could show every account
  at once for U2 (eight cards fit).

**`04` / `05` Review ("Here's what will happen.")**
- U1: understands it is a confirmation. Reads "will be replaced" four times and hesitates.
  Doesn't know what "HUD layout" is (Blizzard calls it Edit Mode). Doesn't know if
  toggling Game settings is safe.
- U2: wants to know which of his accounts his old script already linked. "Already shares
  your main's addon settings" appears only in `09`.
- Misread: the switch under the "Main" chip column looks like a column of buttons; "Include"
  is small grey under the switch.
- Does no work: the folder numbers; "Retail" with the icon above the heading, given the
  heading is generic.
- Missing: the version name in the heading ("Link your Retail accounts"); the per-row
  "what's backed up"; how long it takes (seconds).
- `05` (expanded): "Game settings: Camera, nameplates, chat options" but no reason it's off
  by default. Add: "Off by default: it also holds 'seen this' flags like tutorials."
- Fix 20, fix 14.

**`06` Working**
- Clear. "1 of 3 accounts" over a bar is good. The row labels "Shared", "Sharing",
  "Waiting" become "Linked", "Linking", "Waiting".
- Missing: a line saying "Don't start WoW until this finishes" (U1 might).

**`07` Finished / `11` Finished with notes / `08` One fails**
- U1: relieved at the headline, then confused by notes in `11`.
- U3 (later): would want the update heads-up; good that it's offered.
- `08`: "3 of 4 done." headline is cold for a mostly good result; "Not changed" in red with
  an X reads like damage. Use "Linked 3 of 4 accounts. 1 couldn't be linked and was left as
  it was." Row status "Left as it was" in amber, message underneath. Fix 15.

**`09` Review with notes**
- Fix 14. "WoW2 has a stray file where its addon settings belong. It will be moved into the
  backup." U1: "stray file" sounds like a virus. Say "an unexpected file". The amber note
  "WoW3's keybinds were changed more recently than your main's" is a good catch, but it
  needs a choice: "Keep WoW3's keybinds instead" as a quick per-row skip.

**`10` Already shared main**
- Fix 19.

**`12` No WoW**
- "Couldn't find World of Warcraft on this PC." alone on a big empty screen. Missing: what
  to do. Add "If WoW is installed, press Find it myself and pick the World of Warcraft
  folder (the one with _retail_ inside)." "Look again" is fine. Footer order.

**`13` Only one account**
- Fix 1 (main shows Up to date), fix 13 (different shell). The message is good but long;
  "Bought another licence? Log in on it once, then come back." could be "Got another WoW
  account? Log in on it once, then come back."

### Home

**`20` Up to date**
- U2: likes the single green line. Wants "Check again" next to "Checked just now" (and
  that line should update: "Checked 3 hours ago").
- "All 5 accounts up to date" while six rows are shown (one Not included). Say "5 linked
  accounts up to date".
- Rows: character names in bold are good; realm plus last played is good.
- Does no work: the folder numbers; the version card header repeats the rail's selection
  with a large icon (a smaller header would bring the list up).

**`21` Patch undid sharing**
- The best card in the app: headline, stake, one button. See fix 16 for naming.

**`22` Sharing broke**
- One run-on sentence instead of the headline-plus-stake pattern of `21`. Use the same
  shape: headline "Linking broke on WoW2 (Kordrak)", line "Its addon changes aren't being
  saved until it's fixed." The stake here is worse than `21`'s ("aren't saved"), so this
  should be the most urgent-looking card, and it isn't.

**`23` Small fix**
- Fix 6 (amber card, red rows), fix 18. "Shares through another account" means nothing to
  U1 or U3; "A copy of your main's that no longer updates" is long. Proposed reasons:
  "Linked the long way round" / "Stopped following your main". Both are "small fixes", so
  the row status should be amber "Needs a quick fix", not red.

**`24` Played while off**
- Good content, but "Not now" next to "Fix now" in the card makes postponing easy without
  the stake being first. The stake is the middle sentence. Reorder: "WoW2 was played while
  unlinked, so it has its own addon settings now. Fixing uses your main's again; WoW2's own
  are backed up."
- "while sharing was off": when did the user turn it off? Probably never; it means "while
  Linkstone's link was missing". Say "while it wasn't linked".

**`25` Unplugged drive**
- "from drive E:, which isn't connected" has a colon then a comma. Say "from drive E,
  which isn't plugged in." Buttons "Not now" / "Share your main's" become "Not now" / "Use
  your main's". Row says "Sharing broke" (fix 1).

**`26` Outside folder**
- Fix 1. "shares addon settings with a folder outside this game": U2 knows this is his
  script; U1 never sees it. Offer U2 the takeover (feature 2).

**`27` Settings reset**
- Fix 16 and fix 1.

**`28` Main changed**
- "Your main's keybinds changed" + "Update 3 accounts": clear. But the shell differs
  (fix 13). Missing: when it changed and which accounts (they are amber in the list, fine).
  Consider "Update automatically" as an option for U2 (feature 4).

**`29` New licence**
- "New licence found." is the only place the word licence appears as a noun the user must
  understand; everywhere else they are "accounts". Name it: "New account found: WoW6. Link
  it to your main?" Buttons "Not now", "Link". Fix 1 for the row status. The new account is
  sorted below WoW5; keep rows in WoW number order or put new ones first, consistently.

**`30` Never played (Classic Era)**
- Good message. The rail's hollow dot is the same for "never played" and "not set up"
  (fix 6). The list area is empty; fine.

**`31` Old install hidden**
- "1 old install hidden" in tiny grey at the bottom of the rail. U2 wonders which one.
  Make it a link that opens Settings > Show old installs, or a tooltip naming the folder.

**`32` Test versions**
- Settled feedback: flags and letters on icons with names beside them. Instances still
  present: rail (P, P, B, A, T letters on icons and PTR/BETA/ALPHA/TEST chips under the
  names), card header (PTR flag on the icon and a PTR chip beside the name: twice in one
  header), `33` rail (P on Classic Era test realm plus a chip), `80` icon sheet. Remove
  every one; the names already say "test realm", "beta", "alpha", "test client".
- Fix 1 (rows on a not-set-up version). Seven versions in the rail with wrapped two-line
  names is heavy; group test versions under their parent ("Retail" with "test realm",
  "test realm 2", "beta", "alpha" indented and smaller), or hide test versions that are
  not set up behind "3 test versions".

**`33` All versions**
- "Classic Era test realm" and "Burning Crusade Anniversary" wrap to two lines; the rail
  rows become uneven. Widen the rail slightly or allow smaller type for long names.
- Classic's subtitle "Currently Mists of Pandaria" from `en.ts` doesn't appear anywhere.
  U2 plays Classic and wants to know which Classic that is. Show it in the card header.
- Titan Reforged shows a dashed diamond placeholder icon: reads as "missing" or "error".
  Use a neutral generic WoW mark.
- Amber dot on Burning Crusade Anniversary with no meaning on screen (fix 6).

**`34` Two Battle.net logins**
- "All 3 accounts up to date" over six rows (fix: "3 linked accounts up to date · 3 not
  included").
- Two "WoW1" and two "WoW2" (fix 5).
- "Older WoW login" group whose row reason says "Different Battle.net login": contradicts
  its own heading. Reason: "Old WoW login from before Battle.net".
- "THORNWICK" in capitals where the number usually sits: a login name, shouting. Hide it
  (fix 5).
- U1 with a family member's account on the PC: good that it starts Not included; the
  heading "Another Battle.net login" could say whose ("Another Battle.net login on this
  PC").

**`35` Other tools**
- Four Not included rows with four reasons, two truncated (fix 18). "Set up by another
  tool" and "Managed by another program" sound identical to everyone. U2 wants Linkstone to
  take over his script's setup (feature 2). Merge to one reason, "Linked by another tool",
  with the detail in Details.

**`40`-`43` Details**
- Fix 12. `42` "Needs update" with "keybinds keep changing back ... saved on Blizzard's
  servers": U3 reads "Blizzard is undoing it, nothing I can do". Give the step. `43` "This
  account's whole folder is shared with another account by another tool. Linkstone leaves
  it alone." Then the switch is disabled with no reason next to it. Say why under the
  switch.

### Waiting, failing and refusing

**`50` / `51`**: fix 7.
**`52` file in use, CurseForge**: good, specific. "Close CurseForge" should be followed
by "then press Try again" (it is), but the row is named by characters and the message by
WoW2 (fix 9). Footer has "Done" and "Undo": what would Undo undo, the one that succeeded?
Say "Undo the 1 linked".
**`53` access**: fix 8. "0 of 1 done." is bleak; say "WoW3 couldn't be linked. Nothing was
changed."
**`54` / `55`**: fix 8. Footer "Try again" / "Back": Back goes where? Say "Cancel".

### History

**`60`-`62`**: fix 11. `62`: "This backup is missing. It may have been moved or deleted, so
this change can't be undone from here." is clear, but in amber, which suggests action, and
there is none. Grey is right. "Made by another tool" section: "Found 3 older backups ...
Linkstone leaves them where they are." U2 wants to see where ("Show"), and maybe restore
one (feature 2).
- "Back up everything now" is the most prominent control on the page (top right,
  outlined) and competes with Undo. It is a rare action; move it under the storage line.

### Settings

**`63`, `65`, `74`**: fix 10. `65` "Change main" asks for confirmation inline, then opens a
full page that asks again with another "Change main" button: two confirmations for one
action, the first of which explains nothing specific. Drop the inline warning; the full
page is the confirmation. `74` (Mac): the "Mac: preview, not tested with the game" line is
not visible in the screenshot; it should be at the top of Settings and on the first-run
screen, not the bottom.
**`64`**: the unlink-everything warning area shows only the space error, not what unlinking
does. Show both.

### Change main

**`66`-`69`**: fix 17. `68`: dead end (fix 2). `69`: "Your main's addon settings are
missing. Use WoW3's own, or bring back a backup?" with buttons "WoW3's own", "Bring back",
and a text "Cancel". The primary button "WoW3's own" isn't a verb. Use "Use WoW3's
settings", "Undo from History", "Cancel". Also: the selected card in `69` is the only way
to know WoW3 is meant; if the user picks another card the sentence must update.

### Notices

**`70` interrupted**: two notices, each starting "Linkstone was interrupted last time".
Merge: "Last time Linkstone was closed partway through. It has tidied up: WoW2 was left as
it was before, WoW3 was finished." One Dismiss. The "Dismiss" links are indented under the
icon column and low-contrast; make them a button aligned right.
**`71`**: fix 1. Amber clock banner over a green card: which is true?
**`72` preferences**: "Linkstone can't save its preferences on this PC. Everything else
still works." U1: "preferences" which? Say "Linkstone can't save your choices (like
nicknames) on this PC, so you may be asked again next time. Linking still works."
**`73` run from zip**: fix 2.

### Look-only states (`90-look-*`)

All share fix 1 (green rows under a red card) and fix 2 (no button). Specific:
- `otherWindow`: bold body text, unlike every other card; red for a non-problem. "Linkstone
  is already open in another window. Use that one, or close it and press Check again."
- `otherWindowsUser`: "running as a different Windows user" is developer language for "Run
  as administrator". Say: "Linkstone was opened with Run as administrator (or as another
  Windows user). Close it and open it normally to make changes."
- `programFiles`: "If you always run WoW as administrator, that's why." doesn't say what to
  do. Add: "Open Linkstone normally and press Check again. If this keeps happening, copy
  the report and send it to whoever helps you."
- `movedByAnotherTool`: "moved to another place by another tool. Linkstone can't work
  there yet." "Yet" promises something. Say: "Retail's WTF folder was moved by another
  tool. Linkstone only works when it's in the game folder." (WTF is the one folder name U2
  knows; U1 never reaches this.)
- `newerHistory`: "This history was written by a newer Linkstone." U1: "what history?" Say
  "A newer version of Linkstone was used on this PC. Update Linkstone to make changes."
- `restorePointsMoved`: "backup folder ... has been moved. Put it back in the game folder."
  Where was it? Where is it now? Say "Linkstone's backup folder (Linkstone, inside the
  Retail folder) is missing." with "Show the Retail folder".

### Visual hierarchy, density and consistency

- **Hierarchy:** the version card's header (40 px icon, 20 px name, divider) takes as much
  height as the message; the message is what matters. Make the header slimmer or put the
  version name in the message's line. The status message in look-only cards is body weight
  on some (`90-look-cloudFolder`) and bold on others (`otherWindow`, `unsupportedDrive`).
- **Density:** rows are well spaced (55 px) and readable. With 8 accounts plus groups (U2)
  the list still fits; with test versions the rail does not (fix in `32`).
- **Type sizes:** four sizes are in play on rows (14 medium, 13, 12 medium, 12) plus 12 px
  grey hints in Settings. The 12 px `ink-3` (#8390a6 on #121a26) is the folder line and the
  setting hints: legible but faint; fine once the folder line goes.
- **Alignment:** footers left-aligned to the content column (settled to move right);
  inline confirmations left-aligned within cards; Details panel buttons right-aligned. Pick
  right everywhere.
- **Spacing:** the first-run column starts at 88 px from the top, Home cards at 24 px,
  History title at 28 px: three different top margins.
- **Status colours:** fix 6.
- **Icons:** the alert icon on cards is a stop-sign octagon for red, a triangle for amber,
  a dashed circle for "not set up", a clock for waiting. Fine, but the octagon reads as
  "stop" even for "another window is open".

### Is the status system understandable without a legend?

Partly. "Up to date" and "Not included" are self-explanatory. "Main" is clear once the user
knows what main means (fix 3). The two that fail:
- **"Needs update"**: sounds like the account needs a game update, or that Linkstone
  needs updating. Proposed: "Main changed: update", or simply "Out of date".
- **"Needs fixing"** covers both "losing changes now" and "slightly odd but harmless"
  (fix 6 and `23`). Split: "Broken" (red, losing changes) and "Needs a quick fix" (amber).

The reasons under them are the real problem: eleven reasons, several of which are
technical ("Shares through another account", "A copy of your main's that no longer
updates", "Uses a folder setting Linkstone doesn't support", "Managed by another program",
"Set up by another tool"). Section 3 gives plain replacements. With those, no legend is
needed.

### Are History and Undo understandable and trustworthy?

Understandable at a glance, not yet trustworthy:
- No times, no account names, no list of things (fix 11).
- Two verbs for one act (Undo, Bring back).
- "Uninstalling the game removes them" undermines the "everything is backed up" promise
  made on the review screen.
- No way to see a backup's contents or location (feature 6).
- No message after an undo completes (what is now in effect?).

### Does Settings hold anything a normal user should never see, or anything too easy to press?

- "Show hidden versions", "Add a folder by hand", "Include old accounts": rarely needed but
  harmless; fine under a "More" group.
- "Share addons between Retail and its test realm [Later]": remove.
- "Stop sharing everything": too easy. It is a red outlined button in the same column as
  "Copy report", with no space between them. Fix 10.
- "Copy report": copies to the clipboard silently? Say what it contains ("folder names,
  statuses and the last 20 changes; no passwords") so U1 isn't nervous about pasting it.

### Developer leaking through

- The folder number on every row (fix 5) and "THORNWICK".
- "Older WoW login", "Battle.net login" groupings: correct but internal; acceptable with
  the plain reasons.
- "Different Windows user" (it means Run as administrator).
- "history file", "newer history", "restore points" (in DESIGN, not seen on screen, good).
- "HUD layout" (the game calls it Edit Mode; show "HUD layout (Edit Mode)" once in the
  "Choose what to link" panel).
- The mock scenario chip at the bottom right of the live preview ("upToDate") must not
  ship; nor `80-icons` as a reachable screen. `DECISIONS.md` already notes the production
  build still contains the mock backend.

---

## 3. Text review

"Problem" is what a skimming user would misread. Where the change is only share to link, the
row says so. Strings come from `src/text/en.ts`.

| Current text | Problem | Proposed text |
|---|---|---|
| Finding WoW… | Abbreviation and vague verb on the very first screen | Looking for World of Warcraft… |
| Couldn't find World of Warcraft on this PC. | No next step | Couldn't find World of Warcraft on this PC. If it's installed, press Find it myself and pick its folder. |
| That folder doesn't hold World of Warcraft. Pick the folder WoW is installed in. | "Hold" is odd; doesn't say what the right one looks like | That isn't the World of Warcraft folder. Pick the folder that has _retail_ (or _classic_) inside. |
| Is this your main? | "Main" means main character to players | Which account do you play most? |
| Yes, continue | Fine | Yes, use this one |
| Pick another | Fine; heading after it must change | Pick another |
| This account has no characters and almost no addon settings. Most people pick the account they play most. Use it anyway? | Long; the reason is in the middle | This account has no characters yet. Most people pick the one they play most. Use it anyway? |
| Your accounts already share WoW1's addon settings. Keep WoW1 as your main? | "Share"; second question on a screen that already asks one | Your accounts already use WoW1's addon settings. Keep WoW1 as your main? (as the heading) |
| Use WoW3 instead | Who is WoW3? | Use WoW3 (Fennwick) instead |
| Here's what will happen. | Generic; doesn't name the version | Link your Retail accounts |
| Shared with these accounts: addon settings, keybinds, macros and HUD layout. | Reads as a list of accounts; "share" | Your other accounts will use WoW1's addon settings, keybinds, macros and HUD layout. |
| Change | Reads as "change this sentence" | Choose what to link |
| Everything replaced is backed up first. Undo any time from History. | Good; too faint where shown | Keep; show in normal ink |
| Share now | Settled | Link now |
| Back | Fine | Back |
| Forever: set up later | Reads as an instruction to the user, or a postponed task | Forever: link it after this |
| Include | Label under the switch; unclear what is included in what | Link (beside the switch) |
| Nothing to replace | Fine | Nothing to replace |
| Its addon settings and macros will be replaced by your main's | Sounds like loss | Its own addon settings and macros are backed up, then replaced by WoW1's |
| Your Battle.net login | Fine | Your Battle.net login |
| Another Battle.net login | Whose? | Another Battle.net login on this PC |
| Older WoW login | Unclear | Old WoW login (before Battle.net) |
| Already shares your main's addon settings. | "Share" | Already uses WoW1's addon settings. |
| Looks like a different Battle.net login. Only include it if it's yours. | Fine; "include" becomes "link" | On another Battle.net login. Only link it if it's yours. |
| WoW2 has a stray file where its addon settings belong. It will be moved into the backup. | "Stray file" sounds like malware | WoW2 has an unexpected file where its addon settings go. It will be moved into the backup. |
| WoW3's keybinds were changed more recently than your main's. They'll be replaced and kept in the backup. | No choice offered | WoW3's keybinds are newer than WoW1's. They'll be backed up, then replaced. (+ "Keep WoW3's keybinds") |
| WoW3's keybinds file is locked (read-only). Replace it anyway? | "Read-only" is jargon in brackets | WoW3's keybinds file is set to read-only, which usually means you locked it on purpose. Replace it anyway? |
| Will be replaced / Will be left as it is | Fine | Keep |
| Answer the question above first. | Question may be off screen | 1 question about WoW3 needs an answer (scrolls to it) |
| Waiting / Saving a backup / Sharing / Checking / Shared | "Sharing", "Shared" | Waiting / Backing up / Linking / Checking / Linked |
| Bringing back / Brought back | Second verb for undo | Undoing / Undone |
| Not changed | Red X plus "not changed" is alarming and vague | Left as it was |
| 1 of 3 accounts | Fine as progress; bleak as a waiting heading | Keep for progress; waiting uses "Waiting for World of Warcraft to close" |
| All set. 4 accounts now share your main's setup. | "Share" | Done. 4 accounts now use WoW1's setup. |
| 3 of 4 done. | Cold; doesn't say what happened to the fourth | Linked 3 of 4. One couldn't be linked and was left as it was. |
| Log in once on each account to pick up keybinds and macros. | Sounds like a chore; is the important line | Next time you log in on each account, its keybinds and macros will match WoW1's. |
| Playing on two at once? Change addon settings on your main and close it last. | Not about this moment | Move to help or Details |
| Your main has no saved macros yet, so other accounts' macros were left as they are. | Fine | Keep (collapsed under notes) |
| Your main's keybinds file is empty, so it wasn't copied. | Sounds like the main is broken | WoW1 has no saved keybinds yet, so other accounts kept theirs. |
| 12 characters use their own keybinds, so those weren't changed. | Number without consequence | 12 characters have their own keybinds set in game, so those weren't changed. |
| WoW3's old keybinds are back. If you've logged in on WoW3 since sharing, the game may bring the shared ones back from Blizzard's servers. | Long; "sharing"; no step | WoW3's old keybinds are back. If they change again next login, that's Blizzard's saved copy: set them once in game. |
| Want a heads-up if a game update undoes sharing? Linkstone can check when you sign in to Windows. | "Sharing" | Want a heads-up when a game update unlinks an account? Linkstone can check each time you sign in to Windows. |
| Turn on / No thanks | Fine | Keep |
| Turned on. You can change this in Settings. | Fine | Keep |
| Done / Undo (finished) | "Undo" is ambiguous after a batch | Undo all / Done (primary rightmost) |
| Copy report | What's in it? | Copy report (hint: "A summary for whoever helps you. No passwords.") |
| Couldn't change WoW2: CurseForge has one of its files open. Close CurseForge and try again. | Good; name mismatch with row | Couldn't link WoW2 (Kordrak): CurseForge has one of its files open. Close CurseForge, then press Try again. |
| Couldn't change this account: a file was in use. Close anything that has it open and try again. A folder window or a command window open inside WoW's folder can also cause this. | "This account"; "command window" is developer-speak | Couldn't link WoW3 (Fennwick): something has one of its files open. Close your addon manager and any File Explorer windows in the WoW folder, then press Try again. |
| Windows won't let Linkstone change WoW2's settings. They may belong to another Windows user on this PC. | "Try again" won't help | Windows won't let Linkstone change WoW2's files. They may belong to another Windows user. Sign in as the person who installed WoW, or copy the report. |
| Windows won't let Linkstone change files in this WoW folder. If you always run WoW as administrator, that's why. | No step | Windows won't let Linkstone change this WoW folder, usually because WoW was set to run as administrator. Copy the report and send it to whoever helps you. |
| Windows security blocked Linkstone from changing your WoW folder. Allow Linkstone under Ransomware protection, then try again. | Where is that? | Windows Security blocked Linkstone. Nothing was changed. Open Windows Security > Virus & threat protection > Ransomware protection > Allow an app, add Linkstone, then press Try again. |
| Not enough free space on drive C: to do this safely. Free up some space and try again. | How much? | Not enough space on drive C:. Linkstone needs 120 MB and there is 40 MB. Nothing was changed. |
| Giving 4 accounts their own copy needs 480 MB. Drive C: has 210 MB free. | Doesn't say this blocks unlinking | Unlinking needs 480 MB free on drive C: (each account gets its own copy). There is 210 MB. Nothing was changed. |
| Linkstone is still finishing something. Try again in a moment. | Fine | Keep |
| Couldn't change WoW2. It was put back as it was. | "Put back" verb; no reason | Couldn't link WoW2. It was left as it was. Press Try again, or copy the report. |
| Close World of Warcraft (Retail) to continue. This carries on by itself once it's closed. | Good; needs "nothing has changed" and a way out | Close World of Warcraft (Retail) to continue. Nothing has changed yet; this starts by itself once it's closed. [Cancel] |
| Battle.net is updating Retail. This carries on when it finishes. | Same | Battle.net is updating Retail. Nothing has changed yet; this starts by itself when the update finishes. [Cancel] |
| All 4 accounts up to date | Counts only linked; list shows more | 4 linked accounts up to date |
| Checked just now / Checked … | No way to recheck | Checked just now · Check again |
| A game update undid sharing on 1 account | "Sharing"; which one? | A game update unlinked WoW3 (Fennwick) |
| Sharing needs a small fix on 2 accounts | "Sharing" | 2 accounts need a quick fix |
| Fix now | Good | Fix now |
| Your main's keybinds changed | Fine | WoW1's keybinds changed |
| Update 3 accounts | Good | Update 3 accounts |
| New licence found. Share your main's setup with it? | New noun "licence"; which? | New account found: WoW6. Link it to WoW1's setup? |
| Share | Settled | Link |
| Not now | Fine | Not now |
| Not set up yet / Set up | "Set up" is a fourth verb for linking | Not linked yet / Link accounts |
| It looks like Retail's settings were reset. Your old ones are still in the game folder. Set up sharing again? | Vague on what reset; "Set up" | Retail's settings folder was reset. Your old settings are safe in a renamed folder. Link your accounts again? [Fix now] |
| Not played on this PC yet. Play it once, then come back. | Good | Keep |
| Only one account found for Retail. Nothing to share yet. Bought another licence? Log in on it once, then come back. | "Share", "licence" | Only one account found for Retail, so there's nothing to link yet. Got another WoW account? Log in on it once, then come back. |
| X accounts aren't sharing your main's setup yet | "Sharing" | X accounts aren't linked yet |
| Until it's fixed, addon changes made on WoW2 aren't saved. | Good, the clearest stake | Keep |
| Until it's fixed, WoW3 uses its own addon settings, not your main's. Changes made there won't reach your other accounts. | Answers the wrong worry for U3 | Until it's fixed, WoW3 uses fresh addon settings, not WoW1's. Fixing keeps a backup of anything changed there. |
| Sharing broke on WoW2. The folder it used has moved or gone. Until it's fixed, addon changes made on WoW2 aren't saved. | Run-on; "sharing" | Headline: Linking broke on WoW2 (Kordrak). Line: Its addon changes aren't being saved until it's fixed. |
| WoW2 was played while sharing was off, so it saved its own addon settings. Fixing replaces them with your main's. WoW2's are kept and can be brought back. | "Sharing was off" implies the user turned it off | WoW2 was played while unlinked, so it now has its own addon settings. Fixing uses WoW1's again; WoW2's own are backed up. |
| WoW2 shared addon settings from drive E:, which isn't connected. Share your main's instead? | Punctuation; "share" | WoW2 used addon settings from drive E, which isn't plugged in. Use WoW1's instead? |
| WoW2 shares addon settings with a folder outside this game. Share your main's instead? | "This game"; share | WoW2 uses addon settings from a folder outside the WoW folder (maybe from an old script). Use WoW1's instead? |
| Share your main's / Leave it | Share | Use WoW1's / Leave it |
| Linkstone was interrupted last time and couldn't tidy up Retail on its own. Nothing will change until this is sorted out. | "Sorted out" by whom? | Linkstone was closed partway through a change last time and couldn't finish tidying up Retail. Your game still works. Copy the report and send it to whoever helps you. |
| Linkstone is running as a different Windows user. Close it and open it normally to make changes. | Means "Run as administrator" | Linkstone was opened as administrator or as another Windows user. Close it and open it normally to make changes. |
| Retail's settings have been moved to another place by another tool. Linkstone can't work there yet. | "Yet" | Another tool moved Retail's WTF folder somewhere else. Linkstone only works with it inside the game folder. |
| Linkstone's backup folder for Retail has been moved. Put it back in the game folder to make changes. | Where? | Linkstone's backup folder for Retail is missing from the Retail folder. Put it back to make changes. [Show the Retail folder] |
| Linkstone is already working on Retail in another window. | Not an error | Linkstone is already open in another window. Use that one, or close it and press Check again. |
| Linkstone's history file is damaged. Your settings are fine. Nothing will change until this is sorted out. | "Sorted out" | Linkstone's record of past changes is damaged. Your settings and game are fine. Copy the report and send it to whoever helps you. |
| This history was written by a newer Linkstone. Update Linkstone to make changes. | "History" | A newer version of Linkstone was used here. Update Linkstone to make changes. |
| Your main's addon settings are kept in a folder outside the game, set up by another tool. Linkstone can't share them safely. Pick another main, or undo that setup first. | "Undo that setup" how? | WoW1's addon settings live outside the WoW folder (set up by another tool), so Linkstone can't link them safely. Pick another main, or remove that tool's link first. [Pick another main] |
| Your main's addon settings folder is missing. Pick another main or bring back a backup. | No buttons | WoW1's addon settings are missing. [Pick another main] [Undo from History] |
| Your accounts share addon settings from two accounts, WoW1 and WoW3. Pick one main. The other's settings are kept and can be brought back. | No buttons | Your accounts follow two different mains, WoW1 and WoW3. Which one should they all use? [Keep WoW1] [Keep WoW3]. The other's settings are backed up. |
| Can't share settings here: WoW is on a drive that doesn't allow it. | Which drive, why, what to do | Can't link here: WoW is on a drive that doesn't support links (a USB or network drive). Move WoW to your main drive with Battle.net, then press Check again. |
| Can't share settings here: WoW is in a folder that a cloud service keeps copies of. | Which service, what to do | Can't link here: WoW is inside a OneDrive (or other cloud) folder. Move WoW out of it with Battle.net, then press Check again. |
| Linkstone was interrupted last time. Close World of Warcraft (Retail) so it can tidy up. | Fine | Keep; card below must not say "All up to date" |
| Linkstone was interrupted last time. WoW2 was put back as it was. / …WoW3's sharing was finished. | Two notices, two verbs | Last time Linkstone was closed partway through. WoW2 was left as it was; WoW3 was linked. (one notice) |
| Linkstone can't save its preferences on this PC. Everything else still works. | "Preferences"? | Linkstone can't save your choices (like nicknames) on this PC. Linking still works. |
| Unzip Linkstone first, then open it from there. | How? No button | Linkstone is still inside its zip file. Right-click the zip, choose Extract All, then open Linkstone from the new folder. [Close] |
| A game update undid sharing on Retail. Open Linkstone to fix it. | Which account? | A game update unlinked an account on Retail. Open Linkstone to fix it in one click. |
| Dismiss | Fine | OK |
| Main / Up to date / Needs update / Needs fixing / Not included | "Needs update" reads as a game update; "Needs fixing" covers two severities | Main / Up to date / Out of date / Broken (red) or Needs a quick fix (amber) / Not linked |
| You turned it off | Fine | Keep |
| Different Battle.net login | Fine; wrong for the "Older WoW login" group | Keep; old logins say "Old WoW login" |
| Not played for over a year | Fine | Keep |
| Set up by another tool / Managed by another program | Indistinguishable | Linked by another tool / Handled by another program (detail in Details) |
| Uses a folder setting Linkstone doesn't support | Too long, vague | Unusual folder setup |
| Sharing broke | "Sharing" | Link broken |
| A game update undid sharing | "Sharing" | Unlinked by a game update |
| Played while sharing was off | Implies the user turned it off | Played while unlinked |
| A copy of your main's that no longer updates | Too long; unclear | Stopped following WoW1 |
| Shares through another account | Meaningless to players | Linked the long way round |
| 1 old install hidden | Which? | 1 old install hidden (show) |
| No characters yet / Never played | Fine | Keep |
| Shared with this account / Nothing shared yet | "Shared" | Linked here / Nothing linked yet |
| Nickname / Shown instead of the character names | Hides the best identifier | Nickname / Shown instead of "WoW3" |
| Save (nickname) | Extra step | Remove; save on Enter or leaving the field |
| Your main. Other accounts share its setup. | "Share" | Your main. Other accounts use its setup. |
| This account has its own addon settings. Your main's will replace them. Theirs are kept and can be brought back. | "Theirs" vs "its"; "brought back" | This account has its own addon settings. Linking backs them up, then uses WoW1's. |
| WoW3's keybinds keep changing back. They may be saved on Blizzard's servers for that licence. | No step | WoW3's keybinds keep changing back, probably from Blizzard's saved copy. Log in on WoW3, set them once, log out normally. |
| Its addon settings are a copy of your main's that no longer updates. | Long | It has an old copy of WoW1's addon settings that no longer updates. |
| This account's whole folder is shared with another account by another tool. Linkstone leaves it alone. | Fine; needs what to do | Another tool links this whole account to another one. Linkstone leaves it alone. Remove that tool's link if you want Linkstone to manage it. |
| Shared with N accounts / Fixed sharing on N accounts / Updated … / Changed main / Stopped sharing on … / Backed up everything / Brought back … | Verbs mixed; no names or time | Linked WoW2, WoW3 and WoW4 / Fixed WoW3 / Updated keybinds on WoW2 and WoW3 / Changed main to WoW3 / Unlinked 4 accounts / Backed up everything to … / Undid "Linked 3 accounts" (each with time) |
| Brings back what WoW2, WoW3 and WoW4 had before this change. | "Brings back" | Undo this change? WoW2, WoW3 and WoW4 go back to what they had before 8 Dec, 21:14. |
| Now: / WoW2 shares your main's setup | "Shares" | Right now: WoW2 uses WoW1's setup |
| A copy of how things are now is kept first, so this can be undone too. | Good | Your current setup is backed up first, so you can undo this too. |
| Bring back | Second verb | Undo |
| This backup is missing. It may have been moved or deleted, so this change can't be undone from here. | Fine; in amber | Keep; grey |
| Part of this backup is missing (12 of 493 files). Bring back what's there? | Files are counted here only; "bring back" | Part of this backup is missing. Undo with what's left? (12 of 493 files are gone.) |
| Bring back what's there | Verb | Undo with what's left |
| Found 3 older backups of addon settings made by another tool. Linkstone leaves them where they are. | Where? | 3 older backups from another tool are in the Retail folder. Linkstone leaves them alone. [Show] |
| Backups are kept inside the game folder. Uninstalling the game removes them. | Alarming, no remedy | Backups stay in the Retail folder until you delete them. Uninstalling WoW deletes them too, so use Back up everything now to keep a copy elsewhere. |
| Stored: 1.2 GB | Number without context | Backups use 1.2 GB on drive C: |
| No changes yet. Every change Linkstone makes will be listed here. | Good | Keep |
| Advanced | Makes everything look dangerous | Retail / Linkstone / (danger zone) |
| Also share | "Share" | Also link |
| Share addons between Retail and its test realm [Later] | A promise, not a setting | Remove |
| Add a folder by hand / For a copy of WoW that wasn't found / Find it myself | Fine; button repeats no-WoW wording | Add a WoW folder / For a copy Linkstone didn't find / Add folder |
| Show hidden versions / Old installs that Battle.net no longer manages | "Versions" vs "installs" | Show old installs / Copies of WoW that Battle.net no longer updates |
| Include old accounts / Accounts not played for over a year | Unclear relation to per-account switch | Offer old accounts / Accounts not played for a year start unlinked; turn on to offer them |
| Tell me after a game update / Checks when you sign in to Windows | Fine | Tell me when a game update unlinks an account / Checks each time you sign in to Windows |
| Change main / For Retail | Fine | Change main (under "Retail") |
| Stop sharing everything / For Retail | "Share"; scope buried | Unlink all accounts on Retail |
| Every other account on Retail gets its own copy of what it shares now. Your main keeps its own. | Abstract | Each account keeps a copy of the settings it uses now and stops following WoW1. Nothing is deleted. |
| Pick a new main for Retail. Everything replaced is backed up first, and you can undo it from History. | Redundant second confirmation | Remove (the Change main page is the confirmation) |
| Pick the new main | Doesn't show the current one | Change Retail's main (Now: WoW1, Thunderhoof) |
| WoW3 will become your main. Everyone keeps the same addon settings. Keybinds and macros will come from WoW3 from now on. | "Everyone" | WoW3 becomes your main. Addon settings stay as they are. Keybinds and macros will come from WoW3 from now on. |
| WoW3 has its own addon settings. Which should everyone use? | "Everyone" | WoW3 has its own addon settings. Which should all accounts use? |
| The ones your accounts use now | Whose? | The ones they use now (from WoW1) |
| WoW3's own | Fine | WoW3's own |
| The other set is kept and can be brought back. | "Brought back" | The other set is backed up. |
| WoW4's addon settings folder needs fixing before it can be your main. | How? | WoW4 has no addon settings yet (or its folder is broken). Play WoW4 once, or pick another account. |
| Your main's addon settings are missing. Use WoW3's own, or bring back a backup? | Buttons aren't verbs | WoW1's addon settings are missing. [Use WoW3's settings] [Undo from History] [Cancel] |
| Change main (button) | Fine | Change main |
| WoW3 is now your main. | Fine | Keep |
| Mac: preview, not tested with the game | Fine; must be visible | Keep, at the top of Settings and on first run |

---

## 4. Features

### To add (inside the product's purpose)

1. **The heads-up, offered where it is needed (U3).** "Tell me after a game update" is
   offered once, on the first finished screen, when U1 has no reason to want it. Offer it
   again on the card after fixing a patch break: "This happened after a game update. Want
   a heads-up next time?" Also consider (owner decision already open) checking when
   Linkstone is opened from the notification, so the card is already there.
2. **Take over another tool's setup (U2).** His script's links show as "Set up by another
   tool / Linkstone leaves it alone" or "Shares addon settings with a folder outside this
   game". He wants one button: "Let Linkstone manage this", which backs up, removes the old
   link through the same safe path, and links to the main. Without it, the users most
   likely to try Linkstone first (people who already did this by hand) hit a wall.
3. **All versions at a glance (U2).** With eight licences across Retail, Classic and
   Forever, the rail dots are the only overview. An "All versions" Home (one line per
   version: "Retail: 7 of 8 up to date · 1 broken [Fix]") would let him fix everything
   from one screen. Pair with **Fix all** when several versions need fixing.
4. **Check again (U2, U3).** A small "Check again" beside "Checked just now", and the time
   updating. Look-only cards also need it (fix 2).
5. **Fix from Details (U3).** The broken account's panel gets its own "Fix now" (fix 12).
6. **Show a backup (U1).** "Show in File Explorer" on History lines and the storage line.
   U1 trusts what they can see; it also makes "How to put this back.txt" discoverable.
7. **A one-line "what changed" after undo (U1).** "Undone. WoW2 uses its own settings
   again."
8. **Keyboard (U2).** Enter presses the primary button, Esc cancels or closes Details,
   arrows move between accounts.
9. **A sort order that stays put (U2).** Rows in WoW number order everywhere, new accounts
   at the end marked "New", never re-sorted by status. (In `29`, WoW4 moved below WoW5.)
10. **Character list per account in Details (U2).** The owner wants characters shown
    clearly without overwhelming; the row is the wrong place for 30 characters. Details is
    the right place: grouped by realm (Retail-style) or playstyle (Forever), sorted by last
    played, with "Show all 30".
11. **"Which Classic is this?" (U2).** The subtitle that already exists in `en.ts`
    ("Currently Mists of Pandaria") is never shown. Show it in the version card header.
12. **A plain "Is it safe?" panel, one click away (U1).** Four lines: Linkstone only
    changes the WTF folder; never while WoW is running; everything replaced is backed up;
    Undo works for every change. Reachable from the first screen and Settings. This is
    not a manual: four lines, no more.

### To remove (nobody would miss them)

1. The folder number line on every row (fix 5).
2. The "Share addons between Retail and its test realm [Later]" row.
3. The inline "Change main" warning in Settings (the page that follows is the
   confirmation).
4. The per-row version icon in History when only one version is shown.
5. The separate nickname "Save" button.
6. The "Playing on two at once?" tip on the finished screen (move to Details or help).
7. The second, duplicate "Linkstone was interrupted last time" notice (merge into one).
8. Every on-icon flag and letter, and the chips beside names (settled; instances in
   section 2, `32`).
9. The mock scenario chip and the icon sheet (`80`) from any build users see.

---

## 5. Where the owner's own feedback may not fit these users

Recorded for the owner's decision; none of it reverses a settled point unasked.

- **"Link" is the right verb, but it collides with Battle.net's own "link".** In Blizzard's
  world, "link" means attaching a WoW licence to a Battle.net account, or linking an
  authenticator. U1 may read "Link now" as doing something to their Blizzard account. Pair
  the verb with its object on every button and heading ("Link 3 accounts", "Link your
  Retail accounts") and keep the first-screen subtitle that says what is linked (addon
  settings, keybinds, macros, HUD layout). `DESIGN.md`'s "Words" table must change with
  it, or later work will reintroduce "share".
- **Main button rightmost is the macOS convention; Windows dialogs put OK left of
  Cancel.** Either is fine if it is consistent, and wizards (Back, Next) put the forward
  button rightmost on both platforms. The risk is inline confirmations inside cards
  (`61`, `64`, `65`) and the Details panel getting a different order from the footers.
  One order everywhere. Align footers to the content column's right edge, not the window's,
  or the button ends up far from what it confirms on a wide window.
- **"A cleaner first open" should not mean less explanation.** For U1 the current first
  open is already too bare: no purpose, no reassurance, no meaning for "main". Cleaner
  means fewer elements (no version card header, no folder number), plus one sentence of
  purpose and one of safety.
- **"Show characters much more clearly" must not mean "show more of them on the row".**
  U2's 200 characters and the owner's own goal of not overwhelming point the same way:
  the row carries one recognisable identity (nickname, or top character plus count, and
  realm or playstyle), and the full list lives in Details (feature 10). Bigger character
  lists on rows would also push the status, which U2 and U3 scan for, further right.
- **No chips beside version names** is right when the name already says "test realm".
  It is not safe where a name is truncated (the rail wraps "Classic Era test realm" at the
  current width). Keep names whole.
