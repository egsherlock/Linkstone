import { useCallback, useEffect, useLayoutEffect, useMemo, useReducer, useRef, useState, type ReactNode } from 'react';
import { animate } from 'motion/react';
import { BellRing, Gamepad2, Repeat2, Users } from 'lucide-react';
import type { AccountView, ApplyResult, FinishNote, Plan, ProgressEvent, UiError, VersionDetail } from '../api/types';
import { useApp } from '../state/app';
import { Footer, FooterNote, FocusedLayout, VersionEyebrow } from '../components/Layout';
import { Button } from '../components/Button';
import { InfoCard, InlineNote, Notice } from '../components/Notice';
import { Expander } from '../components/Expander';
import { LinkMark } from '../components/AppMark';
import { RowGlyph } from '../components/RowGlyph';
import { CopyReportButton } from '../components/CopyReport';
import { AccountCard } from '../components/Account';
import { AttentionNotice } from '../components/AttentionNotice';
import { UPDATE_NOTICE_BUILT } from '../logic/features';
import { losesLine } from '../logic/loses';
import { initialProgress, nothingStarted, progressReducer } from '../logic/progress';
import { present, type Phase } from '../logic/presenter';
import { displayNames } from '../logic/accounts';
import { groupedOrder } from '../logic/groups';
import { errorText, needsReport } from '../logic/errors';
import { actionOutcome, errorReport, toUiError } from '../logic/failure';
import { labelOf } from '../logic/versions';
import { reasonText, t } from '../text/en';
import { dayMonth } from '../logic/time';
import { Modal } from '../components/Dialog';
import { UndoConfirmBody } from './UndoConfirm';
import { refusedOnMain, settingsReason, settingsRefusedText } from '../logic/settingsRefused';
import { noteText } from '../logic/finishNotes';
import { jobAccounts, reopenFrom, type Job, type RunOutcome, type UndoReopen } from './jobs';
import { ease } from '../ui/motion';

const clock = () => performance.now();
/** How long one version's finished rows stay before the next version starts, or the finished screen for all of them comes. */
const SEQUENCE_HOLD = 1200;
const SEQUENCE_HOLD_STOPPED = 900;


/** Words for a row's presented phase, by kind of run (FLOW 2.3 progress steps). */
function stepWord(phase: Phase, kind: Job['kind']): string {
  const busy = kind === 'update' ? t.step.updating : kind === 'repair' ? t.step.fixing : kind === 'undo' ? t.step.bringingBack : kind === 'unlinkAll' || kind === 'unlink' ? t.step.unlinking : t.step.linking;
  const done = kind === 'update' ? t.step.updated : kind === 'repair' ? t.step.fixed : kind === 'undo' ? t.step.broughtBack : kind === 'unlinkAll' || kind === 'unlink' ? t.step.unlinked : t.step.linked;
  switch (phase) {
    case 'waiting':
      return t.step.waiting;
    case 'backup':
      return t.step.backingUp;
    case 'linking':
      return busy;
    case 'checking':
    case 'closing':
      return t.step.checking;
    case 'done':
      return done;
    case 'failed':
      return t.step.notChanged;
  }
}

export function Working({
  job,
  onDone,
  onUndo,
  onNext,
  onCancelled,
  onPreviewOnly,
  onPlanChanged,
  onHistory,
  onUndoQuestions,
  onCheckAgain,
  sequence,
}: {
  /**
   * One version of several, run one after another from the all-versions review: the eyebrow says
   * which ("Retail · 1 of 2"), and when the run ends, or is refused, it reports how it went instead
   * of offering its own buttons. The finished screen for all versions says the rest.
   */
  sequence?: { at: number; of: number; onSettled: (outcome: RunOutcome) => void };
  /** After a run that stopped because the main's folder changed: look again and show where things stand. */
  onCheckAgain: () => void;
  /** Something on disk changed since the plan was built: nothing was done; back to the review (or Home) with a calm line. */
  /** The plan changed: back to the review, showing the rebuilt plan when the refusal carries one. */
  onPlanChanged: (rebuilt?: Plan) => void;
  /** The look-only build cannot run this: back to the button's screen, with a quiet note. */
  onPreviewOnly: () => void;
  onHistory: () => void;
  /** An undo refused with `questionsUnanswered`: re-open its dialog in History. */
  onUndoQuestions: (reopen: UndoReopen) => void;
  job: Job;
  onDone: () => void;
  onUndo: (job: Job) => void;
  onNext: (versionId: string) => void;
  /** Cancel while waiting for the game: back where the run started, nothing changed. */
  onCancelled: () => void;
}) {
  const { backend, settings, setSettings, now, scan, refreshScan } = useApp();
  const ids = jobAccounts(job);
  // How the run is worded: a link run whose accounts were all already linked reads as an update.
  const shown: Job['kind'] = job.kind === 'link' && job.wording === 'update' ? 'update' : job.kind;
  const verb = shown === 'update' ? 'update' : shown === 'repair' ? 'fix' : shown === 'link' ? 'link' : 'change';
  const [progress, dispatch] = useReducer(progressReducer, ids, initialProgress);
  const [startAt, setStartAt] = useState(() => clock());
  const [frozen, setFrozen] = useState<Record<string, Phase>>({});
  const [tick, setTick] = useState(() => clock());
  const continued = job.kind !== 'undo' ? job.continued : undefined;
  const [detail, setDetail] = useState<VersionDetail | null>(continued?.detail ?? null);
  // Carried on from the review: its extra lines and switched-off rows show for a moment, then close.
  const [settled, setSettled] = useState(!continued);
  const listRef = useRef<HTMLUListElement>(null);
  const [after, setAfter] = useState<VersionDetail | null>(null);
  const [refused, setRefused] = useState<UiError | null>(null);
  // Resolved with `refused`: nothing changed, whatever the code. A rejected command promises nothing.
  const [refusedBefore, setRefusedBefore] = useState(true);
  const [result, setResult] = useState<ApplyResult | null>(null);
  const [notes, setNotes] = useState<FinishNote[]>([]);
  const [historyId, setHistoryId] = useState<string | null>(null);
  const [confirmUndo, setConfirmUndo] = useState(false);
  const [resumed, setResumed] = useState<number | null>(null);
  const [offer, setOffer] = useState<'show' | 'on' | 'hidden'>(() => (UPDATE_NOTICE_BUILT && job.kind === 'link' && !settings.updateNoticeOffered ? 'show' : 'hidden'));
  const [offerError, setOfferError] = useState<UiError | null>(null);
  const started = useRef(false);
  // The user tried to close while this runs: the close is held and the app closes by itself when done.
  const [closeHeld, setCloseHeld] = useState(false);
  useEffect(() => backend.onCloseHeld(() => setCloseHeld(true)), [backend]);
  const planIdRef = useRef(job.kind === 'undo' ? job.historyId : job.plan.planId);
  const rowRefs = useRef<Record<string, HTMLLIElement | null>>({});
  const lastUserScroll = useRef(0);
  const sequenceRef = useRef(sequence);
  useLayoutEffect(() => {
    sequenceRef.current = sequence;
  });

  const onProgress = useCallback((event: ProgressEvent) => {
    const at = clock();
    dispatch({ kind: 'event', event, at });
    setTick(at);
    if (event.kind === 'unblocked') setResumed(at);
  }, []);

  const run = useCallback(
    async (only?: string[]) => {
      setRefused(null);
      let res: ApplyResult;
      try {
        if (job.kind === 'undo') {
          res = await backend.undo(
            {
              historyId: job.historyId,
              ...(job.acceptPartial ? { acceptPartial: job.acceptPartial } : {}),
              ...(job.accounts?.length ? { accounts: job.accounts } : {}),
              ...(job.acceptChangedLinks?.length ? { acceptChangedLinks: job.acceptChangedLinks } : {}),
            },
            onProgress,
          );
        } else {
          let plan = job.plan;
          if (only) plan = await backend.buildPlan({ ...job.req, include: only });
          planIdRef.current = plan.planId;
          res = await backend.applyPlan({ planId: plan.planId }, onProgress);
        }
      } catch (e) {
        // The whole command was rejected (FLOW: refusals lead with "Nothing was changed.";
        // a code the interface does not know promises nothing).
        const error = toUiError(e);
        if (actionOutcome(error) === 'preview') onPreviewOnly();
        else if (error.code === 'planChanged') onPlanChanged(error.plan);
        // A blocking question was left unanswered: never a failure; back to where it is asked.
        else if (error.code === 'questionsUnanswered') {
          // An undo goes back to its dialog, at the first question still to answer.
          if (job.kind === 'undo') onUndoQuestions(reopenFrom(job, error));
          else onPlanChanged();
        }
        // One of several versions: the finished screen for all of them says what happened.
        else if (sequenceRef.current) sequenceRef.current.onSettled({ kind: 'refused', error, nothingChanged: actionOutcome(error) !== 'stopped' });
        else {
          setRefusedBefore(false);
          setRefused(error);
        }
        return;
      }
      if (res.cancelled) {
        onCancelled();
        return;
      }
      if (res.refused) {
        if (res.refused.code === 'notAvailableYet') onPreviewOnly();
        else if (res.refused.code === 'planChanged') onPlanChanged(res.refused.plan);
        else if (res.refused.code === 'questionsUnanswered') {
          // An undo goes back to its dialog, at the first question still to answer.
          if (job.kind === 'undo') onUndoQuestions(reopenFrom(job, res.refused));
          else onPlanChanged();
        }
        else if (sequenceRef.current) sequenceRef.current.onSettled({ kind: 'refused', error: res.refused, nothingChanged: true });
        else {
          setRefusedBefore(true);
          setRefused(res.refused);
        }
        return;
      }
      setResult(res);
      if (res.historyId) setHistoryId((h) => h ?? res.historyId);
      if (res.notes.length) setNotes((n) => [...n, ...res.notes]);
      backend.versionDetail({ versionId: job.versionId }).then(setAfter, () => undefined);
    },
    [backend, job, onProgress, onCancelled, onPreviewOnly, onPlanChanged, onUndoQuestions],
  );

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    // Names for the rows; if this read fails the rows keep what they were given.
    backend.versionDetail({ versionId: job.versionId }).then(setDetail, () => undefined);
    void run();
  }, [backend, job.versionId, run]);

  // The review becomes this screen (MOTION.md 2): the list starts where the
  // review's list was and slides to its place as the space above closes.
  useLayoutEffect(() => {
    const el = listRef.current;
    if (!continued || !el) return;
    const dy = Math.max(-240, Math.min(240, continued.listTop - el.getBoundingClientRect().top));
    const reduced = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
    const close = window.setTimeout(() => setSettled(true), 120);
    if (Math.abs(dy) < 1) return () => window.clearTimeout(close);
    el.style.transform = `translateY(${dy}px)`;
    const ctl = animate(el, { y: [dy, 0] }, { duration: reduced ? 0 : 0.22, delay: 0.12, ease: ease.inOut });
    return () => {
      window.clearTimeout(close);
      ctl.stop();
      el.style.transform = '';
    };
    // Once, on arrival.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const presented = useMemo(() => present({ progress, startAt, frozen }, tick), [progress, startAt, frozen, tick]);

  // Wake when the presenter's next change is due, or when the backend moves.
  useEffect(() => {
    const at = presented.nextChange;
    if (at === null) return;
    const id = window.setTimeout(() => setTick(clock()), Math.max(0, at - clock()) + 4);
    return () => window.clearTimeout(id);
  }, [presented.nextChange]);
  // "World of Warcraft closed. Carrying on." stays at least 900 ms.
  useEffect(() => {
    if (resumed === null) return;
    const id = window.setTimeout(() => setResumed(null), 900);
    return () => window.clearTimeout(id);
  }, [resumed]);

  const names = useMemo(() => displayNames(detail?.accounts ?? []), [detail]);
  const nameOf = (id: string) => names.get(id) ?? id;
  // The game options a run left alone (`settingsFileRefused` on the plan): one quiet line each in the
  // finished notes. A main that is only read-only needs no line there.
  const refusedLines = [...new Set(
    job.kind === 'undo'
      ? []
      : job.plan.accounts.flatMap((a) =>
          a.notes.flatMap((n) =>
            n.kind === 'settingsFileRefused' && !(refusedOnMain(n) && settingsReason(n.reason) === 'readOnly')
              ? [settingsRefusedText(n, nameOf(a.accountId))]
              : [],
          ),
        ),
  )];
  const accountOf = (id: string): AccountView | undefined => detail?.accounts.find((a) => a.id === id);
  // The rows in the order the review and Home show them (grouped by Battle.net login), not the
  // engine's; the run itself, and what is sent, keep the engine's order.
  const dropped = continued?.dropped;
  const shownIds = useMemo(() => {
    const all = [...progress.order, ...(dropped ?? [])];
    if (!detail) return all;
    const inList = new Set(all);
    const ordered = groupedOrder(detail.accounts.filter((a) => inList.has(a.id))).map((a) => a.id);
    return [...ordered, ...all.filter((id) => !ordered.includes(id))];
  }, [progress.order, dropped, detail]);
  // The review said once what every row loses: the carried rows keep the shape they had there.
  const hoisted = !!continued?.sharedLoses;
  const code = detail?.version.code;
  const version = detail ? labelOf(detail.version) : '';
  const total = ids.length;
  // The main's settings folder changed mid-run: the core put back the account in progress
  // and did not start the rest, so the screen finishes once the started rows have settled.
  const stoppedEarly = !!result?.mainFolderChanged;
  const settledStarted = progress.order.every((id) => {
    const ph = presented.rows[id]?.phase;
    return ph === 'done' || ph === 'failed' || (ph === 'waiting' && progress.rows[id].step === 'waiting');
  });
  const finished = !!result && (presented.finished || (stoppedEarly && settledStarted));
  const failedRows = progress.order.filter((id) => presented.rows[id]?.phase === 'failed');
  const anyFailed = finished && failedRows.length > 0 && !stoppedEarly;
  const putBackName = stoppedEarly ? (failedRows[0] ? nameOf(failedRows[0]) : null) : null;
  const activeId = progress.order.find((id) => {
    const p = presented.rows[id]?.phase;
    return p === 'backup' || p === 'linking' || p === 'checking';
  });
  const waiting = !finished && !refused && progress.blocked !== null;
  const canCancel = waiting && nothingStarted(progress);
  // One of several versions: the mark closes once, on the finished screen for all of them.
  const celebrate = !sequence && finished && !anyFailed && !stoppedEarly && job.kind !== 'undo' && job.kind !== 'unlinkAll' && job.kind !== 'unlink';

  // One of several versions: how it went, for the finished screen for all of them.
  const outcomeNow = (): RunOutcome => ({
    kind: 'finished',
    historyId,
    doneIds: progress.order.filter((id) => progress.rows[id].step === 'done'),
    failed: result?.failed ?? [],
    mainFolderChanged: stoppedEarly,
    putBack: stoppedEarly ? (failedRows[0] ?? null) : null,
    notes,
    refusedLines,
    attention: result?.attention,
  });
  // Once the rows have settled, after a moment to see the ticks. An account that failed keeps this
  // screen, with its reason and Try again; Done there stops the run.
  const reported = useRef(false);
  const reportTimer = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (!sequence || reported.current || !finished || !result || anyFailed) return;
    reported.current = true;
    const outcome = outcomeNow();
    // Due once: a later render does not take it back; leaving the screen does.
    reportTimer.current = window.setTimeout(() => sequenceRef.current?.onSettled(outcome), stoppedEarly ? SEQUENCE_HOLD_STOPPED : SEQUENCE_HOLD);
  });
  useEffect(() => () => window.clearTimeout(reportTimer.current), []);
  // Done after a failure: one of several versions stops the run there; on its own, back to Home.
  const doneAfterFailure = sequence ? () => sequenceRef.current?.onSettled(outcomeNow()) : onDone;

  // Keep the active row in view, unless the user scrolled in the last 3 s.
  useEffect(() => {
    if (!activeId || Date.now() - lastUserScroll.current < 3000) return;
    const reduced = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
    rowRefs.current[activeId]?.scrollIntoView({ block: 'nearest', behavior: reduced ? 'auto' : 'smooth' });
  }, [activeId]);

  const mainName = job.kind !== 'undo' && job.req.main ? nameOf(job.req.main) : detail?.main ? nameOf(detail.main) : '';
  const runTitle =
    shown === 'update'
      ? t.updatingTitle(total)
      : job.kind === 'repair'
        ? t.fixingTitle(total)
        : job.kind === 'undo'
          ? t.bringingBackTitle(total)
          : job.kind === 'unlink' && total === 1
            ? t.unlinkingOneTitle(nameOf(ids[0]))
            : job.kind === 'unlinkAll' || job.kind === 'unlink'
            ? t.unlinkingTitle(total)
            : job.kind === 'changeMain'
              ? t.changingMainTitle
              : t.linkingTitle(total);
  const doneCount = presented.done;

  let headline = runTitle;
  if (finished) {
    if (stoppedEarly) headline = t.mainFolderChangedTitle;
    else if (anyFailed) headline = job.kind === 'repair' ? t.partFixed(doneCount, total) : shown === 'update' ? t.partUpdated(doneCount, total) : t.partLinked(doneCount, total);
    else if (shown === 'update') headline = t.updatedTitle(doneCount);
    else if (job.kind === 'link') headline = t.linkedTitle(doneCount, mainName);
    else if (job.kind === 'repair') headline = t.fixedTitle(doneCount);
    else if (job.kind === 'undo' && job.putBack && ids.length === 1) headline = t.putBackDone(nameOf(ids[0]), dayMonth(job.putBack.when, now()));
    else if (job.kind === 'undo') headline = t.undoneTitle(doneCount);
    else if (job.kind === 'unlink' && doneCount === 1) headline = t.unlinkedOne(nameOf(ids[0]));
    else if (job.kind === 'unlinkAll' || job.kind === 'unlink') headline = t.unlinkedTitle(doneCount);
    else if (job.kind === 'changeMain' && job.req.newMain) headline = t.mainChangedDone(nameOf(job.req.newMain));
  }

  // DIRECTION ruling 15: what is now true after an undo, from the state after it. An account that is
  // linked afterwards says it was before that change too, so the undo never looks as if it failed.
  const nowTrue = useMemo(() => {
    if (job.kind !== 'undo' || !after || job.putBack) return null;
    // Only accounts the undo finished and that are still there: nothing is claimed for the rest.
    const failed = new Set((result?.failed ?? []).map((f) => f.accountId));
    const found = job.accountIds.flatMap((id) => {
      const a = failed.has(id) ? undefined : after.accounts.find((x) => x.id === id);
      return a ? [a] : [];
    });
    const own = found.filter((a) => !(a.uses.length && a.include)).map((a) => a.id);
    const linked = found.filter((a) => a.uses.length && a.include).map((a) => a.id);
    const nm = (list: string[]) => t.undoNames(list.map((id) => names.get(id) ?? id), job.accountIds.length);
    const parts: string[] = [];
    if (own.length) parts.push(t.ownSettingsAgain(nm(own), own.length > 1));
    if (linked.length) parts.push(t.stillLinkedAfterUndo(nm(linked), linked.length > 1));
    return parts.length ? parts.join(' ') : null;
  }, [job, after, names, result]);

  const nextVersion = result?.nextVersion ? scan.versions.find((v) => v.id === result.nextVersion) : undefined;
  const tips: { icon: ReactNode; text: string }[] =
    job.kind === 'link'
      ? [
          { icon: <Gamepad2 size={16} strokeWidth={1.75} />, text: t.tipLogIn },
          { icon: <Repeat2 size={16} strokeWidth={1.75} />, text: t.tipInStep },
          { icon: <Users size={16} strokeWidth={1.75} />, text: t.tipTwoAtOnce },
        ]
      : job.kind === 'repair' || job.kind === 'update'
        ? [
            { icon: <Gamepad2 size={16} strokeWidth={1.75} />, text: t.tipLogIn },
            { icon: <Repeat2 size={16} strokeWidth={1.75} />, text: t.tipInStep },
          ]
        : [];

  const retry = () => {
    const keep: Record<string, Phase> = {};
    for (const id of progress.order) if (!failedRows.includes(id)) keep[id] = presented.rows[id].phase;
    setFrozen(keep);
    setStartAt(clock() - 320);
    setResult(null);
    dispatch({ kind: 'retry', accountIds: failedRows });
    void run(failedRows);
  };
  const reportOnly = anyFailed && failedRows.every((id) => {
    const e = progress.rows[id].error;
    return e ? needsReport(e) : false;
  });

  // ---- footer, by state (FLOW 5.4)
  let footer: ReactNode;
  const stopped = refused !== null && !refusedBefore && actionOutcome(refused) === 'stopped';
  if (refused && stopped) {
    footer = (
      <Footer
        onEscape={onDone}
        left={
          <Button variant="quiet" className="-ml-3" onClick={onDone}>
            {t.done}
          </Button>
        }
        companion={<CopyReportButton size="md" extra={errorReport(refused)} />}
        main={
          <Button variant="primary" main onClick={onHistory}>
            {t.openHistory}
          </Button>
        }
      />
    );
  } else if (refused) {
    footer = (
      <Footer
        onEscape={onDone}
        companion={<Button onClick={onDone}>{t.cancel}</Button>}
        main={
          needsReport(refused) ? (
            <CopyReportButton variant="primary" size="md" main extra={errorReport(refused)} />
          ) : (
            <Button variant="primary" main onClick={() => void run()}>
              {t.tryAgain}
            </Button>
          )
        }
      />
    );
  } else if (finished && sequence && !anyFailed) {
    // One of several versions: in a moment the next one starts, or the finished screen for all of them comes.
    footer = <Footer left={<FooterNote tone="hint">{t.keepGameClosed}</FooterNote>} />;
  } else if (finished && stoppedEarly) {
    footer = (
      <Footer
        onEscape={onDone}
        left={undefined}
        companion={<Button onClick={onDone}>{t.done}</Button>}
        main={
          <Button variant="primary" main autoFocus onClick={onCheckAgain}>
            {t.checkAgain}
          </Button>
        }
      />
    );
  } else if (finished) {
    // One of several versions: its Undo is on the finished screen for all of them.
    const undoBtn =
      !sequence && historyId && doneCount > 0 && job.kind !== 'undo' ? (
        <Button variant="quiet" className="-ml-3" onClick={() => setConfirmUndo(true)}>
          {t.undo}
        </Button>
      ) : undefined;
    footer = anyFailed ? (
      <Footer
        left={undoBtn}
        companion={reportOnly ? <CopyReportButton size="md" /> : <Button onClick={doneAfterFailure}>{t.done}</Button>}
        main={
          reportOnly ? (
            <Button variant="primary" main onClick={doneAfterFailure}>
              {t.done}
            </Button>
          ) : (
            <Button variant="primary" main onClick={retry}>
              {t.tryAgain}
            </Button>
          )
        }
      />
    ) : (
      <Footer
        left={undoBtn}
        companion={nextVersion ? <Button onClick={onDone}>{t.done}</Button> : undefined}
        main={
          nextVersion ? (
            <Button variant="primary" main autoFocus onClick={() => onNext(nextVersion.id)}>
              {t.next(labelOf(nextVersion))}
            </Button>
          ) : (
            <Button variant="primary" main autoFocus onClick={onDone}>
              {t.done}
            </Button>
          )
        }
      />
    );
  } else if (waiting) {
    footer = (
      <Footer
        onEscape={canCancel ? () => void backend.cancelWaiting({ planId: planIdRef.current }) : undefined}
        left={<FooterNote tone="wait">{canCancel ? t.nothingChangedYet : ''}</FooterNote>}
        main={canCancel ? <Button onClick={() => void backend.cancelWaiting({ planId: planIdRef.current })}>{t.cancel}</Button> : undefined}
      />
    );
  } else {
    // While linking there is nothing to press: one line that keeps the run safe, not an empty bar (POLISH 5.3).
    footer = <Footer left={<FooterNote tone="hint">{t.keepGameClosed}</FooterNote>} />;
  }

  const barDone = presented.progress >= 1 && presented.failed === 0 && progress.finished;

  return (
    <FocusedLayout footer={footer}>
      <div onWheel={() => (lastUserScroll.current = Date.now())}>
        <div className="h-9">{code && <VersionEyebrow code={code} label={sequence ? t.versionOfMany(version, sequence.at, sequence.of) : version} />}</div>

        {refused && stopped ? (
          <div className="rise-in">
            <h1 className="text-display leading-tight font-semibold tracking-[-0.012em] text-ink">{t.stoppedTitle}</h1>
            <p className="mt-3 max-w-[60ch] text-lead text-ink-2">{t.stoppedBody}</p>
          </div>
        ) : refused ? (
          <div className="rise-in">
            <h1 className="text-display leading-tight font-semibold tracking-[-0.012em] text-ink">{t.nothingWasChanged}</h1>
            <p className="mt-3 max-w-[60ch] text-lead text-ink-2">
              {refused.code === 'ransomwareProtection'
                ? t.ransomware
                : refused.code === 'unknown'
                  ? t.refusedUnknown
                  : errorText(refused, nameOf(ids[0] ?? ''), verb, version)}
            </p>
            {refused.code === 'ransomwareProtection' && (
              <>
                <p className="mt-2 max-w-[60ch] text-body text-ink-2">{t.ransomwareHow}</p>
                <Button className="mt-5" onClick={() => void backend.openSystemSettings({ page: 'ransomwareProtection' }).catch(() => undefined)}>
                  {t.openWindowsSecurity}
                </Button>
              </>
            )}
          </div>
        ) : (
          <>
            <div className="flex items-center gap-3">
              {celebrate && <LinkMark size={30} />}
              {/* Carried on from the review, the running title replaces the review's at once: a fade-in here left the title area blank for a moment. */}
              <h1 key={finished ? 'f' : 'r'} className={`${finished || !continued ? 'rise-in' : ''} text-display leading-tight font-semibold tracking-[-0.012em] text-ink`} aria-live="polite">
                {headline}
              </h1>
            </div>
            {nowTrue && <p className="rise-in mt-2 text-lead text-ink-2">{nowTrue}</p>}
            {/* Unlinking and putting back are backed up too: say where to undo them (the owner's question). */}
            {finished && !anyFailed && !stoppedEarly && (job.kind === 'unlink' || job.kind === 'unlinkAll' || (job.kind === 'undo' && job.putBack)) && (
              <p className="rise-in mt-2 text-lead text-ink-2">{t.undoWhere}</p>
            )}
            {finished && stoppedEarly && (
              <p className="rise-in mt-2 max-w-[62ch] text-lead text-ink-2">{t.mainFolderChangedBody(mainName || t.yourMain, putBackName)}</p>
            )}

            {closeHeld && !waiting && <InfoCard className="mt-4">{t.closingHeld}</InfoCard>}
            {/* The game is open: one amber line, no box, no breathing dot (POLISH 2.7, 7). */}
            {(waiting || resumed !== null) && !finished && (
              <InlineNote tone={waiting ? 'warn' : 'info'} className="rise-in mt-4 text-body">
                {waiting ? (progress.blocked === 'game' ? t.waitGame(version) : t.waitBattleNet(version)) : t.waitResumed}
              </InlineNote>
            )}

            {/* The bar's space closes as the finished state arrives, so the rows below never jump (MOTION.md 3). */}
            <div className="reveal" data-open={!finished}>
              <div>
                <div className="flex items-center gap-4 pt-5">
                  <div
                    className="relative h-1.5 flex-1 overflow-hidden rounded-full bg-raised"
                    role="progressbar"
                    aria-valuemin={0}
                    aria-valuemax={total}
                    aria-valuenow={doneCount}
                    aria-label={t.progressOf(doneCount, total)}
                  >
                    <div className="bar-fill absolute inset-0 rounded-full bg-ink-2" style={{ transform: `scaleX(${presented.progress})` }} />
                    <div
                      className="bar-fill absolute inset-0 rounded-full bg-ok transition-opacity duration-200"
                      style={{ transform: `scaleX(${presented.progress})`, opacity: barDone ? 1 : 0 }}
                    />
                  </div>
                  <span key={doneCount} aria-live="polite" className="fade-in min-w-14 shrink-0 text-right text-small text-ink-2 tabular-nums">
                    {t.progressOf(doneCount, total)}
                  </span>
                </div>
              </div>
            </div>

            <ul ref={listRef} className="mt-5 overflow-hidden rounded-card border border-line bg-surface" aria-label={runTitle}>
              {shownIds.map((id, i) => {
                const dropped = !progress.order.includes(id);
                const row = presented.rows[id] ?? { phase: 'waiting', since: 0 };
                const a = accountOf(id);
                const active = id === activeId;
                // The progress event carries only the code; the program, drive and sizes come with the result.
                const error = result?.failed.find((f) => f.accountId === id)?.error ?? progress.rows[id]?.error;
                const puttingBack = progress.rows[id]?.step === 'bringingBack' && row.phase !== 'failed' && row.phase !== 'done' && row.phase !== 'waiting';
                // Stopped early: the account in progress was put back; the others never started.
                const word = dropped
                  ? ''
                  : stoppedEarly && finished && row.phase === 'failed'
                    ? t.putBackStep
                    : stoppedEarly && finished && row.phase === 'waiting'
                      ? t.notStarted
                      : puttingBack
                        ? t.step.puttingBack
                        : stepWord(row.phase, shown);
                const plan = job.kind !== 'undo' ? job.plan.accounts.find((x) => x.accountId === id) : undefined;
                // The review's line under each row, kept for a moment so the row does not change shape at once.
                // When the review said it once above the list, the rows carry no line of their own.
                const carried = continued && job.kind !== 'undo' ? (dropped ? reasonText.turnedOff : plan && !hoisted ? losesLine(plan.loses, job.req.link) : null) : null;
                const body = (
                  <div className="px-4 py-3">
                    {a ? (
                      <AccountCard
                        account={a}
                        name={nameOf(id)}
                        now={now()}
                        under={
                          carried && (
                            <div className="reveal" data-open={!settled}>
                              <div>
                                <p className="pt-1 text-small leading-5 text-ink-2">{carried}</p>
                              </div>
                            </div>
                          )
                        }
                        right={
                          <span className="flex h-[22px] w-[150px] shrink-0 items-center justify-end gap-2.5 text-small font-medium">
                            {word && (
                              <span
                                key={word}
                                className={`rise-in ${row.phase === 'done' ? 'text-ok-ink' : row.phase === 'failed' ? 'text-bad-ink' : row.phase === 'waiting' ? 'text-ink-3' : 'text-ink'}`}
                              >
                                {word}
                              </span>
                            )}
                            {!dropped && <RowGlyph phase={row.phase} />}
                          </span>
                        }
                      />
                    ) : (
                      <span className="block min-h-[42px] text-body font-semibold text-ink-2">{nameOf(id)}</span>
                    )}
                    {row.slow && <p className="fade-in pt-1 text-caption text-ink-3">{t.largeBackup}</p>}
                    {row.phase === 'failed' && error && !stoppedEarly && (
                      <div className="rise-in pt-3">
                        <Notice tone="bad">
                          <span className="block">{errorText(error, nameOf(id), verb)}</span>
                          <span className="mt-1 block text-small text-ink-2">{t.putBack}</span>
                        </Notice>
                      </div>
                    )}
                  </div>
                );
                return (
                  <li
                    key={id}
                    ref={(el) => {
                      rowRefs.current[id] = el;
                    }}
                    className={`${continued ? '' : 'lift-in'} ${dropped ? 'reveal' : ''} transition-colors duration-200 ${active ? 'bg-raised' : ''} ${i > 0 ? 'border-t border-line' : ''}`}
                    data-open={dropped ? !settled : undefined}
                    style={{ animationDelay: continued ? undefined : `${Math.min(i, 5) * 40}ms`, contentVisibility: progress.order.length > 20 ? 'auto' : undefined }}
                  >
                    {dropped ? <div>{body}</div> : body}
                  </li>
                );
              })}
            </ul>

            {/* What the run found: below the list, the follow-up after the result (POLISH 5.4.3). */}
            {/* One of several versions: what follows the result is said on the finished screen for all of them. */}
            {!sequence && finished && result?.attention && result.attention.length > 0 && (
              <AttentionNotice afterRun versionId={job.versionId} className="mt-5" items={result.attention} nameOf={(id) => names.get(id) ?? ''} />
            )}
            {!sequence && finished && !anyFailed && !stoppedEarly && tips.length > 0 && (
              <ul className="mt-5 flex flex-col gap-1.5 text-small leading-5 text-ink-2">
                {tips.map((tip, i) => (
                  <li key={i} className="rise-in flex gap-3" style={{ animationDelay: `calc(var(--tips-at) + ${i} * var(--stagger-tips))` }}>
                    <span className="mt-[2px] shrink-0 text-ink-3" aria-hidden="true">
                      {tip.icon}
                    </span>
                    <span className={i === 0 ? 'text-ink' : ''}>{tip.text}</span>
                  </li>
                ))}
              </ul>
            )}
            {!sequence && finished && notes.length + refusedLines.length > 0 && (
              <Expander className="rise-in mt-3" label={t.leftAlone(notes.length + refusedLines.length)} labelClass="text-small text-ink-2">
                <ul className="flex flex-col gap-1.5 pt-1 pl-6 text-small text-ink-2">
                  {notes.map((n, i) => (
                    <li key={i}>{noteText(n, nameOf)}</li>
                  ))}
                  {refusedLines.map((line) => (
                    <li key={line}>{line}</li>
                  ))}
                </ul>
              </Expander>
            )}
            {!sequence && finished && !anyFailed && !stoppedEarly && offer !== 'hidden' && doneCount > 0 && (
              <div className="rise-in mt-5 flex items-center gap-3 border-t border-line pt-4" style={{ animationDelay: 'calc(var(--tips-at) + 3 * var(--stagger-tips))' }}>
                <BellRing size={16} className="shrink-0 text-ink-3" aria-hidden="true" />
                <p className="min-w-0 flex-1 text-small leading-5 text-ink-2">
                  <span className="text-ink">{t.offerTitle}</span>
                  <span className="block">{offerError ? (actionOutcome(offerError) === 'preview' ? t.previewOnly : t.notSaved) : offer === 'on' ? t.offerOn : t.offerBody()}</span>
                </p>
                {offer === 'show' && (
                  <Button
                    size="sm"
                    onClick={async () => {
                      try {
                        await backend.setUpdateNotice({ on: true });
                        await setSettings({ ...settings, tellMeAfterUpdate: true, updateNoticeOffered: true });
                        setOffer('on');
                      } catch (e) {
                        setOfferError(toUiError(e));
                      }
                    }}
                  >
                    {t.turnOn}
                  </Button>
                )}
              </div>
            )}
          </>
        )}
      </div>

      {confirmUndo && historyId && (
        <Modal
          title={t.undoTitle}
          onClose={() => setConfirmUndo(false)}
          footer={(close) => (
            <>
              <Button onClick={close}>{t.cancel}</Button>
              <Button
                variant="primary"
                main
                autoFocus
                onClick={() => onUndo({ versionId: job.versionId, kind: 'undo', historyId, accountIds: jobAccounts(job).filter((x) => progress.rows[x].step === 'done') })}
              >
                {t.undo}
              </Button>
            </>
          )}
        >
          <UndoConfirmBody historyId={historyId} versionId={job.versionId} />
        </Modal>
      )}
      <RefreshOnDone done={finished} refresh={refreshScan} />
    </FocusedLayout>
  );
}

/** Home must arrive already up to date (MOTION.md 2): refresh the scan as the run finishes. */
function RefreshOnDone({ done, refresh }: { done: boolean; refresh: () => Promise<unknown> }) {
  useEffect(() => {
    if (done) void refresh();
  }, [done, refresh]);
  return null;
}
