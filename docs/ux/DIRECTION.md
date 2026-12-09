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
9. **"Do this later"** stays on the pick screen as a quiet text button, bottom left.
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

## For the owner to confirm when he sees it

- "WoW2" as the account title, with characters beneath (or the newest character as title).
- "Linked" as the healthy status word.
- Classic named by its expansion.
- The pace of the linking sequence (about 3.5 seconds for an instant four-account run).
