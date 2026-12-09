import { useEffect, useState } from 'react';
import type { Plan, UiError, VersionDetail } from '../api/types';
import { useApp } from '../state/app';
import { Button } from '../components/Button';
import { Modal } from '../components/Dialog';
import { InlineNote } from '../components/Notice';
import { ActionNotice } from '../components/Failure';
import { RadioMark } from '../components/RadioMark';
import { toUiError } from '../logic/failure';
import { dayMonth, formatBytes } from '../logic/time';
import { labelOf } from '../logic/versions';
import { t } from '../text/en';
import { UndoConfirmBody } from './UndoConfirm';
import type { Job } from './jobs';

type Outcome = 'copy' | 'before';

/**
 * Unlinking, on the version's page (the owner's review): one account, or every linked
 * account. Keeping a copy of what it uses now is the default; putting back what it had
 * before linking is offered only when the core says that backup can be brought back
 * (`beforeLinking`), and runs as the ordinary undo of that entry for this account alone.
 * Not a red action: the main isn't changed and the run is backed up like any other.
 */
export function UnlinkDialog({
  detail,
  accountId,
  nameOf,
  onClose,
  onStart,
}: {
  detail: VersionDetail;
  /** One account; absent: every linked account ("Unlink all accounts"). */
  accountId?: string;
  nameOf: (id: string) => string;
  onClose: () => void;
  onStart: (job: Job) => void;
}) {
  const { backend, settings, info } = useApp();
  const versionId = detail.version.id;
  const account = accountId ? detail.accounts.find((a) => a.id === accountId) : undefined;
  const name = account ? nameOf(account.id) : '';
  const main = detail.main ? nameOf(detail.main) : t.yourMain;
  const before = account?.beforeLinking;
  const [outcome, setOutcome] = useState<Outcome>('copy');
  const [plan, setPlan] = useState<Plan | null>(null);
  const [error, setError] = useState<UiError | null>(null);
  const [adopted, setAdopted] = useState<boolean | null>(null);
  const [confirmBefore, setConfirmBefore] = useState(false);
  const lookOnly = !!info.lookOnly;
  const kind = account ? ('unlink' as const) : ('unlinkAll' as const);
  const req = { versionId, kind, include: account ? [account.id] : [], link: settings.link };

  // The plan, for its space check; the look-only build cannot build one.
  useEffect(() => {
    if (lookOnly) return;
    let live = true;
    backend.buildPlan(req).then(
      (p) => live && setPlan(p),
      (e) => live && setError(toUiError(e)),
    );
    return () => {
      live = false;
    };
    // Once, on opening.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Without a backup from before linking: say why in one quiet line (adopted, or the backup is gone).
  useEffect(() => {
    if (!account || before) return;
    let live = true;
    backend.history({}).then(
      (r) => live && setAdopted(r.entries.some((e) => e.versionId === versionId && e.adopted?.includes(account.id))),
      () => live && setAdopted(true),
    );
    return () => {
      live = false;
    };
  }, [backend, account, before, versionId]);

  const space = plan?.blockers.find((b) => b.kind === 'notEnoughSpace');
  const canGo = outcome === 'before' || lookOnly || (!!plan && !space);

  const go = (close: () => void) => {
    if (lookOnly) {
      setError({ code: 'notAvailableYet' });
      return;
    }
    if (outcome === 'before' && before) {
      setConfirmBefore(true);
      return;
    }
    if (!plan) return;
    close();
    onStart({ versionId, kind, plan, req });
  };

  if (confirmBefore && account && before) {
    // The same review as any undo: what comes back, what each account has now.
    return (
      <Modal
        title={t.unlinkTitle(name)}
        onClose={onClose}
        footer={(close) => (
          <>
            <Button onClick={close}>{t.cancel}</Button>
            <Button
              variant="primary"
              main
              autoFocus
              onClick={() => {
                close();
                onStart({
                  versionId,
                  kind: 'undo',
                  historyId: before.historyId,
                  accountIds: [account.id],
                  accounts: [account.id],
                  acceptPartial: false,
                  putBack: { when: before.when },
                });
              }}
            >
              {t.unlinkAction}
            </Button>
          </>
        )}
      >
        <UndoConfirmBody historyId={before.historyId} versionId={versionId} accounts={[account.id]} at={before.when} />
      </Modal>
    );
  }

  return (
    <Modal
      title={account ? t.unlinkTitle(name) : t.unlinkAllTitle(labelOf(detail.version))}
      onClose={onClose}
      footer={(close) => (
        <>
          <Button autoFocus onClick={close}>
            {t.cancel}
          </Button>
          <Button variant="primary" main disabled={!canGo} onClick={() => go(close)}>
            {account ? t.unlinkAction : t.unlinkAllButton}
          </Button>
        </>
      )}
    >
      <div className="flex flex-col gap-3">
        <p className="text-ink">{account ? t.unlinkBody(name, main) : t.unlinkAllPageBody(labelOf(detail.version))}</p>
        {account && before ? (
          <div role="radiogroup" aria-label={t.unlinkTitle(name)} className="flex flex-col gap-2">
            {(['copy', 'before'] as const).map((o) => (
              <button
                key={o}
                type="button"
                role="radio"
                aria-checked={outcome === o}
                onClick={() => setOutcome(o)}
                className={`group press flex w-full items-start gap-3 rounded-[var(--radius-card)] border px-3.5 py-3 text-left ${
                  outcome === o ? 'border-accent bg-raised' : 'border-line bg-surface hover:border-line-strong hover:bg-hover'
                }`}
              >
                <RadioMark selected={outcome === o} />
                <span className="min-w-0 flex-1">
                  <span className="block text-[14px] text-ink">{o === 'copy' ? t.keepCopy : t.putBackBefore}</span>
                  <span className="block text-[13px] leading-snug text-ink-2">
                    {o === 'copy' ? t.keepCopyHint(name, main) : t.putBackBeforeHint(dayMonth(before.when))}
                  </span>
                </span>
              </button>
            ))}
          </div>
        ) : account ? (
          <>
            <p className="text-[14px] text-ink-2">
              <span className="text-ink">{t.keepCopy}. </span>
              {t.keepCopyHint(name, main)}
            </p>
            {adopted !== null && <p className="text-[13px] text-ink-3">{adopted ? t.noOlderAdopted : t.noOlderGone}</p>}
          </>
        ) : (
          <p className="text-[13px] text-ink-2">{t.unlinkAllHistoryHint}</p>
        )}
        {space && space.kind === 'notEnoughSpace' && outcome === 'copy' && (
          <InlineNote tone="bad">
            {account
              ? t.notEnoughSpaceUnlinkOne(space.drive, formatBytes(space.neededBytes), formatBytes(space.freeBytes))
              : t.notEnoughSpaceUnlink(plan?.accounts.length ?? 0, formatBytes(space.neededBytes), space.drive, formatBytes(space.freeBytes))}
          </InlineNote>
        )}
        {error && <ActionNotice error={error} version={labelOf(detail.version)} onDismiss={() => setError(null)} />}
        <p className="text-[13px] text-ink-2">{t.unlinkSafety}</p>
      </div>
    </Modal>
  );
}
