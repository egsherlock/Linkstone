import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { CircleAlert } from 'lucide-react';
import type { AccountPlan, AccountView, Blocker, BuildPlanRequest, LinkSet, MainProposal, Plan, ReadOnlyFile, UiError, VersionDetail } from '../api/types';
import { readOnlyChoices, roKey } from '../logic/readOnlyChoices';
import { ResetQuestion } from '../components/ResetQuestion';
import { resetQuestions } from '../logic/resetQuestions';
import { ActionNotice, ReadFailed } from '../components/Failure';
import { toUiError } from '../logic/failure';
import { previewPlan } from '../logic/previewPlan';
import { useApp } from '../state/app';
import { Footer, FooterNote, FocusedLayout, ScreenTitle, StepFooter, VersionEyebrow } from '../components/Layout';
import { Button, TextButton } from '../components/Button';
import { Switch } from '../components/Switch';
import { BackupLink, BackupStatus } from '../components/Backup';
import { useBackup } from '../logic/useBackup';
import { BACKUP_BUILT } from '../logic/features';
import { Expander } from '../components/Expander';
import { InlineNote } from '../components/Notice';
import { AccountCard } from '../components/Account';
import { RadioCard } from '../components/RadioCard';
import { SafePanel } from '../components/SafePanel';
import { FlowStages, type Stage } from '../components/FlowStages';
import { accountIsOld, compareAccountsByPlay, displayNames } from '../logic/accounts';
import { beyondAddons, sameLink, thingOrder } from '../logic/loses';
import { groupByLogin, loginKey } from '../logic/groups';
import { LinkedTag } from '../components/Status';
import { labelOf } from '../logic/versions';
import { blockerLine } from '../logic/blockers';
import { pickNote } from '../logic/pickNote';
import { reasonText, t } from '../text/en';
import { tr } from '../ui/motion';
import { CopyPage } from './CopyPage';
import type { Job } from './jobs';

/** The pages of the link flow for one version (POLISH 8.6): one decision on each. */
export type FirstRunStep = 'pick' | 'accounts' | 'copy';

const stageOf: Record<FirstRunStep, Stage> = { pick: 'main', accounts: 'accounts', copy: 'copy' };
const order: FirstRunStep[] = ['pick', 'accounts', 'copy'];

/**
 * The link flow for one version: "Which account is your main?", "Choose accounts to link",
 * "Choose what to copy", then the run (FLOW section 6, POLISH 8.6). The first open starts at
 * the main; Home ("Link accounts", "See what will change", "Link it") starts where its version
 * already has a main, at the accounts, with `scope` to offer only some of them.
 */
export function FirstRun({
  versionId,
  initialStep = 'pick',
  scope,
  takeOver,
  notice,
  onStart,
  onLater,
  onCancel,
  initialMain,
  initialInclude,
  initialReplaceShared,
  previewOnly,
  planChanged,
  rebuilt,
  openedAt,
  onlyOf,
  onChangeMain,
}: {
  /** The page the flow was first opened at, kept across a run that came back (Back from the accounts goes there). */
  openedAt?: FirstRunStep;
  /** Opened from "Link all versions": its pages and button say it links this version only. */
  onlyOf?: boolean;
  /** A main is recorded and another account was picked: that is a change of main, its own flow. */
  onChangeMain?: (accountId: string) => void;
  /** Back from a run whose plan went stale: say so calmly on "Choose what to copy". */
  planChanged?: boolean;
  /** The rebuilt plan a plan-changed refusal carried. */
  rebuilt?: Plan;
  versionId: string;
  /** The main picked before (a run the look-only build could not do, or a version opened from the review of every version). */
  initialMain?: string;
  /** The accounts that were switched on before a run came back here, so none is switched on again unseen. */
  initialInclude?: string[];
  /** The answer already given to "Your accounts already use X's addon settings". */
  initialReplaceShared?: string;
  /** Back from that run: say so quietly. */
  previewOnly?: boolean;
  initialStep?: FirstRunStep;
  /** Offer only these accounts (and skip the pick). */
  scope?: string[];
  takeOver?: string[];
  /** A one-time notice at the top of the pick screen (an interrupted run, tidied). */
  notice?: { text: string; onDismiss: () => void } | null;
  onStart: (job: Job) => void;
  onLater: () => void;
  /** Leave the flow from its first page, back to where it was opened. */
  onCancel?: () => void;
}) {
  const { backend } = useApp();
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [proposal, setProposal] = useState<MainProposal | null>(null);
  const [readError, setReadError] = useState<UiError | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let live = true;
    Promise.all([backend.versionDetail({ versionId }), backend.proposeMain({ versionId })]).then(
      ([d, p]) => {
        if (!live) return;
        setDetail(d);
        setProposal(p);
      },
      (e) => live && setReadError(toUiError(e)),
    );
    return () => {
      live = false;
    };
  }, [backend, versionId, attempt]);

  if (readError)
    return (
      <FocusedLayout
        footer={
          <Footer
            left={
              <Button variant="quiet" className="-ml-3" onClick={onCancel ?? onLater}>
                {onCancel ? t.back : t.doThisLater}
              </Button>
            }
          />
        }
      >
        <ReadFailed
          className="mt-6"
          what={t.readWhat.version}
          error={readError}
          onRetry={() => {
            setReadError(null);
            setAttempt((n) => n + 1);
          }}
        />
      </FocusedLayout>
    );
  if (!detail || !proposal) return <FocusedLayout>{null}</FocusedLayout>;
  const main = initialMain && detail.accounts.some((a) => a.id === initialMain) ? initialMain : (detail.main ?? proposal.accountId);
  return (
    <LinkOne
      detail={detail}
      proposal={proposal}
      initialMain={main}
      initialStep={initialStep === 'pick' && scope ? 'accounts' : initialStep}
      scope={scope}
      takeOver={takeOver}
      notice={notice ?? null}
      onStart={onStart}
      onLater={onLater}
      onCancel={onCancel}
      initialInclude={initialInclude}
      initialReplaceShared={initialReplaceShared}
      previewOnly={!!previewOnly}
      planChanged={!!planChanged}
      rebuilt={rebuilt}
      openedAt={openedAt ?? (initialStep === 'pick' && scope ? 'accounts' : initialStep)}
      onlyOf={!!onlyOf}
      onChangeMain={onChangeMain}
    />
  );
}

// ------------------------------------------------------------------ the flow

function LinkOne({
  detail,
  proposal,
  initialMain,
  initialStep,
  scope,
  takeOver,
  notice,
  onStart,
  onLater,
  onCancel,
  initialInclude,
  initialReplaceShared,
  previewOnly,
  planChanged,
  rebuilt,
  openedAt,
  onlyOf,
  onChangeMain,
}: {
  openedAt: FirstRunStep;
  onlyOf: boolean;
  onChangeMain?: (accountId: string) => void;
  detail: VersionDetail;
  proposal: MainProposal;
  initialMain: string;
  initialStep: FirstRunStep;
  scope?: string[];
  takeOver?: string[];
  notice: { text: string; onDismiss: () => void } | null;
  onStart: (job: Job) => void;
  onLater: () => void;
  onCancel?: () => void;
  initialInclude?: string[];
  initialReplaceShared?: string;
  previewOnly: boolean;
  planChanged: boolean;
  rebuilt?: Plan;
}) {
  const { backend, settings, info, now } = useApp();
  // The look-only build cannot build a plan: the pages show what linking would change, from
  // the scan, and say so up front, so nobody is led to the end to be told.
  const lookOnly = !!info.lookOnly;
  const link = settings.link;
  const [mainId, setMainId] = useState(initialMain);
  const [step, setStep] = useState<FirstRunStep>(initialStep);
  const [dir, setDir] = useState(1);
  const go = (next: FirstRunStep) => {
    setDir(order.indexOf(next) >= order.indexOf(step) ? 1 : -1);
    setStep(next);
  };

  const [plan, setPlan] = useState<Plan | null>(null);
  // What the plan was built for (the main, the switches, the read-only answers): a plan for anything
  // else is never shown for this main, nor the one "Link now" presses against.
  const [planFor, setPlanFor] = useState<{ main: string; link: LinkSet; ro: string } | null>(null);
  const rereads = useRef(0);
  const [include, setInclude] = useState<Record<string, boolean>>({});
  // Which group a row sits in is decided once, when the first plan arrives: turning a
  // switch never moves the row under the pointer (DIRECTION ruling 7).
  const [startedOn, setStartedOn] = useState<Set<string>>(() => new Set());
  const startedFor = useRef<string | null>(null);
  const carriedInclude = useRef(initialInclude);
  const [blockers, setBlockers] = useState<Blocker[]>([]);
  const [resetAsk, setResetAsk] = useState<{ req: BuildPlanRequest; questions: ReturnType<typeof resetQuestions> } | null>(null);
  const backup = useBackup(detail.version.id);
  const [replaceShared, setReplaceShared] = useState(!!initialReplaceShared);
  const sharedRef = useRef<HTMLDivElement>(null);
  const [focusShared, setFocusShared] = useState(false);
  const [busy, setBusy] = useState(false);
  const [planError, setPlanError] = useState<UiError | null>(null);
  const [planAttempt, setPlanAttempt] = useState(0);
  const [noticeKey, setNoticeKey] = useState(0);
  const [actionError, setActionError] = useState<UiError | null>(previewOnly || lookOnly ? { code: 'notAvailableYet' } : null);
  // Read-only files: left alone unless the user says "Replace anyway" (kept for the session).
  const [replaceRO, setReplaceROState] = useState<ReadOnlyFile[]>(() => readOnlyChoices.get(detail.version.id));
  const setReplaceRO = (next: ReadOnlyFile[]) => {
    readOnlyChoices.set(detail.version.id, next);
    setReplaceROState(next);
  };
  // After a plan-changed refusal the main button is briefly inert, so a press already on its way
  // cannot run the new plan unseen; focus goes to the line that says what changed.
  const [armed, setArmed] = useState(!planChanged);
  const changedRef = useRef<HTMLDivElement>(null);
  const usedRebuilt = useRef(false);
  const focusedChange = useRef(false);
  useEffect(() => {
    // Once the new page is on screen: focus the line that says what changed, then arm the button.
    if (armed || !plan || !changedRef.current) return;
    if (!focusedChange.current) {
      focusedChange.current = true;
      changedRef.current.focus();
    }
    const id = window.setTimeout(() => setArmed(true), 800);
    return () => window.clearTimeout(id);
  }, [armed, plan, step]);
  const names = useMemo(() => displayNames(detail.accounts), [detail.accounts]);
  const nameOf = useCallback((id: string) => names.get(id) ?? id, [names]);
  const version = labelOf(detail.version);
  const others = useMemo(() => detail.accounts.filter((a) => a.id !== mainId && (!scope || scope.includes(a.id))), [detail.accounts, mainId, scope]);

  // The plan for every account offered, built again whenever the switches on "Choose what to copy" change.
  useEffect(() => {
    // A main other than the recorded one is a change of main, never a link request (the core refuses it).
    if (detail.main && mainId !== detail.main && !lookOnly) return;
    let live = true;
    const preview = () => previewPlan(detail, mainId, link, now());
    // The rebuilt plan a refusal carried is shown as it is, once; any later change builds afresh.
    const carried = rebuilt && !usedRebuilt.current && rebuilt.versionId === detail.version.id ? rebuilt : null;
    usedRebuilt.current = true;
    (carried
      ? Promise.resolve(carried)
      : lookOnly
        ? Promise.resolve(preview())
        : backend.buildPlan({
            versionId: detail.version.id,
            kind: 'link',
            include: others.map((a) => a.id),
            link,
            main: mainId,
            takeOver,
            ...(replaceRO.length ? { replaceReadOnly: replaceRO } : {}),
          }))
      // A build that only looks answers "not yet": show the preview instead of a failure.
      .catch((e) => {
        if (toUiError(e).code === 'notAvailableYet') return preview();
        throw e;
      })
      .then((p) => {
        if (!live) return;
        setPlanError(null);
        setPlan(p);
        setPlanFor({ main: mainId, link, ro: roKey(replaceRO) });
        rereads.current = 0;
        const starts = (a: AccountView) => (scope ? true : p.accounts.find((x) => x.accountId === a.id)?.leftOutReason === null);
        if (startedFor.current !== mainId) {
          // First plan for this main: rows as the plan starts them, or as they were before a run came back here.
          startedFor.current = mainId;
          const carriedOn = carriedInclude.current;
          carriedInclude.current = undefined;
          setInclude(Object.fromEntries(others.map((a) => [a.id, carriedOn ? carriedOn.includes(a.id) : starts(a)])));
          // An account that is on is in the main list, never folded away (one switched on from "Not linking" before a run came back included).
          setStartedOn(new Set(others.filter((a) => starts(a) || !!carriedOn?.includes(a.id)).map((a) => a.id)));
        } else {
          // A plan built again for other switches: every choice already made stands.
          setInclude((s) => ({ ...Object.fromEntries(others.map((a) => [a.id, starts(a)])), ...s }));
        }
        setBlockers(p.blockers);
      })
      .catch((e) => {
        if (!live) return;
        const err = toUiError(e);
        // Something in the WoW folder changed since it was read: read it again, once, and say so.
        if (err.code === 'planChanged' && rereads.current === 0) {
          rereads.current += 1;
          setPlanAttempt((n) => n + 1);
          return;
        }
        setPlanError(err);
      });
    return () => {
      live = false;
    };
  }, [backend, detail, others, link, mainId, takeOver, scope, planAttempt, lookOnly, now, replaceRO, rebuilt]);

  // The game may be opened or closed while the flow is shown.
  useEffect(() => {
    const id = window.setInterval(() => {
      backend
        .blockers({ versionId: detail.version.id })
        .then((b) => setBlockers((old) => [...old.filter((x) => x.kind !== 'gameRunning' && x.kind !== 'battleNetUpdating'), ...b]))
        // A background check: if it fails, the last answer stands.
        .catch(() => undefined);
    }, 2000);
    return () => window.clearInterval(id);
  }, [backend, detail.version.id]);

  // "Choose which account is the main first." pressed on the last page: its question, on the accounts page.
  useEffect(() => {
    if (!focusShared || step !== 'accounts') return;
    const id = window.setTimeout(() => {
      setFocusShared(false);
      const el = sharedRef.current;
      el?.scrollIntoView?.({ block: 'center', behavior: window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
      el?.querySelector<HTMLButtonElement>('button')?.focus({ preventScroll: true });
    }, 0);
    return () => window.clearTimeout(id);
  }, [focusShared, step]);

  const eyebrow = <VersionEyebrow code={detail.version.code} label={version} />;
  // From the accounts page, Back leaves the flow when it was opened there; from the first open, it goes to the pick.
  const leave = onCancel ?? onLater;
  const backFromAccounts = scope || (openedAt !== 'pick' && onCancel) ? leave : () => go('pick');

  const stages = <FlowStages current={stageOf[step]} />;

  const pickPage = (
    <Pick
      detail={detail}
      proposal={proposal}
      picked={mainId}
      onPick={setMainId}
      notice={notice}
      onContinue={() => (detail.main && mainId !== detail.main && onChangeMain ? onChangeMain(mainId) : go('accounts'))}
      // Opened from Home: the way out is plainly Back, and nothing is put off.
      onBack={onCancel}
      onLater={async () => {
        // Putting it off is only a preference: if it cannot be saved, Home still opens.
        await backend.putOffFirstRun({ versionId: detail.version.id }).catch(() => undefined);
        onLater();
      }}
    />
  );

  // Only a plan built for this main is ever shown for it.
  const shown = plan && planFor?.main === mainId ? plan : null;
  const planFailed = planError && !shown && (
    <>
      <StepFooter>
        <Footer onEscape={backFromAccounts} companion={<Button onClick={backFromAccounts}>{t.back}</Button>} />
      </StepFooter>
      {eyebrow}
      <ScreenTitle>{t.accountsTitle}</ScreenTitle>
      <ReadFailed
        className="mt-6"
        what={t.readWhat.plan}
        error={planError}
        onRetry={() => {
          setPlanError(null);
          setPlanAttempt((n) => n + 1);
        }}
      />
    </>
  );

  const planOf = (id: string): AccountPlan | undefined => shown?.accounts.find((a) => a.accountId === id);
  const on = others.filter((a) => include[a.id]);
  // Accounts already linked to the main: the summary and the button say so, never "linked" again.
  const alreadyOn = on.filter((a) => planOf(a.id)?.alreadyLinked).length;
  const allAlready = on.length > 0 && alreadyOn === on.length;
  const hard = blockers.filter((b) => b.kind !== 'gameRunning' && b.kind !== 'battleNetUpdating');
  const soft = blockers.filter((b) => b.kind === 'gameRunning' || b.kind === 'battleNetUpdating');
  // The others are already linked to another main (by another tool), and a different one was picked.
  const shared = shown?.questions.find((q): q is Extract<typeof q, { kind: 'othersUseAnotherMain' }> => q.kind === 'othersUseAnotherMain');
  const sharedOpen = !!shared && !replaceShared;
  // Why the accounts page cannot go on: only what is about the accounts or the main.
  const accountsWhy = hard.length ? t.cantLinkHere : sharedOpen ? t.sharedFirst : on.length === 0 ? t.turnOnOne : null;
  const nothingOn = !thingOrder.some((x) => link[x]);
  const copyWhy =
    accountsWhy ??
    (nothingOn
      ? t.nothingToLink
      : // Already linked, and nothing but addon settings switched on: the run would change nothing.
        allAlready && beyondAddons(link).length === 0
        ? t.nothingToCopy
        : null);
  // A plan still being built for the main, the switches or the read-only answers on screen: nothing to press against yet.
  const ready = !!shown && !!planFor && sameLink(planFor.link, link) && planFor.ro === roKey(replaceRO);
  const onlyLine = onlyOf && <p className="mt-2 max-w-[60ch] text-small text-ink-2">{t.thisVersionOnly(version)}</p>;

  const blockerLines = [...hard, ...soft].map((b) => {
    const text = blockerLine(b, version);
    return text ? (
      <InlineNote key={b.kind} tone="warn" className="rise-in mt-4">
        {text}
      </InlineNote>
    ) : null;
  });

  const goToQuestion = () => {
    const el = sharedOpen ? sharedRef.current : null;
    if (!el) return;
    el.scrollIntoView?.({ block: 'center', behavior: window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
    el.querySelector<HTMLButtonElement>('button')?.focus({ preventScroll: true });
  };

  const start = async () => {
    if (copyWhy) {
      if (sharedOpen) {
        setFocusShared(true);
        go('accounts');
      }
      return;
    }
    if (!ready) return;
    if (lookOnly) {
      // The button stays, and answers with the note instead of a screen that would only say "not yet".
      setActionError({ code: 'notAvailableYet' });
      setNoticeKey((k) => k + 1);
      return;
    }
    setBusy(true);
    setActionError(null);
    const req = {
      versionId: detail.version.id,
      kind: 'link' as const,
      include: on.map((a) => a.id),
      link,
      main: mainId,
      // Only what the user agreed to replace; every other read-only file is left alone.
      ...(replaceRO.length ? { replaceReadOnly: replaceRO } : {}),
      takeOver,
      // The answer names the account the existing links lead to, as the question showed it.
      ...(replaceShared && shared ? { replaceShared: shared.accountId } : {}),
    };
    await build(req);
  };

  // Builds the plan; asks about a main that looks reset before it runs (COPY-OPTIONS 6).
  const build = async (req: BuildPlanRequest) => {
    setBusy(true);
    let final: Plan;
    try {
      final = await backend.buildPlan(req);
      const resets = resetQuestions(final, req);
      if (resets.length > 0) {
        setBusy(false);
        setResetAsk({ req, questions: resets });
        return;
      }
    } catch (e) {
      setBusy(false);
      const err = toUiError(e);
      if (err.code === 'planChanged') setPlanAttempt((n) => n + 1);
      setActionError(err.code === 'planChanged' ? null : err);
      return;
    }
    onStart({
      versionId: detail.version.id,
      kind: 'link',
      plan: final,
      req,
      firstRun: !scope,
      // Every account on was already linked: the run is worded as an update (the request is unchanged).
      ...(allAlready ? { wording: 'update' as const } : {}),
    });
  };

  // At the footer's left: why the main button is off (taking you to the question it is about), or the reassurance.
  const safeNote = lookOnly ? <FooterNote tone="hint">{t.previewFooter}</FooterNote> : <FooterNote tone="safe">{t.footerBackedUp}</FooterNote>;

  let body: ReactNode;
  if (step === 'pick') body = pickPage;
  else if (planFailed) body = planFailed;
  else if (!shown) body = null;
  else if (step === 'accounts')
    body = (
      <AccountsPage
        others={others}
        startedOn={startedOn}
        include={include}
        planOf={planOf}
        nameOf={nameOf}
        summary={t.accountsSummary(on.length, alreadyOn, nameOf(mainId), lookOnly)}
        eyebrow={eyebrow}
        top={
          <>
            {onlyLine}
            {blockerLines}
            {/* Asked before going on, as carefully as "which settings win": the safe choice first. */}
            {shared && (
              <div ref={sharedRef} className="rise-in mt-5 rounded-card border border-warn/35 bg-surface px-5 py-4">
                <div className="flex items-start gap-3">
                  <CircleAlert size={18} strokeWidth={1.75} className="mt-[2px] shrink-0 text-warn" aria-hidden="true" />
                  <div className="min-w-0 flex-1">
                    <p className="text-body font-semibold text-ink">{t.othersUseAnotherMainTitle(nameOf(shared.accountId))}</p>
                    {replaceShared ? (
                      <p className="mt-1 text-body text-ink-2">
                        {t.madeMainAnswer(nameOf(mainId), nameOf(shared.accountId))}{' '}
                        <TextButton onClick={() => setReplaceShared(false)}>{t.change}</TextButton>
                      </p>
                    ) : (
                      <p className="mt-1 text-body text-ink-2">{t.othersUseAnotherMain(nameOf(shared.accountId), nameOf(mainId))}</p>
                    )}
                  </div>
                </div>
                {!replaceShared && (
                  <div className="mt-4 flex flex-wrap justify-end gap-2">
                    <Button
                      size="sm"
                      onClick={() => {
                        // "Keep WoW1 as the main": back to the pick with that account chosen.
                        setMainId(shared.accountId);
                        go('pick');
                      }}
                    >
                      {t.keepAsMain(nameOf(shared.accountId))}
                    </Button>
                    <Button size="sm" onClick={() => setReplaceShared(true)}>
                      {t.makeMain(nameOf(mainId))}
                    </Button>
                  </div>
                )}
              </div>
            )}
          </>
        }
        onToggle={(id, v) => setInclude((s) => ({ ...s, [id]: v }))}
        footer={
          <Footer
            onEscape={backFromAccounts}
            left={
              accountsWhy ? (
                // The note takes you to the question it refers to, and to its first answer (POLISH 2.12).
                <FooterNote tone="answer" onClick={goToQuestion}>
                  {accountsWhy}
                </FooterNote>
              ) : (
                safeNote
              )
            }
            companion={<Button onClick={backFromAccounts}>{t.back}</Button>}
            main={
              <Button
                variant="primary"
                main
                aria-disabled={!!accountsWhy}
                className={accountsWhy ? 'faded-primary' : ''}
                onClick={() => (accountsWhy ? goToQuestion() : go('copy'))}
              >
                {t.continue}
              </Button>
            }
          />
        }
      />
    );
  else
    body = (
      <>
        {resetAsk && (
          <ResetQuestion
            questions={resetAsk.questions}
            nameOf={nameOf}
            onCancel={() => setResetAsk(null)}
            onDone={(copyResetMain) => {
              const req = { ...resetAsk.req, copyResetMain };
              setResetAsk(null);
              void build(req);
            }}
          />
        )}
        <CopyPage
          eyebrow={eyebrow}
          runs={[{ versionId: detail.version.id, label: version, plan: shown, on: on.map((a) => a.id), nameOf, replaceRO }]}
          summary={t.copySummary(on.length - alreadyOn, alreadyOn, null, nameOf(mainId), lookOnly)}
          only={onlyLine}
          onReadOnly={(a) =>
            setReplaceRO(a.replace ? [...replaceRO, { accountId: a.accountId, thing: a.thing }] : replaceRO.filter((r) => !(r.accountId === a.accountId && r.thing === a.thing)))
          }
          top={
            <>
              {blockerLines}
              {planChanged && (
                <div ref={changedRef} tabIndex={-1} className="mt-4 rounded-sm outline-none focus-visible:outline-2">
                  <InlineNote className="rise-in">{t.planChangedReview}</InlineNote>
                </div>
              )}
              {actionError && <ActionNotice key={noticeKey} className="mt-4" error={actionError} version={version} onDismiss={() => setActionError(null)} />}
            </>
          }
          bottom={
            <>
              {/* Close to the button, once and quietly: the extra copy of everything for people who want one before they start. */}
              {BACKUP_BUILT && !backup.result && !backup.error && !backup.running && (
                <p className="mt-4 flex justify-end text-small">
                  <BackupLink b={backup} />
                </p>
              )}
              <BackupStatus b={backup} version={version} className="mt-4" />
            </>
          }
          footer={(settled) => (
            <Footer
              onEscape={() => go('accounts')}
              left={
                copyWhy ? (
                  <FooterNote tone="answer" onClick={sharedOpen ? () => void start() : undefined}>
                    {copyWhy}
                  </FooterNote>
                ) : lookOnly ? (
                  // The switches above are still saved: the preview line says so, so it is not misread.
                  <FooterNote tone="hint">{t.previewFooterKept}</FooterNote>
                ) : (
                  safeNote
                )
              }
              companion={<Button onClick={() => go('accounts')}>{t.back}</Button>}
              main={
                // The look-only build: this page is the preview; there is no button to press.
                lookOnly ? undefined : (
                  <Button
                    variant="primary"
                    main
                    busy={busy}
                    aria-disabled={!!copyWhy || !armed || !ready || !settled}
                    className={copyWhy || !armed || !ready || !settled ? 'faded-primary' : ''}
                    // Never runs on a press that began before the page showed the plan it would run.
                    onClick={() => armed && settled && void start()}
                  >
                    {onlyOf ? (allAlready ? t.updateOn(on.length, version) : t.linkVersionNow(version)) : allAlready ? t.updateN(on.length) : t.linkNow}
                  </Button>
                )
              }
            />
          )}
        />
      </>
    );

  return (
    <FocusedLayout step={step} dir={dir} progress={stages}>
      {body}
    </FocusedLayout>
  );
}

// ------------------------------------------------------------------ pick

export function Pick({
  detail,
  proposal,
  picked,
  onPick,
  notice,
  onContinue,
  onLater,
  onBack,
  skip,
}: {
  detail: VersionDetail;
  proposal: MainProposal;
  picked: string;
  onPick: (id: string) => void;
  notice: { text: string; onDismiss: () => void } | null;
  onContinue: () => void;
  onLater: () => void;
  /** Opened from Home: "Back" beside Continue (and Escape) instead of "Do this later". */
  onBack?: () => void;
  /** One of several versions: leave this one without a main for now, bottom left. */
  skip?: { label: string; onClick: () => void };
}) {
  const { now, info } = useApp();
  const [safe, setSafe] = useState(false);
  // The look-only build says so before the first choice, not after the review.
  const [previewNote, setPreviewNote] = useState(!!info.lookOnly);
  const names = useMemo(() => displayNames(detail.accounts), [detail.accounts]);
  const nameOf = useCallback((id: string) => names.get(id) ?? id, [names]);
  const n = now();
  const sorted = useMemo(() => [...detail.accounts].sort(compareAccountsByPlay), [detail.accounts]);
  const isOldAcc = (a: AccountView) => accountIsOld(a, n) && a.id !== proposal.accountId;
  const current = sorted.filter((a) => !isOldAcc(a));
  const old = sorted.filter(isOldAcc);
  const pick = detail.accounts.find((a) => a.id === picked)!;
  const suggestionGroup = detail.accounts.find((a) => a.id === proposal.accountId)?.loginGroup;
  const firstKey = suggestionGroup ? loginKey(suggestionGroup) : undefined;

  // The one note under the list, which follows the pick (FLOW 6.4).
  const note = pickNote(detail, proposal, pick.id, nameOf);
  const anyway = !!note?.anyway;

  const radios = (list: AccountView[]) => {
    const groups = groupByLogin(list, (a) => a.loginGroup, firstKey);
    // Another login is always headed; this login's list only when it is not first.
    return groups.map((g, i) => (
      <div key={g.key} className="mt-4 first:mt-0">
        {(g.kind === 'other' || i > 0) && <h2 className="mb-2 text-small font-medium text-ink-2">{g.title}</h2>}
        <div className="flex flex-col gap-2">
          {g.items.map((a) => (
            <PickCard key={a.id} account={a} name={nameOf(a.id)} selected={a.id === picked} onSelect={() => onPick(a.id)} />
          ))}
        </div>
      </div>
    ));
  };

  return (
    <>
      <StepFooter>
        <Footer
          onEscape={onBack}
          left={
            skip ? (
              <Button variant="quiet" className="-ml-3" onClick={skip.onClick}>
                {skip.label}
              </Button>
            ) : onBack ? undefined : (
              <Button variant="quiet" className="-ml-3" onClick={onLater}>
                {t.doThisLater}
              </Button>
            )
          }
          companion={onBack ? <Button onClick={onBack}>{t.back}</Button> : undefined}
          main={
            <Button variant="primary" main onClick={onContinue}>
              {anyway ? t.useAnyway(nameOf(pick.id)) : t.continue}
            </Button>
          }
        />
      </StepFooter>
      <VersionEyebrow code={detail.version.code} label={labelOf(detail.version)} />
      <ScreenTitle>{t.whichMain}</ScreenTitle>
      <p className="mt-2 max-w-[60ch] text-lead text-ink-2">{t.whichMainIntro}</p>
      {previewNote && <ActionNotice className="mt-4" error={{ code: 'notAvailableYet' }} onDismiss={() => setPreviewNote(false)} />}
      <p className="mt-3 flex flex-wrap items-center gap-x-2 gap-y-1 text-small text-ink-2">
        <span>{t.safetyLine}</span>
        <TextButton onClick={() => setSafe(true)}>{t.isItSafe}</TextButton>
      </p>
      {/* An interruption that was already put right: one quiet line, not a box above the question (POLISH 6). */}
      {notice && (
        <InlineNote className="mt-3">
          {notice.text}{' '}
          <TextButton onClick={notice.onDismiss}>{t.gotIt}</TextButton>
        </InlineNote>
      )}

      <div role="radiogroup" aria-label={t.whichMain} className="mt-6">
        {radios(current)}
        {old.length > 0 && (
          <Expander className="mt-2" label={t.moreOldAccounts(old.length)} labelClass="text-small text-ink-2">
            <div className="pt-2">{radios(old)}</div>
          </Expander>
        )}
      </div>
      {/* The note follows the pick and stays in view above the footer, however long the list (FLOW 6.4). */}
      <div className={`sticky bottom-0 -mx-6 bg-gradient-to-t from-canvas from-70% to-transparent px-6 ${note ? 'mt-2 pt-5 pb-3' : ''}`}>
        <AnimatePresence mode="wait" initial={false}>
          {note && (
            <motion.div key={note.text} initial={{ opacity: 0, y: 4 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={tr.state}>
              <InlineNote tone={note.tone}>{note.text}</InlineNote>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
      {safe && <SafePanel onClose={() => setSafe(false)} />}
    </>
  );
}

function PickCard({ account, name, selected, onSelect }: { account: AccountView; name: string; selected: boolean; onSelect: () => void }) {
  const { now } = useApp();
  return (
    <RadioCard selected={selected} focusable={selected} onSelect={onSelect} label={name}>
      <AccountCard account={account} name={name} now={now()} />
    </RadioCard>
  );
}

// ------------------------------------------------------------------ accounts

/**
 * "Choose accounts to link" for one version (FLOW 6.5 as split, POLISH 8.6): the accounts and
 * their switches, the "Not linking" group, another login's group. Nothing about what is copied.
 */
function AccountsPage({
  others,
  startedOn,
  include,
  planOf,
  nameOf,
  summary,
  eyebrow,
  top,
  footer,
  onToggle,
}: {
  others: AccountView[];
  startedOn: Set<string>;
  include: Record<string, boolean>;
  planOf: (id: string) => AccountPlan | undefined;
  nameOf: (id: string) => string;
  summary: string;
  eyebrow: ReactNode;
  top: ReactNode;
  footer: ReactNode;
  onToggle: (id: string, on: boolean) => void;
}) {
  const firstList = others.filter((a) => startedOn.has(a.id));
  const offList = others.filter((a) => !startedOn.has(a.id));
  // Both lists grouped by Battle.net login, as Home and the working screen show them.
  const firstGroups = groupByLogin(firstList, (a) => a.loginGroup);
  const offGroups = groupByLogin(offList, (a) => a.loginGroup);
  // Every row of the list is already linked: its switches decide what is updated, not what is linked.
  const listAlready = firstList.length > 0 && firstList.every((a) => planOf(a.id)?.alreadyLinked);
  const row = (a: AccountView, inOtherLogin: boolean) => (
    <ReviewRow key={a.id} account={a} name={nameOf(a.id)} plan={planOf(a.id)} on={!!include[a.id]} inOtherLogin={inOtherLogin} onToggle={(v) => onToggle(a.id, v)} />
  );
  return (
    <>
      <StepFooter>{footer}</StepFooter>
      {eyebrow}
      <ScreenTitle>{t.accountsTitle}</ScreenTitle>
      <p className="mt-2 max-w-[60ch] text-lead text-ink">{summary}</p>
      {top}
      {firstGroups.map((g, gi) => (
        <div key={g.key} className={gi === 0 ? '' : 'mt-6'}>
          {g.kind === 'other' && <OtherLoginHeading count={g.items.length} className={gi === 0 ? 'mt-5' : ''} />}
          {gi === 0 && (
            // One caption over the switch column, not the word on every row (POLISH 5.2.1).
            <p aria-hidden="true" className={`${g.kind === 'other' ? 'mt-3' : 'mt-5'} mb-1.5 pr-4 text-right text-caption font-medium text-ink-3`}>
              {listAlready ? t.updateToggle : t.linkToggle}
            </p>
          )}
          <ul className="overflow-hidden rounded-card border border-line bg-surface">
            {g.items.map((a, i) => (
              <li key={a.id} className={i > 0 ? 'border-t border-line' : ''}>
                {row(a, g.kind === 'other')}
              </li>
            ))}
          </ul>
        </div>
      ))}
      {offList.length > 0 && (
        <Expander className="mt-5" label={t.notLinking(offList.length)} defaultOpen={offList.length <= 3 || offList.some((a) => include[a.id])}>
          {offGroups.map((g) => (
            <div key={g.key}>
              {g.kind === 'other' && <OtherLoginHeading count={g.items.length} className="mt-4" />}
              <ul className={`${g.kind === 'other' ? '' : 'mt-2'} overflow-hidden rounded-card border border-line`}>
                {g.items.map((a, i) => (
                  <li key={a.id} className={i > 0 ? 'border-t border-line' : ''}>
                    {row(a, g.kind === 'other')}
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </Expander>
      )}
    </>
  );
}

/**
 * An account on "Choose accounts to link": its switch, the Linked tag, and only what is about
 * the account itself (another login, an unexpected file, why it is left out). What is copied,
 * and what that replaces, is said on "Choose what to copy".
 */
export function ReviewRow({
  account,
  name,
  plan,
  on,
  onToggle,
  inOtherLogin,
}: {
  account: AccountView;
  name: string;
  plan?: AccountPlan;
  on: boolean;
  onToggle: (on: boolean) => void;
  /** Under the "Another Battle.net login" heading, which already says what the row warning would. */
  inOtherLogin?: boolean;
}) {
  const { now } = useApp();
  const notes = plan?.notes ?? [];
  const lines: ReactNode[] = [];
  if (on) {
    for (const n of notes) {
      if (n.kind === 'unexpectedFile') lines.push(<Warn key="uf">{t.unexpectedFile(name)}</Warn>);
      // An older WoW login already says so beside its name: it is never called "a different Battle.net
      // login", and once it is linked there is nothing left to warn about.
      if (n.kind === 'differentLogin' && !inOtherLogin) {
        if (account.loginGroup.kind !== 'legacy') lines.push(<Warn key="dl">{t.differentLoginRow}</Warn>);
        else if (!plan?.alreadyLinked) lines.push(<Warn key="dl">{t.differentLoginGroup(1)}</Warn>);
      }
      if (n.kind === 'takesOverOtherTool') lines.push(<p key="to" className="text-ink-2">{t.takesOverOtherTool}</p>);
      // A second account was acting as a main: the one line here where the user should stop and think.
      if (n.kind === 'usedByOthers') lines.push(<Warn key="ubo">{t.usedByOthers(n.count, name)}</Warn>);
      if (n.kind === 'resetByGameUpdate') lines.push(<p key="rgu" className="text-ink-2">{t.resetByGameUpdate}</p>);
      if (n.kind === 'linksInsideKept') lines.push(<p key="lik" className="text-ink-3">{t.linksInsideKept(n.count)}</p>);
      if (n.kind === 'linkTargetNotAFolder') lines.push(<p key="ltn" className="text-ink-3">{t.linkTargetNotAFolder(name, n.target)}</p>);
      if (n.kind === 'sameFolderAsAnother') lines.push(<p key="sfa" className="text-ink-3">{t.sameFolderAsAnother(name)}</p>);
      if (n.kind === 'backupHoldsLinks') lines.push(<p key="bhl" className="text-ink-3">{t.backupHoldsLinks(name)}</p>);
      if (n.kind === 'backupDamaged') lines.push(<p key="bd" className="text-ink-3">{t.backupDamaged(name)}</p>);
      // Notes about one copied thing are on "Choose what to copy"; other engine notes, and kinds a
      // newer engine adds (`other`), are not shown: never a raw name.
    }
  } else {
    const caseSensitive = notes.some((n) => n.kind === 'caseSensitiveFolder');
    lines.push(
      <p key="why" className="text-ink-3">
        {caseSensitive ? t.caseSensitiveFolder : plan?.alreadyLinked && !plan.leftOutReason ? t.leftAsItIs : reasonText[plan?.leftOutReason ?? 'turnedOff']}
      </p>,
    );
  }
  return (
    <div className={`px-4 py-3 transition-colors duration-200 ${on ? '' : 'bg-canvas'}`}>
      <AccountCard
        account={account}
        name={name}
        now={now()}
        dim={!on}
        tag={on && plan?.alreadyLinked ? <LinkedTag /> : undefined}
        under={lines.length > 0 && <div className="mt-1 flex flex-col gap-1 text-small leading-5">{lines}</div>}
        right={<Switch hideLabel label={`${plan?.alreadyLinked ? t.updateToggle : t.linkToggle} ${name}`} checked={on} onChange={onToggle} />}
      />
    </div>
  );
}

/** Above another login's accounts: says once what each row would otherwise warn. */
export function OtherLoginHeading({ count, className = '' }: { count: number; className?: string }) {
  return (
    <div className={className}>
      <h2 className="text-small font-medium text-ink-2">{t.groupOther}</h2>
      <p className="mt-0.5 mb-2 text-small text-ink-3">{t.differentLoginGroup(count)}</p>
    </div>
  );
}

function Warn({ children }: { children: ReactNode }) {
  return (
    <p className="flex items-start gap-2 text-ink">
      <CircleAlert size={14} className="mt-[3px] shrink-0 text-warn" aria-hidden="true" />
      <span>{children}</span>
    </p>
  );
}
