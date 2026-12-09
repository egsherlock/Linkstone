import { useEffect, useId, useState } from 'react';
import { motion, useReducedMotion } from 'motion/react';
import markUrl from '../assets/linkstone-mark.svg';
import { t } from '../text/en';
import { dur, ease } from '../ui/motion';

/**
 * Linkstone's mark: two holed stones, linked (src/assets/linkstone-mark.svg).
 * Shown from the file itself wherever it stands still; the finished state
 * draws the same geometry inline so its two parts can close together.
 */
export function AppMark({ withName = true, nameClass = '' }: { withName?: boolean; nameClass?: string }) {
  return (
    <span className="inline-flex items-center gap-2">
      <img src={markUrl} width={24} height={24} alt="" aria-hidden="true" draggable={false} className="block select-none" />
      {withName && <Wordmark className={`text-[15px] tracking-[0.08em] ${nameClass}`} />}
    </span>
  );
}

const DISPLAY_FONT = '600 16px "Cinzel Variable"';
const fontReady = () => typeof document === 'undefined' || !document.fonts || document.fonts.check(DISPLAY_FONT);
// Ask for the display font as soon as this module loads, so it is usually in by the first paint.
if (typeof document !== 'undefined' && document.fonts && !fontReady()) void document.fonts.load(DISPLAY_FONT).catch(() => undefined);

/**
 * "Linkstone" in the display font. Until the font is in, the word holds its
 * place unseen rather than flashing in a stand-in font; it fades in when the
 * font arrives, or after 400 ms whatever happens. Nothing else waits for it.
 */
export function Wordmark({ className = '' }: { className?: string }) {
  const [ready, setReady] = useState(fontReady);
  useEffect(() => {
    if (ready) return;
    let live = true;
    const show = () => live && setReady(true);
    const id = window.setTimeout(show, 400);
    document.fonts.load(DISPLAY_FONT).then(show, show);
    return () => {
      live = false;
      window.clearTimeout(id);
    };
  }, [ready]);
  return (
    <span className={`font-display font-semibold text-ink transition-opacity duration-150 ${ready ? 'opacity-100' : 'opacity-0'} ${className}`}>
      {t.appName}
    </span>
  );
}

/** The mark large and on its own, for the start screen and the "couldn't find WoW" screen. */
export function BigMark({ size = 64 }: { size?: number }) {
  return <img src={markUrl} width={size} height={size} alt="" aria-hidden="true" draggable={false} className="block select-none" />;
}

// The mark's geometry, in the file's 32-unit space (its view box crops to 1.75 to 30.25).
const STONE = { x: 3.5, y: 7, width: 16, height: 13, rx: 5.5 } as const;
const GOLD = { x: 12.5, y: 12, width: 16, height: 13, rx: 5.5 } as const;
const STROKE = 3.25;
const CUT = 6.25;

/**
 * The one authored moment (MOTION.md 3): beside the finished headline the
 * two stones start apart and slide together once, closing the link. Each
 * stone's cut moves with the stone that makes it, so the weave stays true
 * through the whole movement. Reduced motion: it appears already linked,
 * with a fade.
 */
export function LinkMark({ size = 28, delay = 0.08 }: { size?: number; delay?: number }) {
  const reduced = useReducedMotion();
  const id = useId().replace(/:/g, '');
  // Units in the 32-unit space: 3 px apart each at 28 px is about 3.3 units.
  const from = reduced ? 0 : (3 * 28.5) / size;
  const slide = { duration: dur.bar, delay: delay + 0.08, ease: ease.out };
  const stone = { initial: { x: -from }, animate: { x: 0 }, transition: slide };
  const gold = { initial: { x: from }, animate: { x: 0 }, transition: slide };
  return (
    <motion.svg
      width={size}
      height={size}
      viewBox="1.75 1.75 28.5 28.5"
      fill="none"
      aria-hidden="true"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      transition={{ duration: reduced ? 0.2 : dur.quick, delay, ease: ease.out }}
      className="shrink-0 overflow-visible"
    >
      <defs>
        <clipPath id={`${id}u`}>
          <rect x="-8" y="-8" width="48" height="23.5" />
        </clipPath>
        <clipPath id={`${id}l`}>
          <rect x="-8" y="16.5" width="48" height="23.5" />
        </clipPath>
        <mask id={`${id}g`} maskUnits="userSpaceOnUse" x="-8" y="-8" width="48" height="48">
          <rect x="-8" y="-8" width="48" height="48" fill="#fff" />
          <motion.g {...stone}>
            <rect {...STONE} stroke="#000" strokeWidth={CUT} clipPath={`url(#${id}u)`} />
          </motion.g>
        </mask>
        <mask id={`${id}s`} maskUnits="userSpaceOnUse" x="-8" y="-8" width="48" height="48">
          <rect x="-8" y="-8" width="48" height="48" fill="#fff" />
          <motion.g {...gold}>
            <rect {...GOLD} stroke="#000" strokeWidth={CUT} clipPath={`url(#${id}l)`} />
          </motion.g>
        </mask>
      </defs>
      {/* The mask sits on a still group, so each cut moves only with the stone that makes it. */}
      <g mask={`url(#${id}s)`}>
        <motion.g {...stone}>
          <rect {...STONE} stroke="#b9c1cf" strokeWidth={STROKE} />
        </motion.g>
      </g>
      <g mask={`url(#${id}g)`}>
        <motion.g {...gold}>
          <rect {...GOLD} stroke="var(--color-accent)" strokeWidth={STROKE} />
        </motion.g>
      </g>
    </motion.svg>
  );
}
