import { t } from '../text/en';

/** Placeholder for Linkstone's own mark (not designed yet). Never a game icon. */
export function AppMark({ withName = true }: { withName?: boolean }) {
  return (
    <span className="inline-flex items-center gap-2.5">
      <svg width="22" height="22" viewBox="0 0 22 22" fill="none" aria-hidden="true">
        <rect x="1" y="1" width="20" height="20" rx="6" stroke="var(--color-line-strong)" strokeWidth="1.5" />
        <rect x="5.5" y="8" width="7" height="6" rx="3" stroke="var(--color-ink-2)" strokeWidth="1.5" />
        <rect x="9.5" y="8" width="7" height="6" rx="3" stroke="var(--color-gold)" strokeWidth="1.5" />
      </svg>
      {withName && <span className="font-display text-[15px] font-semibold tracking-[0.08em] text-ink">{t.appName}</span>}
    </span>
  );
}
