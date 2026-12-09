import { CircleAlert } from 'lucide-react';
import type { Attention } from '../api/types';
import { t } from '../text/en';
import { fileWhat } from '../logic/attention';

import { Button } from './Button';
import { CopyReportButton } from './CopyReport';

/** The places, for "Copy report" only: they carry folder names the screen never shows. */
const report = (items: Attention[]) =>
  items.map((a) => `Needs a look: ${a.kind.kind === 'other' ? a.kind.name : a.kind.kind} at ${a.path}${a.other ? ` (also ${a.other})` : ''}`).join('\n');

/**
 * Something recovery or a run found that matched nothing (`attention`): what
 * Linkstone found, that nothing was lost when that is so, and the engine's own
 * step as the next thing to do. Calm, never red: nothing was deleted.
 */
export function AttentionNotice({
  items,
  nameOf,
  onDismiss,
  afterRun,
  className = '',
}: {
  /** From a run: the version is look-only until a person has looked (CONTRACT), so say so. */
  afterRun?: boolean;
  items: Attention[];
  /** The account's display name, or '' when it is not one of this version's. */
  nameOf: (id: string) => string;
  onDismiss?: () => void;
  className?: string;
}) {
  if (!items.length) return null;
  return (
    <section role="status" className={`rise-in rounded-card border border-warn/35 bg-surface px-5 py-4 ${className}`}>
      <ul className="flex flex-col gap-3">
        {items.map((a, i) => (
          <li key={i} className="flex items-start gap-3">
            <CircleAlert size={18} strokeWidth={1.75} className="mt-[2px] shrink-0 text-warn" aria-hidden="true" />
            <div className="min-w-0 flex-1 text-body leading-[21px]">
              <p className="font-medium text-ink">{t.attentionTitle(a.kind.kind, a.accountId ? nameOf(a.accountId) : '', a.kind.kind === 'copiedFile' ? fileWhat(a.kind.file) : undefined)}</p>
              <p className="text-ink-2">
                {a.nothingLost && <span className="text-ink">{t.nothingLost} </span>}
                {a.help}
              </p>
            </div>
          </li>
        ))}
      </ul>
      {afterRun && <p className="mt-2.5 pl-7 text-small text-ink-3">{t.attentionIntro}</p>}
      <div className="mt-4 flex justify-end gap-2">
        <CopyReportButton extra={report(items)} />
        {onDismiss && (
          <Button size="sm" variant="quiet" onClick={onDismiss}>
            {t.gotIt}
          </Button>
        )}
      </div>
    </section>
  );
}
