import type { Phase } from '../logic/presenter';

const arc: Record<Phase, number> = { waiting: 0, backup: 0.25, linking: 0.5, checking: 0.75, closing: 1, done: 1, failed: 0 };

/**
 * The row's status glyph (MOTION.md 3): one ring that closes as the account
 * goes through its steps, then fills and shows a tick. Waiting is a quiet
 * hollow ring. Failure fills red with a cross; no shake, no flash.
 */
export function RowGlyph({ phase }: { phase: Phase }) {
  const busy = phase === 'backup' || phase === 'linking' || phase === 'checking';
  const done = phase === 'done';
  const failed = phase === 'failed';
  const track = done ? 'var(--color-ok)' : failed ? 'var(--color-bad)' : busy || phase === 'closing' ? 'color-mix(in srgb, var(--color-ink) 22%, transparent)' : 'var(--color-ink-3)';
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true" className="shrink-0 overflow-visible">
      <g
        style={{
          transformOrigin: '8px 8px',
          transform: done || failed ? 'scale(1)' : undefined,
          transition: 'transform 200ms var(--ease-out)',
        }}
        className={done || failed ? 'glyph-settle' : ''}
      >
        <circle
          cx="8"
          cy="8"
          r="6.75"
          stroke={track}
          strokeWidth="1.5"
          fill={done ? 'var(--color-ok)' : failed ? 'var(--color-bad)' : 'transparent'}
          style={{ transition: 'stroke 160ms var(--ease-out), fill 160ms var(--ease-out)', opacity: phase === 'waiting' ? 0.7 : 1 }}
        />
        {!done && !failed && (
          <g className={busy ? 'spin' : ''} style={{ transformOrigin: '8px 8px' }}>
            <circle
              cx="8"
              cy="8"
              r="6.75"
              stroke="var(--color-ink)"
              strokeWidth="1.5"
              strokeLinecap="round"
              pathLength={1}
              strokeDasharray={`${arc[phase]} 1`}
              transform="rotate(-90 8 8)"
              style={{ transition: 'stroke-dasharray 320ms var(--ease-out), opacity 160ms', opacity: phase === 'waiting' ? 0 : 1 }}
            />
          </g>
        )}
        {done && (
          <path
            d="M5 8.2 7.1 10.2 11 6"
            stroke="var(--color-canvas)"
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
            pathLength={1}
            className="draw"
          />
        )}
        {failed && (
          <g stroke="var(--color-canvas)" strokeWidth="1.8" strokeLinecap="round">
            <path d="M5.6 5.6 10.4 10.4" pathLength={1} className="draw" />
            <path d="M10.4 5.6 5.6 10.4" pathLength={1} className="draw" style={{ animationDelay: '60ms' }} />
          </g>
        )}
      </g>
    </svg>
  );
}
