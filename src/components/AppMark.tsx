import { motion, useReducedMotion } from 'motion/react';
import { t } from '../text/en';
import { dur, ease } from '../ui/motion';

/** Linkstone's mark (placeholder until one is designed): two rounded rings, linked. Never a game icon. */
export function AppMark({ withName = true }: { withName?: boolean }) {
  return (
    <span className="inline-flex items-center gap-2.5">
      <svg width="22" height="22" viewBox="0 0 22 22" fill="none" aria-hidden="true">
        <rect x="1" y="1" width="20" height="20" rx="6" stroke="var(--color-line-strong)" strokeWidth="1.5" />
        <rect x="5.5" y="8" width="7" height="6" rx="3" stroke="var(--color-ink-2)" strokeWidth="1.5" />
        <rect x="9.5" y="8" width="7" height="6" rx="3" stroke="var(--color-accent)" strokeWidth="1.5" />
      </svg>
      {withName && <span className="font-display text-[15px] font-semibold tracking-[0.08em] text-ink">{t.appName}</span>}
    </span>
  );
}

/** The mark large and on its own, for the start screen. */
export function BigMark() {
  return (
    <svg width="56" height="56" viewBox="0 0 22 22" fill="none" aria-hidden="true">
      <rect x="1" y="1" width="20" height="20" rx="6" stroke="var(--color-line-strong)" strokeWidth="0.9" />
      <rect x="5.5" y="8" width="7" height="6" rx="3" stroke="var(--color-ink-2)" strokeWidth="0.9" />
      <rect x="9.5" y="8" width="7" height="6" rx="3" stroke="var(--color-accent)" strokeWidth="0.9" />
    </svg>
  );
}

/**
 * The one authored moment (MOTION.md 3): beside the finished headline, the
 * mark's two rings start 3 px further apart each and slide together once.
 * Reduced motion: it appears already linked, with a fade.
 */
export function LinkMark({ size = 22, delay = 0.08 }: { size?: number; delay?: number }) {
  const reduced = useReducedMotion();
  const s = size / 22;
  const from = reduced ? 0 : 3;
  return (
    <motion.svg
      width={size}
      height={size}
      viewBox="0 0 22 22"
      fill="none"
      aria-hidden="true"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      transition={{ duration: reduced ? 0.2 : dur.quick, delay, ease: ease.out }}
      className="shrink-0"
      style={{ overflow: 'visible' }}
    >
      <motion.rect
        x="2"
        y="7"
        width="10"
        height="8"
        rx="4"
        stroke="var(--color-ink-2)"
        strokeWidth={1.6 / Math.max(s, 0.8)}
        initial={{ x: -from }}
        animate={{ x: 0 }}
        transition={{ duration: dur.bar, delay: delay + 0.08, ease: ease.out }}
      />
      <motion.rect
        x="10"
        y="7"
        width="10"
        height="8"
        rx="4"
        stroke="var(--color-accent)"
        strokeWidth={1.6 / Math.max(s, 0.8)}
        initial={{ x: from }}
        animate={{ x: 0 }}
        transition={{ duration: dur.bar, delay: delay + 0.08, ease: ease.out }}
      />
    </motion.svg>
  );
}
