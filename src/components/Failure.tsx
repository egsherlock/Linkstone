import { useState } from 'react';
import { CircleAlert, Info } from 'lucide-react';
import type { UiError } from '../api/types';
import { actionOutcome, errorReport } from '../logic/failure';
import { errorText } from '../logic/errors';
import { t } from '../text/en';
import { Button } from './Button';
import { CopyReportButton } from './CopyReport';
import { Notice } from './Notice';

/**
 * A read that was rejected (scan, version, characters, History): says so in
 * plain words, in place of what could not be shown, with "Try again" and
 * "Copy report". `quiet` for a part of a screen whose main button is elsewhere.
 */
export function ReadFailed({ what, error, onRetry, quiet, className = '' }: { what: string; error: UiError | null; onRetry: () => Promise<unknown> | void; quiet?: boolean; className?: string }) {
  const [busy, setBusy] = useState(false);
  return (
    <div role="alert" className={`rise-in rounded-[var(--radius-card)] border border-line bg-surface px-5 py-4 ${className}`}>
      <div className="flex items-start gap-3.5">
        <CircleAlert size={18} className="mt-0.5 shrink-0 text-ink-2" aria-hidden="true" />
        <div className="min-w-0 flex-1">
          <h2 className="text-[15px] leading-[22px] font-medium text-ink">{t.readFailed(what)}</h2>
          <p className="mt-1 text-[14px] leading-[21px] text-ink-2">{t.readFailedBody}</p>
        </div>
      </div>
      <div className="mt-4 flex justify-end gap-2">
        <CopyReportButton size={quiet ? 'sm' : 'md'} extra={errorReport(error)} />
        <Button
          variant={quiet ? 'secondary' : 'primary'}
          size={quiet ? 'sm' : 'md'}
          busy={busy}
          onClick={async () => {
            setBusy(true);
            try {
              await onRetry();
            } finally {
              setBusy(false);
            }
          }}
        >
          {t.tryAgain}
        </Button>
      </div>
    </div>
  );
}

/**
 * The answer to a rejected action, on the screen whose button was pressed.
 * The look-only build's "not yet" is a quiet note, never an error. A known
 * reason was refused before anything changed. A code the interface does not
 * know promises nothing: it points to History and "Copy report".
 */
export function ActionNotice({
  error,
  onDismiss,
  onHistory,
  name = '',
  version = '',
  plain,
  className = '',
}: {
  error: UiError;
  /** Without it the note stays (the look-only build's standing note). */
  onDismiss?: () => void;
  onHistory?: () => void;
  /** The account the action was about, for the refusal's sentence. */
  name?: string;
  version?: string;
  /** For actions that only save Linkstone's own preferences: "couldn't save that". */
  plain?: boolean;
  className?: string;
}) {
  const outcome = actionOutcome(error);
  if (outcome === 'preview') {
    return (
      <div role="status" className={`rise-in flex items-center gap-3 rounded-[var(--radius-card)] border border-line-strong bg-raised px-4 py-2.5 text-[14px] ${className}`}>
        <Info size={16} className="shrink-0 text-ink-2" aria-hidden="true" />
        <span className="min-w-0 flex-1 text-ink">{t.previewOnly}</span>
        {onDismiss && (
          <Button size="sm" variant="quiet" onClick={onDismiss}>
            {t.gotIt}
          </Button>
        )}
      </div>
    );
  }
  if (outcome === 'stopped' && !plain) {
    return (
      <Notice
        tone="bad"
        live
        className={`rise-in ${className}`}
        actions={
          <>
            <CopyReportButton extra={errorReport(error)} />
            {onHistory && (
              <Button size="sm" onClick={onHistory}>
                {t.openHistory}
              </Button>
            )}
          </>
        }
      >
        <span className="block font-medium">{t.stoppedTitle}</span>
        <span className="mt-0.5 block text-[13px] text-ink-2">{t.stoppedBody}</span>
      </Notice>
    );
  }
  return (
    <Notice
      tone="warn"
      live
      className={`rise-in ${className}`}
      actions={
        <>
          {(plain || outcome === 'stopped') && <CopyReportButton extra={errorReport(error)} />}
          {onDismiss && (
            <Button size="sm" variant="quiet" onClick={onDismiss}>
              {t.gotIt}
            </Button>
          )}
        </>
      }
    >
      {plain && outcome === 'stopped' ? t.notSaved : errorText(error, name, 'link', version)}
    </Notice>
  );
}
