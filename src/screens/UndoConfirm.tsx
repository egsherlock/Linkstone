import { useEffect, useState } from 'react';
import { Undo2 } from 'lucide-react';
import type { BackupState, UndoPreview, VersionDetail } from '../api/types';
import { useApp } from '../state/app';
import { Button } from '../components/Button';
import { displayName } from '../logic/format';
import { joinList, t } from '../text/en';

/** Says what comes back and that a copy of now is kept, before an undo runs. */
export function UndoConfirm({
  historyId,
  versionId,
  backup = { kind: 'ok' },
  onConfirm,
  onCancel,
}: {
  historyId: string;
  versionId: string;
  backup?: BackupState;
  onConfirm: (accountIds: string[], acceptPartial: boolean) => void;
  onCancel: () => void;
}) {
  const { backend } = useApp();
  const [preview, setPreview] = useState<UndoPreview | null>(null);
  const [detail, setDetail] = useState<VersionDetail | null>(null);

  useEffect(() => {
    let live = true;
    void Promise.all([backend.previewUndo({ historyId }), backend.versionDetail({ versionId })]).then(([p, d]) => {
      if (!live) return;
      setPreview(p);
      setDetail(d);
    });
    return () => {
      live = false;
    };
  }, [backend, historyId, versionId]);

  if (!preview || !detail) return <div className="h-[120px]" />;
  const nameOf = (id: string) => {
    const a = detail.accounts.find((x) => x.id === id);
    return a ? displayName(a) : id;
  };
  const partial = backup.kind === 'partial';

  return (
    <div className="rise-in rounded-[var(--radius-card)] border border-line-strong bg-raised px-4 py-4" role="group" aria-label={t.undo}>
      {partial ? (
        <p className="text-[14px] text-ink">{t.backupPartial(backup.total - backup.have, backup.total)}</p>
      ) : (
        <p className="text-[14px] font-medium text-ink">{t.undoComesBack(joinList(preview.comesBack.map(nameOf)))}</p>
      )}
      {preview.perAccountNow.length > 0 && (
        <div className="mt-2.5 text-[13px] text-ink-2">
          <span className="text-ink-3">{t.undoNow}</span>
          <ul className="mt-1 flex flex-col gap-0.5">
            {preview.perAccountNow.map((p) => (
              <li key={p.accountId}>{t.accountNow(nameOf(p.accountId), p.now)}</li>
            ))}
          </ul>
        </div>
      )}
      <p className="mt-2.5 text-[13px] text-ink-2">{t.undoKeepsCopy}</p>
      <div className="mt-3.5 flex gap-2">
        <Button variant="primary" size="sm" icon={<Undo2 size={14} />} onClick={() => onConfirm(preview.comesBack, partial)}>
          {partial ? t.bringBackWhatsThere : t.bringBack}
        </Button>
        <Button size="sm" onClick={onCancel}>
          {t.cancel}
        </Button>
      </div>
    </div>
  );
}
