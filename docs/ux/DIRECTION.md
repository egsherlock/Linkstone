# Linkstone interface direction (2026-12-09)

The ruling over the specs in this folder. Read this first.

- `FLOW.md`: the flow, vocabulary, version names, account presentation, button rules, the
  data the interface needs. **The base.**
- `CLARITY.md`: a critique as three first-time users. Its fixes apply on top of FLOW.
- `MOTION.md`: motion tokens, transitions, the "Link now" sequence, every control's states.
- `POLISH.md` (2026-12-09, the newest layer, built in the interface's polish pass): the
  visual system (type sizes, radii, surfaces, colour roles), one specification per
  component, screen-by-screen layout fixes, class colours, accessibility. Its wording
  changes are marked **suggestion** and belong to the owner.

Order when they disagree: this file, then the owner's own words below, then POLISH for
look, layout and components (it is the newest and is what is built), then FLOW, then
CLARITY, then MOTION. On wording, POLISH's suggestions do not overrule FLOW or
`src/text/en.ts` until the owner approves them. Together these replace the screens and
wording in `docs/DESIGN.md` wherever they differ; DESIGN.md's safety rules and checks still
stand. DESIGN.md was folded into line with them on 2026-12-09 and describes the screens as
built.

## The owner's words (settled)

- First open must be cleaner.
- No labels, letters, flags or chips on or around a version icon. The name beside it does
  the work.
- The verb is **link**. The main action reads "Link now".
- Buttons sit at the bottom right: the main one rightmost, "Back" to its left.
- Each account must clearly show its characters: realms on Retail-style versions,
  playstyles on Forever. It must not overwhelm people with many or ancient characters.
  Recently played characters lead.
- Nothing confusing, super simple, easy to understand, and it must look great.

## Rulings where the specs differ or left a choice

1. **First screen.** FLOW's single pick list with the suggestion preselected. Heading
   "Which account is your main?", then one line that also defines the word: "The one you
   play most. Linkstone makes your other accounts use its addon settings, keybinds, macros
   and HUD layout." and a quiet safety line: "Nothing changes until you press Link now.
   Everything replaced is backed up first." (CLARITY fix 3). No separate welcome screen.
2. **Account identity.** FLOW's: the title is the nickname if set, otherwise the licence
   name ("WoW2", or the old-style account name for accounts that have one), with recent
   characters on the lines beneath. The same display name is used in every message, card
   and History line that mentions the account (CLARITY fixes 9 and 16). The folder number
   never appears outside the Details panel.
3. **Characters on rows.** Rows and cards show up to three recent characters and "and N
   more" exactly as FLOW 4.7 sizes them; the full list, grouped by realm or playstyle and
   sorted by last played, lives in Details (CLARITY feature 10). Rows keep their order
   (licence number) and are never re-sorted by status.
4. **"Link" with its object.** The review screen's main button is "Link now" as the owner
   asked. Headings, cards and other buttons name what is linked ("Link 3 accounts", "Link
   your Retail accounts") so nobody reads it as linking a Battle.net account.
5. **Status words.** Main, Linked, Needs update, Needs fixing, Not linked, plus "New, not
   linked yet" and "Not checked" (grey, when the app cannot check). One source of truth:
   the version card is never rosier than its worst row, a row never claims more than is
   known, and the main's row always says Main (CLARITY fix 1). Every mock scenario must
   obey this; a test enforces it.
6. **Colour.** Red only for "broken, needs fixing". Amber only for "needs update" and
   questions. Grey for not linked and not checked. No green dots for "fine"; green appears
   only as the success tick while linking and on the finished state.
7. **Review screen.** FLOW 6.5. Accounts that start left out are a quiet second group
   below the linking list: shown open when there are three or fewer, folded behind
   "Not linking (n)" when there are more.
8. **Finished screen.** Keep the ticked account rows from the progress screen in place as
   the proof (compact), with the headline, the Linkstone mark's closing rings (MOTION) and
   at most three short guidance lines. FLOW's "Next: {version}" and bottom-left Undo stand.
9. **"Do this later"** stays on the pick screen as a quiet text button, bottom left, on the
   first open only. *Updated 2026-12-09 (the owner, after his first real run): opened from
   Home, the pick screen has "Back" instead, at the bottom right beside Continue; there is
   somewhere to go back to, so that is the word. The review opened from Home says "Back"
   too, not "Cancel": one word for leaving a screen that Home opened.*
10. **Every card that asks for something carries the button for it** or a short numbered
    how-to (CLARITY fix 2). Waiting screens get Cancel and "Nothing has changed yet."
    (fix 7). Refusals lead with "Nothing was changed." (fix 8).
11. **Take over another tool's setup** (CLARITY feature 2) is in: where an account's addon
    settings point somewhere other than the main, the card offers "Let Linkstone manage
    this", which goes through the normal review screen. Accounts another tool already
    linked to the main correctly are simply "Linked".
12. **Classic's name.** Named by its current expansion when the build tells us ("Mists of
    Pandaria Classic"), falling back to "Classic". Every other name as FLOW 3.1. Names are
    never truncated; the rail is wide enough or the name wraps under itself, not under the
    icon.
13. **Settings.** FLOW 7.5 and CLARITY fix 10: this version, Linkstone, and a separated
    danger area. "Stop sharing everything" becomes "Unlink all accounts" and says exactly
    what it does. *Updated 2026-12-09 (as built): unlinking moved to the version's own page
    ("Unlink one account" and "Unlink all accounts", quiet rows, never red); the copy
    switches are one app-wide group in Settings, not inside a version's card.*
14. **Motion.** MOTION.md as written, including its minimum display times, no pulsing
    dots, and the one flourish (the mark's rings closing). Reduced motion keeps fades and
    drops movement.
15. **Also in:** "Check again" beside the last-checked time; "Fix now" inside a broken
    account's Details; "Show in File Explorer" on History lines; Enter presses the main
    button and Esc cancels or closes; one sentence after an undo saying what is now true.
    The four-line "Is it safe?" panel, one click from the first screen and from Settings.
16. **Out for now:** an "All versions" overview page and "Fix all" (the rail's attention
    dots cover it until someone asks); class colours (later, only if the data is there).
    *Updated 2026-12-09: the data is there (`docs/CHARACTERS.md` section 8), and class
    colours on character names are built (`POLISH.md` 3.6).*
17. **Dev-only things** (scenario switcher, icon sheet) never appear in a production build.

## Rulings from the owner's first real run (2026-12-09)

The owner ran the real app on Retail and Forever and sent screenshots and recordings.
These are the overseer's answers to what he said, built the same day; they override the
specs where they differ, and each waits for his look like the rest of the interface.

18. **One mark for "linked", the same everywhere.** A small two-ring glyph beside the word
    "Linked": in Home's status column, and as a quiet tag on the title line of a review
    row whose account is already linked. The review no longer spends a line per row on
    "Already linked to your main."
19. **Battle.net logins: one rule on every screen.** The main list carries no login
    heading. Accounts on a different Battle.net login are their own group, headed "Another
    Battle.net login", on Home, the pick screen and the review alike; the review says
    "Only link these if they're yours." once under that heading instead of on each row.
    An old-style account is not a group: it sits in the main list and says "Older WoW
    login" beside its name, where "Played 8 days ago" is. Home, the review and the running
    list show accounts in the same order.
20. **No emails on login groups, for now.** The owner asked whether each login could show
    its email. Not built, and the overseer advises against it: research found nothing on
    disk that ties an account folder's number to an email, so a label would be a guess,
    and reading the launcher's files would break the promise that Linkstone handles no
    personal details. Character names are what tell logins apart. The owner has not ruled.
21. **Accounts found already linked.** The note on Home says what Linkstone can still do
    for them (bring keybinds, macros and HUD layout into line) and its button says where
    it goes: "See what will change". On the review, accounts that are already linked are
    never described as about to be linked: the summary says they already are and what
    will be copied; when every account on the list is already linked the caption over the
    switches is "Update", the main button is "Update N accounts" and the run is worded as
    an update; a switched-off row says "Left as it is. It stays linked."; and with nothing
    but addon settings switched on the button is off, because nothing would change.
22. **Say a thing once.** When every row of the review would carry the same "Replaced,
    and kept in a backup" line, it is said once above the list ("On each account, only
    macros are replaced, and kept in a backup."; "only" when other things are copied
    without replacing anything). An account's "changed more recently" notes are one line,
    not one per thing.
23. **After an undo, say why things look the way they do.** The finished screen says
    "Undone." and then, for accounts that are linked afterwards, that they are linked to
    the main as they were before that change (true whether the change undone was a link
    over accounts already linked, or an unlink). Nothing is claimed for an account whose
    undo failed or that is no longer there.
24. **Steps never draw on top of each other.** The step change stacks the leaving and
    arriving steps in one place; it must not depend on anything the app's content
    security policy blocks (an injected style element is what caused the flicker in the
    real app, which the dev browser never showed). A test keeps `popLayout` out.

## For the owner to confirm when he sees it

- "WoW2" as the account title, with characters beneath (or the newest character as title).
- "Linked" as the healthy status word.
- Classic named by its expansion.
- The pace of the linking sequence (about 3.5 seconds for an instant four-account run).
