import type { ReactNode } from 'react';
import { AlertTriangle, Info, OctagonAlert, Clock } from 'lucide-react';

type Tone = 'info' | 'warn' | 'bad' | 'wait';

const tones: Record<Tone, { box: string; icon: ReactNode }> = {
  info: { box: 'border-line-strong bg-raised', icon: <Info size={16} className="text-ink-2" /> },
  warn: { box: 'border-warn/40 bg-warn/8', icon: <AlertTriangle size={16} className="text-warn" /> },
  bad: { box: 'border-bad/40 bg-bad/8', icon: <OctagonAlert size={16} className="text-bad" /> },
  wait: { box: 'border-warn/40 bg-warn/8', icon: <Clock size={16} className="text-warn" /> },
};

/** A message in a box, with an optional row of buttons under it. */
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
      className={`flex gap-3 rounded-[var(--radius-card)] border px-4 py-3 ${tones[tone].box} ${className}`}
    >
      <span className="mt-[2px] shrink-0">{tones[tone].icon}</span>
      <div className="min-w-0 flex-1">
        <div className="text-[14px] leading-snug text-ink">{children}</div>
        {actions && <div className="mt-3 flex flex-wrap gap-2">{actions}</div>}
      </div>
    </div>
  );
}
