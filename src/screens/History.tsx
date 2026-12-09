import { useCallback, useEffect, useMemo, useState } from 'react';
import { Archive, FolderOpen, HardDrive } from 'lucide-react';
import type { HistoryEntry, HistoryResult, UiError, VersionDetail, VersionSummary } from '../api/types';
import { ActionNotice, ReadFailed } from '../components/Failure';
import { toUiError } from '../logic/failure';
import { useApp } from '../state/app';
import { Button, TextButton } from '../components/Button';
import { Modal } from '../components/Dialog';
import { VersionIcon } from '../components/VersionIcon';
import { displayNames } from '../logic/accounts';
import { thingsText } from '../logic/loses';
import { dayAndTime, formatBytes } from '../logic/time';
import { labelOf } from '../logic/versions';
import { joinList, t } from '../text/en';
import { UndoConfirmBody } from './UndoConfirm';
import type { Job } from './jobs';

export function HistoryPage({
  version,
  onUndo,
  onChangeMain,
  autoConfirm,
}: {
  version: VersionSummary;
  onUndo: (job: Job) => void;
  /** "Change main", from a line that can be undone only after changing the main back. */
  onChangeMain: () => void;
  /** Dev only: open the first undo confirmation. */
  autoConfirm?: boolean;
}) {
  const { backend, now, info } = useApp();
  const lookOnly = !!info.lookOnly;
  const versionId = version.id;
  const [result, setResult] = useState<HistoryResult | null>(null);
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [confirming, setConfirming] = useState<HistoryEntry | null>(null);
  const [backingUp, setBackingUp] = useState(false);
  const [backedUp, setBackedUp] = useState<{ bytes: number; path?: string } | null>(null);
  const [fresh, setFresh] = useState<Set<string>>(new Set());
  const [readError, setReadError] = useState<UiError | null>(null);
  const [actionError, setActionError] = useState<UiError | null>(null);
  // Lines the core said can be undone only after changing the main back (`mainChangedSince`).
  const [afterMainChange, setAfterMainChange] = useState<Set<string>>(new Set());

  const load = useCallback(
    () =>
      Promise.all([backend.history({ versionId }), backend.versionDetail({ versionId })]).then(([r, d]) => {
        setResult(r);
        setDetail(d);
        // A line written in the last few seconds gets a one-time highlight (MOTION.md 4).
        const at = Date.now();
        setFresh(new Set(r.entries.filter((e) => at - new Date(e.when).getTime() < 15_000).map((e) => e.id)));
        return r;
      }),
    [backend, versionId],
  );
  const loadOrSay = useCallback(
    () =>
      load().then(
        (r) => {
          setReadError(null);
          return r;
        },
        (e) => {
          setReadError(toUiError(e));
          return null;
        },
      ),
    [load],
  );
  useEffect(() => {
    void loadOrSay().then((r) => {
      if (r && autoConfirm) setConfirming(r.entries.find((e) => e.undoable && e.backup.kind === 'ok') ?? null);
    });
  }, [loadOrSay, autoConfirm]);
  const names = useMemo(() => displayNames(detail?.accounts ?? []), [detail]);

  if (readError && (!result || !detail))
    return (
      <div className="fade-in">
        <h1 className="text-[24px] leading-tight font-semibold tracking-[-0.012em] text-ink">{t.history}</h1>
        <ReadFailed className="mt-6" what={t.readWhat.history} error={readError} onRetry={loadOrSay} />
      </div>
    );
  if (!result || !detail) return <div className="h-[200px]" />;
  const nameOf = (id: string) => names.get(id) ?? id;
  const stored = result.storedBytes ?? result.entries.reduce((sum, e) => sum + (e.backup.kind === 'missing' ? 0 : e.restorePointBytes), 0);
  const label = labelOf(version);

  return (
    <div className="fade-in">
      <div className="flex items-start justify-between gap-6">
        <div>
          <h1 className="text-[24px] leading-tight font-semibold tracking-[-0.012em] text-ink">{t.history}</h1>
          <p className="mt-1.5 flex items-center gap-2 text-[14px] text-ink-2">
            <VersionIcon code={version.code} size={20} />
            {label}
          </p>
        </div>
        {BACKUP_BUILT && (
        <Button
            busy={backingUp}
            icon={<Archive size={16} />}
            onClick={async () => {
              setBackingUp(true);
              setActionError(null);
              try {
                const r = await backend.backupEverything({ versionId }, () => {});
                setBackedUp(r);
                await loadOrSay();
              } catch (e) {
                setActionError(toUiError(e));
              } finally {
                setBackingUp(false);
              }
            }}
          >
            {backingUp ? t.backingUp : t.backUpEverything}
          </Button>
        )}
      </div>

      {actionError && <ActionNotice className="mt-4" error={actionError} version={label} onDismiss={() => setActionError(null)} />}
      {backedUp && (
        <p role="status" className="rise-in mt-3 text-right text-[13px] text-ink-2">
          {t.backedUpTo(formatBytes(backedUp.bytes), backedUp.path ?? '')}
        </p>
      )}

      {result.entries.length === 0 ? (
        <p className="mt-7 rounded-[var(--radius-card)] border border-dashed border-line-strong px-5 py-10 text-center text-[14px] text-ink-2">{t.nothingYet}</p>
      ) : (
        <ul className="mt-6 overflow-hidden rounded-[var(--radius-card)] border border-line">
          {result.entries.map((e, i) => (
            <li key={e.id} className={`bg-surface ${i > 0 ? 'border-t border-line' : ''} ${fresh.has(e.id) ? 'highlight' : ''}`}>
              <HistoryLine
                entry={e}
                code={version}
                nameOf={nameOf}
                now={now()}
                lookOnly={lookOnly}
                afterMainChange={afterMainChange.has(e.id)}
                onChangeMain={onChangeMain}
                movedBackWhen={e.movedBack?.length ? dayAndTime(e.movedBack[e.movedBack.length - 1].when, now()) : undefined}
                undidWhen={(() => {
                  const target = e.undid ? result.entries.find((x) => x.id === e.undid) : undefined;
                  return target ? dayAndTime(target.when, now()) : undefined;
                })()}
                onAsk={() => {
                  // The look-only build cannot undo: the note answers, with no dialog that could only fail.
                  if (lookOnly) setActionError({ code: 'notAvailableYet' });
                  else setConfirming(e);
                }} onShow={() => void backend.openRestorePoint({ historyId: e.id }).catch((err) => setActionError(toUiError(err)))} />
            </li>
          ))}
        </ul>
      )}

      <div className="mt-4 flex gap-2.5 text-[13px] leading-snug text-ink-2">
        <HardDrive size={15} className="mt-px shrink-0 text-ink-3" aria-hidden="true" />
        <p>
          <span className="text-ink">{t.storage(formatBytes(stored), detail.drive)}</span>
          <span className="block">{BACKUP_BUILT ? t.storageHow : t.storageHowNoBackup}</span>
        </p>
      </div>

      {result.olderBackups > 0 && (
        <section className="mt-8" aria-labelledby="older-title">
          <h2 id="older-title" className="mb-2 text-[13px] font-semibold text-ink-2">
            {t.olderBackupsHeading}
          </h2>
          <div className="flex items-center gap-4 rounded-[var(--radius-card)] border border-line bg-surface px-4 py-3 text-[13px] text-ink-2">
            <p className="min-w-0 flex-1">{t.olderBackups(result.olderBackups)}</p>
            <Button size="sm" icon={<FolderOpen size={14} />} onClick={() => void backend.revealVersionFolder({ versionId }).catch((err) => setActionError(toUiError(err)))}>
              {t.show}
            </Button>
          </div>
        </section>
      )}

      {confirming && (
        <Modal
          title={t.undoTitle}
          onClose={() => setConfirming(null)}
          footer={(close) => (
            <>
              <Button onClick={close}>{t.cancel}</Button>
              <Button
                variant="primary"
                main
                autoFocus
                onClick={() =>
                  onUndo({ versionId, kind: 'undo', historyId: confirming.id, accountIds: confirming.accountIds, acceptPartial: confirming.backup.kind === 'partial' })
                }
              >
                {confirming.backup.kind === 'partial' ? t.undoWhatsLeft : t.undo}
              </Button>
            </>
          )}
        >
          <UndoConfirmBody
            historyId={confirming.id}
            versionId={versionId}
            backup={confirming.backup}
            entry={confirming}
            onMainChangedSince={() => {
              // Not an error: the line itself says what to do.
              setAfterMainChange((s) => new Set(s).add(confirming.id));
              setConfirming(null);
            }}
          />
        </Modal>
      )}
    </div>
  );
}

/**
 * "Back up everything now" waits for the core (`backup_everything` answers
 * `notBuiltYet` in every build). The code path stays; flip this when it is built.
 */
const BACKUP_BUILT = false;

/** What the build with changes could undo; in the look-only build `undoable` is always false. */
const wouldUndo = (e: HistoryEntry) => !e.undoneBy && e.backup.kind !== 'missing' && e.kind !== 'backup' && e.kind !== 'bringBack' && e.kind !== 'changeMain';

function HistoryLine({
  entry,
  code,
  nameOf,
  now,
  onAsk,
  onShow,
  lookOnly,
  undidWhen,
  afterMainChange,
  onChangeMain,
  movedBackWhen,
}: {
  afterMainChange: boolean;
  onChangeMain: () => void;
  /** Its files were moved back into place by a later undo, on this date: not missing. */
  movedBackWhen?: string;
  lookOnly: boolean;
  /** A bring-back: when the change it undid was made. */
  undidWhen?: string;
  entry: HistoryEntry;
  code: VersionSummary;
  nameOf: (id: string) => string;
  now: Date;
  onAsk: () => void;
  onShow: () => void;
}) {
  // Files a later undo moved back are not missing: that line says so instead.
  const missing = entry.backup.kind === 'missing' && !movedBackWhen;
  const adopted = entry.adopted?.length ? entry.adopted : null;
  const accounts = entry.kind === 'changeMain' || entry.kind === 'backup' ? '' : joinList(entry.accountIds.map(nameOf));
  const things = entry.kind === 'backup' || entry.kind === 'changeMain' ? '' : thingsText(entry.things);
  const meta = [undidWhen ? t.undidLine(undidWhen) : '', accounts, things].filter(Boolean);
  return (
    <div className="flex min-h-[60px] items-center gap-3.5 px-4 py-3">
      <VersionIcon code={code.code} size={20} />
      <div className="min-w-0 flex-1">
        <p className="flex flex-wrap items-baseline gap-x-2 text-[14px] leading-5 text-ink">
          <span>{t.historyLine(entry.kind, entry.accountIds.length, thingsText(entry.things), entry.newMain ? nameOf(entry.newMain) : '')}</span>
          <span className="text-[13px] whitespace-nowrap text-ink-3">{dayAndTime(entry.when, now)}</span>
        </p>
        <p className="mt-0.5 text-[13px] leading-5 text-ink-2">
          {meta.map((m, i) => (
            <span key={i}>
              {i > 0 && <span className="mx-1.5 text-ink-3">·</span>}
              {m}
            </span>
          ))}
          {entry.kind === 'backup' && entry.savedTo && <span>{entry.savedTo}</span>}
          {!missing && entry.kind !== 'backup' && (
            <span className="whitespace-nowrap">
              {meta.length > 0 && <span className="mx-1.5 text-ink-3">·</span>}
              <TextButton onClick={onShow}>{t.showInFileManager()}</TextButton>
            </span>
          )}
        </p>
        {missing && <p className="mt-1 text-[13px] leading-snug text-ink-3">{t.backupMissing}</p>}
        {movedBackWhen && <p className="mt-1 text-[13px] leading-snug text-ink-3">{t.movedBackLine(movedBackWhen)}</p>}
        {adopted && <p className="mt-1 text-[13px] leading-snug text-ink-3">{t.adoptedLine(joinList(adopted.map(nameOf)), adopted.length > 1)}</p>}
        {afterMainChange && <p className="mt-1 text-[13px] leading-snug text-ink-2">{t.mainChangedSince}</p>}
        {/* A change of main is undone by changing the main back, not from here (CONTRACT): say so instead of a dead button. */}
        {entry.kind === 'changeMain' && !entry.undoneBy && <p className="mt-1 text-[13px] leading-snug text-ink-3">{t.changeMainNoUndo}</p>}
      </div>
      {entry.undoneBy ? (
        <span className="shrink-0 text-[13px] text-ink-3">{t.undone}</span>
      ) : afterMainChange ? (
        <Button size="sm" onClick={onChangeMain}>
          {t.changeMain}
        </Button>
      ) : entry.undoable || (lookOnly && wouldUndo(entry)) ? (
        <Button size="sm" disabled={missing} onClick={onAsk}>
          {t.undo}
        </Button>
      ) : null}
    </div>
  );
}
