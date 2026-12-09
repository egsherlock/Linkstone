import { useEffect, useState } from 'react';
import type { BackupState, HistoryEntry, UiError, UndoPreview, VersionDetail } from '../api/types';
import { ReadFailed } from '../components/Failure';
import { toUiError } from '../logic/failure';
import { useApp } from '../state/app';
import { displayNames } from '../logic/accounts';
import { dayAndTime } from '../logic/time';
import { joinList, t } from '../text/en';

/**
 * What an undo brings back, what each account has right now, and that the
 * current setup is backed up first (CLARITY fix 11). The body of the
 * "Undo this change?" dialog.
 */
export function UndoConfirmBody({
  historyId,
  versionId,
  backup = { kind: 'ok' },
  entry,
  onMainChangedSince,
  accounts,
  at,
}: {
  /** Bring back only these accounts from the entry (unlink: "put back what it had before linking"). */
  accounts?: string[];
  /** The entry's time, when the caller has no entry at hand. */
  at?: string;
  /** The core refused: this was done before a later change of main. The caller says so calmly. */
  onMainChangedSince?: () => void;
  historyId: string;
  versionId: string;
  backup?: BackupState;
  entry?: HistoryEntry;
}) {
  const { backend, now } = useApp();
  const [preview, setPreview] = useState<UndoPreview | null>(null);
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [error, setError] = useState<UiError | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let live = true;
    Promise.all([backend.previewUndo(accounts?.length ? { historyId, accounts } : { historyId }), backend.versionDetail({ versionId })]).then(
      ([p, d]) => {
        if (!live) return;
        setPreview(p);
        setDetail(d);
      },
      (e) => {
        if (!live) return;
        const err = toUiError(e);
        if (err.code === 'mainChangedSince' && onMainChangedSince) onMainChangedSince();
        else setError(err);
      },
    );
    return () => {
      live = false;
    };
    // The callback is read once per attempt; a new one from the caller does not ask again.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [backend, historyId, versionId, attempt]);

  if (error)
    return (
      <ReadFailed
        quiet
        className="mt-3"
        what={t.readWhat.undo}
        error={error}
        onRetry={() => {
          setError(null);
          setAttempt((n) => n + 1);
        }}
      />
    );
  if (!preview || !detail) return <div className="h-[96px]" />;
  const names = displayNames(detail.accounts);
  const nameOf = (id: string) => names.get(id) ?? id;
  const when = entry ? dayAndTime(entry.when, now()) : at ? dayAndTime(at, now()) : '';
  const comes = preview.comesBack.map(nameOf);

  return (
    <div className="fade-in flex flex-col gap-3">
      {backup.kind === 'partial' ? (
        <p className="text-ink">{t.backupPartial(backup.total - backup.have, backup.total)}</p>
      ) : (
        <p className="text-ink">
          {when ? (comes.length === 1 ? t.undoComesBackOne(comes[0], when) : t.undoComesBack(joinList(comes), when)) : t.undoComesBack(joinList(comes), 'this change')}
        </p>
      )}
      {preview.perAccountNow.length > 0 && (
        <div className="text-[13px]">
          <p className="text-ink-3">{t.rightNow}</p>
          <ul className="mt-1 flex flex-col gap-0.5 text-ink-2">
            {preview.perAccountNow.map((p) => (
              <li key={p.accountId}>{t.accountNow(nameOf(p.accountId), p.now)}</li>
            ))}
          </ul>
        </div>
      )}
      {preview.alsoUndoesNewer && <p className="text-[13px] text-warn-ink">{t.alsoUndoesNewer}</p>}
      <p className="text-[13px] text-ink-2">{t.undoKeepsCopy}</p>
    </div>
  );
}
