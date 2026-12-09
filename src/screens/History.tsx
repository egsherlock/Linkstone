import { useCallback, useEffect, useState } from 'react';
import { Archive, HardDrive } from 'lucide-react';
import type { HistoryEntry, HistoryResult, VersionCode } from '../api/types';
import { useApp } from '../state/app';
import { Button } from '../components/Button';
import { VersionIcon, VersionName } from '../components/VersionIcon';
import { formatBytes, shortDay } from '../logic/format';
import { thingsText } from '../logic/loses';
import { t } from '../text/en';
import { UndoConfirm } from './UndoConfirm';
import type { Job } from './Working';

export function HistoryPage({
  versionId,
  code,
  onUndo,
  autoConfirm,
}: {
  versionId: string;
  code: VersionCode;
  onUndo: (job: Job) => void;
  /** Dev only: open the first undo confirmation. */
  autoConfirm?: boolean;
}) {
  const { backend, now } = useApp();
  const [result, setResult] = useState<HistoryResult | null>(null);
  const [confirming, setConfirming] = useState<string | null>(null);
  const [backingUp, setBackingUp] = useState(false);
  const [backedUp, setBackedUp] = useState<number | null>(null);

  const load = useCallback(
    () =>
      backend.history({ versionId }).then((r) => {
        setResult(r);
        return r;
      }),
    [backend, versionId],
  );
  useEffect(() => {
    void load().then((r) => {
      if (autoConfirm) setConfirming(r.entries.find((e) => e.undoable && e.backup.kind === 'ok')?.id ?? null);
    });
  }, [load, autoConfirm]);

  if (!result) return <div className="h-[200px]" />;
  const stored = result.entries.reduce((sum, e) => sum + (e.backup.kind === 'missing' ? 0 : e.restorePointBytes), 0);

  return (
    <div className="fade-in">
      <div className="flex items-end justify-between gap-6">
        <div>
          <h1 className="text-[24px] leading-tight font-semibold tracking-[-0.01em] text-ink">{t.history}</h1>
          <p className="mt-1 flex items-center gap-2 text-[13px] text-ink-2">
            <VersionIcon code={code} size={24} />
            <VersionName code={code} />
          </p>
        </div>
        <Button
          busy={backingUp}
          icon={<Archive size={16} />}
          onClick={async () => {
            setBackingUp(true);
            const r = await backend.backupEverything({ versionId }, () => {});
            setBackingUp(false);
            if (r.path) setBackedUp(r.bytes);
            await load();
          }}
        >
          {backingUp ? t.backingUp : t.backUpEverything}
        </Button>
      </div>

      {backedUp !== null && (
        <p role="status" className="rise-in mt-3 text-right text-[13px] text-ok-ink">
          {t.backedUp(formatBytes(backedUp))}
        </p>
      )}

      {result.entries.length === 0 ? (
        <p className="mt-6 rounded-[var(--radius-card)] border border-dashed border-line-strong px-5 py-8 text-center text-[14px] text-ink-2">
          {t.nothingYet}
        </p>
      ) : (
        <ul className="mt-5 overflow-hidden rounded-[var(--radius-card)] border border-line">
          {result.entries.map((e, i) => (
            <li key={e.id} className={`bg-surface ${i > 0 ? 'border-t border-line' : ''}`}>
              <HistoryLine
                entry={e}
                code={code}
                now={now()}
                confirming={confirming === e.id}
                onAsk={() => setConfirming(e.id)}
              />
              {confirming === e.id && (
                <div className="px-4 pb-4">
                  <UndoConfirm
                    historyId={e.id}
                    versionId={versionId}
                    backup={e.backup}
                    onCancel={() => setConfirming(null)}
                    onConfirm={(accountIds, acceptPartial) => onUndo({ versionId, kind: 'undo', historyId: e.id, accountIds, acceptPartial })}
                  />
                </div>
              )}
            </li>
          ))}
        </ul>
      )}

      <div className="mt-4 flex flex-col gap-1.5 text-[13px] text-ink-2">
        <p className="flex items-center gap-2">
          <HardDrive size={15} className="shrink-0 text-ink-3" aria-hidden="true" />
          {t.storedSize(formatBytes(stored))}
          <span className="text-ink-3">·</span>
          {t.backupsInGameFolder}
        </p>
      </div>

      {result.olderBackups > 0 && (
        <section className="mt-6" aria-labelledby="older-title">
          <h2 id="older-title" className="mb-2 text-[13px] font-semibold text-ink-2">
            {t.olderBackupsHeading}
          </h2>
          <p className="rounded-[var(--radius-card)] border border-line bg-surface px-4 py-3 text-[13px] text-ink-2">
            {t.olderBackups(result.olderBackups)}
          </p>
        </section>
      )}
    </div>
  );
}

function HistoryLine({
  entry,
  code,
  now,
  confirming,
  onAsk,
}: {
  entry: HistoryEntry;
  code: VersionCode;
  now: Date;
  confirming: boolean;
  onAsk: () => void;
}) {
  const missing = entry.backup.kind === 'missing';
  return (
    <div className="flex min-h-[56px] items-center gap-3.5 px-4 py-2.5">
      <VersionIcon code={code} size={32} ring="var(--color-surface)" />
      <div className="min-w-0 flex-1">
        <p className="text-[14px] text-ink">
          {t.historyEntry(entry.kind, entry.count, thingsText(entry.things))}
          <span className="text-ink-2">, {shortDay(entry.when, now)}</span>
        </p>
        {missing && <p className="mt-0.5 text-[13px] text-warn-ink">{t.backupMissing}</p>}
      </div>
      {entry.undoable && !confirming && (
        <Button size="sm" variant="secondary" disabled={missing} onClick={onAsk}>
          {t.undo}
        </Button>
      )}
    </div>
  );
}
