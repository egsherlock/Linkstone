# Linkstone motion

Written 2026-12-09. How Linkstone moves: every transition, the progress sequence behind
"Link now", and every control's feedback, with exact values a builder can copy. It assumes
the decisions already taken: the main action is "Link now" (with "Linking" and "Linked"
everywhere), buttons sit bottom right with the main one rightmost, version icons carry no
flags or chips, and the first-open flow and account lists are being redesigned. Motion is
therefore specified by pattern (step, row, card, expander, selection) rather than by the
current layouts, so it survives that redesign.

Words in this file: **reduced** means the user's system asks for reduced motion
(`prefers-reduced-motion: reduce`). **Presented** means what the screen shows, which may
trail what the backend has done by a few hundred milliseconds (section 3).

## What exists today (checked 2026-12-09)

- `src/index.css` has four utilities (`fade-in` 180 ms, `rise-in` 220 ms with 4 px,
  `sheet-in` 220 ms with 16 px, `bar-fill` 420 ms) and `spin` (0.9 s linear). All use
  `cubic-bezier(0.16, 1, 0.3, 1)`. This spec keeps that curve and those magnitudes as the
  base and names them.
- The reduced-motion block sets every animation and transition to 0.01 ms and stops the
  spinner. That removes meaningful fades too and leaves a frozen arc that reads as
  "stuck". Section 1 replaces it.
- `.bar-fill` animates `width`, which forces layout every frame. Section 8 replaces it
  with `transform: scaleX()`.
- The Details sheet is a native `<dialog>` that closes instantly (`close()`), so it has an
  entrance but no exit.
- **`motion` is not in `package.json`** (neither `motion` nor `framer-motion` is in
  `node_modules`). Everything below that names `motion` values needs `motion` added
  (`npm i motion`, imported from `motion/react`). Everything marked CSS works without it.
  If the owner prefers no new dependency, sections 2 and 3 can be built with the Web
  Animations API at more effort; the values stay the same.

---

## 1. Principles and tokens

### Principles

1. Motion reports, it never performs: every movement says something happened, is
   happening, or where something went.
2. Calm by default: short distances (4 to 16 px), decelerating curves, no bounce, no loops
   on a settled screen.
3. Fast to answer, unhurried to conclude: a press answers within 80 ms; a finished
   account gets a full third of a second to read as done.
4. One authored moment: the Linkstone mark closing when everything is linked. Nothing
   else celebrates.
5. Reduced motion keeps every fade and colour change and drops every slide, scale and spin.

### Durations

| Token | Value | Used for |
|---|---|---|
| `--dur-instant` | 0 ms | Focus rings, text that must be read at once |
| `--dur-press` | 80 ms | Button and row press-in |
| `--dur-fast` | 120 ms | Hover colours, exits of small things, crossfade out |
| `--dur-quick` | 160 ms | Label crossfade in, tooltips, screen exits |
| `--dur-base` | 220 ms | Routine state changes: notices, toggles, dots, rows |
| `--dur-expand` | 260 ms | Height reveals (expanders, inline confirmations, inserted rows) |
| `--dur-screen` | 320 ms | Screen and step entrances, the Details sheet, ring closing on a row |
| `--dur-bar` | 420 ms | Progress bar fill, the link-mark closing |
| `--dur-highlight` | 1600 ms | One-time "this is new" background fade (new licence, new History line) |
| `--dur-breathe` | 2000 ms | The only allowed loop besides the spinner: "watching for the game to close" |
| `--dur-spin` | 900 ms | One spinner revolution |

### Easing

| Token | Value | Used for |
|---|---|---|
| `--ease-out` | `cubic-bezier(0.16, 1, 0.3, 1)` | Everything that arrives (existing curve) |
| `--ease-in` | `cubic-bezier(0.4, 0, 1, 1)` | Everything that leaves |
| `--ease-in-out` | `cubic-bezier(0.65, 0, 0.35, 1)` | Things that move from one place to another while staying on screen: toggle knob, rail selection, rotating chevrons |
| `--ease-linear` | `linear` | Spinner rotation, the breathe loop |

No spring with overshoot anywhere. No elastic or bounce curves.

### Distances and scales

| Token | Value | Used for |
|---|---|---|
| `--dist-nudge` | 2 px | Row chevron on hover |
| `--dist-rise` | 4 px | Notices, inline messages, labels arriving |
| `--dist-lift` | 8 px | Cards and list blocks arriving on a screen |
| `--dist-step` | 16 px | First-open steps forward and back, content swaps in the shell |
| `--dist-sheet` | 24 px | Details sheet from the right edge |
| `--scale-press` | 0.98 | Buttons and selectable cards while pressed |
| `--scale-dialog` | 0.98 | Modal confirmation entering |

### Stagger

| Token | Value | Rule |
|---|---|---|
| `--stagger-list` | 40 ms | Rows of a list appearing with a screen. Only the first 6 rows stagger (240 ms max); row 7 onwards appears with row 6. |
| `--stagger-reveal` | 24 ms | Items inside an expander (characters). Only the first 8 stagger; the rest appear with the 8th. |
| `--stagger-tips` | 60 ms | The finished screen's tips and notes. |

### CSS custom properties

Add to the `@theme` block in `src/index.css` (Tailwind 4 exposes `--ease-*` and these
custom names as utilities where it has a namespace, and as plain variables otherwise):

```css
@theme {
  --dur-instant: 0ms;
  --dur-press: 80ms;
  --dur-fast: 120ms;
  --dur-quick: 160ms;
  --dur-base: 220ms;
  --dur-expand: 260ms;
  --dur-screen: 320ms;
  --dur-bar: 420ms;
  --dur-highlight: 1600ms;
  --dur-breathe: 2000ms;
  --dur-spin: 900ms;

  --ease-out: cubic-bezier(0.16, 1, 0.3, 1);
  --ease-in: cubic-bezier(0.4, 0, 1, 1);
  --ease-in-out: cubic-bezier(0.65, 0, 0.35, 1);

  --dist-nudge: 2px;
  --dist-rise: 4px;
  --dist-lift: 8px;
  --dist-step: 16px;
  --dist-sheet: 24px;
  --scale-press: 0.98;
  --scale-dialog: 0.98;

  --stagger-list: 40ms;
  --stagger-reveal: 24ms;
  --stagger-tips: 60ms;
}

/* Reduced motion: keep time and opacity, remove travel, scale and rotation. */
@media (prefers-reduced-motion: reduce) {
  :root {
    --dist-nudge: 0px;
    --dist-rise: 0px;
    --dist-lift: 0px;
    --dist-step: 0px;
    --dist-sheet: 0px;
    --scale-press: 1;
    --scale-dialog: 1;
    --stagger-list: 0ms;
    --stagger-reveal: 0ms;
    --stagger-tips: 0ms;
    --dur-screen: 200ms;  /* a plain crossfade does not need 320 ms */
    --dur-expand: 0ms;    /* heights jump; their content still fades */
    --dur-bar: 0ms;
  }
}
```

The existing blanket rule (`animation-duration: 0.01ms !important` on `*`) is deleted.
Each keyframe reads the tokens, so the reduced values above do the work.

### `motion` library values

One module, `src/ui/motion.ts`, is the only place numbers live in TypeScript:

```ts
export const ease = {
  out: [0.16, 1, 0.3, 1],
  in: [0.4, 0, 1, 1],
  inOut: [0.65, 0, 0.35, 1],
} as const;

export const dur = {
  press: 0.08, fast: 0.12, quick: 0.16, base: 0.22, expand: 0.26,
  screen: 0.32, bar: 0.42, highlight: 1.6, breathe: 2.0, spin: 0.9,
} as const;

export const dist = { nudge: 2, rise: 4, lift: 8, step: 16, sheet: 24 } as const;
export const stagger = { list: 0.04, reveal: 0.024, tips: 0.06 } as const;

export const t = {
  enter: { duration: dur.screen, ease: ease.out },
  exit: { duration: dur.quick, ease: ease.in },
  state: { duration: dur.base, ease: ease.out },
  move: { duration: 0.26, ease: ease.inOut },
  expand: { duration: dur.expand, ease: ease.out },
  collapse: { duration: 0.2, ease: ease.in },
  bar: { duration: dur.bar, ease: ease.out },
} as const;
```

The app root wraps everything in `<MotionConfig reducedMotion="user">`. With that, `motion`
drops transform and layout animations for reduced users and keeps opacity and colour,
which matches the CSS rule above. Where a component needs a different reduced behaviour
(spinner, link mark), it reads `useReducedMotion()` and swaps per the tables below.

---

## 2. Screens and steps

Shared rule for every transition: **what is on both screens does not move.** The window
title bar, the Linkstone mark in the top left, the left rail on the home shell, the version
header (icon and name) on focused screens, and the footer bar itself stay perfectly still.
Only the content between them changes. Buttons in the footer do not slide; their labels
crossfade when a button keeps its slot, and buttons that appear or go simply fade.

Exits always finish or overlap so that the total never exceeds the entrance duration plus
80 ms. Input is accepted from the first frame of the entrance; a click during a transition
interrupts it and jumps to its end.

Focus moves to the new screen's title at the **start** of its entrance (as `ScreenTitle`
does now, with `preventScroll`), so screen readers are never kept waiting for an animation.

### First-open steps (any step-to-step flow)

| | Forward | Back |
|---|---|---|
| Outgoing content | opacity 1 to 0, x 0 to `-16 px`, 160 ms `ease-in` | opacity 1 to 0, x 0 to `+16 px`, 160 ms `ease-in` |
| Incoming content | starts at 80 ms; opacity 0 to 1, x `+16 px` to 0, 320 ms `ease-out` | starts at 80 ms; x `-16 px` to 0, otherwise the same |
| Total | 400 ms | 400 ms |
| Footer | Buttons that keep their slot crossfade their label (120 out, 160 in). New buttons fade in 160 ms at 80 ms. | Same |
| Reduced | Crossfade only: out 120 ms, in 200 ms from 80 ms. No travel. | Same |

*Corrected 2026-12-09: not `mode="popLayout"`. That mode adds a style element, which the
app's content security policy blocks, so in the real app the arriving step was drawn under
the leaving one and jumped. The two steps are stacked in one grid cell instead
(`FocusedLayout` in `src/components/Layout.tsx`; `docs/DECISIONS.md`).*

`motion`: `AnimatePresence custom={direction}` around the step content, both steps in one grid cell,
variants `{ enter: d => ({ opacity: 0, x: 16 * d }), center: { opacity: 1, x: 0 }, exit:
d => ({ opacity: 0, x: -16 * d }) }`, `transition={t.enter}` and `exit` transition
`t.exit`, incoming `delay: 0.08`.

The step content's own blocks do not stagger on a step change (the whole step moves as
one). Lists inside a step stagger only the first time the flow opens.

### Confirm step to the working screen (pressing "Link now")

*As built 2026-12-09: not a continuation any more. "Link now" is on "Choose what to copy",
which has no account list to carry on from, so the run is a plain screen change: the flow's
layout goes and the working screen's comes, its title rising 4 px and its rows rising 8 px
with the 40 ms stagger, as from Home. The two screens are never drawn together (DIRECTION
24). The flow's own pages (Main, Accounts, What to copy) use the step change above, with
the progress bar of stages in the footer standing still (since 2026-12-10; before, a line
of stages above the steps); only its colours change, over `--dur-base`. "Link now" there cannot be pressed for
400 ms after the page appears (`COPY_SETTLE_MS`), and the footer ignores a held Enter, so a
press meant for the page before never runs the change. The carry-on below is kept as the
record; nothing in the code does it now.*

This was a continuation, not a new screen: the accounts the user just confirmed become the
progress rows. Rows are keyed by account id and keep their identity (`motion` `layout` on
the list and each row, `layoutId` = account id).

| Element | What happens | Timing |
|---|---|---|
| Version header | Stays still. | |
| Title | "Here's what will happen." crossfades to "0 of 4 accounts". | out 120 ms, in 160 ms from 80 ms, 4 px rise |
| Things that only belong to the review (the "what is shared" card, notes under rows, "Everything replaced is backed up first", other versions) | Fade out, then their space closes. | opacity 120 ms `ease-in`, then height via layout 220 ms `ease-in-out` |
| Rows switched off (not included) | Fade out, then the rows below close the gap (FLIP). | opacity 120 ms, layout 220 ms from 120 ms |
| Included rows | Stay in place, then slide up together as the space above closes. Their right-hand control (toggle, "Main" badge excluded) crossfades into the step label "Waiting" with a hollow ring. | crossfade 120 out, 160 in; layout 220 ms `ease-in-out` |
| The main's row, if listed | Collapses out like an excluded row (the working screen lists only the accounts being changed). | as excluded rows |
| Progress bar track | Fades in under the title at its final position. Fill starts at 0. | 160 ms from 160 ms |
| Footer | "Link now" and "Back" fade out. The footer bar is hidden while working (there is nothing to press), so it fades 160 ms and its space is not reclaimed until the finished state (no jump in the content). | 160 ms |
| Total | Settled at 380 ms. Row 1 starts at 320 ms (see section 3). | |
| Reduced | Everything crossfades in place; layout changes jump at 120 ms when the outgoing fade ends. | 120 out, 200 in |

### Entering the working screen from home ("Fix now", "Update 3 accounts", a new licence's "Link now")

No preceding list to carry over. The home shell's content fades out 160 ms `ease-in`; the
focused layout fades in 320 ms `ease-out`, title rises 4 px, rows rise 8 px with 40 ms
stagger. The left rail fades out with the content (the working screen has none); it does
not slide.

### Finished to home ("Done")

| Element | What happens | Timing |
|---|---|---|
| Finished screen content and footer | Fade out. | 160 ms `ease-in` |
| Left rail | Fades in from x `-12 px`. Its selection indicator is already on the version just linked (no slide). | 320 ms `ease-out` from 80 ms |
| Version card | Rises 8 px, fades in. Arrives already in its new state ("All 4 accounts up to date"); it does **not** replay a fix animation the user just watched. | 320 ms from 80 ms |
| Account list | Rows rise 8 px, 40 ms stagger, first 6 only. Statuses arrive already updated. | 320 ms from 120 ms |
| Reduced | Crossfade 200 ms. | |

### Opening and closing account Details (side sheet)

| | Open | Close |
|---|---|---|
| Backdrop | opacity 0 to 1, 220 ms `ease-out` | 1 to 0, 160 ms `ease-in` |
| Sheet | x `+24 px` to 0, opacity 0 to 1, 320 ms `ease-out` | x 0 to `+24 px`, opacity to 0, 160 ms `ease-in` |
| Content | No stagger. Title takes focus at start. | |
| The row that opened it | Keeps its hover-pressed background while the sheet is open, so the link between row and sheet is visible. | Returns to normal 220 ms after close starts. |
| Reduced | Sheet and backdrop crossfade, 200 ms open, 120 ms close. | |

The native `<dialog>` closes instantly, so close is: set `data-closing`, run the exit
animation, call `dialog.close()` on `animationend` (and after a 250 ms safety timeout, in
case the event never fires). Escape and backdrop click go through the same path. Do not
use `@starting-style` / `transition-behavior: allow-discrete` for this: macOS WKWebView
only has them from Safari 17.4/17.5 and older macOS versions would lose the animation or
the close.

### History and Settings (sections inside the shell)

The rail and the page header area do not move. Only the content column changes.

- Outgoing content: opacity to 0, 120 ms `ease-in`.
- Incoming content: from 60 ms, opacity 0 to 1 and y `+4 px` to 0, 220 ms `ease-out`.
  Lists inside do not stagger on section switches (they would on every click and become
  noise).
- Rail selection indicator: slides to the new item within its group; between the versions
  and the pages it fades out and in instead (section 4).
- Switching between versions in the rail is the same transition.
- Reduced: crossfade 120 out, 160 in.

### Confirmation dialogs

Two kinds exist.

**Inline confirmations** (Undo in History, "Change" toggles, "Stop sharing everything",
read-only file "Replace it / Skip"): the panel opens in place below the line that asked.

- Open: height 0 to auto 260 ms `ease-out` (grid rows `0fr` to `1fr`); content opacity 0 to
  1, 180 ms from 60 ms. The button that opened it is replaced by the panel's own buttons,
  so it fades out 120 ms.
- Close (Cancel): content fades 100 ms, height closes 200 ms `ease-in`, the original
  button fades back in 160 ms.
- Focus moves to the panel's first control at the start of the open.
- Reduced: height jumps; content fades 160 ms.

**Modal confirmations** (anything that blocks the whole window, such as the change-main
warning if it stays modal after the redesign):

- Backdrop 0 to 1, 220 ms. Dialog scale 0.98 to 1 and opacity 0 to 1, 220 ms `ease-out`.
- Close: opacity to 0, 140 ms `ease-in`, no scale.
- No delay on the buttons: a confirmation is readable and pressable immediately.
- Reduced: opacity only, 160 ms in, 120 ms out.

---

## 3. The core moment: "Link now"

### Decisions

- **Rows animate in sequence, and the active row is emphasised.** The backend works one
  account at a time, so the screen does too: one row is visibly busy, rows above it are
  done, rows below are waiting. Emphasis is a background change (surface to raised) and a
  brighter label, not movement. Done rows stay at full strength (they are good news); they
  are never dimmed.
- **One indicator carries the whole story:** each row's status glyph is a ring that closes
  as the account goes through its steps, then fills and shows a tick. Working turning into
  linked is literally an open ring becoming a closed one, which echoes the Linkstone mark.
- **The only celebration** is the Linkstone mark's two rings sliding together once beside
  the finished headline. No confetti, no particles, no glow, no sound, no row wave.

### The row glyph

A 16 px SVG (current `StepLabel` slot, 18 px wide), all strokes 1.5 px, one element that
changes state rather than swapped icons, so it can animate between them.

| Presented step | Track ring | Arc | Rotation | Centre | Label |
|---|---|---|---|---|---|
| Waiting | `ink-3`, opacity 0.7 | none | none | empty | "Waiting", `ink-3` |
| Saving a backup | `ink` at 22% | 90 deg, `ink` | spinning, 900 ms per turn, linear | empty | "Saving a backup", `ink` |
| Linking | same | 180 deg | spinning | empty | "Linking", `ink` |
| Checking | same | 270 deg | spinning | empty | "Checking", `ink` |
| Linked | `ok` solid | closes to 360 deg | eases to a stop | `ok` fill, tick in `canvas` | "Linked", `ok-ink` |
| Not changed (failed) | `bad` solid | none | stops | `bad` fill, cross in `canvas` | "Not changed", `bad-ink` |

(For a bring-back run the busy label is "Bringing back" and the done label "Brought back";
the glyph is identical.)

Between steps the arc length grows over 320 ms `ease-out` (`stroke-dashoffset`) while it
keeps spinning. Rotation runs on the SVG group; arc length on the path. With `motion`:
rotation via `animate(rotate, rotate.get() + 360, { repeat: Infinity, ease: 'linear',
duration: 0.9 })`, arc via `pathLength` 0.25 / 0.5 / 0.75 / 1.

### Frame by frame, one account

Times from the moment the row becomes active (presented).

| ms | What the user sees |
|---|---|
| 0 | Row background surface to raised (220 ms `ease-out`). Label crossfades "Waiting" to "Saving a backup" (120 out, 160 in, 4 px rise). Ring track fades from `ink-3` to the 22% track and a 90 deg arc fades in (160 ms) already spinning. |
| 240 (min) | "Linking". Arc grows 90 to 180 deg over 320 ms. Label crossfade as above. Progress bar advances (below). |
| 480 (min) | "Checking". Arc grows to 270 deg. |
| 680 (min) | **Close.** Rotation decelerates to rest at the next whole turn (240 ms `ease-out`); arc grows 270 to 360 deg in the same 240 ms. The ring is closed. |
| 800 | Next row becomes active (overlap: the eye moves on while this row finishes). |
| 920 | Ring stroke and fill go to `ok` (fill opacity 0 to 1, 160 ms). Tick draws (`pathLength` 0 to 1, 200 ms `ease-out`). Glyph scales 0.92 to 1 over 200 ms `ease-out` (no overshoot). Label crossfades to "Linked" in `ok-ink`. Headline count steps ("1 of 4 accounts"). |
| 1120 | Row background raised back to surface (320 ms). Settled. |

### Minimum display times (the presenter)

The backend may finish an account in milliseconds. A small presenter sits between progress
events and the screen (a pure function plus a timer, beside `src/logic/progress.ts`; the
reducer stays the source of truth, the presenter only decides when the screen catches up).

| Presented step | Minimum dwell (4 accounts or fewer) |
|---|---|
| Saving a backup | 240 ms |
| Linking | 240 ms |
| Checking | 200 ms |
| Closing the ring to the tick | 240 ms close + 200 ms tick, next row starts 120 ms into the close |
| Failed | No dwell of its own; shown as soon as the step before it has had its dwell |
| Hold after the last row settles, before the finished state | 200 ms |

So the cadence is **800 ms per account** when the backend is instant.

Rules:

1. **Never backwards.** The presenter only moves forward, matching the reducer's rank.
2. **Real time wins.** If a step really takes longer than its dwell, nothing is added;
   the next step shows the moment its event arrives (and the previous dwell has elapsed).
3. **Skip, don't queue.** If a row has more than one step waiting to be shown, the
   presenter jumps to the latest (one 120 ms crossfade), except that "Linked" and "Not
   changed" are never skipped.
4. **Lag cap.** The screen may trail the backend by at most one account. If the backend
   has finished account k+2 while the screen is on account k, account k+1 is shown with
   every dwell at 120 ms.
5. **More accounts, shorter dwells.** For n > 4 accounts every dwell is multiplied by 4/n,
   floor 120 ms. When the floor is reached the three busy steps merge into one "Linking"
   step of 240 ms.
6. **Padding budget.** Total time added by dwells over a whole run is capped at 4 s. Past
   that, remaining rows go straight to the skip rule.
7. **A long step stays alive.** If one real step lasts over 8 s (large backups), a second
   line fades in under the account name: "Large backup, still working" (`ink-3`, 220 ms).
   The spinner never stops while the backend is working. (Copy is a proposal for the owner.)
8. **Waiting for the game freezes the presenter** (below) and it resumes from where it was.

### The overall progress

- Bar: 6 px track (`raised`), fill `ink-2`, rounded. The fill is `transform: scaleX(p)`
  with `transform-origin: left`, transition 420 ms `ease-out`.
- `p` counts accounts, with partial credit for the presented step of the active row:
  waiting 0, saving a backup 0.2, linking 0.55, checking 0.85, linked or not changed 1.
  `p = sum / total`. It only increases.
- The headline count ("2 of 4 accounts") changes when a tick lands, not when the backend
  reports it. The number crossfades (120 out, 160 in), no rolling digits.
- When the last account is linked and none failed, the fill colour crossfades `ink-2` to
  `ok` over 220 ms (a second fill layer fading in; `background-color` transition is
  acceptable here as it is one small element).
- If the window has more rows than fit, the active row is kept in view with
  `scrollIntoView({ block: 'nearest', behavior: reduced ? 'auto' : 'smooth' })`, unless
  the user has scrolled the list in the last 3 s.

### Four-account run, backend instant

| ms from click | |
|---|---|
| 0 | Press: "Link now" scale 0.98, colour to `gold-press` (80 ms). |
| 0 to 380 | Confirm step becomes the working screen (section 2). Title "0 of 4 accounts". |
| 320 | Row 1 active, "Saving a backup". |
| 560 / 800 | Row 1 "Linking" / "Checking". |
| 1000 | Row 1 ring closes. |
| 1120 | Row 2 active. Row 1 tick at 1240, "1 of 4". Bar 25% plus row 2's credit. |
| 1920 | Row 3 active. Row 2 tick at 2040, "2 of 4". |
| 2720 | Row 4 active. Row 3 tick at 2840, "3 of 4". |
| 3400 | Row 4 ring closes; tick at 3640, "4 of 4"; bar turns `ok`. |
| 3840 | Last tick complete. 200 ms hold. |
| 4040 | Finished arrival starts. |
| 4940 | Finished state fully settled, "Done" focused. |

Roughly 3.5 s of progress for an operation that really took 50 ms: long enough to see four
backups being made and four rings closing, short enough not to feel staged. A run whose
backups really take 20 s shows in about 20.5 s.

### One account fails while the others finish

- The failing row's arc stops where it is and fades (120 ms). The track goes to `bad`, the
  fill to `bad` (160 ms), and the cross draws as two strokes, 100 ms each, the second
  starting at 60 ms. Label "Not changed" in `bad-ink`. **No shake, no flash, no red bar.**
- The reason panel opens under the row: height 0 to auto, 260 ms `ease-out`; content fades
  in 180 ms from 60 ms. The rows below slide down with it (FLIP, 260 ms). Its "Try again"
  button is not shown until the whole run has finished (as today), then fades in 160 ms.
- The run carries on to the next row at the normal cadence. The bar still advances for the
  failed account (it has been handled) but never turns `ok`.
- At the end, no link-mark animation. The headline crossfades to "3 of 4 done." and the
  finished arrival runs without its celebration step (below).
- "Try again" on the row: the panel collapses (200 ms `ease-in`), the row's glyph resets to
  waiting (crossfade 160 ms), the headline goes back to the count, and only that row runs
  the sequence again. Other rows do not move or reset.

### Waiting while the game is open, and the automatic resume

- On `blockedByGame` (or Battle.net updating): the presenter freezes. The active row (or
  the first waiting row) shows "Waiting" with its hollow ring, spinner stopped (the arc
  fades out 160 ms, rotation eases to rest). Nothing spins while nothing is happening.
- The wait notice enters above the rows: opacity and 4 px rise, 220 ms; the rows slide
  down to make room (FLIP 260 ms).
- Inside the notice, a 6 px `warn` dot before "This carries on by itself once it's closed"
  breathes: opacity 1 to 0.4 to 1 over 2000 ms, `linear` sine, infinite. This is the one
  loop allowed on a still screen, because the app is genuinely watching. It pauses when
  the window is hidden or minimised.
- When the game closes: the notice's text crossfades to "World of Warcraft closed. Carrying
  on." with the dot turned `ok` and steady (220 ms). It stays at least 900 ms, then the
  notice fades (160 ms) and collapses (220 ms), the rows slide back up, and the presenter
  resumes with the next row becoming active. (Copy is a proposal for the owner.)
- If the game opens again mid-run, the same notice returns the same way.
- Reduced: no breathing (the dot is steady); everything else as crossfades.

### The arrival of the finished state (no failures)

Times from the end of the 200 ms hold.

| ms | |
|---|---|
| 0 | The progress bar fades (160 ms) and its 6 px space closes (220 ms `ease-in-out`). |
| 0 | Headline "4 of 4 accounts" fades out 120 ms. |
| 120 | Headline "All set. 4 accounts now share your main's setup." fades in, 4 px rise, 320 ms. To its left, a 22 px copy of the Linkstone mark: two rounded rings, the grey one and the gold one, start 3 px further apart each (6 px gap) and at opacity 0. |
| 120 to 280 | Mark fades in (160 ms). |
| 200 to 620 | The two rings slide together to the mark's normal interlinked position, 420 ms `ease-out`. That is the whole celebration: the link closes, once. |
| 360 onward | Tips, notes and the update-notice offer rise in (4 px, 220 ms), 60 ms apart. |
| 480 | Footer fades in (220 ms) with "Done" (main, rightmost) and "Undo". Focus goes to "Done" (headline is already announced by `aria-live`). |
| 900 | Settled. Rows unchanged: their ticks already happened; there is no second wave. |

With failures, the mark is not shown and the rest is identical. For bring-back runs the
mark is not shown either (undoing is not a moment to celebrate).

Reduced: bar and headline crossfade; the mark appears already linked with a 200 ms fade;
tips and footer fade in together at 120 ms.

---

## 4. Micro-interactions

### Buttons (all variants)

| State | Change | Timing |
|---|---|---|
| Hover | Background and border colours as today | 120 ms `ease-out` in, 160 ms out |
| Press | `scale(0.98)` and the variant's active colour | 80 ms `ease-out` in; release 160 ms `ease-out` |
| Focus-visible | 2 px `focus` outline, offset 2 px | instant; never animated |
| Disabled | Colours change; no hover, no press scale; cursor `not-allowed` | 160 ms when a button becomes disabled while visible |
| Busy | Spinner (14 px) fades into the icon slot; label stays; button width locked to its idle width (measure on entry, set `min-width`) so nothing beside it jumps | Shown only if the action has not finished after 150 ms; once shown, stays at least 400 ms; spinner fade 120 ms |
| Reduced | Press has no scale (colour only); everything else unchanged | |

Pressing "Link now" twice is impossible: the button is disabled from the first click.

### Toggles (Include, settings switches)

- Knob travels 16 px (2 to 18 px), 200 ms `ease-in-out`. Track and border colour 200 ms.
- While pressed, the knob widens from 16 to 19 px toward its travel direction
  (`scaleX(1.18)` with the right origin), 80 ms; released, it travels and settles.
- The whole labelled row is the hit area; hovering the row brightens the track border
  (120 ms).
- If turning a toggle changes text elsewhere (the row's "will be replaced" line), that
  line crossfades 160 ms. It does not slide.
- Reduced: knob jumps; colours still fade 160 ms.

### Selectable cards ("Pick another", "Which should everyone use?")

- Hover: border `line` to `line-strong`, background `surface` to `hover`, 120 ms.
- Press: `scale(0.99)`, 80 ms.
- Selected: border to `gold` (160 ms), and a 16 px check badge in the top right scales
  0.6 to 1 and fades in, 200 ms `ease-out`. The previously selected card's border and badge
  fade out together (120 ms). One selected at a time; selection never slides between cards
  (they may wrap and that would look like a glitch).
- No lift, no shadow growth.
- Reduced: no scale on the badge; it fades.

### List rows (accounts, History lines)

- Hover: background to `hover`, 100 ms; chevron (where there is one) moves right 2 px, 160
  ms `ease-out`.
- Press: background to `raised`, 80 ms.
- Rows never move on hover. Rows with no action have no hover.
- Reduced: chevron does not move.

### Expanders ("and 11 more" characters, "Change", "Advanced")

- Chevron rotates 180 deg (down to up), 220 ms `ease-in-out`.
- Region: grid rows `0fr` to `1fr`, 260 ms `ease-out`; content fades in 180 ms from 60 ms.
  Revealed items (character names) rise 4 px with 24 ms stagger for the first 8; the rest
  appear with the 8th.
- Collapse: content fades 100 ms, region closes 200 ms `ease-in`, chevron back 220 ms.
- If the expanded region would end below the visible area, the container scrolls it into
  view (`block: 'nearest'`) after the expand finishes, not during.
- The trigger label may change ("and 11 more" to "Show fewer"); crossfade 160 ms.
- Reduced: height jumps; content fades 160 ms; chevron swaps with a 120 ms crossfade.

### Version list selection indicator (left rail)

- The rail has two groups, the versions and the pages under them (Backups, History,
  Settings), and each has its own background pill (DECISIONS 2026-12-10, the owner's
  words). Within a group the pill is one element that slides to the new item: a `layoutId`
  of its own per group (`rail-selection-<rail>-versions-<n>`, `…-pages-<n>`), 260 ms
  `ease-in-out` (`tr.move`). Text colour of old and new items crossfade 160 ms.
- **Between the groups nothing travels.** The old group's pill fades out where it is
  (`tr.fadeOut`, 120 ms `ease-in`) and the new group's fades in on the item chosen
  (`tr.fadeIn`, 160 ms `ease-out`), both starting together. Each group remembers where its
  pill sat: coming back to that item fades the same element back in from wherever its fade
  had reached, so a quick click back and forth never flashes; coming back to another item
  of that group draws a new element there (a new layout id, so it has nothing to slide
  from) while the old one finishes fading. The rules are `logic/railSelection.ts`.
- Keyboard movement through the rail does the same.
- First paint: drawn in place, no animation. Each rail has its own ids, so coming back
  from another screen never slides the pill in from where an earlier rail had it.
- Hidden drawer: never holds the selection (a hidden version is not open). A version hidden
  while open hands the selection to the first one still shown, which is a slide within the
  versions.
- Reduced: nothing slides. Within a group too, the pill fades out on the old item and in on
  the new (120 ms out, 160 ms in, overlapping).

### The version list: Hide, the Hidden drawer, rows leaving and joining

- **Hide on a row:** fades in 120 ms `ease-out` as the row is pointed at or gets keyboard
  focus; the status dot under it fades out in the same time. No movement.
- **A row hidden:** after the press is saved, the row folds away by grid rows (`.reveal`,
  0fr, 260 ms `ease-out`, content fading 100 ms), then the list is read again, so the rows
  below close up without a jump. The "Hidden" line then appears (or its count changes) with
  no animation of its own.
- **A row shown again:** it joins at its place by the same fold opening (0fr to 1fr,
  260 ms, content fading in 180 ms from 60 ms); the wrapper's classes drop once it has
  opened, so its focus ring is never clipped and focus is kept.
- **The drawer:** opens with `drawer-in` (opacity 0 to 1, rising 8 px, 220 ms
  `ease-out`) and leaves with `drawer-out` (fade and 8 px down, 120 ms `ease-in`), then
  is removed. The line's chevron turns 180 deg with it (220 ms `ease-in-out`). Nothing else
  in the rail or the page moves: the drawer is drawn over the list, not beside it.
- Plain CSS classes and data attributes only: no `motion` layout or presence tricks (no
  `popLayout`, no injected style element; DIRECTION ruling 24).
- **Reduced:** the fold jumps (`--dur-expand` is 0) and the list is read again at once; the
  drawer only fades (its 8 px is `--dist-lift`, 0 there) and is removed at once when
  closed; the chevron swaps without turning.

### Status dots

**"Needs fixing" does not pulse.** Reasons:

- The app is often left open beside the game. A pulsing red dot is a permanent alarm that
  nags and raises anxiety about a problem that is not urgent in seconds; the card already
  says in words what is at stake and offers "Fix now".
- The dot is never the only cue (each status has a word and a colour), so motion adds no
  information, only pressure.
- A permanent loop costs repaints all day and draws the eye away from the one main button.

Instead:

- When a dot's status **changes while the user is looking**, it gets one ring ripple: a
  ring of the new colour scales from 1 to 2.5 and fades from 0.5 to 0, 600 ms `ease-out`,
  once. Colour change of the dot itself 220 ms.
- On screen load, dots appear in their state with no ripple.
- The rail's dot changes the same way.
- Reduced: colour fade only.

The breathing dot in the wait notice (section 3) is different: it shows something live,
and stops as soon as it is resolved.

### Tooltips (truncated reasons, folder names, disabled buttons' explanations)

- Show after 500 ms hover, or immediately on keyboard focus.
- Enter: opacity 0 to 1 and 2 px toward the pointer side, 120 ms `ease-out`. Exit: 80 ms.
- Warm-up: after one tooltip has shown, another shown within 300 ms appears instantly.
- Never cover the thing hovered; never animate position while the pointer moves.
- Reduced: fade only.

### Copy report

- Click: button keeps its width. Its icon and label crossfade (120 out, 160 in) to a tick
  and "Copied". The tick draws (`pathLength` 200 ms).
- Holds 1600 ms, then crossfades back (160 ms). Clicking again during the hold restarts
  the hold.
- `aria-live="polite"` announces "Report copied" once.
- If copying fails, the label becomes "Couldn't copy" in `bad-ink` with the same timing.
- Reduced: crossfades only.

### Undo confirmation and the result

- The inline confirmation opens as in section 2.
- "Bring back" runs the working screen sequence (section 3) without the link mark.
- Back on History: the line that was undone has its "Undo" button crossfade (160 ms) to
  the plain text "Brought back, 9 Dec" in `ink-3`. The new History line for the bring-back
  appears at the top: height 0 to auto 260 ms, content fade 180 ms, and a one-time
  highlight background (`gold` at 8%) that fades to the normal row background over
  1600 ms.
- Reduced: no height animation; highlight still fades (it is colour).

### Text inputs (nickname)

- Focus: border to `focus`, 120 ms; focus ring instant.
- "Save": becomes busy per the button rules; on success the button label crossfades to
  "Saved" for 1200 ms, then back. The account's name in the list and sheet title
  crossfades to the new nickname (160 ms).

---

## 5. State changes on the home screen

Principle: **if the user caused it and watched it happen elsewhere, it arrives already
changed. If it changes under their eyes, it animates once, briefly. If it did not change,
nothing moves.**

| Change | What animates | What simply updates |
|---|---|---|
| Version card "needs fixing" to "up to date", after a fix the user ran | Nothing. The user saw the run; Home arrives already up to date (section 2, "Finished to home"). | Everything |
| The same change discovered by a background check while Home is visible (for example the user fixed it in another way) | Card sentence crossfades (120 out, 220 in, 4 px rise). Tone icon crossfades from the warning icon to the `ok` check, which draws (`pathLength` 280 ms). "Fix now" fades out (120 ms) and the card's height eases to its new size (layout 260 ms). "At stake" line collapses (200 ms). | The timestamp line ("Checked just now") |
| An account's status changes in the list | Dot colour 220 ms with the single ripple (section 4). Status word crossfades 160 ms. Reason line under it collapses or expands (200 / 260 ms). | Row order does not change while visible; if grouping would move the row, it moves on the next visit, not live. |
| Status changes to something worse while visible | As above. The card's message and button appear with the same crossfade plus the button fading in (160 ms from 120 ms). No attention-grabbing beyond the ripple. | |
| A new licence appears | New row inserts: height 0 to auto 260 ms, content fades 180 ms from 60 ms, rows below slide (FLIP). Then a one-time highlight background (`gold` 8%) fades out over 1600 ms. The card's sentence crossfades to "New licence found…" and its buttons fade in. | Count text ("All 4 accounts" to "All 5") crossfades without rolling. |
| A new version appears in the rail | Rail item inserts like a new row (260 ms), with the same one-time highlight. The rail becomes visible if it was hidden (fades 220 ms; content column does not slide: it is re-laid out in one step after the fade). | |
| Background check starts | Nothing for 400 ms. If still running after 400 ms, the card's timestamp line crossfades to "Checking…" with a 12 px spinner. | |
| Background check finishes, nothing changed | "Checking…" crossfades back to "Checked just now" (160 ms). If the check took under 400 ms, nothing visible happens at all. | |
| Background check finishes with changes | Only the changed elements animate, per the rows above. No toast, no banner for good news. | |
| Recovery banners (interrupted last time) | Enter with opacity and 4 px rise (220 ms) at the top of the content; dismiss: fade 120 ms, collapse 200 ms. | |

---

## 6. Loading, empty and skeleton states

### Finding WoW on first open

- 0 to 1000 ms: nothing but the window background and the Linkstone mark (as DESIGN.md
  says, no spinner under a second). This avoids a flash for the common fast case.
- After 1000 ms: a 16 px spinner and "Looking for World of Warcraft…" fade in (220 ms). Once
  shown, it stays at least 600 ms so it never flashes.
- Found: the text fades (120 ms) and step 1 enters as a forward step (section 2).
- Not found: the "Couldn't find World of Warcraft on this PC." screen fades in (220 ms), no
  travel; a failed search is not a forward step.
- "Look again": the button goes busy (section 4); the screen does not reset.
- Reduced: spinner replaced by the static ring with the arc pulsing opacity (below).

### Re-checking on window focus

- No visible loading. Existing content stays exactly as it is, interactive.
- The check is debounced: at most once every 2 s of focus changes.
- Only the "Checking…" line appears, and only after 400 ms (section 5).
- Never a skeleton, never a full-screen spinner, never a disabled screen for a background
  check.

### Skeletons

Used only when a list's data takes over 300 ms and the screen has nothing to show
otherwise (Details opening on a slow drive, History with many restore points).

- Blocks match the real row heights and text line widths so nothing shifts on arrival.
  Colour `raised` on `surface`, radius 4 px.
- No shimmer sweep. Blocks breathe opacity 0.55 to 0.85 over 1600 ms, `ease-in-out`,
  infinite, all in phase.
- Real content crossfades in (180 ms), no stagger.
- Reduced: static blocks at 0.7.

### Long lists of characters

- Collapsed by default ("Brightmane, Stoneleaf and 12 more"); expanding follows section 4.
- More than 8 names: only the first 8 stagger, the rest appear with the 8th.
- More than 40 names: no stagger at all, and rows outside the visible area use
  `content-visibility: auto` with `contain-intrinsic-size` equal to the row height.
- Account lists over 20 rows: no entrance stagger, no FLIP on insert (rows simply appear),
  so long lists never pay for animation.

### Empty states ("Only one account", "Not played on this PC yet", nothing in History)

- Enter like any content (220 ms fade, 4 px rise). Nothing loops. They are informative
  statements, not invitations to animate.

### Spinner in reduced motion

Everywhere a spinner appears, reduced users see the full ring track with a 90 deg arc that
does not rotate; the arc's opacity pulses 1 to 0.45 to 1 over 1600 ms. That still says
"working" without spatial motion. The row glyph keeps its growing arc steps (they are
state, not motion), shown as instant changes.

---

## 7. Sound

**None.** Reasons:

- Users often run it with the game or Battle.net open, voice chat on, music playing. Any
  sound competes with that and gets the app muted or resented.
- Every outcome is already visible and announced to screen readers through `aria-live`.
- The one event that happens when the user is not looking (a game update undid sharing) is
  a Windows or macOS notification, which uses the system's own sound and the user's own
  notification settings. That is the right place for it.
- It avoids an audio asset, a settings toggle to turn it off, and an accessibility
  exception.

---

## 8. Performance and implementation rules

### Properties

- Animate only `transform` and `opacity` wherever the element moves or appears.
- Colour transitions (`background-color`, `border-color`, `color`) are allowed on small
  elements (buttons, dots, toggles, one row at a time). Not on whole lists.
- SVG `stroke-dashoffset` / `pathLength` on the 16 px glyphs and the link mark only.
- Height reveals: grid rows `0fr` to `1fr` on a single container, or `motion` `layout`
  (which uses transforms). Never animate `height`, `width`, `top`, `left` or margins on a
  list's rows directly. Never use `interpolate-size` / `calc-size()` (Chromium only;
  WKWebView lacks it).
- Progress bar: `transform: scaleX(p)`, never `width` (replace today's `.bar-fill`).
- No `filter: blur()`, no `backdrop-filter`, no animated `box-shadow`. The dialog backdrop
  stays a flat translucent colour. Blur and shadow animation are costly on WebView2 with
  integrated graphics and on older Macs, and gain nothing here.
- `will-change: transform` only while an element is animating (`motion` handles this;
  in CSS add it on the animating class only). Never globally.

### Long lists

- One FLIP layout animation per change, scoped to the list that changed (`LayoutGroup`
  around that list only). Never a `layout` prop on the whole page.
- Read all measurements first, then write (motion does this); never interleave
  `getBoundingClientRect` and style writes in a loop.
- Over 20 rows: no stagger and no layout animation (section 6).
- Off-screen rows: `content-visibility: auto`.

### Loops

- Only three loops exist: the spinner, the wait-notice breathing dot, the skeleton
  breathe. Each runs only while its condition is true.
- All three pause (`animation-play-state: paused`, or stop the `motion` animation) when
  `document.visibilityState` is `hidden` and when the Tauri window is minimised or hidden
  (`getCurrentWindow().onFocusChanged` is not enough; listen for the window's minimise /
  hide and `visibilitychange`). WebView2 does not always throttle a minimised window.
- On a settled Home screen with nothing running, the GPU should be idle: verify with the
  WebView2 DevTools Performance panel that no frames are produced for 5 s.

### WebView2 (Windows) and WKWebView (macOS)

- Target Chromium WebView2 and Safari 16.4+ WebKit features only. Do not rely on the View
  Transitions API, `@starting-style`, `transition-behavior`, scroll-driven animations or
  `interpolate-size`; WKWebView on older macOS lacks some of them and the app must look
  the same on both.
- `motion` uses the Web Animations API where it can, which both support.
- Avoid animating anything under the native title bar region or the window's edges; never
  animate the window itself (size, position, opacity). Tauri window effects (Mica,
  vibrancy) are not used.
- Text in a scaled element can shimmer on Windows at fractional scales: the press scale
  (0.98) is short enough not to matter, but never leave text at a non-1 scale at rest.
- Test at 100%, 125% and 150% Windows display scaling: 1 px borders and 2 px distances
  snap differently.

### Testing in the existing vitest setup

`vitest` runs in jsdom (`vite.config.ts`), which runs no real animations and has no
`matchMedia`.

1. **Make the presenter a pure, tested module.** `src/logic/presenter.ts` takes the
   reducer state and a clock and returns the presented state plus the time of its next
   change. Test it like `progress.test.ts` with `vi.useFakeTimers()`:
   - an instant four-account run (row 1 active at 320 ms) presents each step for at least
     its dwell, completes the last tick at 3840 ms and starts the finished state at 4040 ms
     (+/- 1 frame);
   - a slow step adds no time beyond its real length;
   - more than one queued step for a row skips to the latest but never skips "Linked" or
     "Not changed";
   - lag never exceeds one account; padding never exceeds 4 s; n = 12 uses merged steps;
   - steps never move backward;
   - `blockedByGame` freezes the clock and resume continues from the same step;
   - a failure is presented no later than one dwell after it arrives.
2. **Add `src/test/setup.ts`** (registered as `test.setupFiles`) that stubs
   `window.matchMedia` (reduced = false by default, overridable per test) and wraps renders
   in `<MotionConfig reducedMotion="always">` through a test render helper, so `motion`
   completes instantly and existing tests keep their speed.
3. **Presence tests**: after an exit is triggered, assert the element is gone after
   `await vi.advanceTimersByTimeAsync(400)` and that focus has moved to the new title
   immediately (not after the timer).
4. **Token test**: read `src/index.css` as text and assert every token in section 1 exists,
   that the reduced block sets every `--dist-*` to `0px`, and that the old blanket
   `animation-duration: 0.01ms` rule is gone.
5. **No-width-animation guard**: a test that greps `src/**/*.{tsx,css}` for
   `transition: width`, `transition-property: width` and `animate={{ height`/`width` and
   fails on a hit.
6. Visual timing (does it feel right) is checked by hand in the running app with the mock
   backend's `speed` at 0 (instant), 1 and 4, and with Windows "Show animations" off
   (which sets reduced motion in WebView2). The `scripts/screenshots.mjs` run should set
   reduced motion so screenshots never catch mid-animation frames.

---

## 9. Things that must not animate

- Focus rings (appear and move instantly).
- The Linkstone mark in the header, the left rail, the version header and the footer bar
  during transitions.
- Game version icons: never scaled, rotated, recoloured or moved on their own (Blizzard's
  artwork is shown as provided; they move only as part of a whole screen or row).
- Footer buttons' positions: the main button stays rightmost and never slides.
- Error, refusal and safety messages: they fade in, but never shake, flash, bounce or
  pulse. The text of a warning is never revealed letter by letter.
- Numbers: no counting up of account counts, sizes ("Stored: 1.2 GB") or dates.
- Row order in any list while it is on screen.
- The scroll position, except bringing the active progress row or a just-opened expander
  into view.
- Anything on a settled Home screen: no idle loops, no "needs fixing" pulse, no glow.
- The window itself (no animated open, resize or close).
- Text inputs' contents and the caret.
- Disabled controls changing state repeatedly (no flicker of busy spinners under 150 ms).
