import type { ReactNode } from 'react';
import { CircleAlert, Clock, Info, OctagonAlert } from 'lucide-react';

type Tone = 'info' | 'warn' | 'bad' | 'wait';

const icon: Record<Tone, ReactNode> = {
  info: <Info size={16} className="text-ink-2" />,
  warn: <CircleAlert size={16} className="text-warn" />,
  bad: <OctagonAlert size={16} className="text-bad" />,
  wait: <Clock size={16} className="text-warn" />,
};

const box: Record<Tone, string> = {
  // Tells, asks nothing: no border (POLISH 4.9).
  info: 'border-transparent bg-raised',
  warn: 'border-warn/35 bg-surface',
  bad: 'border-bad/40 bg-surface',
  wait: 'border-warn/35 bg-surface',
};

/** A message in a box: app notices, refusals, a failed account's reason. Buttons sit at its right. */
export function Notice({
  tone = 'info',
  children,
  actions,
  live,
  className = '',
}: {
  tone?: Tone;
  children: ReactNode;
  actions?: ReactNode;
  live?: boolean;
  className?: string;
}) {
  return (
    <div
      role={live ? 'status' : undefined}
      className={`flex items-start gap-3 rounded-card border px-4 py-3 ${box[tone]} ${className}`}
    >
      <span className="mt-[2px] shrink-0" aria-hidden="true">
        {icon[tone]}
      </span>
      <div className="min-w-0 flex-1 text-body leading-snug text-ink">{children}</div>
      {actions && <div className="-my-0.5 flex shrink-0 items-center gap-2 self-center">{actions}</div>}
    </div>
  );
}

/** A line with an icon and no box: the amber "game is open" line, notes under a list. */
export function InlineNote({ tone = 'info', children, className = '' }: { tone?: Tone; children: ReactNode; className?: string }) {
  return (
    <p role="status" className={`flex items-start gap-2.5 text-small leading-snug ${tone === 'info' ? 'text-ink-2' : 'text-ink'} ${className}`}>
      <span className="mt-px shrink-0" aria-hidden="true">
        {icon[tone]}
      </span>
      <span className="min-w-0">{children}</span>
    </p>
  );
}

/**
 * The info card (POLISH 4.9): tells, asks nothing. `raised` fill, no border, a 16 px icon,
 * body text, and one quiet dismiss at the right. A box with a border always asks for something.
 */
export function InfoCard({ children, actions, className = '' }: { children: ReactNode; actions?: ReactNode; className?: string }) {
  return (
    <div role="status" className={`rise-in flex items-center gap-3 rounded-card bg-raised px-4 py-3 ${className}`}>
      <Info size={16} strokeWidth={1.75} className="shrink-0 text-ink-2" aria-hidden="true" />
      <div className="min-w-0 flex-1 text-body text-ink">{children}</div>
      {actions && <div className="-my-1 flex shrink-0 items-center gap-2">{actions}</div>}
    </div>
  );
}
