# Linkstone: flow, first open and account presentation

Specification, 2026-12-09. Written after the owner's review of the first build. Where this
file and `DESIGN.md` disagree on flow, wording, account presentation, version names or
button placement, this file wins; `DESIGN.md` still owns behaviour, safety rules and the
failure cases behind each message (`FAILURE-MODES.md` stays the authority for those).

Nothing here changes what Linkstone does to files. It changes what the user sees and says.

Contents:

1. Principles
2. Vocabulary (task D)
3. Version names and icons (task C)
4. Account presentation (task B)
5. Button placement and hierarchy (task E)
6. First-open flow (task A)
7. Home, details, History and Settings after the change
8. Other changes, each with its reason (task F)
9. Data the interface needs from the backend
10. Open points for the owner

---

## 1. Principles

- **One verb.** The product is Linkstone; what it does is *link*. An account is *linked to
  your main*. Nothing else is called linking, and nothing that is linking is called
  anything else.
- **Lead with what people recognise.** Players recognise their accounts by the in-game
  licence name they pick at login ("WoW2") and by their recent characters. Folders,
  Battle.net numbers and realm counts are secondary or hidden.
- **Recent first, old quiet.** Every character list is sorted by last played. Characters
  not played for over a year are muted and, in long lists, folded away.
- **Two screens before anything changes.** Pick your main, check what will change, link.
  A screen with nothing to decide is skipped.
- **The main button is always bottom right.** Its companion ("Back", "Cancel") sits
  directly to its left. Reassurance sits at the bottom left, in the same footer.
- **No extra marks.** No letter flags on icons, no chips beside names, no green dots for
  "fine". Text says what something is; colour only ever says "look here".

---

## 2. Vocabulary

### 2.1 The rule for "link"

- **Link is what happens to an account.** An account is linked to your main, or it is not.
  Use "link" for the act ("Link now"), the state ("Linked"), its loss ("A game update
  unlinked WoW2") and its undoing ("Unlink all accounts").
- **Never "link" a thing.** Addon settings, keybinds, macros and HUD layout are not
  linked; they are *your main's*, and a linked account *uses* them. Say "uses your main's
  addon settings", never "links addon settings" or "linked keybinds".
- **Plain words for plain acts.** Backups are "backed up". Undo is "bring back". Repairs
  are "fix". When the main's keybinds, macros or HUD layout change, the others are
  "updated". These are not linking and are not called linking.
- **Banned on every normal screen:** junction, symlink, SavedVariables, WTF, master,
  slave, source, target, sync, share, shared, copy (as the name of what Linkstone does).
  "Copy report" stays (it copies text to the clipboard, which is what people expect).

### 2.2 Being honest about copies without teaching two ideas

Addon settings follow the main by themselves. Keybinds, macros and HUD layout are brought
over at link time and must be brought over again when the main's change. The user is told
this once, as a promise of what Linkstone will do, not as a mechanism:

> Addon settings stay in step by themselves. When you change keybinds, macros or HUD
> layout on your main, Linkstone offers to update the others.

That sentence appears on the finished screen and in the account details panel ("What a
linked account uses"). The home card then does what it promised: "Your main's keybinds
changed" + "Update 3 accounts". The status for this is "Needs update". The user learns
one idea (linked accounts use the main's setup) and one habit (press Update when asked).

### 2.3 Term table

"WoW2" stands for the account's display name (section 4.2). `{n}` is a number with the
noun pluralised ("1 account", "3 accounts"). `{things}` is a list such as "addon
settings, keybinds and macros" (no Oxford comma).

#### Buttons and controls

| Where | Was | Now |
|---|---|---|
| Review screen, main button | Share now | Link now |
| Pick-your-main screen, main button | Yes, continue | Continue |
| Pick your main, warning case | Use it anyway (dialog) | Use WoW4 anyway (the main button relabels itself) |
| Pick your main, already linked | Keep WoW1 / Use WoW3 instead | removed; the pick list does both (section 6.4) |
| Review row toggle | Include | Link |
| Details panel toggle | Include | Link this account |
| Home card, new licence | Share / Not now | Link it / Not now |
| Home card, not set up | Set up | Link accounts |
| Home card, settings reset | Set up | Link again |
| Unplugged drive / outside folder | Share your main's / Not now / Leave it | Link to your main / Not now / Leave it |
| Home card, fix | Fix now | Fix now (unchanged) |
| Home card, update | Update 3 accounts | Update 3 accounts (unchanged) |
| Finished screen | Done / Undo | Done / Undo (unchanged); "Next: Forever" when another version is waiting (6.7) |
| Settings | Stop sharing everything | Unlink all accounts |
| Settings group heading | Also share | Also use your main's |
| Settings (later) | Share addons between Retail and its test realm | Use Retail's addons on its test realm |

#### Progress steps (one per account row)

| Was | Now |
|---|---|
| Waiting | Waiting |
| Saving a backup | Backing up |
| Sharing | Linking |
| Bringing back | Bringing back |
| Checking | Checking |
| Shared | Linked |
| Brought back | Brought back |
| Not changed | Not changed |

For an update run (keybinds etc. only) the "Linking" step reads "Updating" and the done
step reads "Updated". For a fix run they read "Fixing" and "Fixed".

#### Statuses (one per account, worst wins)

| Was | Now |
|---|---|
| Main | Main |
| Up to date | Linked |
| Needs update | Needs update |
| Needs fixing | Needs fixing |
| Not included | Not linked |

#### Status reasons

| Was | Now |
|---|---|
| You turned it off | You chose not to link it |
| Different Battle.net login | Different Battle.net login |
| Not played for over a year | Not played for over a year |
| Set up by another tool | Set up by another tool |
| Managed by another program | Managed by another program |
| Uses a folder setting Linkstone doesn't support | Uses a folder setting Linkstone doesn't support |
| Sharing broke | The link broke |
| A game update undid sharing | A game update unlinked it |
| Played while sharing was off | Played while unlinked |
| A copy of your main's that no longer updates | Has an old copy of your main's addon settings |
| Shares through another account | Linked through another account |

#### Home card sentences

| Was | Now |
|---|---|
| All 4 accounts up to date | All 4 accounts linked |
| Checked just now | Checked just now |
| A game update undid sharing on 1 account | A game update unlinked 1 account |
| Sharing needs a small fix on 1 account | 1 link needs a small fix |
| Your main's keybinds changed | Your main's keybinds changed (unchanged) |
| New licence found. Share your main's setup with it? | New account found: WoW5. Link it to your main? |
| Not set up yet | Not linked yet |
| It looks like Retail's settings were reset. Your old ones are still in the game folder. Set up sharing again? | It looks like Retail's settings were reset. Your old ones are still in the game folder. Link your accounts again? |
| Not played on this PC yet. Play it once, then come back. | Not played on this PC yet. Play it once, then come back. (unchanged) |
| Only one account found for Retail. Nothing to share yet. Bought another licence? Log in on it once, then come back. | Only one account here, so there's nothing to link yet. Bought another licence? Log in on it once, then come back. |
| 2 accounts aren't sharing your main's setup yet | 2 accounts aren't linked yet |

#### What is at stake (under a "Needs fixing" card)

| Was | Now |
|---|---|
| Until it's fixed, addon changes made on WoW2 aren't saved. | Until it's fixed, addon changes made on WoW2 aren't saved. (unchanged) |
| Until it's fixed, WoW2 uses its own addon settings, not your main's. Changes made there won't reach your other accounts. | unchanged |
| WoW2 was played while sharing was off, so it saved its own addon settings. Fixing replaces them with your main's. WoW2's are kept and can be brought back. | WoW2 was played while it was unlinked, so it saved its own addon settings. Fixing replaces them with your main's. WoW2's are kept and can be brought back. |

#### Account questions and messages that used "share"

| Was | Now |
|---|---|
| Sharing broke on WoW2. The folder it used has moved or gone. Until it's fixed, addon changes made on WoW2 aren't saved. | WoW2's link broke. The folder it used has moved or gone. Until it's fixed, addon changes made on WoW2 aren't saved. |
| WoW2 shared addon settings from drive E:, which isn't connected. Share your main's instead? | WoW2 is linked to addon settings on drive E:, which isn't connected. Link it to your main instead? |
| WoW2 shares addon settings with a folder outside this game. Share your main's instead? | WoW2 is linked to a folder outside this game. Link it to your main instead? |
| Your accounts already share WoW1's addon settings. Keep WoW1 as your main? | Your accounts are already linked to WoW1. (note under the pick list, 6.4) |
| Your accounts share addon settings from two accounts, WoW1 and WoW3. Pick one main. The other's settings are kept and can be brought back. | Your accounts are linked to two different mains, WoW1 and WoW3. Pick one. The other's addon settings are kept and can be brought back. |
| Already shares your main's addon settings. (review row) | Already linked to your main. |
| Can't share settings here: WoW is on a drive that doesn't allow it. | Can't link accounts here: WoW is on a drive that doesn't allow it. |
| Can't share settings here: WoW is in a folder that a cloud service keeps copies of. | Can't link accounts here: WoW is in a folder that a cloud service keeps copies of. |
| Your main's addon settings are kept in a folder outside the game, set up by another tool. Linkstone can't share them safely. ... | ... Linkstone can't link to them safely. Pick another main, or undo that setup first. |
| This account's whole folder is shared with another account by another tool. Linkstone leaves it alone. | Another tool has joined this account's whole folder to another account. Linkstone leaves it alone. |
| Giving 4 accounts their own copy needs 480 MB. Drive C: has 210 MB free. | Unlinking 4 accounts needs 480 MB, so each keeps its own copy. Drive C: has 210 MB free. |
| Linkstone was interrupted last time. WoW2's sharing was finished. | Linkstone was interrupted last time. WoW2's link was finished. |
| A game update undid sharing on Retail. Open Linkstone to fix it. (system notification) | A game update unlinked your Retail accounts. Open Linkstone to fix it. |
| Want a heads-up if a game update undoes sharing? Linkstone can check when you sign in to Windows. | Want a heads-up if a game update breaks a link? Linkstone can check when you sign in to Windows. |
| Tell me after a game update | Tell me if a game update breaks a link |
| WoW3's old keybinds are back. If you've logged in on WoW3 since sharing, ... | WoW3's old keybinds are back. If you've logged in on WoW3 since it was linked, the game may bring your main's back from Blizzard's servers. |

#### Finished screen

| Was | Now |
|---|---|
| All set. 4 accounts now share your main's setup. | Linked. 3 accounts now use WoW1's setup. |
| 3 of 4 done. | 3 of 4 linked. |
| Log in once on each account to pick up keybinds and macros. | Log in once on each account to pick up keybinds and macros. (unchanged) |
| (new) | Addon settings stay in step by themselves. When you change keybinds, macros or HUD layout on your main, Linkstone offers to update the others. |
| Playing on two at once? Change addon settings on your main and close it last. | Playing two at once? Change addon settings on your main, and close it last. |

#### History lines

| Was | Now |
|---|---|
| Shared with 3 accounts | Linked 3 accounts |
| Fixed sharing on 1 account | Fixed 1 link |
| Updated keybinds on 2 accounts | Updated keybinds on 2 accounts (unchanged) |
| Changed main | Changed main to WoW3 |
| Stopped sharing on 4 accounts | Unlinked 4 accounts |
| Backed up everything | Backed up everything (unchanged) |
| Brought back 2 accounts | Brought back 2 accounts (unchanged) |
| WoW2 shares your main's setup (undo preview, "Now:") | WoW2 is linked to your main |
| WoW2 uses its own settings | WoW2 uses its own settings (unchanged) |
| WoW2 isn't sharing | WoW2 isn't linked |

#### Settings and dialogs

| Was | Now |
|---|---|
| Stop sharing everything | Unlink all accounts |
| Every other account on Retail gets its own copy of what it shares now. Your main keeps its own. | Every account linked to your main keeps a copy of what it uses now, and stops following your main. Your main isn't changed. |
| Pick a new main for Retail. Everything replaced is backed up first, and you can undo it from History. | unchanged |
| WoW3 will become your main. Everyone keeps the same addon settings. Keybinds and macros will come from WoW3 from now on. | unchanged |
| Nickname hint: Shown instead of the character names | Shown instead of WoW2 |
| Your main. Other accounts share its setup. | Your main. Linked accounts use its setup. |
| Shared with this account | What this account uses from your main |
| Nothing shared yet | Not linked yet |

Every other message in `DESIGN.md` "Messages" stays word for word.

---

## 3. Version names and icons

### 3.1 Names

The name alone must tell versions apart. No flag on the icon, no chip, no subtitle line
beside it. Names follow what players and Battle.net say.

| Code | Name shown | Icon |
|---|---|---|
| `wow` | Retail | World of Warcraft |
| `wowt` | Retail test realm | World of Warcraft |
| `wowxptr` | Retail test realm 2 | World of Warcraft |
| `wow_beta` | Retail beta | World of Warcraft |
| `wow_alpha` / `wowdev` | Retail alpha | World of Warcraft |
| `wow_classic` | Classic | Classic, mint |
| `wow_classic_ptr` | Classic test realm | Classic, mint |
| `wow_classic_era` | Classic Era | Classic, gold |
| `wow_classic_era_ptr` | Classic Era test realm | Classic, gold |
| `wow_anniversary` | Burning Crusade Anniversary | Classic, green |
| `wowf` | Forever | Forever |
| `wow_classic_beta` | Forever test client | Forever |
| `wow_classic_titan` | Titan Reforged | none (empty slot, see 3.3) |

Rules:

- Every test version's name starts with its parent's name and ends with the kind of test:
  "test realm", "beta", "alpha", "test client". So it sorts and reads as a variant.
- "Classic" has no subtitle. The "Currently Mists of Pandaria" line is removed (it was a
  label beside the icon). See section 10 for the alternative.
- Names are never shortened or truncated. In the left rail a long name wraps to a second
  line, aligned with the first line's text, never under the icon.

### 3.2 Order and grouping in the left rail

Fixed order, by family, parent first, then its test versions:

```
Retail
   Retail test realm
   Retail test realm 2
   Retail beta
   Retail alpha
Classic
   Classic test realm
Classic Era
   Classic Era test realm
Burning Crusade Anniversary
Forever
   Forever test client
Titan Reforged
```

Only installed versions appear. A test version is indented 16 px and its icon is 24 px
(the parent's is 28 px). The indent and the smaller icon show "this belongs to Retail"
without a word. If the parent is not installed, its test versions are not indented. Old
installs stay hidden as now ("1 old install hidden" at the bottom of the rail).

### 3.3 Where the icon appears

| Place | Icon size | Next to it |
|---|---|---|
| Left rail row | 28 px (24 px for test versions) | Name, 14 px, medium weight |
| Version page header (home card) | 40 px | Name as the page title, 20 px, semibold |
| First-run screen eyebrow (pick main, review, working, finished) | 24 px | Name, 14 px, muted |
| History line | 20 px | The line's text (the version name is in the page title) |
| Waiting and blocked banners | none | The sentence names the version |

Nothing else is drawn on or beside the icon. Titan Reforged keeps an empty slot of the
same size so its name lines up with the others. The rail shows a status dot only when the
version needs attention (section 7.1); there is no green dot for "all fine".

---

## 4. Account presentation

### 4.1 What an account is made of, on screen

| Part | Shown where | Example |
|---|---|---|
| Display name | Everywhere, as the account's title | WoW2 |
| Characters | Everywhere, under the title, sized per place | Kordrak, Sablethorn and 4 more |
| Realm or playstyle | Per character, or once for the account | Argent Dawn / PvP |
| Last played | Account level everywhere; per character in details | Played 4 days ago |
| Status | Home, details | Linked |
| Battle.net login | As a group heading, only when there is more than one group | Another Battle.net login |
| Folder name | Details panel only, under "About this account" | 123456789#2 |

### 4.2 The account's title

- Without a nickname: the in-game licence name, "WoW2". Players see this name in the
  Battle.net launcher's account picker, so it is the one they already know.
- With a nickname: the nickname, then the licence name in muted text: "Raid alt  WoW2".
- The folder name is no longer shown in rows or cards. It is in the details panel.

This reverses the first build, which titled each row with character names. Reason: a list
of names changes length and order, so titles jumped around and two accounts with the same
first character looked alike. A stable short title plus a character line reads faster.

### 4.3 Order of characters

Always by last played, newest first. Ties by name, A to Z. A character never played
(folder exists, no play time) goes last.

### 4.4 Realms and playstyles

- **One realm on the whole account:** the realm is written once, on the account's meta
  line ("Argent Dawn · Played 4 days ago"), not beside each character.
- **More than one realm:** each character line carries its realm, muted, after the name.
  The account's meta line says only when it was played. Realm counts ("38 realms") are
  never shown; the number helps nobody recognise anything.
- **Forever:** the playstyle takes the realm's place, written as the game writes it: PvE,
  PvP, RP, RP-PvP, Hardcore. One playstyle on the whole account: once on the meta line.
  Several: per character. Playstyle unknown: nothing is written (no "Unknown realm", no
  dash).
- **Forever names:** a two-word name is shown with a space ("Ashwin Thorne"), as the game
  shows it. The backend supplies the display form (section 9).

### 4.5 Old characters and old accounts

- A character not played for over a year is **old**. In card and details sizes its name
  and realm are in the muted text colour. In row size nothing changes (it only shows the
  newest three, and only an old account has old characters there).
- In the details panel, characters are grouped by when they were played (4.7), and "Over a
  year ago" starts folded.
- An account whose newest play is over a year ago: its whole row or card uses the muted
  text colour for the title and character line, at full opacity (not faded, so it stays
  readable). It starts "Not linked" as now.

### 4.6 Time wording

Used for "Played ..." (account) and for the per-character time in details.

| Age | Account meta line | Per character (details) |
|---|---|---|
| Under 24 hours | Played today | Today |
| 1 day | Played yesterday | Yesterday |
| 2 to 13 days | Played 4 days ago | 4 days ago |
| 14 to 59 days | Played 3 weeks ago | 3 weeks ago |
| 60 days up to 12 months, this year or last | Played in March | March |
| 12 to 24 months | Played in March 2025 | March 2025 |
| Over 24 months | Played in 2019 | 2019 |
| Never | Never played | (character omitted from times) |

"Today" and "yesterday" follow the user's local calendar day.

### 4.7 The three sizes

#### Row size (home account list, working and finished screens)

Two lines, fixed height 56 px.

```
WoW2                                                     ● Needs update  >
Kordrak, Sablethorn and 4 more · Argent Dawn · Played 4 days ago
```

- Line 1: title (14 px, medium). Status at the right edge (home only).
- Line 2 (13 px, muted): up to three character names, newest first, then "and {n} more".
  Then the single realm or playstyle if there is exactly one, then "Played ...".
- If line 2 would overflow the row at the current width, drop names from the end (three,
  then two, then one) and raise "and {n} more" to match. Never cut a name with an
  ellipsis. With one name and still too long, drop the realm part.
- Two names exactly: "Fennwick and Lunarae". One: "Gorstag". Three with no more:
  "Brannoch, Quillon and Velloria".

#### Card size (pick-your-main list, review screen rows)

Title line, then up to three character lines, then a "more" line.

```
WoW1                                              Played yesterday
  Thunderhoof      Argent Dawn
  Mistweave        Silvermoon
  Embervale        Kazzak
  and 61 more
```

- Title (15 px, semibold) left; "Played ..." (13 px, muted) right.
- Character lines (14 px): name, then realm or playstyle in a muted second column (only
  when the account has more than one; else it goes once under the title, see examples).
  Old characters muted.
- "and {n} more" (13 px, muted), not interactive.
- Fewer than four characters: show them all, no "more" line.

#### Details size (the account details panel)

Every character, grouped by when played, with a search field when there are more than 20.

```
Characters (140)                               [ Search names or realms   ]

Played in the last month
  Thunderhoof      Argent Dawn          Yesterday
  Vexmoor          Draenor              6 days ago
  Pellawyn         Argent Dawn          3 weeks ago

Earlier
  Grimtusk         Kazzak               March
  ...                                                   (68 lines)

> Over a year ago (69)
```

- Groups: "Played in the last month" (under 30 days), "Earlier" (30 days to a year),
  "Over a year ago" (folded, with its count; click to unfold). "Never played" (folded)
  last, only if any. An empty group is not shown. If every character falls in one group,
  no group headings at all.
- Each line: name, realm or playstyle, time (4.6), right-aligned.
- Search filters names and realms as you type, case-insensitive, shows matches from all
  groups (folded ones too) under a single "{n} found" heading. Empty result: "No
  characters match".
- The list scrolls inside the panel; the panel header (title, status, close) stays.

### 4.8 Class colour, level and faction (later, when known)

Not required by anything above. If the backend can supply them for a character:

- **Class colour:** the character's name is drawn in its class colour in card and details
  sizes, using a lifted tint that reaches 4.5:1 contrast on the panel colour (Blizzard's
  raw colours are too dark for some classes on a dark background, notably Priest on light
  and Death Knight on dark). Row size stays plain text: a line of five colours is noise.
  Old characters keep the muted colour regardless of class. Colour never carries meaning
  the user needs, so nothing is lost when it is absent.
- **Level:** in details only, muted, before the realm column: "60". Not in rows or cards.
- **Faction:** not shown. It adds a third symbol to every line for little recognition.

### 4.9 Examples

Display names are invented. "Played" times are relative to today.

**A. Three characters on one realm**

Row:
```
WoW3
Fennwick, Lunarae and Brisketh · Silvermoon · Played 13 days ago
```
Card:
```
WoW3                                            Played 13 days ago
Silvermoon
  Fennwick
  Lunarae
  Brisketh
```
(One realm, so it sits once under the title, muted, and the character lines have no
second column.)

Details: three lines in a single group, no headings, no search.

**B. 64 characters on 38 realms**

Row:
```
WoW1
Thunderhoof, Mistweave, Embervale and 61 more · Played yesterday
```
Card:
```
WoW1                                              Played yesterday
  Thunderhoof      Argent Dawn
  Mistweave        Silvermoon
  Embervale        Kazzak
  and 61 more
```
Details: "Characters (64)", search field, grouped.

**C. 140 characters, most of them old (3 played in the last 30 days, 69 over a year ago)**

Row:
```
WoW2
Ravelin, Ostara, Duskmantle and 137 more · Played 2 days ago
```
Card:
```
WoW2                                             Played 2 days ago
  Ravelin          Twisting Nether
  Ostara           Draenor
  Duskmantle       Twisting Nether
  and 137 more
```
Details:
```
Characters (140)                               [ Search names or realms   ]
Played in the last month                                        (3 lines)
Earlier                                                        (68 lines)
> Over a year ago (69)
```

**D. Forever account, two characters on different playstyles**

Row:
```
WoW1
Ashwin Thorne and Mara Vell · Played 3 days ago
```
Card:
```
WoW1                                             Played 3 days ago
  Ashwin Thorne    PvP
  Mara Vell        RP
```
Same playstyle on both: "PvP" once under the title and no second column. Playstyle
unknown: no second column and nothing under the title.

**E. A never-played licence**

Row:
```
WoW4
No characters yet · Never played
```
Card:
```
WoW4                                                 Never played
  No characters yet
```
Details: "Characters" section replaced by the line "No characters yet. Log in on WoW4
once and its characters will show here."

---

## 5. Button placement and hierarchy

### 5.1 The footer

Every full-window screen (first run, working, finished, waiting, change main) has a footer
bar, 72 px high, top border 1 px, padding 24 px each side.

```
| [shield] Reassurance or blocking reason                  [Back]  [Link now] |
```

- **Main button:** bottom right. Filled in the accent colour. Only one per screen.
- **Companion button** ("Back", "Cancel"): directly left of the main button, 8 px gap,
  outline style.
- **Tertiary action** ("Undo" on finished, "Do this later" on pick your main): text-only
  button at the far left of the footer. When a tertiary action exists, the reassurance
  line moves out of the footer into the body, just above the footer.
- **Reassurance or blocking reason:** far left, 13 px, with its icon (shield for
  reassurance, clock for waiting, amber circle for "answer first"). Never in a box.
- Keyboard: Enter presses the main button unless focus is in a text field or on another
  button. Escape presses the companion button if it is "Back" or "Cancel".
- A disabled main button keeps its size and place, and the far-left text says why.

### 5.2 Home and details

- The home version card's single button sits at the card's right edge, vertically centred
  on the card sentence. A second, quieter button ("Not now", "Leave it") sits to its left.
- Details panel (slides in from the right, 400 px): the "Link this account" toggle and any
  button are at the bottom of the panel, right-aligned, pinned. The close button is top
  right.
- Toggles in any list sit at the row's right edge, label to their left ("Link").

### 5.3 Dialogs

Modal, centred, 440 px wide. Title (16 px, semibold) says the action as a question or
statement. Body says what happens and what is kept. Footer right: [Cancel] [Action].

| Kind | Action button style | Default focus |
|---|---|---|
| Ordinary (bring back, change main) | Accent fill | Action |
| Destructive (Unlink all accounts) | Red fill, white text | Cancel |
| Choice between two answers (which settings win) | Two radio options in the body, then [Cancel] [Change main] | First option |

Destructive actions never appear as a main button on a full-window screen and never sit
in a footer next to a safe main action. "Unlink all accounts" is reached from Settings
only and always through its dialog.

### 5.4 Per screen

| Screen | Far left | Companion | Main |
|---|---|---|---|
| Looking for WoW | none | none | none |
| Couldn't find WoW | none | Look again | Find it myself |
| Only one account | none | none | Look again |
| Pick your main | Do this later | none | Continue (or "Use WoW4 anyway") |
| Review | Backup reassurance, or why the button is off | Back | Link now |
| Working | none | none (Cancel only while waiting for the game) | none |
| Waiting for the game | Clock + nothing changed yet | Cancel | none |
| Finished | Undo | none | Done, or Next: Forever |
| Finished, some failed | Undo | Done | Try again |
| Change main, pick | none | Cancel | Continue |
| Change main, confirm | none | Back | Change main |

---

## 6. First-open flow

### 6.1 Overview

```
App starts
  |
  v
[1 Looking for WoW] --no WoW--> [1a Couldn't find WoW]
  |               \--no version with 2+ played accounts--> [1b Only one account]
  |               \--everything already linked, nothing to decide--> Home + welcome note
  v
[2 Pick your main]   (skipped when there is nothing to decide, see 6.4)
  |
  v
[3 Check what will change]   (never skipped; the safety review)
  |  Link now
  v
[4 Linking]  --game open--> waits in place, Cancel available
  |
  v
[5 Linked]  --Next: Forever--> back to 2 for that version
  |  Done
  v
Home
```

Two screens before anything changes. The review cannot be skipped: it is where the user
sees, per account, what will be replaced.

*As built 2026-12-09 (the owner's picture): screen 3 is two pages, one decision on each.
"Choose accounts to link" (the accounts and their switches, nothing about what is copied,
main button "Continue"), then "Choose what to copy" (Settings' copy switches, which it
saves, with what applies to each thing under it, main button "Link now"). Its three stages
(Main, Accounts, What to copy) show on every page as a progress bar in the footer, above the
buttons (since 2026-12-10; at first a quiet line at the top). The flow opens at
the accounts when the version already has a main. "Link all versions" runs the same flow
for several versions: a main page for each without one, one accounts page with a card per
version, one "Choose what to copy". `POLISH.md` 8.6. Section 6.5 below is the original
single page; what it says about rows, groups and the footer stands for the accounts page,
and what it says about loses and notes per thing now lives on "Choose what to copy".*

There is no welcome screen. The pick-your-main screen opens with a one-line explanation
of the app, so the first thing a new user sees is their own accounts, which is both the
welcome and the first decision.

### 6.2 Which version first

First run handles one version at a time. Linkstone starts with the version that:

1. is not a test version, and
2. has at least two accounts with a folder the game wrote, and
3. was played most recently (the newest "last played" of any account in it).

If only test versions qualify, the newest-played test version. Other qualifying versions
are offered one by one from the finished screen (6.7). Versions with fewer than two
accounts are never part of first run; they appear on Home. Once Home is reached, "Link all
versions" in the rail reviews every version with something to link on one screen and runs
them one after another (`POLISH.md` 8.5); first run itself is unchanged.

### 6.3 Screen 1: Looking for WoW

Purpose: show the app is alive while it scans.

```
+--------------------------------------------------------------+
|                                                              |
|                                                              |
|                         [Linkstone mark]                     |
|                            Linkstone                         |
|                                                              |
|                 Looking for World of Warcraft...             |
|                                                              |
|                                                              |
+--------------------------------------------------------------+
```

- The mark and name show at once (the first build showed a blank window for a second).
- "Looking for World of Warcraft..." fades in only if the scan takes longer than 600 ms.
- No buttons. The screen moves on by itself. Minimum display time: none (no artificial
  delay); if the scan finishes under 600 ms the user only sees the mark for a moment.

#### 1a. Couldn't find WoW

```
+--------------------------------------------------------------+
|                         [Linkstone mark]                     |
|                                                              |
|          Couldn't find World of Warcraft on this PC          |
|   If WoW is installed somewhere unusual, show Linkstone      |
|   the folder you installed it in.                            |
|                                                              |
+--------------------------------------------------------------+
|                                    [Look again] [Find it myself] |
+--------------------------------------------------------------+
```

- Title: "Couldn't find World of Warcraft on this PC" ("on this Mac" on macOS, "on this computer" on Linux).
- Body: "If WoW is installed somewhere unusual, show Linkstone the folder you installed it
  in."
- Main: "Find it myself" (opens the folder picker). Companion: "Look again".
- Wrong folder picked: inline under the body, amber: "That folder doesn't hold World of
  Warcraft. Pick the folder WoW is installed in."
- Content is centred vertically in the body (the first build left it top-left with empty
  space below).

#### 1b. Only one account

Shown when WoW is found but no version has two or more played accounts.

```
+--------------------------------------------------------------+
|                    [icon] Retail                              |
|                                                              |
|          Only one account here, so there's nothing           |
|          to link yet                                         |
|   Bought another licence? Log in on it once, then come back. |
|                                                              |
|   WoW1                                                       |
|   Thunderhoof, Mistweave and 12 more · Played yesterday      |
+--------------------------------------------------------------+
|                                                 [Look again] |
+--------------------------------------------------------------+
```

- Eyebrow: the most recently played version's icon and name.
- Title: "Only one account here, so there's nothing to link yet"
- Body: "Bought another licence? Log in on it once, then come back."
- The one account, in row size, so the user sees Linkstone found the right thing.
- Main: "Look again". The app also looks again by itself whenever its window regains
  focus.

### 6.4 Screen 2: Pick your main

Purpose: choose which account every other account will follow.

**Decision: a single pick-your-main screen with the suggestion preselected, replacing the
yes/no question.** Reasons, for a non-technical user:

- A yes/no question about one card asks the user to judge it without seeing the others.
  Most people can only say "that's my main" by comparing it with the alternatives.
- "Pick another" led to a second screen with the same title and a different layout (03),
  so the user met the same decision twice in two shapes.
- With the suggestion preselected, the common path is still one click ("Continue"), and
  the uncommon path costs nothing extra.
- Warnings ("no characters", "already linked to WoW1") become a line under the list that
  updates as the user changes the pick, instead of extra dialogs and extra screens.

```
+--------------------------------------------------------------+
| [icon] Retail                                                |
|                                                              |
| Which account is your main?                                  |
| Your other accounts will use its addon settings, keybinds,   |
| macros and HUD layout.                                       |
|                                                              |
| +----------------------------------------------------------+ |
| | (o) WoW1                                Played yesterday | |
| |       Thunderhoof      Argent Dawn                       | |
| |       Mistweave        Silvermoon                        | |
| |       Embervale        Kazzak                            | |
| |       and 61 more                                        | |
| +----------------------------------------------------------+ |
| | ( ) WoW2                               Played 4 days ago | |
| |       Argent Dawn                                        | |
| |       Kordrak                                            | |
| |       Sablethorn                                         | |
| |       Duskhollow                                         | |
| |       and 3 more                                         | |
| +----------------------------------------------------------+ |
| | ( ) WoW3                              Played 13 days ago | |
| |       ...                                                | |
| +----------------------------------------------------------+ |
| | ( ) WoW4                                    Never played | |
| |       No characters yet                                  | |
| +----------------------------------------------------------+ |
|   > 1 more account not played for over a year               |
|                                                              |
+--------------------------------------------------------------+
| Do this later                                     [Continue] |
+--------------------------------------------------------------+
```

- Eyebrow: version icon (24 px) and name.
- Title: "Which account is your main?"
- Intro: "Your other accounts will use its addon settings, keybinds, macros and HUD
  layout."
- List: every account of this version in card size, one radio per card, the whole card
  clickable. Order: last played, newest first; never-played last. The suggested main is
  preselected (rule as `DESIGN.md`: the account others are already linked to, else most
  characters and most recent play). No "Suggested" label: the preselection says it.
- Accounts whose newest play is over a year ago are folded under "1 more account not
  played for over a year" ("{n} more accounts ..."), unless one of them is the suggestion.
- More than one Battle.net login group: the list gets group headings, "This Battle.net
  login" first (the group holding the suggestion), then "Another Battle.net login", then
  "Older WoW login". Only one group: no headings.
- The list scrolls inside the body; title and footer stay.
- Footer: "Do this later" (far left, text button, goes to Home with this version "Not
  linked yet"). Main: "Continue".

**Notes under the list** (one at a time, 13 px, with an info or amber icon, directly under
the last card; they change as the pick changes):

| When | Note | Main button |
|---|---|---|
| Accounts are already linked to WoW1, and WoW1 is picked | Your accounts are already linked to WoW1. | Continue |
| Already linked to WoW1, user picks WoW3 | Your accounts are already linked to WoW1. Picking WoW3 makes it the main instead. WoW1's addon settings are kept and can be brought back. | Continue |
| Picked account has no characters and almost no addon settings | WoW4 has no characters and almost no addon settings. Most people pick the account they play most. | Use WoW4 anyway |
| Picked account has far less addon data than another | WoW3 has far fewer addon settings than WoW1. Most people pick the account they play most. | Use WoW3 anyway |
| Two mains found (both preselectable) | Your accounts are linked to two different mains, WoW1 and WoW3. Pick one. The other's addon settings are kept and can be brought back. | Continue |
| Picked account is on another Battle.net login | WoW5 looks like it's on a different Battle.net login. Only pick it if it's yours. | Continue |

For two mains, the more recently played of the two is preselected.

**Skipped when there is nothing to decide:** if every played account is already linked to
one main, nothing differs from that main, and nothing is broken, both this screen and the
review are skipped. The user goes to Home with a one-time note at the top of the version
page: "Linkstone found your accounts already linked to WoW1. It checks them every time it
opens." with a "Got it" text button at its right. If something does differ (for example
the main's keybinds are newer), Home's card says so ("Your main's keybinds changed" +
"Update 3 accounts"), which is already a one-decision screen.

If exactly two accounts exist and one has never been played, the played one is the only
sensible main; the screen is still shown (the user must see which account is the main
before the review names it), but it needs one click.

### 6.5 Screen 3: Check what will change

*Split into two pages as built: see the note in 6.1 and `POLISH.md` 8.6.*

Purpose: show, per account, what will be replaced before anything changes; let the user
leave accounts out.

```
+--------------------------------------------------------------+
| [icon] Retail                                                |
|                                                              |
| Here's what will change                                      |
| 3 accounts will be linked to WoW1. They'll use its addon     |
| settings, keybinds, macros and HUD layout.  Change           |
|                                                              |
| +----------------------------------------------------------+ |
| | WoW2                               Played 4 days ago  [x] | |
| |   Argent Dawn                                        Link | |
| |   Kordrak                                                 | |
| |   Sablethorn                                              | |
| |   Duskhollow                                              | |
| |   and 3 more                                              | |
| |   Replaced, and kept in a backup: addon settings and      | |
| |   macros                                                  | |
| +----------------------------------------------------------+ |
| | WoW3                              Played 13 days ago  [x] | |
| |   ...                                                Link | |
| |   Already linked to your main.                            | |
| |   Replaced, and kept in a backup: keybinds                | |
| |   ! WoW3's keybinds were changed more recently than your  | |
| |     main's.                                               | |
| +----------------------------------------------------------+ |
| | WoW4                                    Never played  [x] | |
| |   No characters yet                                  Link | |
| |   Nothing to replace                                      | |
| +----------------------------------------------------------+ |
|                                                              |
|   > Not linking (2)                                          |
|                                                              |
+--------------------------------------------------------------+
| [shield] Everything replaced is backed up first.  [Back] [Link now] |
|          You can undo it from History.                        |
+--------------------------------------------------------------+
```

- Eyebrow: version icon and name.
- Title: "Here's what will change"
- Summary: "{n} accounts will be linked to WoW1. They'll use its addon settings, keybinds,
  macros and HUD layout." The list of things follows the current toggles. Then an inline
  text button "Change" that unfolds the six toggles below the summary, two columns,
  labels: "Addon settings", "Keybinds", "Macros", "HUD layout", "Game settings" (hint
  "Camera, nameplates, chat options"), "Chat windows". The main is not a row: it is named
  in the summary.
- **Linking list:** every account that will be linked or changed (toggle on), in card
  size, each with a "Link" toggle at the top right (on). Under the characters, one line
  saying what it loses:
  - "Replaced, and kept in a backup: {things}" (things it has of its own that the main's
    will replace)
  - "Nothing to replace" (never played, or nothing of its own)
  - "Already linked to your main." (addon settings already the main's) followed, if any,
    by the "Replaced, and kept in a backup: ..." line for the copied things.
  - Any row note from `DESIGN.md` ("stray file", "changed more recently", "different
    Battle.net login") as a further line, amber icon, wording per section 2.3.
- **Read-only question** on a row: the line "WoW3's keybinds file is locked (read-only).
  Replace it anyway?" with two small buttons on the row's right: [Skip] [Replace it]. After
  an answer the buttons give way to "Will be replaced" or "Will be left as it is" and a
  text button "Change".
- **Not linking (n):** folded group at the bottom, for accounts that start off (other
  Battle.net login, not played for over a year) or that the user turned off. Each row in
  card size, muted, with its reason ("Different Battle.net login", "Not played for over a
  year", "You chose not to link it") and its "Link" toggle (off). Turning a toggle on moves
  the row up into the linking list (animated 200 ms), where it shows what it will lose.
  Turning a toggle off in the linking list moves the row down into this group.
  - A row in "Not linking" that is on another Battle.net login shows, when turned on, the
    line "Looks like a different Battle.net login. Only link it if it's yours."
- Game open at the moment the screen loads, or opened while it is shown: an amber line
  between summary and list: "World of Warcraft (Retail) is open. Close it before linking.
  Linkstone waits for you." The main button stays enabled (pressing it goes to the waiting
  state in 6.6).
- Footer far left: shield icon + "Everything replaced is backed up first. You can undo it
  from History." Companion: "Back" (returns to Pick your main with the pick kept). Main:
  "Link now".
- Main disabled when:
  - a question is unanswered: far left reads "Answer the question on WoW3 first." (amber
    icon), and that row scrolls into view when the disabled button is clicked;
  - no account is in the linking list: "Turn on at least one account to link."
- Blocked before anything starts (unsupported drive, cloud folder, not enough space): the
  amber line names it in the message's words, the main button is disabled, and the far
  left reads "Can't link here. See above."

### 6.6 Screen 4: Linking

Purpose: show progress per account. Wording per 2.3.

```
+--------------------------------------------------------------+
| [icon] Retail                                                |
|                                                              |
| Linking 3 accounts                                           |
| [=============================-------------]  2 of 3         |
|                                                              |
| +----------------------------------------------------------+ |
| | WoW2                                          Linked  (v) | |
| | Kordrak, Sablethorn and 4 more · Argent Dawn              | |
| +----------------------------------------------------------+ |
| | WoW3                                        Linking  (~)  | |
| | Fennwick, Lunarae and Brisketh · Silvermoon               | |
| +----------------------------------------------------------+ |
| | WoW4                                        Waiting  ( )  | |
| | No characters yet                                         | |
| +----------------------------------------------------------+ |
+--------------------------------------------------------------+
```

- Title: "Linking {n} accounts". Bar with "{done} of {n}" at its right.
- Rows in row size (no "Played ..." part), step word and icon at the right.
- No footer buttons while work runs. The window cannot be closed mid-account; a close
  attempt shows "Linkstone is finishing WoW3. It will close when that's done." and closes
  after the current account.
- **Waiting for the game** (game open when "Link now" was pressed): above the bar, an amber
  line with a clock: "Close World of Warcraft (Retail) to continue. This carries on by
  itself once it's closed." Footer far left: "Nothing has changed yet." Companion:
  "Cancel" (back to the review screen with everything as it was). There is no main
  button. As soon as the game closes, Cancel goes away and work starts.
- Battle.net updating: same pattern with "Battle.net is updating Retail. This carries on
  when it finishes."

### 6.7 Screen 5: Linked

Purpose: confirm, say the one thing to do next, offer the next version.

```
+--------------------------------------------------------------+
| [icon] Retail                                                |
|                                                              |
|                (v)                                           |
| Linked. 3 accounts now use WoW1's setup.                     |
|                                                              |
| [game]  Log in once on each account to pick up keybinds      |
|         and macros.                                          |
| [sync]  Addon settings stay in step by themselves. When you  |
|         change keybinds, macros or HUD layout on your main,  |
|         Linkstone offers to update the others.               |
| [two]   Playing two at once? Change addon settings on your   |
|         main, and close it last.                             |
|                                                              |
| +----------------------------------------------------------+ |
| | Tell me if a game update breaks a link                    | |
| | Linkstone can check when you sign in to Windows. [Turn on]| |
| +----------------------------------------------------------+ |
|                                                              |
+--------------------------------------------------------------+
| Undo                                       [Next: Forever]   |
+--------------------------------------------------------------+
```

- Title: "Linked. {n} accounts now use WoW1's setup." ("1 account now uses ...").
- Three guidance lines with small icons, in this order. Finish notes from `DESIGN.md`
  (main has no macros, empty keybinds file, character keybinds) follow as further lines,
  wording unchanged.
- The account list is removed from this screen. It repeated the working screen word for
  word; the title carries the count. (On partial failure the list returns, see below.)
- Update offer, first finish only: a quiet panel. Title "Tell me if a game update breaks
  a link", body "Linkstone can check when you sign in to Windows." ("your Mac" on macOS, "your computer" on Linux),
  one button "Turn on" at the panel's right. No "No thanks" button: not pressing it is
  "no", and it is always in Settings. After pressing: the panel reads "Turned on. You can
  change this in Settings."
- Footer far left: "Undo" (text button; opens the bring-back dialog for this change).
- Main:
  - "Next: {version}" when another version qualifies under 6.2 and has not been linked or
    put off. It goes to Pick your main for that version. Companion then: "Done" (to Home).
  - Otherwise "Done", alone.
- **Some failed:** title "{done} of {n} linked." The list returns, in row size, failed
  rows in red with the reason in full under the name and the line "Put back as it was."
  Main: "Try again" (retries the failed ones only). Companion: "Done". Far left: "Undo".

### 6.8 Problem variants during first run

| Situation | Where it shows | What the user sees |
|---|---|---|
| No WoW | Screen 1a | As 1a |
| WoW found, one account everywhere | Screen 1b | As 1b |
| One version has one account, another has several | Not shown | First run picks the version with several; the one-account version is on Home |
| Game open | Review screen line, then waiting state on Linking | 6.5, 6.6 |
| Battle.net updating that version | Same as game open | 6.6 |
| Interrupted last time, game closed | Before screen 2, a notice at the top of screen 2 | "Linkstone was interrupted last time. WoW2 was put back as it was." with "Got it" |
| Interrupted, game open | Screen 1 is replaced by a waiting screen | "Linkstone was interrupted last time. Close World of Warcraft (Retail) so it can tidy up." No buttons; carries on by itself |
| Look-only reasons (another Windows user, history damaged...) | Home, not first run | First run is skipped; Home shows the version card's message |
| Run from a zip, preferences read-only | As today | Unchanged |

---

## 7. Home, details, History and Settings after the change

### 7.1 Left rail

```
+------------------------+
| [mark] Linkstone       |
|                        |
| [W] Retail             |
|    [w] Retail test     |
|        realm        ●  |
| [C] Classic Era        |
| [F] Forever         ●  |
|                        |
|                        |
| 1 old install hidden   |
|   Show                 |
|                        |
| History                |
| Settings               |
+------------------------+
```

*As built 2026-12-09: the old installs line sits under the version list and shows them
there and then ("Show"; once shown, "Hide 1 old install" in the same place). It used to
open Settings, which did nothing when Settings was already open.*

- Icon and name only, per 3.2 and 3.3.
- Dot at the right only when the version needs the user: amber for "Needs update" or "Not
  linked yet" with two or more played accounts, red for "Needs fixing". No dot when all
  is well, when the version has one account, or when it is look-only.
- Hidden when only one version is visible (unchanged).

### 7.2 Version page

```
+--------------------------------------------------------------+
| [W]  Retail                                                   |
|                                                              |
| +----------------------------------------------------------+ |
| | (v) All 4 accounts linked                                 | |
| |     Checked just now                                      | |
| +----------------------------------------------------------+ |
|                                                              |
| Main                                                          |
| +----------------------------------------------------------+ |
| | WoW1                                          Main     >  | |
| | Thunderhoof, Mistweave, Embervale and 61 more · Played ...| |
| +----------------------------------------------------------+ |
|                                                              |
| Linked accounts                                              |
| +----------------------------------------------------------+ |
| | WoW2                                          Linked   >  | |
| | ...                                                       | |
| +----------------------------------------------------------+ |
|                                                              |
| > Not linked (1)                                             |
+--------------------------------------------------------------+
```

- Page title: icon (40 px) and version name. The status card sits below it as its own
  card (sentence left, one button right).
- Account list in three parts:
  - "Main": the main alone.
  - "Linked accounts": every account that is linked, needs update or needs fixing, in
    status order (needs fixing first, then needs update, then linked), then by last
    played.
  - "Not linked ({n})": folded when every account in it is not linked by default (old or
    another login); unfolded when one of them needs the user (a new account found).
- Statuses: "Main" (plain text, no box), "Linked" (no dot), "Needs update" (amber dot),
  "Needs fixing" (red dot), "Not linked" (hollow dot, muted). The reason shows under the
  status where it helps, as now.
- More than one Battle.net login group: inside "Linked accounts" and "Not linked", rows
  are grouped under "This Battle.net login" / "Another Battle.net login" / "Older WoW
  login" headings, only when more than one group is present in that part.
- Row size per 4.7. The folder name is gone from rows.

### 7.3 Details panel

```
+------------------------------------------+
| WoW2                                  X  |
| Played 2 days ago                        |
| ● Needs update                           |
|   Your main's keybinds changed.          |
|------------------------------------------|
| What this account uses from your main    |
|   Addon settings, keybinds, macros and   |
|   HUD layout.                            |
|   Addon settings stay in step by         |
|   themselves. When you change keybinds,  |
|   macros or HUD layout on your main,     |
|   Linkstone offers to update the others. |
|------------------------------------------|
| Characters (140)   [Search names...]     |
|   ... details size, 4.7 ...              |
|------------------------------------------|
| Nickname  [                 ] [Save]     |
|           Shown instead of WoW2          |
| > About this account                     |
|     In game: WoW2                        |
|     Folder: 123456789#2                  |
|     Battle.net login: this one           |
|------------------------------------------|
|                    Link this account [o] |
+------------------------------------------+
```

- Header: title (4.2), "Played ...", status with reason; any account question and its
  buttons under it (button right-aligned).
- "What this account uses from your main" (for the main: "Your main. Linked accounts use
  its setup.") with the honest sentence from 2.2. Not linked: "Not linked yet".
- Characters in details size.
- Nickname, then "About this account" folded: "In game", "Folder", "Battle.net login"
  ("this one", "another one", "an older WoW login").
- Pinned bottom: "Link this account" toggle, right-aligned. Hidden for the main.

### 7.4 History

Per version, unchanged in structure. Lines per 2.3. The version icon on each line is 20 px
with no flag. "Back up everything now" stays at the top right of the page (it is a page
action, not a footer). Undo buttons stay at each line's right.

### 7.5 Settings

*As built 2026-12-09: Settings is the same page whichever version was last open. There is
no version group: "Change main" is "Change" beside the main on the version's own page,
unlinking lives there too, and what is copied is one app-wide group that the link flow's
"Choose what to copy" also changes.*

- Remove the "Advanced" heading (it is the only section; a heading over everything says
  nothing).
- Group 1, "{Version}" (the version selected in the rail): "Also use your main's" with
  "Game settings" (hint "Camera, nameplates, chat options") and "Chat windows"; "Change
  main"; "Unlink all accounts".
- Group 2, "Linkstone": "Tell me if a game update breaks a link" (hint "Checks when you
  sign in to Windows"), "Show hidden versions", "Include old accounts", "Add a folder by
  hand", "Copy report".
- "Unlink all accounts" is the last row of its group, with an outline red button; its
  dialog title: "Unlink all accounts on Retail?", body per 2.3, buttons [Cancel] [Unlink
  all] (red fill, focus on Cancel).
- "Use Retail's addons on its test realm" with a muted "Later" (unchanged behaviour) moves
  to the bottom of group 1, shown only on Retail.

---

## 8. Other changes, each with its reason

1. **No welcome screen; the pick list is the welcome.** One line of explanation above the
   user's own accounts says what the app does and asks the first question at once. A
   separate welcome screen would be a click that decides nothing.
2. **Start screen shows the mark immediately.** The first build's first second was a blank
   window, which reads as broken.
3. **Account titles become "WoW2", characters move to the line below.** Stable, short,
   matches the Battle.net launcher's account picker (4.2).
4. **Folder names leave rows and cards.** "123456789#2" means nothing to a player and
   doubled every row's visual weight. It stays in details for support.
5. **The review shows only what will change, and folds the rest.** The safety review now
   lists exactly the accounts that will be touched, each with what it loses; accounts left
   out sit folded under "Not linking". Less to read, same protection.
6. **The main is not a row on the review screen.** It is not changed; naming it in the
   summary sentence removes a row that had no toggle and a "Main" box.
7. **The finished screen drops the account list.** It repeated the progress screen. The
   list comes back only when something failed.
8. **"No thanks" is removed from the update offer.** Not pressing "Turn on" is the answer.
   One button instead of two.
9. **"Do this later" on Pick your main.** A user who only came for Forever is never trapped
   in Retail's setup.
10. **"Next: Forever" on the finished screen.** Several versions are linked one after
    another without hunting through Home.
11. **Cancel while waiting for the game.** The first build's waiting screen had no way out.
    Nothing has changed at that point, so leaving is safe.
12. **No green dots.** Dots appear only where the user is needed, so a dot always means
    "look here".
13. **"Use WoW4 anyway" replaces a warning dialog.** The warning is a line under the list,
    and the main button's label carries the consent. One less dialog, same deliberate
    choice.
14. **Two Settings groups instead of one "Advanced" list.** What belongs to the selected
    version is separated from what belongs to the app.
15. **Old accounts folded on Pick your main and Home.** A 2019 licence is not a candidate
    for main for most people and should not push the real choices down.

---

## 9. Data the interface needs from the backend

Types are TypeScript-style for the UI; the Rust core supplies them through `ts-rs` as
today. Times are ISO 8601 with offset; the UI does the wording in 4.6.

### Per version

| Field | Type | Notes |
|---|---|---|
| `id` | string | Stable per install |
| `code` | `VersionCode` | The UI maps code to name and icon (3.1). Includes `wowdev` for Retail alpha |
| `oldInstall` | boolean | Unchanged |
| `lastPlayed` | time or null | Newest `lastPlayed` of any account; drives 6.2 |
| `playedAccountCount` | number | Accounts with at least one character or a game-written file; drives 6.2 and 1b |
| `firstRunState` | `'needsPick' \| 'alreadyLinkedNothingToDecide' \| 'twoMains' \| 'linked'` | Drives 6.4 skipping |
| `card` | `VersionCard` | Unchanged kinds; `newLicence` renamed in text only |
| `statuses` | `AccountStatus[]` | Unchanged |
| `gameRunning` | boolean | Live, for the review screen line (6.5) |
| `battleNetBusy` | boolean | Live, same |

### Per account

| Field | Type | Notes |
|---|---|---|
| `id` | string | |
| `licenceName` | string | "WoW2", the in-game name |
| `licenceIndex` | number | For a stable tiebreak |
| `folder` | string | Details only |
| `nickname` | string or null | |
| `loginGroup` | `{kind:'yours'} \| {kind:'other', n} \| {kind:'legacy'}` | Unchanged |
| `lastPlayed` | time or null | Newest of its characters, or of game-written account files if it has none |
| `characterCount` | number | |
| `topCharacters` | `Character[]` (up to 3) | Newest first, per 4.3. Enough for row and card sizes without the full list |
| `realmSummary` | `{kind:'single', place: Place} \| {kind:'many'} \| {kind:'none'}` | Lets the UI decide "once on the meta line" vs per character (4.4) |
| `oldCharacterCount` | number | Over a year, for details' folded group count |
| `isMain`, `include`, `status`, `reason`, `conditions`, `ownThings`, `shared`, `notes` | as today | Unchanged |
| `addonDataSize` | `'none' \| 'little' \| 'normal'` | For the "far fewer addon settings" note; replaces guessing from the warning enum |

Full character list, fetched when the details panel opens:
`list_characters(versionId, accountId) -> Character[]`, all of them, newest first.

### Per character

| Field | Type | Notes |
|---|---|---|
| `id` | string | Folder-based, stable |
| `name` | string | Display form. Forever two-word names with a space |
| `place` | `Place` or null | See below. Null when nothing is known |
| `lastPlayed` | time or null | From the character folder's game-written files only (`RESEARCH.md`, MA-05); never from anything Linkstone wrote |
| `classId` | number, optional | Later (4.8). Absent today |
| `level` | number, optional | Later (4.8) |

`Place` is `{kind:'realm', name: string}` or `{kind:'playstyle', value: 'pve' | 'pvp' |
'rp' | 'rppvp' | 'hardcore'}`. The UI writes playstyles as "PvE", "PvP", "RP", "RP-PvP",
"Hardcore". For Forever, the core maps a realm folder to a playstyle only when the mapping
is known; otherwise `place` is null, never the raw folder name.

### Plans and results

| Field | Change |
|---|---|
| `AccountPlan.loses` | Unchanged; rendered as "Replaced, and kept in a backup: ..." |
| `AccountPlan.alreadyLinked` | New boolean, so the row can say "Already linked to your main." before the loses line (today it is a note) |
| `Plan.linkCount` | Number of accounts in the linking list, for the summary sentence |
| `ApplyResult.nextVersion` | Version id or null: the next version per 6.2 not yet linked or put off, for "Next: {version}" |
| `HistoryEntry.newMain` | Account id, for "Changed main to WoW3" |
| `put_off_first_run(versionId)` | New command for "Do this later", so the next-version chain and Home know |

---

## 10. Open points for the owner

1. **Classic's name.** "Classic" with no subtitle (this spec) versus "Mists of Pandaria
   Classic", derived from the build's expansion. The second is unmistakable but long, and
   changes when Classic moves on.
2. **Retail test realm 2.** Named after Battle.net's second PTR; Battle.net's own label for
   it was not checked against a real launcher.
3. **Account titles as "WoW2".** This assumes players recognise the launcher's account
   names. If testers don't, switch the title back to the newest character's name and keep
   "WoW2" muted beside it.
4. **"Do this later" on Pick your main.** Remove it if the owner wants first run to be a
   single path.
5. **Status word "Linked" versus "Up to date".** "Linked" fits the one verb; "Up to date"
   said more about freshness. "Needs update" covers the stale case either way.
6. **The trademark fallback in `DESIGN.md`** no longer matters for icons: nothing is drawn
   on them now.
