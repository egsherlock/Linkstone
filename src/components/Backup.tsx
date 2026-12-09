import type { BackupState } from '../logic/useBackup';
import { formatBytes } from '../logic/time';
import { t } from '../text/en';
import { Button, TextButton } from './Button';
import { ActionNotice } from './Failure';

/** The running line, the finished line, or the refusal. Nothing when idle. */
export function BackupStatus({ b, version, className = '' }: { b: BackupState; version: string; className?: string }) {
  if (b.error) return <ActionNotice className={className} error={b.error} version={version} onDismiss={b.clearError} />;
  if (b.running) {
    const p = b.progress;
    const pct = p && p.bytesTotal > 0 ? Math.min(100, (p.bytesDone / p.bytesTotal) * 100) : 0;
    return (
      <div className={`flex items-center gap-4 ${className}`}>
        <div className="min-w-0 flex-1">
          <div className="h-1.5 overflow-hidden rounded-full bg-raised" aria-hidden="true">
            <div className="bar-fill h-full origin-left rounded-full bg-ink-2 transition-transform duration-[var(--dur-bar)] ease-out" style={{ transform: `scaleX(${pct / 100})` }} />
          </div>
          <p role="status" aria-live="polite" className="mt-1.5 text-small text-ink-2 tabular-nums">
            {p && p.filesTotal > 0 ? t.backupProgress(p.filesDone, p.filesTotal, formatBytes(p.bytesDone), formatBytes(p.bytesTotal)) : t.backupCounting}
          </p>
        </div>
        <Button size="sm" variant="quiet" disabled={b.cancelling} onClick={b.cancel}>
          {t.cancel}
        </Button>
      </div>
    );
  }
  const r = b.result;
  if (!r || !r.path) return null;
  return (
    <div role="status" className={`rise-in text-small text-ink-2 ${className}`}>
      <p className="text-ink">{r.unfinished ? t.backupUnfinished(r.files ?? 0, r.path) : t.backupDone(r.files ?? 0, formatBytes(r.bytes), r.path)}</p>
      {!!r.filesNotCopied && <p className="mt-0.5">{t.backupNotCopied(r.filesNotCopied)}</p>}
    </div>
  );
}

/** The quiet link on the review's safety line: offered once, for people who want a copy before they start. */
export function BackupLink({ b }: { b: BackupState }) {
  if (b.running || b.result) return null;
  return <TextButton onClick={() => void b.start()}>{t.backUpFirst}</TextButton>;
}
