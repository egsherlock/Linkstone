import { useId, useState } from 'react';
import type { AccountStatus } from '../api/types';
import { statusColour, type Dot } from '../logic/status';
import { statusText } from '../text/en';

/**
 * "Linked", as a small mark: two interlocked rings in the spirit of the app's own mark
 * (one passes over the other at the top, under it at the bottom). Drawn in `currentColor`,
 * never on or beside a version icon. Decorative: the word beside it says it.
 */
export function LinkedGlyph({ size = 14, className = '' }: { size?: number; className?: string }) {
  const id = useId().replace(/:/g, '');
  // Two rings of radius 3.75, centres 5 apart: they cross at (8, 5.2) and (8, 10.8).
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" aria-hidden="true" className={`shrink-0 ${className}`}>
      <defs>
        <mask id={`${id}l`} maskUnits="userSpaceOnUse" x="0" y="0" width="16" height="16">
          <rect width="16" height="16" fill="#fff" />
          <circle cx="8" cy="10.8" r="1.75" fill="#000" />
        </mask>
        <mask id={`${id}r`} maskUnits="userSpaceOnUse" x="0" y="0" width="16" height="16">
          <rect width="16" height="16" fill="#fff" />
          <circle cx="8" cy="5.2" r="1.75" fill="#000" />
        </mask>
      </defs>
      <circle cx="5.5" cy="8" r="3.75" stroke="currentColor" strokeWidth={1.5} mask={`url(#${id}l)`} />
      <circle cx="10.5" cy="8" r="3.75" stroke="currentColor" strokeWidth={1.5} mask={`url(#${id}r)`} />
    </svg>
  );
}

/** The glyph and "Linked", quiet: Home's status column and the review's tag use the same. */
export function LinkedTag({ className = '' }: { className?: string }) {
  return (
    <span className={`inline-flex items-center gap-1.5 whitespace-nowrap ${className}`}>
      <LinkedGlyph />
      {statusText.linked}
    </span>
  );
}

const dotFill: Record<Exclude<Dot, null>, string> = { warn: 'bg-warn', bad: 'bg-bad' };

/**
 * A status dot. Never pulses. When its colour changes while on screen it
 * ripples once (MOTION.md 4); on load it simply appears.
 */
export function StatusDot({ dot, hollow, className = '' }: { dot: Dot; hollow?: boolean; className?: string }) {
  // Compare with the previous colour during render (React's "previous props" pattern).
  const [prev, setPrev] = useState(dot);
  const [ripple, setRipple] = useState(0);
  if (prev !== dot) {
    setPrev(dot);
    if (dot) setRipple(ripple + 1);
  }
  if (!dot && !hollow) return null;
  return (
    <span aria-hidden="true" className={`relative inline-flex h-2 w-2 shrink-0 ${className}`}>
      <span
        className={`status-dot h-2 w-2 rounded-full transition-colors duration-200 ${dot ? dotFill[dot] : 'border border-ink-3'}`}
      />
      {ripple > 0 && dot && (
        <span
          key={ripple}
          className={`absolute inset-0 rounded-full ${dotFill[dot]}`}
          style={{ animation: 'ripple 600ms var(--ease-out) both' }}
        />
      )}
    </span>
  );
}

const textClass: Record<AccountStatus, string> = {
  main: 'text-ink font-semibold',
  linked: 'text-ink-2',
  needsUpdate: 'text-warn-ink',
  needsFixing: 'text-bad-ink',
  notLinked: 'text-ink-3',
  newNotLinked: 'text-warn-ink',
  notChecked: 'text-ink-3',
};

/**
 * One status word with its dot: amber or red only when the user is needed,
 * hollow for "Not linked", nothing for Main, Linked and Not checked
 * (FLOW 7.2, DIRECTION ruling 6).
 */
export function StatusLabel({
  status,
  reason,
  align = 'right',
}: {
  status: AccountStatus;
  reason?: string | null;
  align?: 'left' | 'right';
}) {
  const c = statusColour[status];
  const dot: Dot = c === 'bad' ? 'bad' : c === 'warn' ? 'warn' : null;
  return (
    <span className={`flex min-w-0 flex-col ${align === 'right' ? 'items-end text-right' : 'items-start'}`}>
      {status === 'linked' ? (
        <LinkedTag className={`text-small leading-5 font-medium ${textClass.linked}`} />
      ) : (
        <span className={`inline-flex items-center gap-2 text-small leading-5 font-medium whitespace-nowrap ${textClass[status]}`}>
          <StatusDot dot={dot} hollow={status === 'notLinked'} />
          {statusText[status]}
        </span>
      )}
      {reason && <span className="text-caption leading-4 text-ink-3">{reason}</span>}
    </span>
  );
}
