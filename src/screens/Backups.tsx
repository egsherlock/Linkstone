import { useCallback, useEffect, useRef, useState, type ReactNode, type RefObject } from 'react';
import { Archive, Check, CircleAlert, FolderOpen } from 'lucide-react';
import type { BackupFolderView, BackupSet, BackUpNowResult, BackupsOverview, UiError } from '../api/types';
import { ActionNotice, ReadFailed } from '../components/Failure';
import { Button, TextButton } from '../components/Button';
import { InlineNote, Notice } from '../components/Notice';
import { VersionIcon } from '../components/VersionIcon';
import {
  canShow,
  firstMark,
  folderExists,
  folderStateLine,
  outcomeOf,
  readablePath,
  relativeIsExact,
  relativeWhen,
  setBytes,
  setStateLine,
  setTitle,
  versionNamer,
  warningText,
} from '../logic/backups';
import { toUiError } from '../logic/failure';
import { dayAndTime, formatBytes } from '../logic/time';
import { useApp } from '../state/app';
import { joinList, t } from '../text/en';

type Progress = { versionId?: string; filesDone: number; filesTotal: number; bytesDone: number; bytesTotal: number };

/** A whole-call refusal about the folder: said by the button, pointing at the folder row. */
const isFolderRefusal = (e: UiError) => e.code === 'destinationNotUsable' || e.code === 'destinationInsideGame';

/**
 * Backups (the owner's picture, `docs/DESIGN.md` "Backups"): full backups of every version on
 * the rail, by hand, into one remembered folder. The same page whichever version was open.
 * Built today: "Back up now", the backup folder, the list. The automatic backups and "What is
 * kept" sections of the picture are stored by the core but acted on by nothing yet, so they
 * are not shown; they go between "Back up now" and the folder when they are built.
 * Works the same in the look-only build: a backup never writes under a game folder.
 */
export function BackupsPage() {
  const { backend, scan, now } = useApp();
  const [overview, setOverview] = useState<BackupsOverview | null>(null);
  const [readError, setReadError] = useState<UiError | null>(null);
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const [result, setResult] = useState<BackUpNowResult | null>(null);
  const [runError, setRunError] = useState<UiError | null>(null);
  const [changing, setChanging] = useState(false);
  const [folderChanged, setFolderChanged] = useState(false);
  const [folderError, setFolderError] = useState<UiError | null>(null);
  const [actionError, setActionError] = useState<UiError | null>(null);
  const titleRef = useRef<HTMLHeadingElement>(null);
  const folderHeadingRef = useRef<HTMLHeadingElement>(null);
  const nameOf = versionNamer(scan.versions);

  // Focus goes to the page title on arrival, as on every screen that replaces the last.
  useEffect(() => {
    titleRef.current?.focus({ preventScroll: true });
  }, []);

  const load = useCallback(async () => {
    try {
      setOverview(await backend.backupsOverview());
      setReadError(null);
    } catch (e) {
      setReadError(toUiError(e));
    }
  }, [backend]);
  useEffect(() => {
    void Promise.resolve().then(load);
  }, [load]);

  const backUp = async () => {
    setRunning(true);
    setProgress(null);
    setCancelling(false);
    setResult(null);
    setRunError(null);
    setFolderChanged(false);
    try {
      // No list: every version on the rail (CONTRACT `back_up_now`).
      const r = await backend.backUpNow({}, (e) => {
        if (e.kind === 'backupProgress')
          setProgress((p) => ({ versionId: e.versionId ?? p?.versionId, filesDone: e.filesDone, filesTotal: e.filesTotal, bytesDone: e.bytesDone, bytesTotal: e.bytesTotal }));
      });
      setResult(r);
    } catch (e) {
      setRunError(toUiError(e));
    } finally {
      setRunning(false);
      await load();
    }
  };

  const cancel = () => {
    setCancelling(true);
    void backend.cancelBackup().catch(() => undefined);
  };

  const changeFolder = async () => {
    setChanging(true);
    setFolderError(null);
    try {
      const r = await backend.changeBackupFolder();
      if (r.changed) {
        setOverview((o) => (o ? { ...o, folder: r.folder } : o));
        setFolderChanged(true);
        setRunError(null);
        await load();
      }
    } catch (e) {
      setFolderError(toUiError(e));
    } finally {
      setChanging(false);
    }
  };

  const toFolder = () => {
    folderHeadingRef.current?.scrollIntoView?.({ block: 'center', behavior: 'smooth' });
    folderHeadingRef.current?.focus({ preventScroll: true });
  };

  const show = (backupId: string) => void backend.openRestorePoint({ historyId: backupId }).catch((e) => setActionError(toUiError(e)));

  if (readError && !overview)
    return (
      <div className="fade-in">
        <PageTitle titleRef={titleRef} />
        <ReadFailed className="mt-6" what={t.backups} error={readError} onRetry={load} />
      </div>
    );

  const last = overview?.lastSet;
  const runningName = progress?.versionId ? nameOf(progress.versionId) : null;

  return (
    <div className="fade-in">
      <PageTitle titleRef={titleRef} />
      <p className="mt-1.5 max-w-[64ch] text-body text-ink-2">{t.backupsIntro}</p>
      {actionError && <ActionNotice className="mt-4" error={actionError} onDismiss={() => setActionError(null)} />}

      {/* Back up now. Its height is kept from the first paint, so nothing below moves as the page loads. */}
      <section aria-labelledby="backups-now" className="mt-6 rounded-card border border-line bg-surface px-5 py-4">
        <div className="flex min-h-[46px] items-center gap-4 max-[560px]:flex-col max-[560px]:items-stretch">
          <div className="min-w-0 flex-1">
            <h2 id="backups-now" className="text-title leading-snug font-semibold text-ink">
              {!overview ? ' ' : running ? (runningName ? t.backingUpVersion(runningName) : t.backingUpStarting) : last ? t.lastFullBackup(relativeWhen(last.when, now())) : t.noFullBackups}
            </h2>
            {!running && (
              <p className="mt-0.5 min-h-5 text-small text-ink-2">
                {!overview
                  ? ' '
                  : last
                    ? [
                        ...(relativeIsExact(last.when, now()) ? [] : [dayAndTime(last.when, now())]),
                        joinList(last.versions.map((v) => nameOf(v.versionId, v.label))),
                        formatBytes(setBytes(last)),
                      ].join(' · ')
                    : t.noFullBackupsHint}
              </p>
            )}
            {running && (
              <div className="mt-2">
                <div className="h-1.5 overflow-hidden rounded-full bg-raised" aria-hidden="true">
                  <div
                    className="bar-fill h-full origin-left rounded-full bg-ink-2 transition-transform duration-[var(--dur-bar)] ease-out"
                    style={{ transform: `scaleX(${progress && progress.bytesTotal > 0 ? Math.min(1, progress.bytesDone / progress.bytesTotal) : 0})` }}
                  />
                </div>
                <p role="status" aria-live="polite" className="mt-1.5 text-small text-ink-2 tabular-nums">
                  {progress && progress.filesTotal > 0
                    ? t.backupProgress(progress.filesDone, progress.filesTotal, formatBytes(progress.bytesDone), formatBytes(progress.bytesTotal))
                    : t.backupCounting}
                </p>
              </div>
            )}
          </div>
          {running ? (
            <Button aria-label={t.cancelBackupLabel} disabled={cancelling} onClick={cancel}>
              {t.cancel}
            </Button>
          ) : (
            <Button variant="primary" icon={<Archive size={16} strokeWidth={1.75} />} disabled={!overview} onClick={() => void backUp()}>
              {t.backUpNow}
            </Button>
          )}
        </div>

        {runError &&
          (isFolderRefusal(runError) ? (
            <Notice tone="warn" live className="rise-in mt-4" actions={<TextButton onClick={toFolder}>{t.seeBackupFolder}</TextButton>}>
              {t.runFolderRefused}
            </Notice>
          ) : (
            <ActionNotice className="mt-4" error={runError} onDismiss={() => setRunError(null)} />
          ))}

        {result && !running && result.versions.length > 0 && (
          <div role="status" className="rise-in mt-4 border-t border-line pt-3.5">
          <ul aria-label={t.backUpNow} className="flex flex-col gap-2.5">
            {result.versions.map((v) => {
              const version = scan.versions.find((x) => x.id === v.versionId);
              const name = nameOf(v.versionId);
              const o = outcomeOf(v, name);
              return (
                <li key={v.versionId} className="flex items-start gap-3">
                  {version ? <VersionIcon code={version.code} size={20} /> : <span className="w-5 shrink-0" />}
                  <div className="min-w-0 flex-1 text-small">
                    <p className="text-ink">
                      <span className="font-medium">{name}</span>
                      <span className="text-ink-2"> · {o.text}</span>
                    </p>
                    {o.notCopied && <p className="mt-0.5 text-ink-2">{o.notCopied}</p>}
                  </div>
                  <span className="mt-0.5 shrink-0" aria-hidden="true">
                    {o.fine ? <Check size={16} strokeWidth={2.25} className="text-ink-2" /> : <CircleAlert size={16} className="text-warn" />}
                  </span>
                </li>
              );
            })}
          </ul>
          </div>
        )}
      </section>

      {/* The automatic backups and "What is kept" go here once the app acts on them. */}

      <section aria-labelledby="backups-folder" className="mt-9">
        <h2 id="backups-folder" ref={folderHeadingRef} tabIndex={-1} className="mb-2 rounded-sm text-small font-medium text-ink-2 outline-none focus-visible:outline-2">
          {t.backupFolderHeading}
        </h2>
        <div className="rounded-card border border-line bg-surface px-4 py-3.5">
          <FolderRow folder={overview?.folder ?? null} changing={changing} running={running} onChange={() => void changeFolder()} onShow={() => void backend.revealBackupFolder().catch((e) => setActionError(toUiError(e)))} />
          {overview && <FolderNotes folder={overview.folder} changed={folderChanged} />}
          {folderError && <ActionNotice className="mt-3" error={folderError} onDismiss={() => setFolderError(null)} />}
        </div>
      </section>

      {overview && (
        <section aria-labelledby="backups-list" className="mt-9">
          <h2 id="backups-list" className="mb-2 text-small font-medium text-ink-2">
            {t.yourBackupsHeading}
          </h2>
          {overview.record !== 'ok' && <InlineNote className="mb-3">{t.recordLost}</InlineNote>}
          {overview.sets.length > 0 ? (
            <SetList sets={overview.sets} nameOf={nameOf} onShow={show} />
          ) : (
            <p className="text-body text-ink-3">{t.backupsEmpty}</p>
          )}
        </section>
      )}

      {overview && overview.elsewhere.length > 0 && (
        <section aria-labelledby="backups-elsewhere" className="mt-9">
          <h2 id="backups-elsewhere" className="text-small font-medium text-ink-2">
            {t.elsewhereHeading}
          </h2>
          <p className="mt-0.5 mb-2 text-small text-ink-3">{t.elsewhereHint}</p>
          <SetList sets={overview.elsewhere} nameOf={nameOf} onShow={show} />
        </section>
      )}
    </div>
  );
}

function PageTitle({ titleRef }: { titleRef: RefObject<HTMLHeadingElement | null> }) {
  return (
    <h1 ref={titleRef} tabIndex={-1} className="text-display leading-tight font-semibold tracking-[-0.012em] text-ink outline-none">
      {t.backups}
    </h1>
  );
}

/** Where backups go: the path as a person reads it, its sizes, "Show in folder" and "Change". */
function FolderRow({ folder, changing, running, onChange, onShow }: { folder: BackupFolderView | null; changing: boolean; running: boolean; onChange: () => void; onShow: () => void }) {
  const sizes = folder
    ? [folder.bytesUsed !== undefined && folder.bytesUsed > 0 ? t.folderUsed(formatBytes(folder.bytesUsed)) : null, folder.freeBytes !== undefined ? t.folderFree(formatBytes(folder.freeBytes)) : null].filter(
        (x): x is string => !!x,
      )
    : [];
  return (
    <div className="flex min-h-[42px] items-center justify-between gap-4 max-[560px]:flex-col max-[560px]:items-stretch">
      <div className="flex min-w-0 items-start gap-2.5">
        <FolderOpen size={16} strokeWidth={1.75} className="mt-0.5 shrink-0 text-ink-3" aria-hidden="true" />
        <div className="min-w-0">
          <p className="text-body break-words text-ink" title={folder?.path}>
            {!folder ? ' ' : folder.path ? readablePath(folder.path) : t.folderNotChosen}
          </p>
          <p className="min-h-5 text-small text-ink-3">{sizes.join(' · ') || ' '}</p>
        </div>
      </div>
      <div className="flex shrink-0 items-center gap-3">
        {folder && folderExists(folder) && (
          <TextButton aria-label={t.showFolderLabel} onClick={onShow}>
            {t.showInFolder}
          </TextButton>
        )}
        <Button size="sm" aria-label={t.changeFolderLabel} busy={changing} disabled={!folder || running} onClick={onChange}>
          {t.change}
        </Button>
      </div>
    </div>
  );
}

/** The folder's state, then each warning in one calm line, then what a change of folder means. */
function FolderNotes({ folder, changed }: { folder: BackupFolderView; changed: boolean }) {
  const state = folderStateLine(folder);
  const lines: { key: string; tone: 'info' | 'warn'; text: string }[] = [];
  if (state) lines.push({ key: 'state', ...state });
  for (const w of folder.warnings) lines.push({ key: `w-${w.kind}`, tone: 'info', text: warningText(w) });
  if (changed) lines.push({ key: 'changed', tone: 'info', text: t.folderChanged });
  if (lines.length === 0) return null;
  return (
    <div className="mt-3 flex flex-col gap-1.5 border-t border-line pt-3">
      {lines.map((l) => (
        <InlineNote key={l.key} tone={l.tone}>
          {l.text}
        </InlineNote>
      ))}
    </div>
  );
}

function SetList({ sets, nameOf, onShow }: { sets: BackupSet[]; nameOf: (versionId: string, label?: string) => string; onShow: (backupId: string) => void }) {
  return (
    <ul className="overflow-hidden rounded-card border border-line">
      {sets.map((s) => (
        <li key={s.setId} className="border-t border-line bg-surface px-4 py-3 first:border-t-0">
          <SetRow set={s} nameOf={nameOf} onShow={onShow} />
        </li>
      ))}
    </ul>
  );
}

/** One press of "Back up now": when, why, which versions, the size; a line per version that is not fine. */
function SetRow({ set, nameOf, onShow }: { set: BackupSet; nameOf: (versionId: string, label?: string) => string; onShow: (backupId: string) => void }) {
  const { now } = useApp();
  const when = setTitle(set.when, now());
  const name = (v: BackupSet['versions'][number]) => nameOf(v.versionId, v.label);
  const first = firstMark(set, name);
  const problems = set.versions.map((v) => ({ v, line: setStateLine(v, name(v)) })).filter((x): x is { v: typeof x.v; line: string } => !!x.line);
  const showable = set.versions.filter(canShow);
  let actions: ReactNode = null;
  if (showable.length === 1 && set.versions.length === 1) {
    actions = (
      <TextButton aria-label={t.showBackupLabel(name(showable[0]), when)} onClick={() => onShow(showable[0].backupId)}>
        {t.showInFolder}
      </TextButton>
    );
  } else if (showable.length > 0) {
    // Each version of a set has its own folder.
    actions = (
      <span className="flex flex-wrap items-center justify-end gap-x-3 gap-y-1 text-small">
        <span className="text-ink-3">{t.showInFolder}:</span>
        {showable.map((v) => (
          <TextButton key={v.backupId} aria-label={t.showBackupLabel(name(v), when)} onClick={() => onShow(v.backupId)}>
            {name(v)}
          </TextButton>
        ))}
      </span>
    );
  }
  return (
    <div className="flex min-h-[42px] items-start justify-between gap-4 max-[560px]:flex-col max-[560px]:gap-2">
      <div className="min-w-0">
        <p className="flex flex-wrap items-baseline gap-x-2 text-body font-medium text-ink">
          {when}
          {first && <span className="rounded-sm bg-raised px-1.5 text-caption font-normal text-ink-2">{first}</span>}
        </p>
        <p className="text-small text-ink-2">{[t.backupReason(set.reason), joinList(set.versions.map(name)), formatBytes(setBytes(set))].join(' · ')}</p>
        {problems.map(({ v, line }) => (
          <p key={v.backupId} className="mt-1 flex items-start gap-2 text-small text-ink">
            <CircleAlert size={14} className="mt-[3px] shrink-0 text-warn" aria-hidden="true" />
            <span>{line}</span>
          </p>
        ))}
      </div>
      {actions && <div className="shrink-0 pt-0.5">{actions}</div>}
    </div>
  );
}
