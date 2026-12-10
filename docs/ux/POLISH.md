# Linkstone polish pass (2026-12-09)

The visual and interaction build list for the first release. It sits under `DIRECTION.md`
and does not overrule it; where it touches wording, the change is marked **suggestion**
and belongs to the owner. It does not repeat `IMPROVEMENTS.md` (product and safety).

Method: an independent read of `src/index.css`, `src/components/`, `src/screens/`,
`src/ui/motion.ts`, `src/text/en.ts`, and about 85 of the screenshots in
`.dev/screenshots/` (980 px) and `.dev/screenshots/860/`, covering every state family
(first run, review, working, finished, Home in each status, Details, dialogs, change main,
History, Settings, look-only, read failures, refusals, interruptions, the linking sequence).
Contrast ratios below were computed (WCAG 2.x relative luminance) against the palette in
`src/index.css`. Nothing here was run in the app.

---

## 1. Verdict in five lines

1. What works: one calm dark theme, a single accent used only for the main action, a
   footer that never moves, real Blizzard icons, plain words, and a linking sequence that
   explains itself. Every text colour in the palette passes AA on every surface.
2. Held back first by **too many boxes that look alike**: good news, warnings, app notices,
   failures and the "Unlink all" area are all bordered cards of the same weight, stacked
   in different orders on different screens (`40-home-found-linked`, `85-interrupted`,
   `91-fail-preview-home`, `92-look-only-home`), so nothing reads as more important.
3. Second, **the same thing is drawn several ways**: the account appears in three formats
   (card, row, Details table) with "Played" in a different place in each; blocked screens
   use four layouts (`16-no-wow`, `88-run-from-zip`, `91-fail-read-scan`, `92-busy`);
   radio marks differ (`77-change-main-which`); notice tones are applied by mood, not rule.
4. Third, **loose system values**: nine type sizes, eight radii, three weights used
   interchangeably, fixed row heights that will clip at 150 percent text, and a hover
   surface that is barely different from the raised one (1.04 to 1).
5. Fix those three and the app looks finished without a single new feature.

---

## 2. System-level fixes

All values go in `src/index.css` `@theme` (Tailwind 4 reads them as utilities). Components
then use the named utility, never an arbitrary `text-[13px]`.

### 2.1 Type scale

In use today: 12, 13, 14, 15, 16, 18, 20, 22, 24 px (nine sizes; 13 px alone appears 83
times, 15 px 20 times as a mix of titles and paragraphs). Target: six.

```css
--text-caption: 12px;  --text-caption--line-height: 16px;  /* reasons under a status, meta */
--text-small: 13px;    --text-small--line-height: 20px;    /* character lines, hints, footer notes */
--text-body: 14px;     --text-body--line-height: 21px;     /* body, buttons, row titles */
--text-lead: 15px;     --text-lead--line-height: 23px;     /* the one intro paragraph under a screen title */
--text-title: 17px;    --text-title--line-height: 24px;    /* card headlines, dialog and Details titles */
--text-display: 24px;  --text-display--line-height: 30px;  /* every screen and page title */
```

Mapping:
- 16 px dialog title (`Dialog.tsx` 65), 18 px Details title (`Details.tsx` 100), 15 px
  card headline (`Home.tsx` 420), 15 px Settings version name (`Settings.tsx` 102) and 15 px
  failure title (`Failure.tsx` 23): all `title` (17).
- 20 px version title on Home (`Home.tsx` 297, 383), 20 px interrupted-game-open title
  (`App.tsx` 578), 24 px focused titles: all `display` (24). History and Settings already
  render at 24; the version page is the odd one out at 20 (`20-home-linked` against
  `70-history`).
- 22 px wordmark (`App.tsx` 544) stays: it is the logo, not type.
- Account card title (15 px semibold, `Account.tsx` 185) and Home row title (14 px medium,
  `Account.tsx` 89): both `body` 14 at weight 600. One account title everywhere.

Weights: three, each with one job.
- 600: screen titles, card headlines, account titles, the primary button label.
- 500: status words, section labels ("Main", "Linked accounts"), secondary button labels,
  character names.
- 400: everything else.
Today `font-semibold` appears 37 times and is used for section labels and buttons alike.

Letter spacing: `display` -0.012em only. Remove the -0.01em on the 20 px title once it
becomes `display`.

### 2.2 Line lengths

- Intro paragraphs (`lead`): `max-width: 60ch`. Already set in most places; `FirstRun.tsx`
  543 uses 62ch and `App.tsx` 643 uses 48ch: make all 60ch.
- Card body text: `max-width: 64ch` so a 656 px card does not run text edge to edge
  (`21-home-patch-unlinked` body runs 580 px).
- Footer note: keep `max-width: 360px`, but see 2.13 for 150 percent text.

### 2.3 Spacing rhythm

A 4 px base, seven steps only: 4, 8, 12, 16, 24, 32, 48. Today 0.5, 1.5, 2.5 and 3.5
Tailwind steps (2, 6, 10, 14 px) appear 40 times. Rules:
- Card padding: 16 px vertical, 16 px horizontal for list rows; 20 px all round for a
  card that holds a message (one value, `px-5 py-4`; today 16/12, 16/14 and 20/16 mix).
- Title to intro: 8. Intro to the first control: 24. Section label to its list: 8.
  Between sections: 32. Page title block to first section: 24.
- Inside a row: title to character line 2; icon to text 12; text to trailing control 16.

### 2.4 Radii

In use: 2, 4, 6 (twice, one as `rounded-md`), 8, 10, 12, `xl`, full. Target four:

```css
--radius-sm: 6px;       /* expander hit area, filter segments, inline text-button focus */
--radius-control: 8px;  /* buttons, inputs, switch track is full */
--radius-card: 10px;    /* cards, notices, list groups */
--radius-dialog: 12px;  /* modal only */
```
Plus `rounded-full` for dots, switch, radio. Replace `rounded`, `rounded-sm`, `rounded-md`
and `rounded-[6px]` with `--radius-sm`; `rounded-[12px]` with `--radius-dialog`.

### 2.5 Borders versus shadows

- Borders carry structure; shadows carry elevation, and only two things are elevated: the
  modal (keep `0 18px 48px rgb(0 0 0 / 0.5)`) and the Details sheet (add
  `-12px 0 32px rgb(0 0 0 / 0.35)` so its edge reads against the scrim; today it is a 1 px
  line, `45-details-64`).
- Cards on canvas: 1 px `line` border, no shadow (as now).
- A card that asks for action: border tinted by tone (2.7). A card that only informs: no
  border at all, `raised` fill. This is the main lever against "every box looks alike".

### 2.6 Surface levels

Today hover `#1a2537` against raised `#182233` is 1.04 to 1: a hovered raised element does
not visibly change. Spread the steps:

```css
--p-canvas:  #0d131d;  /* unchanged */
--p-rail:    #0a0f17;  /* unchanged */
--p-surface: #121a26;  /* cards, rows */
--p-raised:  #182233;  /* selected card, active row while linking, info notice */
--p-hover:   #1d283b;  /* was #1a2537 */
--p-press:   #222e43;  /* was #1e2a3e */
```
Ratios of the quietest text on the new steps: `ink-3` on hover 4.98, on press 4.62 (pass).
Selected rail item uses `raised`, not `hover`, so hover on an unselected item is distinct
from selection. The `raised` background belongs to its group: the versions have one and the
pages (Backups, History, Settings) have another. It slides within a group and fades
between the two, never travelling across the rail (MOTION.md 4, DECISIONS 2026-12-10).

Optional, only if class colours look noisy on the navy (section 3): drop the neutrals'
blue by about a third (`canvas #0e1219`, `surface #141921`, `raised #1a202b`,
`hover #1f2633`). The lifted class colours in section 3 pass on these too (each by a
wider margin, as they are no lighter). Owner's call; not in the top twenty.

### 2.7 Colour roles

Neutrals: `ink` (titles, names, values), `ink-2` (body and secondary), `ink-3` (meta,
waiting, disabled). Accent `#e3b45a`: the one main button, a selected radio and switch,
the text caret. Nothing else: not section labels, not icons, not links.

Status, as `DIRECTION.md` ruling 6, made mechanical:

| Token | Role | Allowed on | Never on |
|---|---|---|---|
| `bad` / `bad-ink` | broken, needs fixing; a run step that failed | status word with a filled dot or cross; the border of a "needs fixing" card; its icon | headings outside that card, buttons (the fix button stays accent), character names |
| `warn` / `warn-ink` | act on this: needs update, a question, new account, game is open | status word with a filled dot; the border and icon of a card that asks for something; footer "answer first" icon | information that needs no action (interruptions that were already put right, look-only, preferences that could not be saved) |
| `ok` / `ok-ink` | the success tick while linking and on the finished state | the row glyph and its word on the working and finished screens; the progress bar's final fill | Home, Details, History. No green dots anywhere. |
| grey (`ink-3`) | not linked, not checked | status word, hollow dot for Not linked only | |

Fix these mismatches:
- `87-preferences`: "can't save its preferences, everything else works" is drawn amber. It
  asks for nothing: make it the info tone.
- `93-run-attention` and `93-recovery-attention`: "delete the extra copy" asks the user to
  act, but is drawn as a grey info card. Make it the warn tone (amber border and icon),
  and keep the bold "Nothing was lost." in `ink`.
- `85-interrupted` and `19-interrupted-first-run`: already put right, nothing to do: info
  tone, single line (correct today; keep).
- `11-review-game-open` draws "game is open" as an amber inline line, `60-waiting-game`
  as an amber boxed banner with a dot. One treatment: the inline amber line (`InlineNote
  tone="warn"`) on both, no box, no dot.

Contrast (all text passes AA; ratios on `surface` / `raised`):
`ink` 14.75 / 13.47, `ink-2` 8.27 / 7.55, `ink-3` 5.85 / 5.35, `bad-ink` 9.17 / 8.38,
`warn-ink` 11.32 / 10.34, `ok-ink` 11.52 / 10.52, `on-accent` on accent 9.58,
on accent-press 7.93.

Failures are non-text (WCAG 1.4.11, 3 to 1 for a control's boundary where the boundary is
what identifies it):
- The nickname input's border `line-strong` on `surface`: **1.52**. Fails. Use a new
  `--p-line-input: #64728a` (3.59 on surface, 3.28 on raised) for inputs only.
- The secondary button's border `line-strong` on canvas: 1.62. Its label identifies it, so
  this is not a failure, but the button reads as nearly borderless on canvas
  (`16-no-wow`, `64-refused-ransomware`). Raise secondary borders to `line-hover`
  `#3a4860` (2.02 on canvas) at rest and `#4a5872` on hover.
- Switch off-state track `raised` with `line-strong` border on `surface`: 1.39. The knob
  (`ink-2`, 7.55 on raised) carries the state, so this passes; keep.
- Disabled primary (`raised` fill, `ink-3` label) is exempt, but see 2.10.

### 2.8 Focus rings

Keep `2px solid var(--color-focus)` (`#7eaaff`, 7.56 on surface), offset 2 px, for
free-standing controls. Two fixes:
- Rows inside a rounded, clipped list card (`Home.tsx` 601, the History lines, the review
  rows) lose the outside ring to the card's clipping. Use an inset ring there:
  `outline-offset: -2px; border-radius: inherit`.
- `ScreenTitle` takes focus on arrival with `outline-none`: right for a heading, keep.

### 2.9 Hover and pressed states

One recipe for every control:
- Primary: hover `accent-hover`, press `accent-press` + scale 0.98 (as now).
- Secondary: hover fill `hover` and border `#4a5872`; press fill `press` + scale 0.98.
- Quiet and text buttons: hover `ink-2` to `ink`, underline to full `currentColor`; no
  fill on hover for text buttons inside sentences; quiet footer buttons get the `hover`
  fill (as now).
- List rows: hover fill `hover`, chevron nudge 2 px (as now). Press fill `press`, no scale
  (rows are too wide for 0.98 to look right; today `.press` scales them: remove `press`
  from row buttons and use colour only).
- Switch and radio: hover raises the ring or track border to `ink-2`.

### 2.10 Disabled states

- Primary disabled (`76-change-main-pick`, `10-review-notes`): `raised` fill and `ink-3`
  label at full opacity read as an inactive secondary. Use the accent at 35 percent
  (`color-mix(in srgb, var(--color-accent) 35%, var(--color-canvas))`) with `on-accent`
  label at 60 percent, so it is visibly the same button, not yet available, and the footer
  note beside it says why (as now).
- Switches: `opacity: 0.45` (as now). Inputs: `ink-3` text, `line` border.
- `cursor: not-allowed` stays.

### 2.11 Icons

In use: 12, 13, 14, 15, 16, 18, 20, 24, 28, 30, 40 px, lucide strokes default 2, custom
glyphs 1.5 and 1.8. Target:
- UI icons (lucide): **16 px, stroke 1.75** inline with text and in buttons; **18 px,
  stroke 1.75** as a card's leading icon. Set `absoluteStrokeWidth` off and pass
  `strokeWidth={1.75}` through one wrapper. Replace the 13, 14 and 15 px uses.
- Row glyph (tick, cross, ring): 16 px, stroke 1.5 (as `MOTION.md`).
- Version icons: 20 px in History lines and filter, 24 px rail and eyebrow, **32 px**
  page title (was 40, `Home.tsx`; 40 px dwarfs a 24 px title, `20-home-linked`).
- The chevron on rows: 16 px `ink-3` (as now).

### 2.12 Density at the small window (860 by 600)

`860/03-pick-main` hides the fourth account and the "1 more account" line;
`860/08-review` shows two rows; `860/10-review-notes` puts the question the footer refers
to below the fold.
- When the window is 640 px tall or less: header 48 px (was 56), focused column top
  padding 8 (was 16), eyebrow-to-title 8 (was 12), title-to-intro 4, intro-to-list 16
  (was 24). Gains about 40 px: one more account row.
- The footer note "Answer the question on WoW5 first." becomes a button that scrolls the
  question into view and focuses its first button (`FooterNote` already takes `onClick`).
- Review rows: drop the per-row "Link" label (5.2) and the row grows no taller than 56 px
  when it has no note.
- Details sheet: at 860 it covers 47 percent of the window (`860/45-details-64`); keep
  400 px but let the scrim click close it (as now) and do not dim the rail.

### 2.13 Text at 150 percent

Fixed heights will clip: `Home.tsx` rows `h-11` and `h-14`, footer `h-[72px]`, the
`h-[42px]` name slot in `Working.tsx` 573, the eyebrow `h-6`. Change each to `min-h-*` of
the same value with vertical padding, so larger text grows the row.

---

## 3. Class colours

### 3.1 Where

Character names, and only character names, in class colour where the class is known:
- Pick your main cards (`03`, `04`, `05`, `06`, `07`, `19`), Change main pick (`76`, `79`).
- Review cards (`08`, `09`, `10`, `11`, `68`, `69`, `93-review-more-notes`).
- Working and finished rows (`12` to `15`, `60`, `62`, `66`, `67`, `93-run-attention`,
  `94-close-held`, the `95` and `96` sequences).
- Home row character lines (`20` to `44`, every version page), Only-one-account card
  (`17`).
- Details character table and its search results (`45` to `55`).

Not in class colour:
- Account titles (WoW1, nicknames, old-style names): they are accounts, not characters.
- "and N more", realms, playstyles, played times: stay `ink-2` / `ink-3`.
- Banners, messages, dialogs, History lines and the rail: they name accounts, not
  characters.
- Characters in a dimmed account (not played for over a year, or "Not linking" on the
  review): plain `ink-3`, no class colour, so dimming still reads as dimming.

### 3.2 The thirteen colours on this app's surfaces

One value per class for every surface (no per-surface switching). Four are lifted: hue
kept, lightness raised, so they still read as the class. Ratios on canvas `#0d131d` /
surface `#121a26` / raised `#182233` / hover `#1d283b` (proposed) / press `#222e43`
(proposed):

| Class | Use | canvas | surface | raised | hover | press | Note |
|---|---|---|---|---|---|---|---|
| Warrior | `#C69B6D` | 7.37 | 6.92 | 6.32 | 5.9 | 5.6 | game value |
| Paladin | `#F48CBA` | 8.25 | 7.75 | 7.08 | 6.6 | 6.3 | game value |
| Hunter | `#AAD372` | 10.88 | 10.21 | 9.33 | 8.8 | 8.3 | game value |
| Rogue | `#FFF468` | 16.31 | 15.31 | 13.98 | 13.1 | 12.4 | game value |
| Priest | `#FFFFFF` | 18.62 | 17.48 | 15.96 | 15.0 | 14.2 | game value |
| Death Knight | `#E8687B` | 5.94 | 5.57 | 5.09 | 4.8 | 4.6 | lifted from `#C41E3A` (3.19 / 2.99 / 2.73: fails) |
| Shaman | `#3D9BFF` | 6.50 | 6.10 | 5.57 | 5.3 | 5.0 | lifted from `#0070DD` (3.87 / 3.63 / 3.32: fails) |
| Shaman, Classic Era | `#F48CBA` | as Paladin | | | | | Era keeps the pink Shaman |
| Mage | `#3FC7EB` | 9.38 | 8.81 | 8.04 | 7.6 | 7.2 | game value |
| Warlock | `#8788EE` | 6.02 | 5.65 | 5.16 | 4.9 | 4.66 | game value |
| Monk | `#00FF98` | 13.97 | 13.12 | 11.98 | 11.3 | 10.7 | game value |
| Druid | `#FF7C0A` | 7.22 | 6.77 | 6.19 | 5.8 | 5.5 | game value |
| Demon Hunter | `#C77DE3` | 6.62 | 6.22 | 5.68 | 5.4 | 5.1 | lifted from `#A330C9` (3.39 / 3.18 / 2.91: fails) |
| Evoker | `#3FB39B` | 7.21 | 6.77 | 6.18 | 5.9 | 5.6 | lifted from `#33937F` (passes canvas 4.98 and surface 4.68, fails raised 4.27 and hover 4.12) |

(Ratios on the proposed hover and press are rounded to one place; every value is at
least 4.6.) Put them in `src/ui/classColours.ts` as one table keyed by version family,
following `CHARACTERS.md` 8.5 for the valid IDs per version, and expose them as CSS
custom properties `--class-1` to `--class-13` so a light theme later swaps one block.

### 3.3 Unknown class

Plain `ink` (the colour character names use today), weight 500. No dot, no icon, no grey
"unknown" marker, nothing else.

### 3.4 The class as a word

- Nowhere in rows or cards: the colour is the class.
- In Details only, the character table gets the class as a native tooltip on the name
  (`title="Death Knight"`), and, below the table, the one quiet line from `CHARACTERS.md`
  8.6, shown only when at least one name is coloured. No class column (it would double
  the table's width for something the colour already says).
- Screen readers: the coloured name carries `aria-label="Thunderhoof, Death Knight"` in
  Details only; elsewhere the name alone (lists stay short to listen to).

### 3.5 Keeping class colour from reading as status

The rule, in two halves:
1. **Class colour only ever sits on a character name.** Character names only appear on
   the second line of a card or row, or in the Details table. Never on a title line,
   never on a status word, never on a heading.
2. **Status colour never stands alone.** Every status is a word plus a glyph (filled dot,
   hollow dot, tick, cross) in the right-hand status column, on the title line. Red or
   amber text without its glyph is not allowed anywhere outside the card that owns it.

With that, a red Death Knight name and a red "Needs fixing" are never on the same line or
in the same column. Two supporting changes:
- Character names at weight 500 (not 600) so they read as names, not alerts.
- The "Needs fixing" reason line under the status (`22-home-link-broke`) stays `ink-3`,
  not red, so red in a row is only ever the word and its dot.

### 3.6 As built (2026-12-09)

**Neutrals: the less-blue set (2.6's option), kept.** Compared on `20-home-linked` and
`38-home-eight-linked` with class-coloured rosters: on the navy neutrals the blue Shaman,
cyan Mage and violet names sat in a blue cast and the gold accent read warmer than it is; on
the graphite set every class colour reads as itself and the page looks cleaner. Accent and
status roles unchanged. `src/index.css` `:root`:

```css
--p-canvas: #0e1219;  --p-rail: #0a0d12;  --p-surface: #141921;  --p-raised: #1a202b;
--p-hover: #1f2633;   --p-press: #252c3a;
--p-line: #232934;    --p-line-strong: #303745;  --p-line-hover: #3c4454;  /* secondary edge at rest */
--p-line-active: #4c5566;  /* secondary edge on hover */   --p-line-input: #677084;  /* inputs only */
--p-ink: #e9ecf1;     --p-ink-2: #aab2bf;   --p-ink-3: #8c95a5;
/* accent #e3b45a, on-accent #1b1305, ok / warn / bad and their -ink: unchanged */
```

**Class colours** (`--class-1` to `--class-13`, `--class-7-era`; `src/ui/classColours.ts`
picks by version and checks the valid IDs per version from `CHARACTERS.md` 8.5). Two values
differ from 3.2: Death Knight lifted further to `#EC7082` and Warlock lifted to `#8F90F0`,
because 3.2's values fall under 4.5 on the pressed row (`#E8687B` 4.35, `#8788EE` 4.41 on
the proposed press). Every class now passes 4.5 on every surface, pressed included (WCAG
2.x, computed):

| Class | Use | canvas | surface | raised | hover | press | Note |
|---|---|---|---|---|---|---|---|
| Warrior | `#C69B6D` | 7.43 | 6.98 | 6.47 | 6.01 | 5.54 | game value |
| Paladin | `#F48CBA` | 8.32 | 7.82 | 7.24 | 6.73 | 6.20 | game value |
| Hunter | `#AAD372` | 10.96 | 10.30 | 9.55 | 8.87 | 8.18 | game value |
| Rogue | `#FFF468` | 16.43 | 15.45 | 14.31 | 13.30 | 12.26 | game value |
| Priest | `#FFFFFF` | 18.76 | 17.64 | 16.34 | 15.18 | 14.00 | game value |
| Death Knight | `#EC7082` | 6.44 | 6.05 | 5.61 | 5.21 | 4.80 | lifted from #C41E3A |
| Shaman | `#3D9BFF` | 6.55 | 6.16 | 5.70 | 5.30 | 4.89 | lifted from #0070DD |
| Shaman, Classic Era | `#F48CBA` | 8.32 | 7.82 | 7.24 | 6.73 | 6.20 | Era keeps the pink Shaman |
| Mage | `#3FC7EB` | 9.45 | 8.89 | 8.23 | 7.65 | 7.05 | game value |
| Warlock | `#8F90F0` | 6.63 | 6.23 | 5.77 | 5.36 | 4.94 | lifted from #8788EE (4.41 on press) |
| Monk | `#00FF98` | 14.08 | 13.23 | 12.26 | 11.39 | 10.50 | game value |
| Druid | `#FF7C0A` | 7.27 | 6.84 | 6.33 | 5.88 | 5.43 | game value |
| Demon Hunter | `#C77DE3` | 6.68 | 6.27 | 5.81 | 5.40 | 4.98 | lifted from #A330C9 |
| Evoker | `#3FB39B` | 7.27 | 6.83 | 6.33 | 5.88 | 5.42 | lifted from #33937F |

| Text | Value | canvas | surface | raised | hover | press |
|---|---|---|---|---|---|---|
| `ink` | `#e9ecf1` | 15.84 | 14.89 | 13.80 | 12.82 | 11.82 |
| `ink-2` | `#aab2bf` | 8.78 | 8.25 | 7.65 | 7.11 | 6.55 |
| `ink-3` | `#8c95a5` | 6.22 | 5.84 | 5.41 | 5.03 | 4.64 |
| `bad-ink` | `#ffa3a3` | 9.85 | 9.25 | 8.57 | 7.97 | 7.35 |
| `warn-ink` | `#f8c886` | 12.15 | 11.42 | 10.58 | 9.83 | 9.06 |
| `ok-ink` | `#93e2bb` | 12.36 | 11.62 | 10.76 | 10.00 | 9.22 |
| `focus` | `#7eaaff` | 8.11 | 7.63 | 7.06 | 6.56 | 6.05 |
| `accent` | `#e3b45a` | 9.78 | 9.19 | 8.51 | 7.91 | 7.29 |

on-accent on accent 9.58 on accent-press 7.93
line-input on surface 3.55 raised 3.29 canvas 3.78
line-hover (secondary edge) on canvas 1.92
raised vs surface 1.08 hover vs raised 1.08 hover vs surface 1.16

Rules as built: class colour only on a character name (cards, rows, review, working and
finished rows, the one-account screen, Details' table), at weight 500; unknown class, a
class the version does not have, an old character and every name in a dimmed account:
plain text, nothing else. Account titles, History, banners, dialogs and the rail never carry
class colour. The class as a word only in Details (a native tooltip and the screen reader's
name), with the one quiet line "Class is read from the game's Adventure Guide setting."
shown when a name there is coloured. Forced colours drops class colours by design.

---

## 4. Primitives

### 4.1 Button (`Button.tsx`)

Inconsistent today: secondary buttons with and without icons in the same footer
(`16-no-wow` "Look again" with icon beside "Find it myself" with icon; `17` "Look again"
as primary with icon); footer button heights match but secondary borders nearly vanish on
canvas; disabled primary looks like secondary (`76`).
Spec:
- Sizes: `md` 36 px high, 16 px horizontal padding, `body` 14 at 600 (primary) / 500
  (others); `sm` 32 px, 12 px padding, `small` 13. Minimum width 88 px for footer buttons,
  so "Back" and "Done" do not look like chips beside a long main label (`13-linked`).
- Radius `--radius-control`. Every variant has a 1 px border (transparent on primary and
  quiet) so forced colours draws an edge (9.5).
- Icons: only where the verb needs one to be recognised (Copy report, Show in File
  Explorer, Add folder). Remove the icons from "Look again", "Find it myself" and
  "Change main"; icons on two of three buttons look accidental.
- Busy: as now (spinner after 150 ms, held 400 ms, width locked).
- Variants `danger` and `dangerFill`: unused on screen today. Remove them until a screen
  needs one, so nobody reaches for red buttons.

### 4.2 Link-style actions (`TextButton`)

"Check again", "Change", "Is it safe?", "History for Retail", "Show in File Explorer",
"Fix WoW4 first". Today underlined at 40 percent, `ink-2`.
- Keep the look. Hit area: 24 px minimum height by vertical padding with negative margin
  (`py-[3px] -my-[3px]`) so the line does not move.
- Use for navigation and secondary actions inside a sentence only. "Fix WoW4 first"
  appears both as a button and a link on one screen (`79-change-main-refused`): keep the
  button, drop the footer duplicate (5.8).

### 4.3 Switch (`Switch.tsx`)

38 by 22, travel 16, knob widens on press. Good. Changes:
- Hit area 44 by 32 via a transparent `::before` (the control is 22 px high).
- Off track `raised` with border `line-hover` (was `line-strong`), knob `ink-2`.
- On track accent, knob `on-accent` (as now).
- Settings uses two switches side by side in one row (`73-settings`, "Game settings |
  Chat windows"). Switches are always one per row, label left, switch right.

### 4.4 Checkbox

None in the app; keep it that way. Multi-select is switches (review) or radio cards.

### 4.5 Radio choice card

Used on pick (`03`), change main pick (`76`), change main which (`77`), unlink one
(`94-unlink-one`). Inconsistent: `77` draws the unselected radio with a filled grey dot
(reads as disabled or selected) and its cards are 46 px single lines while `94` cards
have two lines at a different padding.
Spec:
- Card: `surface`, 1 px `line`, radius card, padding 16; selected `raised` fill, 1 px
  `accent` border (no second ring, no glow).
- Radio: `RadioMark` 18 px, 1.5 px ring `ink-3`, selected ring and 8 px dot `accent`. The
  unselected state is an empty ring everywhere; fix `77`.
- Content: title `body` 600, optional description `small` `ink-2`, 2 px between.
- Gap between cards 8. Whole card is the hit target; arrow keys move selection within
  the group (native radio semantics: `role="radiogroup"`, roving tabindex).
- Motion: dot scales 0.5 to 1 over 200 ms `ease-out` (as now); border colour 120 ms.

### 4.6 Chip and filter chip

Only the History filter (`70-history`). Today three pill buttons, each with an icon, the
selected one only an accent border.
Spec: a segmented control. One container (`surface`, 1 px `line`, radius control,
padding 2), segments 30 px high, `small` 13 at 500, selected segment `raised` fill and
`ink`, others `ink-2`. Version icon 16 px in segments except "All". Shown only when two or
more versions have entries (as now). `role="radiogroup"`.

### 4.7 Input (`Details.tsx` nickname)

Today 36 px, `line-strong` border (1.52: fails 1.4.11), Save beside it always enabled.
Spec: 36 px, `canvas` fill, 1 px `--p-line-input #64728a`, radius control, padding 12,
`body` 14; focus border `accent` plus the focus ring; placeholder `ink-3`. Save is
`secondary sm` and disabled until the value differs from the saved one; Enter saves.

### 4.8 Select or menu

None today. Keep none: every choice is a radio card or switch.

### 4.9 Card

Three kinds, and only three:
- **List group**: `surface`, 1 px `line`, radius card, rows divided by 1 px `line`.
- **Action card** (asks for something): `surface`, 1 px border in tone (`bad/40` or
  `warn/35`), 18 px tone icon, `title` headline, `body` `ink-2` text, actions
  bottom-right in their own row. Always bottom-right: today the button is beside the
  text in `22` and `29` and below it in `21`, `24`, `25`, `85`.
- **Info card** (tells, asks nothing): `raised` fill, **no border**, 16 px `ink-2` icon,
  `body` text, one quiet dismiss ("Got it") at the right.
The healthy summary ("4 accounts linked to WoW1, Checked just now, Check again") stops
being a card (5.10).

### 4.10 List row (`Home.tsx` `AccountRow`)

Today two heights (44 and 56), a hover-only Unlink button overlaid at `right: 112px`, and
`press` scaling a full-width row.
Spec: `min-h-14` (or `min-h-11` single line), padding 16 / 10, title line then character
line (4.13), status column right-aligned with word and glyph, 16 px chevron. Hover fill,
press fill, no scale, inset focus ring. Remove the hover Unlink (section 8).

### 4.11 Dialog (`Dialog.tsx` `Modal`)

Good bones: 440 px, title, body, divided footer, Cancel then action. Changes:
- Title `title` 17; first body sentence `body` `ink` 500 (it is the consequence); the rest
  `ink-2`. Today the first line is bold and the rest varies (`94-unlink-all` has three
  paragraphs of the same weight after it).
- Body max three blocks: consequence, the choice (if any), the safety line. In
  `94-unlink-all` "To put one account's old settings back instead, use History." is a
  fourth block; **suggestion**: fold it into the safety line or cut it.
- Radius `--radius-dialog` 12. Padding 24 / 20.
- Footer buttons `md`, primary rightmost (as now). Initial focus on the primary for
  reversible actions (all of them here are reversible from History).

### 4.12 Toast or notice

No toasts exist; keep it that way. Feedback stays in place (the button's own "Copied",
the row's own status). App-level notices use the info card (4.9).

### 4.13 The account line (card and row)

The owner's "the same account looks the same from one step to the next" is broken today:
- Card (`03`, `08`, `12`): "WoW2  Played 2 days ago" then "Ravelin Twisting Nether ·
  Ostara Draenor · ...".
- Row (`20`): "WoW2" then "Ravelin, Ostara, Duskmantle and 26 more · Played 2 days ago".
- Details: name, realm, when in a table.
Spec, both sizes:
- Line 1: title (`body` 600) then "Played 2 days ago" (`small` `ink-3`) beside it, always.
  Status column at the right on this line.
- Line 2: the character line. Cards keep per-name realms when realms differ (FLOW 4.7);
  rows keep the compact form. Played time is never on line 2. Names in class colour
  (section 3), realms `ink-2`, separators and "and N more" `ink-3`.
- An account with nothing to show: one line, title then "Not played on this PC" `ink-3`
  (as now).

### 4.14 Banner

Same as the action and info cards (4.9). One place: directly under the page title, never
above it. Today it is above the title in `85-interrupted`, `87-preferences` and
`91-fail-preview-home`, below in `40` and `92-look-only-home`. Order when several:
action card (red before amber), then at most one info card. More than one info card:
show the newest, the rest wait.

### 4.15 Progress

6 px track `raised`, fill `ink-2`, turning `ok` at the end (MOTION). Keep. Put the count
("2 of 3") in `small` `ink-2` with tabular figures (as now). Raise the track to 8 px
only if the owner finds it thin; not needed.

### 4.16 Empty state

One pattern for empty and blocked screens alike (5.12): eyebrow if a version is known,
`display` title, `lead` body, optional inline secondary action, buttons in the footer.
No large mark, no vertical centring.

### 4.17 Tooltip

Native `title` only: on truncated character lines (as now), on the Details name for the
class (3.4), on the rail item when a name wraps. No custom tooltip component.

### 4.18 Version icon tile (`VersionIcon.tsx`)

- Sizes: 20, 24, 32 (2.11). No tile, no background, no ring (as now).
- The Classic family files carry Blizzard's "CLASSIC" wordmark under the emblem
  (`89-icons`, `34-home-all-versions`). At 20 and 24 px it renders as unreadable letter
  noise, and the emblem inside the same square is a third smaller than Retail's, so the
  rail looks misaligned. **Owner's decision** (it touches "no letters around the icon" and
  "shown whole and unaltered"): crop those files' `viewBox` to the emblem for sizes under
  32 px. The art stays Blizzard's, at one quality.
- Titan Reforged keeps its empty slot (FLOW 3.3).

### 4.19 The account row's status

Words and glyphs as `Status.tsx`, with the status column a fixed 128 px so words line up
down a list (today they align right but the reason line pushes some up, `23-home-small-fix`).

### 4.20 The character line

Covered in 4.13 and 3. One more rule: the fitted line (`FitLine`) and the card line must
use the same separator (" · ") and the same "and N more" form. Today rows use commas and
cards use middots.

### 4.21 The version list: old installs, Hide, the Hidden line and drawer (as built 2026-12-09, late)

The owner's picture (`.dev/screenshots/proposals/options-hidden-drawer.png`), built in
`Home.tsx` `Rail`.

- **Old install row:** after every other version; name `ink-3` (`body`, 500), "Old
  install" under it in `caption` `ink-3`; the icon gets `.icon-muted` (grayscale, 55 %
  opacity). The row keeps its 44 px minimum and grows to two lines. Its status dot stays.
- **Hide:** a 28 px outlined button (`border-line-hover`, `bg-surface`, `caption` 500
  `ink-2`, eye-off 14 px and the word), 6 px from the row's right, vertically centred,
  over the status dot, which fades while it shows (`.on-row` / `.off-row`). Seen on
  pointer hover (only where the device can hover), while a key has moved focus into the row
  (`:has(:focus-visible)`), and on a touch screen while the row holds focus. Always in the
  accessibility tree with its full name ("Hide Forever").
  Not on the last version shown; hidden below 700 px.
- **Remove (as built 2026-12-10):** on an old install's row in place of Hide, the same
  button: list-x 14 px and "Remove" (82 px wide against Hide's 64, so its right edge lines
  up with every Hide), the same placement, showing, busy and refusal handling. The owner
  approved the words "Remove from list"; the row button is shortened to "Remove" for width,
  with the full meaning in its tooltip and accessible name; awaiting his word. "Remove from
  list" was tried (`93-removed-rail-hover-*-full-words`): 130 px, it covers the name and the
  "Old install" line at 260 and 236 px. The tooltip carries the rest ("Stops showing it here
  and leaves it out of linking and backups. Nothing on your PC is deleted. Put it back in
  Settings."); the same sentence is the button's `aria-describedby` description, in a
  visually hidden span beside it, because a `title` reaches neither the keyboard nor most
  screen readers. Accessible name "Remove Retail (old install) from the list". A removed version is in neither the list nor
  the drawer.
- **Hidden line:** outside the scrolling list, under it, 36 px tall, the list's 10 px side
  inset; `caption`, "Hidden" 500 then the count, `ink-3` (`ink-2` on hover or while open),
  a 14 px chevron-up at the right that turns to point down while open. Not rendered when
  nothing is hidden, so it leaves no gap. Below 700 px: an eye-off icon (15 px) and the
  count, centred, the word kept for screen readers, "N versions hidden" as its tooltip.
- **Drawer:** a raised panel (`bg-surface`, 1 px `line` border on top and sides, top
  corners `card` radius, a soft upward shadow `0 -10px 24px -12px` black 60 %), 6 px
  in from the rail's sides, its foot at the bottom of the versions area, so the line sits
  inside it as its footer. It lies over the bottom of the version list and is never taller than the area
  between the logo and the rail's pages, scrolling inside itself past that. Rows: 44 px,
  icon 24 muted, name `ink-3`, "Old install" under it where it is one, "Show" (eye 14 px
  and the word) as the Hide button's twin. Below 700 px it is a 248 px panel 8 px beside
  the rail, foot aligned with the line, all four corners rounded, with a "Hidden" caption
  on top.
- **Refusal by a row:** one `caption` `ink-3` line under the row it was pressed on
  (`role="status"`), until the next Hide or Show.

---

## 5. Screen by screen

Each entry: what the eye lands on first, whether that is right, then fixes in order.

### 5.1 First run: pick your main (`03`, `04`, `05`, `06`, `07`, `19`)

Eye lands on: the heading, then the gold-bordered selected card. Right.
1. Account line spec (4.13); class colours (3).
2. `04-pick-already-linked`: "Your accounts are already linked to WoW2." sits below the
   list, off-screen at 860. Move it to replace the safety line under the intro (it is the
   most important fact on that screen).
3. "1 more account not played for over a year" expander (`03`): `small` `ink-2`, 8 px
   below the list (today 24).
4. Small window density (2.12).

### 5.2 Review (`08`, `09`, `10`, `11`, `68`, `69`, `93-review-more-notes`)

Eye lands on: the column of gold switches. Wrong: it should be the heading and the list
of accounts; seven identical gold switches (`68`) shout.
1. Remove the visible "Link" word beside every switch; give each switch
   `aria-label="Link WoW2"`. Put one `caption` "Link" above the switch column, right
   aligned, once.
2. The "Change" link after the intro sentence (`08`) is ambiguous: it sits after the list
   of copied things and reads as "change what's copied". It goes back to the main pick.
   Move it next to "WoW1" in the sentence, **suggestion** wording "Change main".
3. Add "What's copied" (section 8.4).
4. Notes inside rows: amber icon notes (`10`) keep `InlineNote` warn, 4 px above;
   the question row's Skip / Replace it buttons `sm` secondary, aligned right.
5. Footer: "Back" (first run) and "Cancel" (`68`, `69`, entering from Home) are both
   right; keep, they are different exits.

### 5.3 Working (`12`, `60`, `94-close-held`, `95-*`, `96-*`)

Eye lands on: the active row. Right.
1. The footer is an empty bar with a top border while linking (`12`, `95-seq-*`). Either
   remove the border while empty, or (**suggestion**) put a footer note there: "Keep
   World of Warcraft closed until this finishes." Prefer the note.
2. `60-waiting-game`: drop the amber box and the breathing dot; amber inline line (2.7).
   "Nothing has changed yet." at footer left (as now).
3. `94-close-held`: info card is right (nothing to do). Keep.

### 5.4 Finished (`13`, `14`, `15`, `62`, `66`, `67`, `93-run-attention`)

Eye lands on: the headline with the mark. Right.
1. Tips (`13`): first tip in `ink` with 500, others `ink-2` (as now); icons 16 px stroke
   1.75 (they are 14 px today). Max three (as now).
2. `15-one-fails`: the failed row expands with a red notice inside the list group. Keep,
   but the notice's sub-line "Put back as it was." becomes `ink-2` (today `ink-3` on a
   red tint, still passing at 5.0, but it is the reassurance and should read).
3. `93-run-attention`: warn tone (2.7); place it below the list, not above: the headline
   is the result, the list proves it, the note is the follow-up.
4. Undo at footer left `quiet` (as now).
5. An account refused because something about it changed after the review
   (`planChanged` on that account, `95-account-changed`): an `info` notice in its row,
   not the red one, "Something about WoW3 changed after you reviewed it, so nothing was
   changed on it.", with a small secondary "Review again" at the notice's right. When it is
   the only account left to deal with, the footer is Done alone (Try again would meet the
   same thing).

### 5.5 Home, a version's page (`20` to `44`)

Eye lands on: today the bordered summary card. For a healthy version it should be the
list; for a broken one the action card.
1. **Healthy summary is not a card.** Move "4 accounts linked to WoW1" under the version
   title as a `body` `ink-2` subtitle with "Checked just now · Check again" after it. No
   tick icon, no box. Boxes now mean "something to do".
2. Title: 32 px icon, `display` 24 title (2.1, 2.11).
3. `40-home-found-linked`: the info notice and the summary card say the same thing. Merge:
   subtitle "4 accounts linked to WoW1", and the info card "Linkstone found these already
   linked." with "Review what's linked" and "Got it". One box.
4. Section label "Main" gets a quiet text action "Change" at its right (8.3).
5. The bottom "Unlink" section: replace the boxed card with two quiet rows (8.1).
6. "Not linked (n)" expander: same style as "Not linking (n)" on review (it is).
7. Status column fixed width (4.19).
8. `42-home-real-machine`: the two "Battle.net login" group labels sit inside the list
   group as grey bands; make them section labels above two separate list groups
   (consistent with "Main" and "Linked accounts").
9. `38-home-eight-linked`: "Raid alt WoW3" nickname with muted licence name: keep.
   Old-style names in capitals (BRAMBLEMOOR) are the user's real data; leave.

### 5.6 Account Details (`45` to `55`, `91-fail-read-characters`)

Eye lands on: the account name, then the characters. Right.
1. Status line under the title (`47` "Linked" in plain bold) uses the status word and
   glyph component, same as the row.
2. "What this account uses from your main" (`47`, `51`) lists "Game settings" and "Chat
   windows": replace with the `COPY-OPTIONS.md` section 6 set; list only what is on, then
   one `small` `ink-3` line "Not copied: Camera, Nameplates, Chat options, Gameplay
   options" for the ones that are off.
3. The bottom bar's "Link this account" switch (`47`, `51`): replace with a secondary
   button "Unlink WoW3" for a linked account and the primary "Link WoW3" for an unlinked
   one (8.1). IMPROVEMENTS 1.1 covers why the switch misleads; this is the visual fix.
4. Main's Details (`45`): add "Change main" as a secondary button in the bottom bar.
5. Character table: names in class colour; columns name, realm, when; `small` 13 for
   realm and when; the search field only above 12 characters.
6. `91-fail-read-characters`: the read failure inside Details uses the quiet form; fine.
   **Suggestion**: "Nothing was changed." is odd for a read (reading never changes
   anything); drop it from read failures.

### 5.7 Unlink dialogs (`94-unlink-one`, `94-unlink-all`, `94-unlink-backup-gone`, `94-unlink-adopted`, `94-unlink-no-space`)

Eye lands on: the selected choice card. Right for `94-unlink-one`.
1. Dialog spec (4.11); radio cards spec (4.5).
2. `94-unlink-all`: four text blocks; cut to three (4.11).
3. Primary stays accent (unlink is undoable from History).

### 5.8 Change main (`76`, `77`, `78`, `79`, `80`)

Eye lands on: the list, with no selection (`76`). Right: the user must choose.
1. `77`: unselected radio drawn as a filled grey dot; fix (4.5). The two choice cards are
   single-line and shorter than every other radio card; give them a description line
   ("Kept and can be brought back" style) or match padding (16) so they are the same card.
2. `79`: the refusal is shown twice (inline under the list and in the footer). Keep the
   inline one with its "Fix WoW4 first" button; the footer shows only the hint "Pick
   another account" or nothing.
3. `76`: the list is ordered WoW2, WoW3, WoW5, WoW4 (by play time). Fine for a pick list,
   but the first-run pick (`03`) orders by licence. Use one order for pick lists: by
   recency, the suggestion first (FLOW). Note it for the owner.
4. Footer "Cancel" (not Back): right, it leaves the flow.

### 5.9 History (`70`, `71`, `72`, `93-history-adopted`, `94-history-from-version`, `94-history-three`)

Eye lands on: the filter row and then the first Undo. The first entry would be better.
1. One list group per day, entries divided by lines, not one card per entry. Halves the
   boxes on screen.
2. Undo: `sm` secondary (as now) but aligned to the entry's title line, not centred.
3. Version icon on each entry: keep only when the filter is "All"; hide when one version
   is chosen.
4. Filter as a segmented control (4.6).
5. "Backups use 98 MB" (`72`): fine; move above "Made by another tool" as a footer line
   of the list, `small` `ink-2`.

### 5.10 Settings (`73`, `81-mac-settings`, `91-fail-settings`, `18-safe-panel`)

*As built 2026-12-09: the version card is gone (it changed with the last version looked at,
and its content loaded after the page, which moved everything under it). Settings opens on
"What Linkstone copies". The shell's scroll area keeps the scrollbar's room
(`scrollbar-gutter: stable`), so a page that scrolls never shifts sideways against one that
does not.*

Eye lands on: the Retail card and its "Change main" button. Acceptable.
1. Replace the two side-by-side switches with the `COPY-OPTIONS.md` section 6 switches,
   one per row, inside the version card: first group "Copied when you link or update"
   (Keybinds, Macros, HUD layout, on), second group "Also copy" (Camera, Nameplates, Chat
   options, Gameplay options, off), each with its hint in `small` `ink-3`. "Chat windows"
   goes.
2. "Change main" without its icon (4.1).
3. `91-fail-settings` looks identical to `73` in the screenshot at this scroll position:
   the failure is not visible above the fold. Put a settings read failure at the top of
   the page.
4. `18-safe-panel`: good. Icons 16 px stroke 1.75; "Got it" primary is right.

*As built 2026-12-10: "Removed from the list" (`93-removed-settings`), after Linkstone and
before Help, only while something is removed. The heading and its hint as the copies
section has them (`small` 500 `ink-2`, then `small` `ink-3`, 64ch); one card; each row the
usual Settings row (16 px sides, 14 px top and bottom): the icon 24 muted, the name `body`
`ink-2`, "Old install" `small` `ink-3` under it, and a secondary `sm` "Put back" with
list-plus 15 px at the right, as "Add folder". A failure is the page's usual notice at the
top.*

### 5.10a Backups (as built 2026-12-09 night, `src/screens/Backups.tsx`)

The owner's picture `backups-page.png`, the parts that work today. Same shell, column
(760 px) and type as History and Settings.
1. **Rail:** Backups, History, Settings under the versions, same item recipe, lucide
   `Archive` 16 px stroke 1.75. Top bar (one version): the same three as `TopLink`s.
2. **Title:** `display`, takes focus on arrival (`tabIndex -1`, no ring), then one `body`
   `ink-2` line saying what a full backup is.
3. **Back up now card:** a list-group surface (`surface`, 1 px `line`, radius card, 20 / 16
   padding) holding `title` "Last full backup: …" over a `small` `ink-2` meta line, the
   primary `md` "Back up now" (archive icon) at the right; under 560 px it drops below,
   full width. Running: the title names the version, the 6 px bar and the counts
   (`small`, tabular, `role=status`, polite) replace the meta line, and a secondary
   "Cancel" takes the button's place. The row keeps a 46 px minimum and the meta line
   its 20 px from the first paint, so nothing moves as the overview loads. Results sit
   under a 1 px divider inside the card: 20 px version icon, name `medium`, outcome
   `ink-2`, a tick (`ink-2`) or amber circle at the right. A whole-press refusal is a
   `warn` notice inside the card.
4. **Backup folder:** `small` `ink-2` heading (focusable target for "See the backup
   folder"), one row in a surface box: folder icon `ink-3`, path `body`, sizes `small`
   `ink-3` (height reserved), "Show in folder" text button and `sm` "Change" at the right.
   State, warnings and the after-change line are `InlineNote`s under a divider.
5. **Your full backups / In an earlier folder:** list groups like History's, rows 12 px
   vertical padding, title `body` `medium` with the "First" mark as a `caption` chip on
   `raised`; meta `small` `ink-2` joined by " · "; problem lines `small` with a 14 px amber
   icon (the words carry the state). "Show in folder" text button at the right; a set of
   several versions shows "Show in folder:" then one named text button per version.
   The page scrolls; no virtualising.
6. **Not built yet:** the picture's "Automatic backups" group (two switches, the "How
   often" segmented control, the background switch) and "What is kept" ("Backups kept"
   segmented control). Their place is between the Back up now card and "Backup folder";
   the picture's "Backup folder" row sat inside "What is kept" and is its own group until
   then. No new motion: `fade-in` on the page, `rise-in` on results and notices, the
   existing bar transition.

### 5.11 Look-only states (`90-look-*`, `92-look-only-*`)

1. `92-look-only-home` offers an enabled "Fix now" primary under a notice saying this copy
   changes nothing. If it is enabled, disable it and put the reason as the hint beside it;
   the button must not invite a press that cannot work.
2. One position for the look-only notice (4.14): under the title, after any action card.
   `91-fail-preview-home` puts it above the title.
3. `90-look-twoMains`, `90-look-otherWindow` and siblings: action card tone by rule (2.7):
   "open in another window" asks the user to act: amber, not the grey info drawn today.
   Rows show "Not checked" in grey (correct).

### 5.12 Blocked and error screens (`16`, `17`, `62`, `63`, `64`, `65`, `79`, `86`, `88`, `91-fail-*`, `92-busy`, `92-held-folder`, `92-refused-unknown`)

Four layouts today: centred with a large mark (`16`), vertically centred left-aligned
(`88`), a centred card (`91-fail-read-scan`), top-aligned (`64`, `92-busy`). Use the
`64` pattern for all: focused layout, top-aligned, eyebrow if known, `display` title,
`lead` body, an inline secondary action if one exists ("Open Windows Security"), footer
buttons. Specifically:
1. `16-no-wow`: drop the large mark (the header already has it); title left-aligned.
2. `88-run-from-zip`: top-aligned like the rest.
3. `91-fail-read-scan`: not a floating card; title "Linkstone couldn't read your World of
   Warcraft folders", body, footer "Copy report" (secondary) and "Try again" (primary).
4. `02-looking`: the spinner arc is nearly invisible on canvas; draw the arc in `ink-2`,
   track `line-strong`.

### 5.13 Interruptions (`19`, `85`, `86`, `93-recovery-attention`, `93-main-folder-changed`)

1. `85`: info card goes under the title (4.14).
2. `93-recovery-attention`: warn tone (2.7), stacked above the subtitle; it replaces the
   healthy subtitle's position, not adds a second box.

---

## 6. Onboarding: the first sixty seconds

**(a) Nothing linked.** `01-starting` splash, `02-looking`, `03-pick`, `08-review`,
linking, `13-linked`. Two pre-screens before content. Show the splash only if the scan
takes over 400 ms; otherwise go straight to the pick screen with the header mark already
in place. The pick screen is calm. Defer: the "1 more account" expander is right where it
is; the safety link is enough. Cut nothing else.

**(b) An old script's links in place.** `04-pick-already-linked` then Home `40`. Calmest
version: on the pick screen the "already linked to WoW2" line replaces the safety line
under the intro (5.1.2), WoW2 preselected; Continue leads to the review where those
accounts read "Already linked to your main" (as `10` does). On Home, one info card, not
two (5.5.3).

**(c) One account only.** `17`. Already calm. The single account card is useful (proves
Linkstone found the right thing). "Look again" as the only, primary button: right.

**(d) Nothing found.** `16`. Make it the standard blocked layout (5.12.1). Two buttons:
"Look again" secondary, "Find it myself" primary (as now) without icons.

Interrupted first run (`19`): the info card above the eyebrow pushes the question down
70 px. Show it as a footer-left note instead ("Linkstone was interrupted last time. WoW2
was put back as it was."), dismissing itself when the user continues.

---

## 7. Motion

Against `MOTION.md`:

Keep, as specified: press scale 0.98 in 80 ms; step slide 16 px, 320 ms `ease-out` with
an 80 ms delay, exit 160 ms `ease-in`; dialog scale 0.98 to 1 in 220 ms, out 140 ms;
sheet 24 px slide in 320 ms, out 160 ms; reveal by grid rows 260 ms; the row glyph and
presenter; the mark's closing rings; the new-row highlight 1600 ms; skeleton breathing.

Remove or change:
- **Breathing dots.** `App.tsx` 577 and `Working.tsx` 490 put `breathe` (2 s opacity loop)
  on an amber dot. `DIRECTION.md` ruling 14 says no pulsing dots. Remove the class; the
  dot is static, or gone with the box (2.7).
- **Row press scale.** Remove `press` from list rows (2.9): a 656 px row scaling 0.98
  moves its edges 6 px, which reads as a jolt.
- **Status dot ripple** (600 ms): keep only when a dot changes to `bad` or `warn` while on
  screen (it explains a change). Never on load (as now).
- **`section-in`** for History and Settings: 220 ms with a 60 ms delay: keep.
- Dialog exit safety timeout 250 ms: keep.

Durations and easings as values (unchanged tokens):
`--dur-press 80ms`, `--dur-fast 120ms`, `--dur-quick 160ms`, `--dur-base 220ms`,
`--dur-expand 260ms`, `--dur-screen 320ms`, `--dur-bar 420ms`;
`--ease-out cubic-bezier(0.16, 1, 0.3, 1)`, `--ease-in cubic-bezier(0.4, 0, 1, 1)`,
`--ease-in-out cubic-bezier(0.65, 0, 0.35, 1)`.

Explains a state: step slide (where you are in a flow), sheet slide (where Details came
from), row glyph (each account's progress), bar, highlight on a new row, ripple on a
status change. Decoration: the finished mark's rings (the one allowed flourish), the
chevron nudge (harmless, 2 px). Nothing else should move.

Reduced motion: as `index.css` (distances 0, scale 1, staggers 0, screen 200 ms, expand
and bar 0, spinner pulses opacity). Add: the row glyph's tick draws instantly (the `.draw`
animation is not covered by the reduced block today; set `--dur-tick: 0ms` there).

The linking pace: 800 ms per account for four or fewer, about 3.6 s for four, scaled for
more (`MOTION.md` 3). Keep it; it is the one moment the user watches and it reads as
careful, not slow. If the owner finds it slow, cut the 200 ms hold before the finished
state first, then the "Checking" dwell to 120 ms; do not shorten the ring close.

---

## 8. Discoverability

### 8.1 Unlinking one account

Today: a quiet "Unlink" appears only on row hover or keyboard focus (`Home.tsx` 616 to
625), and in Details as a switch that, switched off, opens the dialog. The owner did not
find either.
Proposal, no button added to rows:
1. **The "Unlink" section** at the bottom of the version page (`22`, `37`), already
   titled "Unlink", becomes two quiet rows in one list group: "Unlink one account"
   (opens a dialog: radio list of linked accounts, then the existing choice of keep or put
   back) and "Unlink all accounts" (the existing dialog). The person who asks "is there an
   option to unlink?" scans for the word, and it is there.
2. **Details bottom bar**: the switch becomes a visible secondary button "Unlink WoW3"
   (5.6.3).
3. Remove the hover-only button from rows.

### 8.2 The History filter

Shown only when two or more versions have entries; today three pills that look like
tags. A segmented control (4.6) reads as a filter. "History for Retail" on the version page
opens History with that segment chosen (as now).

### 8.3 Change main

Today only in Settings (`73`). Add it where the main is: a quiet "Change" text action at
the right of the "Main" section label on the version page, and a secondary button in the
main's Details bottom bar. Keep it in Settings.

### 8.4 What Linkstone will copy

Today: the review's intro sentence names four things; the switches live in Settings,
labelled "For every game version", and Details lists two stale names. Proposal:
- On the review screen, under the intro, a `small` expander "What's copied" that opens the
  version's copy switches (the same component as Settings, 5.10.1). Closed by default.
- Details lists only what is copied for that version (5.6.2).
- Settings keeps the switches in the version card.

*Superseded the same night by 8.6: the chips are gone (`CopyChips.tsx` removed); what is
copied is its own page, "Choose what to copy", with Settings' own rows. What follows is
kept as the record of what was built.*

*As built, 2026-12-09 late (the owner's decision 1, from a picture): the expander is gone; the
review shows "What's copied" always, as a row of chips (`CopyChips.tsx`).*
- A `small` `ink-2` label "What's copied", 8 below it the first row: Addon settings,
  Keybinds, Macros, HUD layout. 8 below, the second row, led by the `caption` `ink-3` label
  "Game options": Camera, Nameplates, Chat options, Gameplay options. Rows wrap; at 573 CSS
  px (860 at 150 percent text) the first row fits on one line.
- A chip is a real button (`aria-pressed`, one tab stop each, the global focus ring), 32 px
  high, `rounded-full`, 12 px padding, `small` 13 at 500. On: 1 px `accent` border, `accent`
  at 10 percent as the fill, `ink` label, a 14 px check in `accent` before the label. Off:
  1 px `line-hover` border, no fill, `ink-3` label; hover `line-active` and `ink-2`. Colour
  changes over `--dur-fast`, no movement, so reduced motion needs nothing more. In forced
  colours a pressed chip gets a 2 px `Highlight` outline. Never `bg-accent`: the one main
  button stays the only filled accent on the screen.
- Addon settings is always on and disabled (linking is what it is; there has never been a
  switch for it), with the native tooltip "Always copied: this is what linking is."; each
  other chip's tooltip is its Settings hint.
- When a game option is on, the one line under the chips says when they take effect
  (`gameOptionsHint`, `caption` `ink-3`), as it did under the switches.
- The chips edit the review's own copy of the switches for that run, as the folded switches
  did; Settings is unchanged. "Back up everything first" sits right-aligned, 8 below the
  chips; its running and finished line stays where it was.

### 8.5 One review for every version (the owner's decision 3, as built 2026-12-09 late)

Built from the owner's approved picture. `src/screens/LinkAll.tsx`.

*Reshaped the same night by 8.6: the one page became the link flow's pages (a main page per
version without a main, the accounts page with these cards, "Choose what to copy" once).
The entry, the cards, a card that cannot run, the run and the finished screen stand as
below; the chips, the summary that named copied things, and the "already linked" line's
"what each loses" moved to "Choose what to copy".*

- **Entry.** One place: a quiet item under the version list in the rail, "Link all
  versions", with a 16 px `Layers` icon (not the linked glyph, which means a status), styled
  as the History and Settings items (`small`, 36 px high). Shown only when two or more
  versions have something to link (`logic/linkAll.ts`). In the rail because it is about the
  versions the rail lists, it is visible from every section, and it folds to its icon with
  the rail; a version page would have made it look like that version's action.
- **Screen.** The focused layout. Title "Here's what will change", one `lead` sentence over
  every version that is on ("7 accounts on 2 versions will use WoW1's setup."; "their
  main's" when the mains differ; worded as already linked when every account on is), the
  chips (8.4) once, then one card per version, 12 apart, in the rail's order.
- **Card.** A list-group card. Header row (56 px min, wraps at narrow widths): 24 px version
  icon, the name in `body` 600, "Main: WoW1" in `small` `ink-3` with a text button
  "Change", and the version's switch at the right (`Link Retail`, or `Update Retail` when
  every account on is already linked). A 1 px line, then the body in `small`:
  - accounts already linked: one `ink-2` line ("6 accounts are already linked." and, when it
    is the same for every row, "On each account, only macros are replaced, and kept in a
    backup."), then a folded "Show the 6 accounts" with the review's own rows;
  - accounts about to be linked: one line ("1 account will be linked.") and the rows, open;
  - the rest folded behind "Not linking (n)", grouped by Battle.net login as everywhere.
  Rows inside a card run edge to edge, divided by `line`, with the review's switch, tag and
  notes.
- **A card that cannot run from here** is off with its switch disabled, and the body is one
  `InlineNote` line with at most one `sm` secondary button at its right: "Something on Retail
  needs your answer first." with "Review Retail"; "Pick a main for X first." (info tone) with
  "Pick a main"; the game open ("Close it first to include Forever.") with no button, since
  it turns on by itself when the game closes; a hard blocker in the single review's words.
- **Footer** as the single review: the backup reassurance (or why the button is off), Back,
  and "Link now" or "Update N accounts". The look-only build: a preview title and note, no
  main button.
- **Running.** Each version is its own run on the working screen; the eyebrow reads
  "Retail · 1 of 2". Its finished rows stay 1.2 s, then the next version starts; the mark,
  tips and notes wait for the end. An account that fails keeps the working screen with its
  reason and Try again; Done there stops the run.
- **Finished.** The headline as a single run's when every version finished ("Linked. 7
  accounts now use WoW1's setup.", with the mark and the tips), or "1 of 3 versions done."
  and "Linkstone stopped at Classic Era, so the version after it was not started.". One list
  group, a row per version: 24 px icon, name, a line of what is true now, the status word and
  row glyph at the right (Linked / Updated in `ok-ink`, Not changed in `bad-ink`, Not started
  in `ink-3`), and its own quiet "Undo" when it changed something. Under the list, "Each
  version is its own change in History, with its own Undo.". Footer: Done; when the stop was
  a refusal before anything changed, or a cancel while waiting, Done and "Try again", which
  runs that version again and then the ones not started.

### 8.6 The link flow, one decision per page (the owner's picture, as built 2026-12-09)

Built from `.dev/screenshots/proposals/new-flow.png`. `src/screens/FirstRun.tsx` (one
version), `src/screens/LinkAll.tsx` (every version), `src/screens/CopyPage.tsx` (the last
page of both), `src/components/FlowStages.tsx` (the progress bar, drawn by
`FocusedLayout`'s `progress` in `src/components/Layout.tsx`), `src/logic/copyNotes.ts`.

- **Stages** (changed 2026-12-10, the owner's picture
  `.dev/screenshots/proposals/options-steps-top-bottom.png`, "Bottom"). A progress bar in the
  footer bar, its first row, above the reassurance line and the buttons, aligned to the
  content column: three equal segments, 6 px apart, "1 Main", "2 Accounts", "3 What to
  copy". Each is a `caption` 12 label, then 7 px below it a 3 px bar with a 2 px radius. A
  finished stage: an 11 px `accent` tick (stroke 3.2) and its name in `ink-2`, bar `accent`
  at 55 %. The current one: its number in `ink-3`, its name in `ink` 600, bar `accent`. The
  later ones: number and name in `ink-3`, bar `line-hover`. The numbers are the stage's,
  not the page's: the main stage can be several pages and stays "1". 14 px above the labels,
  2 px under the bars, then the footer's own row. Not a control. `FocusedLayout` draws it
  (`progress`) in a still footer bar of its own, with the step's `Footer` row under it, so it
  stays still while a page slides and shows on a page whose step has no buttons; only its
  colours change, over `--dur-base` with `--ease-out`. An ordered list labelled "Steps",
  `aria-current="step"` on the current stage; a finished one is read out as "Main, done";
  the tick, the numbers and the bars are hidden from screen readers.
- **Main.** The pick screen, unchanged. One version: as before. Every version: one page per
  version with no saved main, in the rail's order, each with its version eyebrow; a version
  with a saved main has none. Bottom left, quiet: "Skip Forever", which leaves that version
  without a main; its card then says "Pick a main for Forever first." with "Pick a main".
- **Accounts.** Title "Choose accounts to link", one `lead` sentence that says nothing about
  what is copied ("3 accounts will be linked to WoW1."; "7 accounts on 2 versions will use
  WoW1's setup."; "6 accounts are already linked to WoW1."). One version: the review's rows,
  groups and "Not linking (n)", the caption "Link" or "Update" over the switches, the
  question about another main. Every version: the cards of 8.5. A row carries only what is
  about the account (the Linked tag, another login, an unexpected file, a second main, why
  it is left out). Main button "Continue", off with its reason ("Turn on at least one
  account to link.", "Choose which account is the main first.", "Can't link here. See
  above.").
- **What to copy.** Title "Choose what to copy"; under it, `lead` `ink-2`: "Addon settings
  are always linked. These are copied from your main as well."; then the summary in `body`
  `ink` (the review's summary sentence, with "On each account, only macros are replaced,
  and kept in a backup." when it is the same for every account). Then `CopySwitches` with
  "Select all" (a text button, `small`, right-aligned 8 above the list; "Clear all" when
  every switch is on; addon settings has no switch and is never turned off). A switch here
  is the saved setting (`setSettings`, the same call and failure line as Settings); the
  plan is built again, and "Link now" stays off (faded, `aria-disabled`) until the plan for
  the switches on screen is back. Under a row, 10 below its hint, only when it applies and
  only while the thing is on, `small` lines naming the accounts (and "On Forever, " when
  more than one version is in the run; one line with no names when it is every account):
  amber `CircleAlert` 14 and `ink` for "changed more recently than your main's"; `ink-3`
  for held back ("Keybinds not copied to WoW3: your main has far fewer", "Macros not
  copied: your main's look reset") and a read-only file left alone, with "Replace anyway";
  `ink-2` for a read-only file that will be replaced ("Leave it alone"), what is replaced
  when it differs ("Replaced on WoW2 and WoW3, and kept in a backup."), and the game
  options count ("8 settings change on WoW2 and 10 on WoW3."). A game options file that
  cannot be used is said once under the "Game options" caption. Under the lists,
  right-aligned, "Back up everything first". Footer as the review's: the reassurance, Back,
  "Link now" or "Update N accounts"; the look-only build has no main button.
- **Moving.** Back goes to the page before; from the first page, to where the flow was
  opened. The flow opens at the accounts when the version has a main. A run that comes back
  (the plan changed, the look-only build, Check again) comes back to "Choose what to copy"
  (Check again: the accounts) with the same accounts switched on.

*After the independent review of the flow (2026-12-09 night), as built:*
- **What to copy, top.** Title; one `lead` sentence that only counts ("3 accounts will be
  linked to WoW1."; "7 accounts on 2 versions: 1 will be linked to WoW1, and 6 already linked
  will be brought up to date."); the addon settings line in `body` `ink-2`, with "Addon
  settings are replaced on WoW2 and WoW3, and kept in a backup." under it when it applies;
  then one row over both lists: "Kept for next time. Also in Settings." (`small` `ink-3`) at
  the left and "Select all" / "Clear all" at the right, its accessible name "Select all 7" /
  "Clear all 7". What is replaced is always said under its thing, never in the summary, and
  never for an account the thing is held back for. A save that fails is said just above the
  lists. Each write builds on the one before, so two quick presses both stand.
- **Notes as descriptions.** The lines under a copy switch are its `aria-describedby`; a
  Link-all version switch that is off and unavailable is described by its card's line.
- **Link now waits a moment.** Unpressable for 400 ms after "Choose what to copy" appears
  (both flows), on top of the plan-changed arming; the footer ignores a held Enter.
- **Look-only footer** there: "A preview: nothing here changes your game. What you choose is
  still kept."
- **A recorded main.** "Change" on a Link-all card, and a different pick on a one-version
  main page, open Change main for that version and come back; a link for another main is
  never sent. A card whose plan meets "planChanged" is read again from what is recorded
  once, with "Something on Retail changed, so this is how it stands now."; a card that still
  cannot be read keeps its main and "Change".
- **Link all and a read-only file.** It no longer takes a version out: the line and "Replace
  anyway" are under the thing on "Choose what to copy", and the answer goes in that
  version's request. A version that needs an answer says what the question is ("Classic Era
  needs your answer first: your main has far fewer keybinds than WoW2."). On "Choose what to
  copy", a version that left the run since the accounts page says why (a question, the game
  open, another blocker, its plan not read).
- **Accounts already linked, on a card:** "6 accounts are already linked. They stay linked
  and are brought up to date." ("They stay linked." when nothing beyond addon settings is
  copied). Another login's accounts start as in one version's flow (already linked: on).
- **One version from Link all** ("Review Classic Era"): its pages say "This links Classic Era
  only. The other versions wait in Link all versions.", its button reads "Link Classic Era
  now" (or "Update 3 accounts on Classic Era"), and its finished screen's main button is
  "Link the other versions", back to Link all without that version.
- **An account that is on is never folded away** in "Not linking": after a run comes back
  it is in the main list, and the group opens when one inside it is on.
- **Rail:** an old install sits after the others, greyed, with "Old install" under its
  name (4.21); "Retail (old install)" is how it is named where there is no second line.

---

## 9. Accessibility

**Keyboard order.** Shell: rail (versions, then History, Settings), then page title,
action card buttons, rows, bottom section. Focused screens: content, then footer left,
companion, main. Enter presses the main button and Esc the companion (as `Layout.tsx`).
Add: arrow keys within radio groups and the History filter (roving tabindex); Esc closes
Details and dialogs (as now).

**Visible focus.** 2 px `#7eaaff`, offset 2; inset on rows inside clipped list groups
(2.8). Test the review rows and History entries, which clip today.

**Hit targets (24 by 24 minimum, WCAG 2.5.8).** Fail: inline text buttons ("Check again",
"Change", "Is it safe?", "Show in File Explorer") at about 18 px high; the switch at 22 px
high. Fix per 4.2 and 4.3. Pass: buttons (32 and 36), rows, the Details close (32), radio
cards.

**Names for icon-only controls.** Details close has `aria-label` (good). Each review
switch, once its visible "Link" is removed, needs `aria-label="Link WoW2"`. Version
icons are `aria-hidden` with the name beside (good); the rail item's accessible name is the
version name plus, when present, "needs fixing" or "needs attention" for its dot (today the
dot is silent). The finished screen's mark is decorative: `aria-hidden`.

**Contrast failures.** Text: none. Non-text: nickname input border 1.52 (fix 2.7). Class
colours: Death Knight, Shaman, Demon Hunter fail on every surface and Evoker on raised and
hover at the game's values; the lifted values in 3.2 pass everywhere.

**Windows High Contrast (forced colours).** Today:
- The primary button has no border, so in forced colours it is text on Canvas with no
  edge. Give every button a 1 px border (transparent normally) (4.1).
- Status dots, the radio's inner dot, the switch knob (inline `background`) and the
  progress fill are backgrounds, which forced colours removes. Add:

```css
@media (forced-colors: active) {
  .status-dot, .radio-dot, .switch-knob, .bar-fill, .row-glyph { forced-color-adjust: none; background: CanvasText; }
  [aria-checked='true'] .switch-knob, .radio-dot { background: Highlight; }
  .card-selected { outline: 2px solid Highlight; }
  :focus-visible { outline-color: Highlight; }
}
```
  (Class names are placeholders for the elements in `Status.tsx`, `RadioMark.tsx`,
  `Switch.tsx`, `Working.tsx`; add them.)
- Class colours are dropped in forced colours by design; the names stay as text.

**Text at 150 percent.** Fixed heights clip (2.13). The footer note wraps to three lines at
150 percent in 860 width; let the footer grow (`min-h-[72px]`, padding 16).

**Screen-reader flow.** `ScreenTitle` focuses on arrival (good). The working screen's
counter should be `aria-live="polite"` and announce only on each tick, not each step.

---

## 10. Top twenty, ranked

The first ten give the biggest visible difference for the least risk.

1. **S** Healthy summary leaves its box: one subtitle line under the version title
   (5.5.1). Boxes now mean action.
2. **S** One notice position and tone rule: under the title, action cards before one info
   card; fix the tone of `87`, `93-run-attention`, `93-recovery-attention`, `90-look-otherWindow` (2.7, 4.14).
3. **S** Type scale to six tokens and three weights; version page title to 24 with a 32 px
   icon (2.1, 2.11).
4. **S** One account line: "Played" beside the title everywhere, same separators in rows
   and cards (4.13, 4.20).
5. **M** Class colours on character names with the four lifted values and the two-part
   rule (3).
6. **S** Review: remove the per-row "Link" word, one caption above the switches (5.2.1).
7. **S** Remove breathing dots and the row press scale (7).
8. **S** Radii to four tokens; secondary button border to `line-hover`; hover and press
   surface steps (2.4, 2.6, 2.7).
9. **S** Blocked and empty screens on one top-aligned layout; drop the big mark from
   `16-no-wow` (5.12).
10. **M** Unlink made visible: "Unlink one account" in the Unlink section, a button in
    Details, hover button removed (8.1).
11. **M** Settings copy switches per `COPY-OPTIONS.md` 6, one per row; Details lists the
    same set (5.10.1, 5.6.2).
12. **S** "Change" beside the Main section label and in the main's Details (8.3).
13. **S** Action cards: actions always bottom-right; info cards borderless on `raised`
    (4.9).
14. **S** History: one list group per day, Undo on the title line, segmented filter (5.9,
    4.6).
15. **S** Disabled primary as faded accent, not grey (2.10).
16. **S** Fixed heights to minimum heights; footer grows (2.13).
17. **M** Forced-colours rules and button borders (9).
18. **S** Hit areas for text buttons and switches (4.2, 4.3); input border `#64728a` (4.7).
19. **S** Small window density below 640 px tall; footer note scrolls to the question
    (2.12).
20. **M** Review "What's copied" expander reusing the Settings switches (8.4). *Replaced
    by the always-showing chips (8.4, as built).*

Owner decisions raised here (not in the list): cropping the Classic icons' wordmark under
32 px (4.18); the optional less-blue neutrals (2.6); every wording item marked
**suggestion** above.
