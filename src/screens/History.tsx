import { useCallback, useEffect, useMemo, useState } from 'react';
import { Archive, FolderOpen, HardDrive } from 'lucide-react';
import type { HistoryEntry, HistoryResult, UiError, VersionDetail, VersionSummary } from '../api/types';
import { ActionNotice, ReadFailed } from '../components/Failure';
import { BACKUP_BUILT } from '../logic/features';
import { BackupStatus } from '../components/Backup';
import { useBackup } from '../logic/useBackup';
import { toUiError } from '../logic/failure';
import { useApp } from '../state/app';
import { Button, TextButton } from '../components/Button';
import { VersionIcon } from '../components/VersionIcon';
import { displayNames } from '../logic/accounts';
import { thingsText } from '../logic/loses';
import { dayAndTime, dayHeading, formatBytes, timeOfDay } from '../logic/time';
import { fullLabelOf } from '../logic/versions';
import { joinList, t } from '../text/en';
import { UndoDialog } from './UndoConfirm';
import type { UndoReopen } from './jobs';
import type { Job } from './jobs';

/**
 * History, one combined list for every game version (the owner's review): newest first,
 * grouped by day, each line carrying its version's icon and name. A filter row appears only
 * when two or more versions have entries. Nothing here depends on the version selected in
 * the rail; each line acts on its own version.
 */
export function HistoryPage({
  initialFilter,
  onUndo,
  onChangeMain,
  autoConfirm,
  reopen,
}: {
  /** Opened from a version's page ("History for Retail"): that version's filter chosen. */
  initialFilter?: string;
  onUndo: (job: Job) => void;
  /** "Change main" for a line's version, from a line that can be undone only after changing the main back. */
  onChangeMain: (versionId: string) => void;
  /** Dev only: open the first undo confirmation. */
  autoConfirm?: boolean;
  /** An undo refused with `questionsUnanswered`: its dialog opens again at the first unanswered question. */
  reopen?: UndoReopen;
}) {
  const { backend, now, info, scan } = useApp();
  const lookOnly = !!info.lookOnly;
  const [result, setResult] = useState<HistoryResult | null>(null);
  // Each version's own accounts, for its own names and nicknames (WoW2 on Retail and on Forever may differ).
  const [details, setDetails] = useState<Record<string, VersionDetail>>({});
  const [filter, setFilter] = useState<string | null>(initialFilter ?? null);
  const [confirming, setConfirmingRaw] = useState<HistoryEntry | null>(null);
  const setConfirming = setConfirmingRaw;
  const [fresh, setFresh] = useState<Set<string>>(new Set());
  const [readError, setReadError] = useState<UiError | null>(null);
  const [actionError, setActionError] = useState<UiError | null>(null);
  // Lines the core said can be undone only after changing the main back (`mainChangedSince`).
  const [afterMainChange, setAfterMainChange] = useState<Set<string>>(new Set());

  const load = useCallback(async () => {
    // Every version at once: the core merges them, and each entry carries its version.
    const r = await backend.history({});
    const installed = new Set(scan.versions.map((v) => v.id));
    const ids = [...new Set(r.entries.map((e) => e.versionId))].filter((id) => installed.has(id));
    const pairs = await Promise.all(ids.map((id) => backend.versionDetail({ versionId: id }).then((d) => [id, d] as const, () => null)));
    setResult(r);
    setDetails(Object.fromEntries(pairs.filter((p): p is readonly [string, VersionDetail] => p !== null)));
    // A line written in the last few seconds gets a one-time highlight (MOTION.md 4).
    const at = Date.now();
    setFresh(new Set(r.entries.filter((e) => at - new Date(e.when).getTime() < 15_000).map((e) => e.id)));
    return r;
  }, [backend, scan.versions]);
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
    void Promise.resolve()
      .then(loadOrSay)
      .then((r) => {
      if (r && reopen) setConfirming(r.entries.find((e) => e.id === reopen.historyId) ?? null);
      else if (r && autoConfirm) setConfirming(r.entries.find((e) => e.undoable && e.backup.kind === 'ok') ?? null);
    });
    // `reopen` is read once, on arrival.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [loadOrSay, autoConfirm]);
  // The version a backup copies: the one chosen in the filter, else the one History was opened from.
  const backupId = (filter && scan.versions.some((v) => v.id === filter) ? filter : initialFilter && scan.versions.some((v) => v.id === initialFilter) ? initialFilter : scan.versions[0]?.id) ?? '';
  const backup = useBackup(backupId, () => void loadOrSay());
  const names = useMemo(() => Object.fromEntries(Object.entries(details).map(([id, d]) => [id, displayNames(d.accounts)])), [details]);

  if (readError && !result)
    return (
      <div className="fade-in">
        <h1 className="text-display leading-tight font-semibold tracking-[-0.012em] text-ink">{t.history}</h1>
        <ReadFailed className="mt-6" what={t.readWhat.history} error={readError} onRetry={loadOrSay} />
      </div>
    );
  if (!result) return <div className="h-[200px]" />;

  const versionOf = (id: string) => scan.versions.find((v) => v.id === id) ?? null;
  // A version no longer installed has no accounts to read: name its accounts as the game does
  // ("WoW2" from the folder's #2), never by the folder number.
  const licenceGuess = (id: string) => {
    const m = /#(\d+)$/.exec(id);
    return m ? `WoW${m[1]}` : id;
  };
  const nameIn = (versionId: string) => (id: string) => names[versionId]?.get(id) ?? licenceGuess(id);
  // Chips only for versions with entries, and only when there are two or more of them.
  const withEntries = [...new Set(result.entries.map((e) => e.versionId))];
  const showFilter = withEntries.length >= 2;
  const active = showFilter && filter && withEntries.includes(filter) ? filter : null;
  const backupVersion = versionOf(backupId);
  const shown = result.entries.filter((e) => !active || e.versionId === active);
  const days: { heading: string; entries: HistoryEntry[] }[] = [];
  for (const e of shown) {
    const heading = dayHeading(e.when, now());
    const last = days[days.length - 1];
    if (last && last.heading === heading) last.entries.push(e);
    else days.push({ heading, entries: [e] });
  }
  const stored = result.storedBytes ?? result.entries.reduce((sum, e) => sum + (e.backup.kind === 'missing' ? 0 : e.restorePointBytes), 0);
  const split = (result.storedByVersion ?? []).filter((x) => x.bytes > 0);
  const versionWord = (id: string) => {
    const v = versionOf(id);
    return v ? fullLabelOf(v) : t.versionNoLongerHere;
  };

  return (
    <div className="fade-in">
      <div className="flex items-start justify-between gap-6">
        <h1 className="text-display leading-tight font-semibold tracking-[-0.012em] text-ink">{t.history}</h1>
      </div>

      {actionError && <ActionNotice className="mt-4" error={actionError} onDismiss={() => setActionError(null)} />}

      {showFilter && (
        // A segmented control reads as a filter, not as tags (POLISH 4.6, 8.2). Arrow keys move the choice.
        <div role="radiogroup" aria-label={t.history} className="mt-5 inline-flex max-w-full flex-wrap gap-0.5 rounded-control border border-line bg-surface p-0.5">
          {[null, ...withEntries].map((id) => {
            const v = id ? versionOf(id) : null;
            const on = active === id;
            return (
              <button
                key={id ?? 'all'}
                type="button"
                role="radio"
                aria-checked={on}
                tabIndex={on ? 0 : -1}
                onClick={() => setFilter(id)}
                onKeyDown={(e) => {
                  if (!['ArrowRight', 'ArrowLeft', 'ArrowDown', 'ArrowUp'].includes(e.key)) return;
                  e.preventDefault();
                  const all = [...(e.currentTarget.parentElement?.querySelectorAll<HTMLButtonElement>('[role=radio]') ?? [])];
                  const i = all.indexOf(e.currentTarget);
                  const next = all[(i + (e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : all.length - 1)) % all.length];
                  next?.focus();
                  next?.click();
                }}
                className={`inline-flex h-[30px] items-center gap-2 rounded-sm px-3 text-small font-medium transition-colors ${
                  on ? 'bg-raised text-ink' : 'text-ink-2 hover:bg-hover hover:text-ink'
                }`}
              >
                {v && <VersionIcon code={v.code} size={16} />}
                {id ? versionWord(id) : t.filterAll}
              </button>
            );
          })}
        </div>
      )}

      {result.entries.length === 0 ? (
        <p className="mt-6 text-lead text-ink-2">{t.nothingYet}</p>
      ) : (
        days.map((day) => (
          <section key={day.heading} className="mt-6" aria-label={day.heading}>
            <h2 className="mb-2 text-small font-medium text-ink-2">{day.heading}</h2>
            <ul className="overflow-hidden rounded-card border border-line">
              {day.entries.map((e, i) => {
                const v = versionOf(e.versionId);
                return (
                  <li key={e.id} className={`bg-surface ${i > 0 ? 'border-t border-line' : ''} ${fresh.has(e.id) ? 'highlight' : ''}`}>
                    <HistoryLine
                      entry={e}
                      version={v}
                      nameOf={nameIn(e.versionId)}
                      afterMainChange={afterMainChange.has(e.id)}
                      onChangeMain={() => onChangeMain(e.versionId)}
                      movedBackWhen={e.movedBack?.length ? dayAndTime(e.movedBack[e.movedBack.length - 1].when, now()) : undefined}
                      undidWhen={(() => {
                        const target = e.undid ? result.entries.find((x) => x.id === e.undid) : undefined;
                        return target ? dayAndTime(target.when, now()) : undefined;
                      })()}
                      lookOnly={lookOnly}
                      showIcon={active === null}
                      onAsk={() => {
                        // The look-only build cannot undo: the note answers, with no dialog that could only fail.
                        if (lookOnly) setActionError({ code: 'notAvailableYet' });
                        else setConfirming(e);
                      }}
                      onShow={() => void backend.openRestorePoint({ historyId: e.id }).catch((err) => setActionError(toUiError(err)))}
                    />
                  </li>
                );
              })}
            </ul>
          </section>
        ))
      )}

      {/* Storage, and the one place to back up everything (POLISH 5.9.5). */}
      <section aria-label={t.backUpEverything} className="mt-6 flex flex-col gap-3 text-small text-ink-2">
        <div className="flex gap-2.5">
          <HardDrive size={16} strokeWidth={1.75} className="mt-0.5 shrink-0 text-ink-3" aria-hidden="true" />
          <p className="min-w-0 flex-1">
            <span className="text-ink">{t.storageTotal(formatBytes(stored))}</span>
            {/* With backups on more than one version, the split, so a large one can be found. */}
            {split.length > 1 && (
              <span className="block">{t.storageSplit(split.map((x) => `${versionWord(x.versionId)} ${formatBytes(x.bytes)}`).join(' · '))}</span>
            )}
            <span className="block">{BACKUP_BUILT ? t.storageHow : t.storageHowNoBackup}</span>
          </p>
        </div>
        {BACKUP_BUILT && backupVersion && (
          <div className="pl-[26px]">
            {!backup.running && (
              <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                <Button size="sm" icon={<Archive size={16} strokeWidth={1.75} />} onClick={() => void backup.start()}>
                  {t.backUpEverything}
                </Button>
                <span className="text-ink-3">{t.backupWhich(fullLabelOf(backupVersion))}</span>
              </div>
            )}
            <BackupStatus b={backup} version={fullLabelOf(backupVersion)} className={backup.running ? '' : 'mt-3'} />
          </div>
        )}
      </section>

      {result.olderBackups > 0 && (
        <section className="mt-8" aria-labelledby="older-title">
          <h2 id="older-title" className="mb-2 text-small font-medium text-ink-2">
            {t.olderBackupsHeading}
          </h2>
          <div className="flex items-center gap-4 rounded-card border border-line bg-surface px-4 py-3 text-small text-ink-2">
            <p className="min-w-0 flex-1">{t.olderBackups(result.olderBackups)}</p>
            <Button
              size="sm"
              icon={<FolderOpen size={16} strokeWidth={1.75} />}
              onClick={() => void backend.revealVersionFolder({ versionId: active ?? withEntries[0] ?? scan.versions[0].id }).catch((err) => setActionError(toUiError(err)))}
            >
              {t.show}
            </Button>
          </div>
        </section>
      )}

      {confirming && (
        <UndoDialog
          key={confirming.id}
          title={t.undoTitle}
          historyId={confirming.id}
          versionId={confirming.versionId}
          entryAccounts={confirming.accountIds}
          accounts={reopen?.historyId === confirming.id ? reopen.accounts : undefined}
          backup={confirming.backup}
          entry={confirming}
          mainLabel={t.undo}
          reopen={reopen?.historyId === confirming.id ? reopen : undefined}
          onClose={() => setConfirming(null)}
          onRun={(run) =>
            onUndo({
              versionId: confirming.versionId,
              kind: 'undo',
              historyId: confirming.id,
              accountIds: run.accounts ?? confirming.accountIds,
              ...(run.accounts ? { accounts: run.accounts } : {}),
              ...(run.acceptPartial ? { acceptPartial: run.acceptPartial } : {}),
              ...(run.acceptChangedLinks ? { acceptChangedLinks: run.acceptChangedLinks } : {}),
              ...(reopen?.historyId === confirming.id && reopen.putBack ? { putBack: reopen.putBack } : {}),
            })
          }
          onMainChangedSince={() => {
            // Not an error: the line itself says what to do.
            setAfterMainChange((s) => new Set(s).add(confirming.id));
            setConfirming(null);
          }}
        />
      )}
    </div>
  );
}


function HistoryLine({
  entry,
  version,
  nameOf,
  onAsk,
  lookOnly,
  showIcon = true,
  onShow,
  undidWhen,
  afterMainChange,
  onChangeMain,
  movedBackWhen,
}: {
  afterMainChange: boolean;
  onChangeMain: () => void;
  /** Its files were moved back into place by a later undo, on this date: not missing. */
  movedBackWhen?: string;
  /** A bring-back: when the change it undid was made. */
  undidWhen?: string;
  entry: HistoryEntry;
  /** The line's own version; null when it is no longer installed (its backups went with its folder). */
  version: VersionSummary | null;
  nameOf: (id: string) => string;
  onAsk: () => void;
  lookOnly?: boolean;
  showIcon?: boolean;
  onShow: () => void;
}) {
  const gone = version === null;
  // Files a later undo moved back are not missing: that line says so instead.
  const missing = (entry.backup.kind === 'missing' || entry.notUndoable === 'backupMissing') && !movedBackWhen && !gone;
  // Made under another main: undone once the main is changed back to it (the core accepts it then).
  const underOtherMain = entry.notUndoable === 'mainChangedSince' || afterMainChange;
  const mainThen = entry.mainThen ? nameOf(entry.mainThen) : null;
  const adopted = entry.adopted?.length ? entry.adopted : null;
  const accounts = entry.kind === 'changeMain' || entry.kind === 'backup' ? '' : joinList(entry.accountIds.map(nameOf));
  const things = entry.kind === 'backup' || entry.kind === 'changeMain' ? '' : thingsText(entry.things);
  const meta = [undidWhen ? t.undidLine(undidWhen) : '', accounts, things].filter(Boolean);
  return (
    // Undo sits level with the entry's title line, not centred on the block (POLISH 5.9.2).
    <div className="flex min-h-[60px] items-start gap-3.5 px-4 py-3">
      {/* Which game it was: the version's icon, only while every version is listed (POLISH 5.9.3). */}
      {showIcon && (version ? <span className="mt-0.5 shrink-0"><VersionIcon code={version.code} size={20} /></span> : <span className="h-5 w-5 shrink-0" aria-hidden="true" />)}
      <div className="min-w-0 flex-1">
        <p className="flex flex-wrap items-baseline gap-x-2 text-body leading-5 text-ink">
          <span>
            {t.historyLine(
              entry.kind,
              entry.accountIds.length,
              thingsText(entry.things),
              entry.kind === 'unlinkAll' && entry.accountIds.length === 1 ? nameOf(entry.accountIds[0]) : entry.newMain ? nameOf(entry.newMain) : '',
            )}
          </span>
          <span className="text-small whitespace-nowrap text-ink-3">
            {version ? fullLabelOf(version) : t.versionNoLongerHere} · {timeOfDay(entry.when)}
          </span>
        </p>
        <p className="mt-0.5 text-small leading-5 text-ink-2">
          {meta.map((m, i) => (
            <span key={i}>
              {i > 0 && <span className="mx-1.5 text-ink-3">·</span>}
              {m}
            </span>
          ))}
          {entry.kind === 'backup' && entry.savedTo && <span className="break-all">{entry.savedTo}</span>}
          {entry.backup.kind !== 'missing' && (!gone || entry.kind === 'backup') && (
            <span className="whitespace-nowrap">
              {(meta.length > 0 || (entry.kind === 'backup' && entry.savedTo)) && <span className="mx-1.5 text-ink-3">·</span>}
              <TextButton onClick={onShow}>{t.showInFileManager()}</TextButton>
            </span>
          )}
        </p>
        {missing && <p className="mt-1 text-small text-ink-3">{entry.kind === 'backup' ? t.backupFolderGone : t.backupMissing}</p>}
        {entry.kind === 'backup' && entry.backup.kind === 'partial' && (
          <p className="mt-1 text-small text-ink-3">{t.backupUnfinishedLine(entry.backup.have, entry.backup.total)}</p>
        )}
        {gone && entry.kind !== 'backup' && <p className="mt-1 text-small leading-snug text-ink-3">{t.versionGone}</p>}
        {movedBackWhen && <p className="mt-1 text-small leading-snug text-ink-3">{t.movedBackLine(movedBackWhen)}</p>}
        {adopted && <p className="mt-1 text-small leading-snug text-ink-3">{t.adoptedLine(joinList(adopted.map(nameOf)), adopted.length > 1)}</p>}
        {underOtherMain && !entry.undoneBy && (
          <p className="mt-1 text-small leading-snug text-ink-2">{mainThen ? t.mainChangedSinceThen(mainThen) : t.mainChangedSince}</p>
        )}
        {/* A change of main is undone by changing the main back, not from here (CONTRACT): say so instead of a dead button. */}
        {entry.kind === 'changeMain' && !entry.undoneBy && !gone && <p className="mt-1 text-small leading-snug text-ink-3">{t.changeMainNoUndo}</p>}
      </div>
      {/* The look-only build changes nothing: no Undo or Change main that only looks pressable. */}
      {gone || lookOnly ? null : entry.undoneBy ? (
        <span className="shrink-0 text-small text-ink-3">{t.undone}</span>
      ) : underOtherMain ? (
        <Button size="sm" onClick={onChangeMain}>
          {t.changeMain}
        </Button>
      ) : entry.undoable ? (
        <Button size="sm" disabled={missing} onClick={onAsk}>
          {t.undo}
        </Button>
      ) : null}
    </div>
  );
}
