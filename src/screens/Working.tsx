import { useEffect, useReducer, useRef, useState } from 'react';
import { BellRing, Check, Circle, Gamepad2, Info, X } from 'lucide-react';
import type { BuildPlanRequest } from '../api/backend';
import type { AccountView, ApplyResult, FinishNote, Plan, PlanKind, ProgressEvent, UiError, VersionDetail } from '../api/types';
import { useApp } from '../state/app';
import { FocusedLayout } from '../components/Layout';
import { Button } from '../components/Button';
import { Notice } from '../components/Notice';
import { Spinner } from '../components/Spinner';
import { VersionIcon, VersionName } from '../components/VersionIcon';
import { AccountText } from '../components/AccountText';
import { activeAccount, initialProgress, progressCounts, progressReducer, type RowStep } from '../logic/progress';
import { displayName } from '../logic/format';
import { versionLabel } from '../logic/versions';
import { t, thingName } from '../text/en';
import { UndoConfirm } from './UndoConfirm';
import { errorText } from '../logic/errors';

export type Job =
  | { versionId: string; kind: PlanKind; plan: Plan; req: BuildPlanRequest }
  | { versionId: string; kind: 'undo'; historyId: string; accountIds: string[]; acceptPartial: boolean };

function jobAccounts(job: Job): string[] {
  return job.kind === 'undo' ? job.accountIds : job.plan.accounts.filter((a) => a.include).map((a) => a.accountId);
}


function noteText(note: FinishNote, nameOf: (id: string) => string): string {
  switch (note.kind) {
    case 'mainHasNoMacros':
      return t.mainHasNoMacros;
    case 'mainFileEmpty':
      return t.mainFileEmpty(thingName[note.thing]);
    case 'characterKeybinds':
      return t.characterKeybinds(note.count);
    case 'keybindsBroughtBack':
      return t.keybindsBroughtBack(nameOf(note.accountId));
  }
}

export function Working({ job, onDone, onUndo }: { job: Job; onDone: () => void; onUndo: (job: Job) => void }) {
  const { backend, settings, setSettings, now } = useApp();
  const ids = jobAccounts(job);
  const [state, dispatch] = useReducer(progressReducer, ids, initialProgress);
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [refused, setRefused] = useState<UiError | null>(null);
  const [historyId, setHistoryId] = useState<string | null>(null);
  const [notes, setNotes] = useState<FinishNote[]>([]);
  const [confirmUndo, setConfirmUndo] = useState(false);
  const [offer, setOffer] = useState<'show' | 'on' | 'hidden'>(() =>
    job.kind === 'share' && !settings.updateNoticeOffered ? 'show' : 'hidden',
  );
  const started = useRef(false);

  const onProgress = (event: ProgressEvent) => dispatch({ kind: 'event', event });

  const run = async (only?: string[]) => {
    setRefused(null);
    let res: ApplyResult;
    if (job.kind === 'undo') {
      res = await backend.undo({ historyId: job.historyId, acceptPartial: job.acceptPartial }, onProgress);
    } else {
      let plan = job.plan;
      if (only) {
        dispatch({ kind: 'retry', accountIds: only });
        plan = await backend.buildPlan({ ...job.req, include: only });
      }
      res = await backend.applyPlan({ planId: plan.planId }, onProgress);
    }
    if (res.refused) {
      setRefused(res.refused);
      return;
    }
    if (res.historyId) setHistoryId((h) => h ?? res.historyId);
    if (res.notes.length) setNotes((n) => [...n, ...res.notes]);
  };

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    void backend.versionDetail({ versionId: job.versionId }).then(setDetail);
    void run();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const accountOf = (id: string): AccountView | undefined => detail?.accounts.find((a) => a.id === id);
  const nameOf = (id: string) => {
    const a = accountOf(id);
    return a ? displayName(a) : id;
  };
  const code = detail?.version.code;
  const counts = progressCounts(state);
  const active = activeAccount(state);
  const finished = state.finished && !state.running;
  const anyFailed = counts.failed > 0;
  const isUndo = job.kind === 'undo';

  const headline = !finished
    ? t.progressCount(counts.done, counts.total)
    : anyFailed
      ? t.partDone(counts.done, counts.total)
      : isUndo
        ? t.allBroughtBack(counts.done)
        : job.kind === 'changeMain' && job.req.newMain
          ? t.mainChangedDone(nameOf(job.req.newMain))
          : job.kind === 'stopSharing'
            ? t.partDone(counts.done, counts.total)
            : t.allSet(counts.done);

  const showTips = finished && !isUndo && (job.kind === 'share' || job.kind === 'repair' || job.kind === 'update');

  const footer = confirmUndo ? null : finished ? (
    <>
      <Button variant="primary" onClick={onDone}>
        {t.done}
      </Button>
      {historyId && counts.done > 0 && !isUndo && (
        <Button variant="quiet" onClick={() => setConfirmUndo(true)}>
          {t.undo}
        </Button>
      )}
    </>
  ) : refused ? (
    <>
      <Button variant="primary" onClick={() => void run()}>
        {t.tryAgain}
      </Button>
      {refused.code === 'programFilesNoPermission' && <Button onClick={() => void backend.copyReport()}>{t.copyReport}</Button>}
      <Button onClick={onDone}>{t.back}</Button>
    </>
  ) : null;

  return (
    <FocusedLayout footer={footer}>
      <div className="mb-3 flex h-8 items-center gap-2.5 text-[14px] text-ink-2">
        {code && (
          <>
            <VersionIcon code={code} size={32} />
            <VersionName code={code} />
          </>
        )}
      </div>

      {refused ? (
        <Notice tone="bad" live className="mt-2">
          {errorText(refused, nameOf(ids[0] ?? ''))}
        </Notice>
      ) : (
        <>
          <h1 className="text-[24px] leading-tight font-semibold tracking-[-0.01em] text-ink" aria-live="polite">
            {headline}
          </h1>
          {!finished && (
            <div
              className="mt-4 h-1.5 overflow-hidden rounded-full bg-raised"
              role="progressbar"
              aria-valuemin={0}
              aria-valuemax={counts.total}
              aria-valuenow={counts.done}
              aria-label={t.progressCount(counts.done, counts.total)}
            >
              <div
                className="bar-fill h-full rounded-full bg-ink-2"
                style={{ width: `${counts.total ? ((counts.done + (active ? 0.5 : 0)) / counts.total) * 100 : 0}%` }}
              />
            </div>
          )}
          {state.blocked && code && (
            <Notice tone="wait" live className="rise-in mt-4">
              {state.blocked === 'game' ? t.gameRunning(versionLabel(code)) : t.battleNetUpdating(versionLabel(code))}
            </Notice>
          )}
          {showTips && counts.done > 0 && (
            <ul className="mt-4 flex flex-col gap-2 text-[14px] text-ink-2">
              <li className="flex gap-2.5">
                <Gamepad2 size={16} className="mt-[2px] shrink-0 text-ink-3" aria-hidden="true" />
                {t.logInOnce}
              </li>
              <li className="flex gap-2.5">
                <Info size={16} className="mt-[2px] shrink-0 text-ink-3" aria-hidden="true" />
                {t.twoAtOnce}
              </li>
            </ul>
          )}
          {finished && notes.length > 0 && (
            <ul className="mt-3 flex flex-col gap-1.5 border-t border-line pt-3 text-[13px] text-ink-2">
              {notes.map((n, i) => (
                <li key={i}>{noteText(n, nameOf)}</li>
              ))}
            </ul>
          )}
          {finished && offer !== 'hidden' && counts.done > 0 && !anyFailed && (
            <Notice
              tone="info"
              className="rise-in mt-4"
              actions={
                offer === 'show' ? (
                  <>
                    <Button
                      size="sm"
                      icon={<BellRing size={14} />}
                      onClick={async () => {
                        await backend.setUpdateNotice({ on: true });
                        await setSettings({ ...settings, tellMeAfterUpdate: true, updateNoticeOffered: true });
                        setOffer('on');
                      }}
                    >
                      {t.turnOn}
                    </Button>
                    <Button
                      size="sm"
                      variant="quiet"
                      onClick={async () => {
                        await setSettings({ ...settings, updateNoticeOffered: true });
                        setOffer('hidden');
                      }}
                    >
                      {t.noThanks}
                    </Button>
                  </>
                ) : undefined
              }
            >
              {offer === 'on' ? t.updateOfferOn : t.updateOffer()}
            </Notice>
          )}
        </>
      )}

      {confirmUndo && historyId && (
        <div className="mt-5">
          <UndoConfirm
            historyId={historyId}
            versionId={job.versionId}
            onCancel={() => setConfirmUndo(false)}
            onConfirm={(accountIds, acceptPartial) =>
              onUndo({ versionId: job.versionId, kind: 'undo', historyId, accountIds, acceptPartial })
            }
          />
        </div>
      )}

      <ul className="mt-5 overflow-hidden rounded-[var(--radius-card)] border border-line">
        {state.order.map((id, i) => {
          const row = state.rows[id];
          const a = accountOf(id);
          return (
            <li key={id} className={`bg-surface px-4 py-3 ${i > 0 ? 'border-t border-line' : ''}`}>
              <div className="flex items-center gap-4">
                <div className="min-w-0 flex-1">{a ? <AccountText account={a} now={now()} /> : <span className="text-ink-2">{id}</span>}</div>
                <StepLabel step={row.step} undo={isUndo} />
              </div>
              {row.step === 'failed' && row.error && (
                <div className="rise-in mt-2.5 flex items-start gap-4 rounded-lg border border-bad/35 bg-bad/8 px-3 py-2.5">
                  <p className="min-w-0 flex-1 text-[13px] text-ink">{errorText(row.error, nameOf(id))}</p>
                  {finished && (
                    <Button size="sm" onClick={() => void run([id])}>
                      {t.tryAgain}
                    </Button>
                  )}
                </div>
              )}
            </li>
          );
        })}
      </ul>
    </FocusedLayout>
  );
}

function StepLabel({ step, undo }: { step: RowStep; undo: boolean }) {
  const label =
    step === 'done' ? (undo ? t.stepLabel.broughtBack : t.stepLabel.done) : step === 'failed' ? t.stepLabel.failed : t.stepLabel[step];
  const icon =
    step === 'done' ? (
      <span className="flex h-[18px] w-[18px] items-center justify-center rounded-full bg-ok text-canvas">
        <Check size={12} strokeWidth={3} />
      </span>
    ) : step === 'failed' ? (
      <span className="flex h-[18px] w-[18px] items-center justify-center rounded-full bg-bad text-canvas">
        <X size={12} strokeWidth={3} />
      </span>
    ) : step === 'waiting' ? (
      <Circle size={16} className="text-ink-3" />
    ) : (
      <Spinner size={16} className="text-ink" />
    );
  const color =
    step === 'done' ? 'text-ok-ink' : step === 'failed' ? 'text-bad-ink' : step === 'waiting' ? 'text-ink-3' : 'text-ink';
  return (
    <span className={`flex w-[150px] shrink-0 items-center justify-end gap-2.5 text-[13px] font-medium ${color}`}>
      <span>{label}</span>
      <span aria-hidden="true" className="flex w-[18px] justify-center">
        {icon}
      </span>
    </span>
  );
}
