import type { AccountStatus } from '../api/types';
import type { Dot } from '../logic/status';
import { t } from '../text/en';

const dotClass: Record<Dot, string> = {
  ok: 'bg-ok',
  attention: 'bg-warn',
  problem: 'bg-bad',
  idle: 'border border-ink-3 bg-transparent',
};

export function StatusDot({ dot, className = '' }: { dot: Dot; className?: string }) {
  return <span aria-hidden="true" className={`inline-block h-2 w-2 shrink-0 rounded-full ${dotClass[dot]} ${className}`} />;
}

const statusDot: Record<AccountStatus, Dot | null> = {
  main: null,
  upToDate: 'ok',
  needsUpdate: 'attention',
  needsFixing: 'problem',
  notIncluded: 'idle',
};

const statusText: Record<AccountStatus, string> = {
  main: 'text-ink',
  upToDate: 'text-ink-2',
  needsUpdate: 'text-warn-ink',
  needsFixing: 'text-bad-ink',
  notIncluded: 'text-ink-3',
};

/** One status, with its reason under it when there is one. */
export function StatusLabel({ status, reason, align = 'right' }: { status: AccountStatus; reason?: string | null; align?: 'left' | 'right' }) {
  const dot = statusDot[status];
  return (
    <span className={`flex min-w-0 flex-col ${align === 'right' ? 'items-end text-right' : 'items-start'}`}>
      {status === 'main' ? (
        <span className="inline-flex h-[22px] items-center rounded-md border border-line-strong bg-raised px-2 text-[13px] font-semibold text-ink">
          {t.status.main}
        </span>
      ) : (
        <span className={`inline-flex items-center gap-2 text-[13px] font-medium ${statusText[status]}`}>
          {dot && <StatusDot dot={dot} />}
          {t.status[status]}
        </span>
      )}
      {reason && <span className="mt-0.5 max-w-[190px] truncate text-2xs text-ink-3" title={reason}>{reason}</span>}
    </span>
  );
}
