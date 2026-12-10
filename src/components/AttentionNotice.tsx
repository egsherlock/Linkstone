import { useState } from 'react';
import { CircleAlert } from 'lucide-react';
import type { Attention, UiError } from '../api/types';
import { t } from '../text/en';
import { fileWhat } from '../logic/attention';

import { Button, TextButton } from './Button';
import { useBackend } from '../state/app';
import { CopyReportButton } from './CopyReport';
import { ActionNotice } from './Failure';
import { toUiError } from '../logic/failure';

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
  versionId,
  className = '',
}: {
  /** With it, each place gets "Show in File Explorer" (`reveal_attention`). */
  versionId?: string;
  /** From a run: the version is look-only until a person has looked (CONTRACT), so say so. */
  afterRun?: boolean;
  items: Attention[];
  /** The account's display name, or '' when it is not one of this version's. */
  nameOf: (id: string) => string;
  onDismiss?: () => void;
  className?: string;
}) {
  const backend = useBackend();
  // A refused "Show in File Explorer" is said, as the other "Show" buttons say it (R7-1).
  const [revealError, setRevealError] = useState<UiError | null>(null);
  if (!items.length) return null;
  const refusal = revealError && <ActionNotice className="mt-3" error={revealError} onDismiss={() => setRevealError(null)} />;
  // One of Linkstone's own working folders was not empty and was left in place: not a failure,
  // so a quiet line with the folder and "Show in File Explorer", never the amber card.
  const quiet = items.filter((a) => a.kind.kind === 'unexpectedTempItem');
  const loud = items.filter((a) => a.kind.kind !== 'unexpectedTempItem');
  const reveal = (a: Attention) =>
    versionId && (
      <TextButton className="text-small"         onClick={() => {
          setRevealError(null);
          void backend.revealAttention({ versionId, attentionId: a.id }).catch((e) => setRevealError(toUiError(e)));
        }}
      >
        {t.showInFileManager()}
      </TextButton>
    );
  const quietLines = quiet.length > 0 && (
    <ul className={`flex flex-col gap-1 text-small text-ink-2 ${loud.length ? 'mt-3' : className}`}>
      {quiet.map((a) => (
        <li key={a.id}>
          {t.tempItemLeft(a.path)} {reveal(a)}
        </li>
      ))}
    </ul>
  );
  if (!loud.length)
    return (
      <>
        <div role="status">{quietLines}</div>
        {refusal}
      </>
    );
  return (
    <>
    <section role="status" className={`rise-in rounded-card border border-warn/35 bg-surface px-5 py-4 ${className}`}>
      <ul className="flex flex-col gap-3">
        {loud.map((a, i) => (
          <li key={i} className="flex items-start gap-3">
            <CircleAlert size={18} strokeWidth={1.75} className="mt-[2px] shrink-0 text-warn" aria-hidden="true" />
            <div className="min-w-0 flex-1 text-body leading-[21px]">
              <p className="font-medium text-ink">{t.attentionTitle(a.kind.kind, a.accountId ? nameOf(a.accountId) : '', a.kind.kind === 'copiedFile' ? fileWhat(a.kind.file) : undefined)}</p>
              <p className="text-ink-2">
                {a.nothingLost && <span className="text-ink">{t.nothingLost} </span>}
                {a.help}
              </p>
              {versionId && <p className="mt-1">{reveal(a)}</p>}
            </div>
          </li>
        ))}
      </ul>
      {afterRun && <p className="mt-2.5 pl-7 text-small text-ink-3">{t.attentionIntro}</p>}
      <div className="mt-4 flex justify-end gap-2">
        <CopyReportButton extra={report(loud)} />
        {onDismiss && (
          <Button size="sm" variant="quiet" onClick={onDismiss}>
            {t.gotIt}
          </Button>
        )}
      </div>
    </section>
    {quietLines}
    {refusal}
    </>
  );
}
