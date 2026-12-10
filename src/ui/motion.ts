// The only place motion numbers live in TypeScript (MOTION.md section 1).
// CSS reads the same values as custom properties in src/index.css.
export const ease = {
  out: [0.16, 1, 0.3, 1],
  in: [0.4, 0, 1, 1],
  inOut: [0.65, 0, 0.35, 1],
} as const;

export const dur = {
  press: 0.08,
  fast: 0.12,
  quick: 0.16,
  base: 0.22,
  expand: 0.26,
  screen: 0.32,
  bar: 0.42,
  highlight: 1.6,
  breathe: 2.0,
  spin: 0.9,
} as const;

export const dist = { nudge: 2, rise: 4, lift: 8, step: 16, sheet: 24 } as const;
export const stagger = { list: 0.04, reveal: 0.024, tips: 0.06 } as const;

export const tr = {
  enter: { duration: dur.screen, ease: ease.out },
  exit: { duration: dur.quick, ease: ease.in },
  state: { duration: dur.base, ease: ease.out },
  move: { duration: 0.26, ease: ease.inOut },
  expand: { duration: dur.expand, ease: ease.out },
  collapse: { duration: 0.2, ease: ease.in },
  bar: { duration: dur.bar, ease: ease.out },
  /** A background appearing or leaving in place, with no travel: the rail's selection between its groups. */
  fadeIn: { duration: dur.quick, ease: ease.out },
  fadeOut: { duration: dur.fast, ease: ease.in },
} as const;

/** Stagger delay for the i-th row: only the first six stagger (MOTION.md 1). */
export const listDelay = (i: number, base = 0) => base + Math.min(i, 5) * stagger.list;

/** Step-to-step variants for the first-open flow (MOTION.md 2). `custom` is +1 forward, -1 back. */
export const stepVariants = {
  enter: (d: number) => ({ opacity: 0, x: dist.step * d }),
  center: { opacity: 1, x: 0, transition: { ...tr.enter, delay: 0.08 } },
  exit: (d: number) => ({ opacity: 0, x: -dist.step * d, transition: tr.exit }),
};
