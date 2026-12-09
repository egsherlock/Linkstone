import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { CircleAlert } from 'lucide-react';
import type { AccountPlan, AccountView, Blocker, BuildPlanRequest, LinkSet, LinkThing, MainProposal, Plan, ReadOnlyFile, UiError, VersionDetail } from '../api/types';
import { readOnlyChoices } from '../logic/readOnlyChoices';
import { settingsRefusedText } from '../logic/settingsRefused';
import { ResetQuestion } from '../components/ResetQuestion';
import { resetQuestions } from '../logic/resetQuestions';
import { ActionNotice, ReadFailed } from '../components/Failure';
import { toUiError } from '../logic/failure';
import { previewPlan } from '../logic/previewPlan';
import { useApp } from '../state/app';
import { Footer, FooterNote, FocusedLayout, ScreenTitle, StepFooter, VersionEyebrow } from '../components/Layout';
import { Button, TextButton } from '../components/Button';
import { Switch } from '../components/Switch';
import { CopySwitches } from '../components/CopySwitches';
import { BackupLink, BackupStatus } from '../components/Backup';
import { useBackup } from '../logic/useBackup';
import { BACKUP_BUILT } from '../logic/features';
import { Expander } from '../components/Expander';
import { InlineNote } from '../components/Notice';
import { AccountCard } from '../components/Account';
import { RadioCard } from '../components/RadioCard';
import { SafePanel } from '../components/SafePanel';
import { accountIsOld, compareAccountsByPlay, displayNames } from '../logic/accounts';
import { beyondAddons, losesLine, sharedLosesLine, summaryLine, thingOrder, thingsArePlural, thingsText } from '../logic/loses';
import { groupByLogin, loginKey } from '../logic/groups';
import { LinkedTag } from '../components/Status';
import { labelOf } from '../logic/versions';
import { joinList, reasonText, t, thingName } from '../text/en';
import { tr } from '../ui/motion';
import type { Job } from './jobs';

export type FirstRunStep = 'pick' | 'review' | 'change';

/**
 * First open: "Which account is your main?", then "Here's what will change",
 * then the run (FLOW section 6). Also reached from Home ("Link accounts",
 * "Link again", "Choose one main") and, for the review alone, from
 * "Let Linkstone manage this" with `scope`.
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
  previewOnly,
  planChanged,
  rebuilt,
}: {
  /** Back from a run whose plan went stale: say so calmly above the rebuilt review. */
  planChanged?: boolean;
  /** The rebuilt plan a plan-changed refusal carried. */
  rebuilt?: Plan;
  versionId: string;
  /** The main picked before a run the look-only build could not do. */
  initialMain?: string;
  /** Back from that run: say so quietly on the review. */
  previewOnly?: boolean;
  initialStep?: FirstRunStep;
  /** Review only these accounts (and skip the pick step). */
  scope?: string[];
  takeOver?: string[];
  /** A one-time notice at the top of the pick screen (an interrupted run, tidied). */
  notice?: { text: string; onDismiss: () => void } | null;
  onStart: (job: Job) => void;
  onLater: () => void;
  /** With `scope`: leave the review without linking. */
  onCancel?: () => void;
}) {
  const { backend } = useApp();
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [proposal, setProposal] = useState<MainProposal | null>(null);
  const [mainId, setMainId] = useState<string | null>(null);
  const [step, setStep] = useState<'pick' | 'review'>(initialStep === 'pick' && !scope ? 'pick' : 'review');
  const [dir, setDir] = useState(1);
  const [readError, setReadError] = useState<UiError | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let live = true;
    Promise.all([backend.versionDetail({ versionId }), backend.proposeMain({ versionId })]).then(
      ([d, p]) => {
        if (!live) return;
        setDetail(d);
        setProposal(p);
        setMainId(initialMain && d.accounts.some((a) => a.id === initialMain) ? initialMain : (d.main ?? p.accountId));
      },
      (e) => live && setReadError(toUiError(e)),
    );
    return () => {
      live = false;
    };
  }, [backend, versionId, initialMain, attempt]);

  const go = (next: 'pick' | 'review') => {
    setDir(next === 'review' ? 1 : -1);
    setStep(next);
  };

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
  if (!detail || !proposal || !mainId) return <FocusedLayout>{null}</FocusedLayout>;

  return (
    <FocusedLayout step={step} dir={dir}>
      {step === 'pick' ? (
        <Pick
          detail={detail}
          proposal={proposal}
          picked={mainId}
          onPick={setMainId}
          notice={notice ?? null}
          onContinue={() => go('review')}
          // Opened from Home: the way out is plainly Back, and nothing is put off.
          onBack={onCancel}
          onLater={async () => {
            // Putting it off is only a preference: if it cannot be saved, Home still opens.
            await backend.putOffFirstRun({ versionId }).catch(() => undefined);
            onLater();
          }}
        />
      ) : (
        <Review
          detail={detail}
          mainId={mainId}
          scope={scope}
          takeOver={takeOver}
          openChange={initialStep === 'change'}
          // Opened straight on the review from Home (scoped, or "Review what's linked"): back is Cancel.
          onBack={scope || (initialStep === 'review' && onCancel) ? (onCancel ?? onLater) : () => go('pick')}
          backLabel={t.back}
          onStart={onStart}
          previewOnly={!!previewOnly}
          planChanged={!!planChanged}
          rebuilt={rebuilt}
          onKeepMain={(id) => {
            setMainId(id);
            go('pick');
          }}
        />
      )}
    </FocusedLayout>
  );
}

// ------------------------------------------------------------------ pick

function Pick({
  detail,
  proposal,
  picked,
  onPick,
  notice,
  onContinue,
  onLater,
  onBack,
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
  const richest = detail.accounts.filter((a) => a.addonDataSize === 'normal').sort((a, b) => b.characterCount - a.characterCount)[0];
  let note: { tone: 'info' | 'warn'; text: string } | null = null;
  let anyway = false;
  if (pick.characterCount === 0 && pick.addonDataSize !== 'normal') {
    note = { tone: 'warn', text: t.noteNoCharacters(nameOf(pick.id)) };
    anyway = true;
  } else if (pick.addonDataSize !== 'normal' && richest && richest.id !== pick.id) {
    note = { tone: 'warn', text: t.noteFewerSettings(nameOf(pick.id), nameOf(richest.id)) };
    anyway = true;
  } else if (pick.loginGroup.kind !== 'yours') {
    note = { tone: 'warn', text: t.noteOtherLogin(nameOf(pick.id)) };
  } else if (proposal.twoMains) {
    note = { tone: 'info', text: t.noteTwoMains(nameOf(proposal.twoMains[0]), nameOf(proposal.twoMains[1])) };
  } else if (proposal.linkedTo) {
    note = {
      tone: 'info',
      text: pick.id === proposal.linkedTo ? t.noteAlreadyLinked(nameOf(proposal.linkedTo)) : t.noteAlreadyLinkedPickOther(nameOf(proposal.linkedTo), nameOf(pick.id)),
    };
  }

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
            onBack ? undefined : (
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

// ------------------------------------------------------------------ review

const blockerLine = (b: Blocker, version: string): string | null => {
  switch (b.kind) {
    case 'gameRunning':
      return t.gameOpenLine(version);
    case 'battleNetUpdating':
      return t.battleNetLine(version);
    case 'unsupportedDrive':
      return t.lookOnly('unsupportedDrive', version, [], {});
    case 'cloudFolder':
      return t.lookOnly('cloudFolder', version, [], {});
    case 'movedByAnotherTool':
    case 'restorePointsMoved':
    case 'otherWindowsUser':
    case 'otherWindow':
      return t.lookOnly(b.kind, version, [], {});
    case 'notEnoughSpace':
      return null;
  }
};

function Review({
  detail,
  mainId,
  scope,
  takeOver,
  openChange,
  onBack,
  backLabel,
  onStart,
  previewOnly,
  planChanged,
  rebuilt,
  onKeepMain,
}: {
  rebuilt?: Plan;
  /** "Keep WoW1 as the main": back to the pick with that account chosen. */
  onKeepMain?: (id: string) => void;
  previewOnly: boolean;
  planChanged: boolean;
  detail: VersionDetail;
  mainId: string;
  scope?: string[];
  takeOver?: string[];
  openChange: boolean;
  onBack: () => void;
  backLabel: string;
  onStart: (job: Job) => void;
}) {
  const { backend, settings, info, now } = useApp();
  // The look-only build cannot build a plan: the review shows what linking would change,
  // from the scan, and says so up front, so nobody is led to the end to be told.
  const lookOnly = !!info.lookOnly;
  const [link, setLink] = useState<LinkSet>(settings.link);
  const [plan, setPlan] = useState<Plan | null>(null);
  const [include, setInclude] = useState<Record<string, boolean>>({});
  // Which group a row sits in is decided once, when the plan arrives: turning a
  // switch never moves the row under the pointer (DIRECTION ruling 7).
  const [startedOn, setStartedOn] = useState<Set<string>>(() => new Set());
  const listRef = useRef<HTMLUListElement>(null);
  const [blockers, setBlockers] = useState<Blocker[]>([]);
  const [resetAsk, setResetAsk] = useState<{ req: BuildPlanRequest; questions: ReturnType<typeof resetQuestions> } | null>(null);
  const backup = useBackup(detail.version.id);
  const [replaceShared, setReplaceShared] = useState(false);
  const sharedRef = useRef<HTMLDivElement>(null);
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
    // Once the new review is on screen: focus the line that says what changed, then arm the button.
    if (armed || !plan || !changedRef.current) return;
    if (!focusedChange.current) {
      focusedChange.current = true;
      changedRef.current.focus();
    }
    const id = window.setTimeout(() => setArmed(true), 800);
    return () => window.clearTimeout(id);
  }, [armed, plan]);
  const names = useMemo(() => displayNames(detail.accounts), [detail.accounts]);
  const nameOf = (id: string) => names.get(id) ?? id;
  const version = labelOf(detail.version);
  const others = useMemo(
    () => detail.accounts.filter((a) => a.id !== mainId && (!scope || scope.includes(a.id))),
    [detail.accounts, mainId, scope],
  );

  useEffect(() => {
    let live = true;
    const preview = () => previewPlan(detail, mainId, settings.link, now());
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
          link: settings.link,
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
        const first = Object.fromEntries(others.map((a) => [a.id, scope ? true : p.accounts.find((x) => x.accountId === a.id)?.leftOutReason === null]));
        setInclude(first);
        setStartedOn(new Set(others.filter((a) => first[a.id]).map((a) => a.id)));
        setBlockers(p.blockers);
      })
      .catch((e) => live && setPlanError(toUiError(e)));
    return () => {
      live = false;
    };
  }, [backend, detail, others, settings.link, mainId, takeOver, scope, planAttempt, lookOnly, now, replaceRO, rebuilt]);

  // The game may be opened or closed while the review is shown.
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

  if (planError && !plan)
    return (
      <>
        <StepFooter>
          <Footer onEscape={onBack} companion={<Button onClick={onBack}>{backLabel}</Button>} />
        </StepFooter>
        <VersionEyebrow code={detail.version.code} label={labelOf(detail.version)} />
        <ScreenTitle>{t.reviewTitle}</ScreenTitle>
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
  if (!plan) return null;
  const planOf = (id: string): AccountPlan | undefined => plan.accounts.find((a) => a.accountId === id);
  const on = others.filter((a) => include[a.id]);
  // Accounts already linked to the main: the summary and the button say so, never "linked" again.
  const alreadyOn = on.filter((a) => planOf(a.id)?.alreadyLinked).length;
  const allAlready = on.length > 0 && alreadyOn === on.length;
  const firstList = others.filter((a) => startedOn.has(a.id));
  const offList = others.filter((a) => !startedOn.has(a.id));
  // Both lists grouped by Battle.net login, as Home and the working screen show them.
  const firstGroups = groupByLogin(firstList, (a) => a.loginGroup);
  const offGroups = groupByLogin(offList, (a) => a.loginGroup);
  // Every row of the list would lose the same: said once, above it.
  const sharedLosesText = sharedLosesLine(
    firstList.map((a) => ({ loses: planOf(a.id)?.loses ?? [], settingChanges: planOf(a.id)?.settingChanges })),
    link,
  );
  // Rows keep their shape whatever is switched on; the line itself is not shown over a list with nothing on.
  const sharedLoses = sharedLosesText && on.length > 0 ? sharedLosesText : null;
  // Every row of the list is already linked: its switches decide what is updated, not what is linked.
  const listAlready = firstList.length > 0 && firstList.every((a) => planOf(a.id)?.alreadyLinked);
  const nothingOn = !thingOrder.some((x) => link[x]);
  const hard = blockers.filter((b) => b.kind !== 'gameRunning' && b.kind !== 'battleNetUpdating');
  const soft = blockers.filter((b) => b.kind === 'gameRunning' || b.kind === 'battleNetUpdating');
  // The others are already linked to another main (by another tool), and a different one was picked.
  const shared = plan?.questions.find((q): q is Extract<typeof q, { kind: 'othersUseAnotherMain' }> => q.kind === 'othersUseAnotherMain');
  const disabledWhy = hard.length
    ? t.cantLinkHere
    : shared && !replaceShared
      ? t.sharedFirst
      : on.length === 0
        ? t.turnOnOne
        : nothingOn
          ? t.nothingToLink
          : // Already linked, and nothing but addon settings switched on: the run would change nothing.
            allAlready && beyondAddons(link).length === 0
            ? t.nothingToCopy
            : null;

  const goToQuestion = () => {
    const el = shared && !replaceShared ? sharedRef.current : null;
    if (!el) return;
    el.scrollIntoView?.({ block: 'center', behavior: window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
    el.querySelector<HTMLButtonElement>('button')?.focus({ preventScroll: true });
  };
  const start = async () => {
    if (disabledWhy) {
      goToQuestion();
      return;
    }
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
    await go(req);
  };

  // Builds the plan; asks about a main that looks reset before it runs (COPY-OPTIONS 6).
  const go = async (req: BuildPlanRequest) => {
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
    // The run carries on from this list (MOTION.md 2): it starts where these rows are now.
    const top = listRef.current?.getBoundingClientRect().top;
    onStart({
      versionId: detail.version.id,
      kind: 'link',
      plan: final,
      req,
      firstRun: !scope,
      // Every account on was already linked: the run is worded as an update (the request is unchanged).
      ...(allAlready ? { wording: 'update' as const } : {}),
      continued: top === undefined ? undefined : { listTop: top, dropped: firstList.filter((a) => !include[a.id]).map((a) => a.id), detail, sharedLoses: !!sharedLosesText },
    });
  };

  const resetDialog = resetAsk && (
    <ResetQuestion
      questions={resetAsk.questions}
      nameOf={nameOf}
      onCancel={() => setResetAsk(null)}
      onDone={(copyResetMain) => {
        const req = { ...resetAsk.req, copyResetMain };
        setResetAsk(null);
        void go(req);
      }}
    />
  );

  const row = (a: AccountView, opts: { inOtherLogin?: boolean; hideLoses?: boolean } = {}) => (
    <ReviewRow
      key={a.id}
      account={a}
      name={nameOf(a.id)}
      plan={planOf(a.id)}
      on={!!include[a.id]}
      link={link}
      inOtherLogin={opts.inOtherLogin}
      hideLoses={opts.hideLoses}
      onToggle={(v) => setInclude((s) => ({ ...s, [a.id]: v }))}
      readOnlyLeft={(plan?.questions ?? []).flatMap((q) => (q.kind === 'replaceReadOnly' && q.accountId === a.id ? [q.thing] : []))}
      readOnlyReplaced={replaceRO.filter((r) => r.accountId === a.id).map((r) => r.thing)}
      onReplaceReadOnly={(thing, yes) =>
        setReplaceRO(yes ? [...replaceRO, { accountId: a.id, thing }] : replaceRO.filter((r) => !(r.accountId === a.id && r.thing === thing)))
      }
    />
  );

  return (
    <>
      <StepFooter>
        <Footer
          onEscape={onBack}
          left={
            disabledWhy ? (
              // The note takes you to the question it refers to, and to its first answer (POLISH 2.12).
              <FooterNote tone="answer" onClick={goToQuestion}>
                {disabledWhy}
              </FooterNote>
            ) : lookOnly ? (
              <FooterNote tone="hint">{t.previewFooter}</FooterNote>
            ) : (
              <FooterNote tone="safe">{t.footerBackedUp}</FooterNote>
            )
          }
          companion={<Button onClick={onBack}>{backLabel}</Button>}
          main={
            // The look-only build: this screen is the preview; there is no Link button to press.
            lookOnly ? undefined : (
              <Button
                variant="primary"
                main
                busy={busy}
                aria-disabled={!!disabledWhy || !armed}
                className={disabledWhy || !armed ? 'faded-primary' : ''}
                // Never runs on a press that began before the new review was shown.
                onClick={() => armed && void start()}
              >
                {allAlready ? t.updateN(on.length) : t.linkNow}
              </Button>
            )
          }
        />
      </StepFooter>
      {resetDialog}
      <VersionEyebrow code={detail.version.code} label={version} />
      {/* The look-only preview says what would change: it cannot change anything. */}
      <ScreenTitle>{lookOnly ? t.reviewTitlePreview : t.reviewTitle}</ScreenTitle>
      <p className="mt-2 max-w-[60ch] text-lead text-ink-2">
        <span className="text-ink">{summaryLine(on.length, nameOf(mainId), link, lookOnly, alreadyOn)}</span>
      </p>
      {/* What's copied, as words above and as the same switches as Settings here (POLISH 8.4). */}
      {/* What's copied (the same switches as Settings, POLISH 8.4), and on the same line, once and quietly,
          the extra copy of everything for people who want one before they start. */}
      <div className="relative mt-3">
        <Expander label={t.whatsCopied} labelClass="text-small text-ink-2" defaultOpen={openChange}>
          <div className="pt-3">
            <CopySwitches link={link} onChange={(thing, v) => setLink((s) => ({ ...s, [thing]: v }))} />
          </div>
        </Expander>
        {BACKUP_BUILT && !backup.result && !backup.error && !backup.running && (
          <span className="absolute top-0.5 right-0 text-small">
            <BackupLink b={backup} />
          </span>
        )}
      </div>
      <BackupStatus b={backup} version={version} className="mt-3" />

      {[...hard, ...soft].map((b) => {
        const text = blockerLine(b, version);
        return text ? (
          <InlineNote key={b.kind} tone="warn" className="rise-in mt-4">
            {text}
          </InlineNote>
        ) : null;
      })}

      {planChanged && (
        <div ref={changedRef} tabIndex={-1} className="mt-4 rounded-sm outline-none focus-visible:outline-2">
          <InlineNote className="rise-in">{t.planChangedReview}</InlineNote>
        </div>
      )}
      {/* Asked before Link now can be pressed, as carefully as "which settings win": the safe choice first. */}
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
              <Button size="sm" onClick={() => onKeepMain?.(shared.accountId)}>
                {t.keepAsMain(nameOf(shared.accountId))}
              </Button>
              <Button size="sm" onClick={() => setReplaceShared(true)}>
                {t.makeMain(nameOf(mainId))}
              </Button>
            </div>
          )}
        </div>
      )}
      {actionError && (
        <ActionNotice key={noticeKey} className="mt-4" error={actionError} version={version} onDismiss={() => setActionError(null)} />
      )}
      {firstGroups.map((g, gi) => (
        <div key={g.key} className={gi === 0 ? '' : 'mt-6'}>
          {g.kind === 'other' && <OtherLoginHeading count={g.items.length} className={gi === 0 ? 'mt-5' : ''} />}
          {gi === 0 && (
            // One caption over the switch column, not the word on every row (POLISH 5.2.1); at its left, what
            // every row would lose when that is the same for all of them.
            <div className={`${g.kind === 'other' ? 'mt-3' : 'mt-5'} mb-1.5 flex items-end gap-4 pr-4`}>
              <p className="min-w-0 flex-1 text-small text-ink-2">{sharedLoses}</p>
              <p aria-hidden="true" className="shrink-0 text-caption font-medium text-ink-3">
                {listAlready ? t.updateToggle : t.linkToggle}
              </p>
            </div>
          )}
          <ul ref={gi === 0 ? listRef : undefined} className="overflow-hidden rounded-card border border-line bg-surface">
            {g.items.map((a, i) => (
              <li key={a.id} className={i > 0 ? 'border-t border-line' : ''}>
                {row(a, { inOtherLogin: g.kind === 'other', hideLoses: !!sharedLosesText })}
              </li>
            ))}
          </ul>
        </div>
      ))}
      {offList.length > 0 && (
        <Expander className="mt-5" label={t.notLinking(offList.length)} defaultOpen={offList.length <= 3}>
          {offGroups.map((g) => (
            <div key={g.key}>
              {g.kind === 'other' && <OtherLoginHeading count={g.items.length} className="mt-4" />}
              <ul className={`${g.kind === 'other' ? '' : 'mt-2'} overflow-hidden rounded-card border border-line`}>
                {g.items.map((a, i) => (
                  <li key={a.id} className={i > 0 ? 'border-t border-line' : ''}>
                    {row(a, { inOtherLogin: g.kind === 'other' })}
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

function ReviewRow({
  account,
  name,
  plan,
  on,
  link,
  onToggle,
  readOnlyLeft,
  readOnlyReplaced,
  onReplaceReadOnly,
  inOtherLogin,
  hideLoses,
}: {
  account: AccountView;
  name: string;
  plan?: AccountPlan;
  on: boolean;
  link: LinkSet;
  onToggle: (on: boolean) => void;
  /** Under the "Another Battle.net login" heading, which already says what the row warning would. */
  inOtherLogin?: boolean;
  /** What it loses is said once above the list. */
  hideLoses?: boolean;
  /** Read-only files the plan leaves alone (its `replaceReadOnly` questions for this account). */
  readOnlyLeft: LinkThing[];
  /** Read-only files the user agreed to replace. */
  readOnlyReplaced: LinkThing[];
  onReplaceReadOnly: (thing: LinkThing, replace: boolean) => void;
}) {
  const { now } = useApp();
  const notes = plan?.notes ?? [];
  const lines: ReactNode[] = [];
  if (on) {
    // Already linked: the quiet tag on the title line says it, not a line of its own.
    const loses = plan ? losesLine(plan.loses, link, plan.settingChanges) : t.losesNothing;
    if (!hideLoses && !(plan?.alreadyLinked && loses === t.losesNothing)) lines.push(<p key="lo" className="text-ink-2">{loses}</p>);
    // The main has far fewer than this account (a first copy, unanswered): said quietly, per thing.
    {
      // Things a guard held back for this account: `heldBack` notes (and `mainHasFarLess`), said quietly.
      const held = (reason: 'mainHasFarLess' | 'mainLooksReset') => [
        ...new Set([
          ...(reason === 'mainHasFarLess' ? (plan?.mainHasFarLess ?? []) : []),
          ...notes.flatMap((n) => (n.kind === 'heldBack' && n.reason === reason ? [n.thing] : [])),
        ]),
      ];
      const cap = (x: string) => x.replace(/^./, (c) => c.toUpperCase());
      const fewer = held('mainHasFarLess');
      const reset = held('mainLooksReset');
      if (fewer.length) lines.push(<p key="lof" className="text-ink-3">{t.leftOutFewer(cap(joinList(fewer.map((x) => thingName[x]))))}</p>);
      if (reset.length) lines.push(<p key="lor" className="text-ink-3">{t.heldBackReset(cap(joinList(reset.map((x) => thingName[x]))))}</p>);
    }
    // Everything changed more recently than the main's, in one line.
    const newer = thingOrder.filter((x) => notes.some((n) => n.kind === 'changedMoreRecently' && n.thing === x));
    for (const n of notes) {
      if (n.kind === 'unexpectedFile') lines.push(<Warn key="uf">{t.unexpectedFile(name)}</Warn>);
      if (n.kind === 'changedMoreRecently' && n.thing === newer[0]) lines.push(<Warn key="cm">{t.changedMoreRecently(name, thingsText(newer), thingsArePlural(newer))}</Warn>);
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
      // Quiet: that game options file could not be read as settings, so its game options were left alone.
      // Quiet: its game options were left alone, with the reason in plain words (never a raw code).
      if (n.kind === 'settingsFileRefused') lines.push(<p key="sfr" className="text-ink-3">{settingsRefusedText(n)}</p>);
      // Other engine notes, and kinds a newer engine adds (`other`), are not shown: never a raw name.
    }
  } else {
    const caseSensitive = notes.some((n) => n.kind === 'caseSensitiveFolder');
    lines.push(
      <p key="why" className="text-ink-3">
        {caseSensitive ? t.caseSensitiveFolder : plan?.alreadyLinked && !plan.leftOutReason ? t.leftAsItIs : reasonText[plan?.leftOutReason ?? 'turnedOff']}
      </p>,
    );
  }
  // Read-only files: never a blocking question. A quiet line each, with the other choice as a link.
  const cap = (x: string) => x.replace(/^./, (c) => c.toUpperCase());
  if (on) {
    for (const thing of readOnlyLeft)
      lines.push(
        <p key={`rol${thing}`} className="text-ink-3">
          {t.readOnlyLeftAlone(cap(thingName[thing]))}{' '}
          <TextButton onClick={() => onReplaceReadOnly(thing, true)}>{t.replaceAnyway}</TextButton>
        </p>,
      );
    for (const thing of readOnlyReplaced)
      lines.push(
        <p key={`ror${thing}`} className="text-ink-2">
          {t.readOnlyReplacing(cap(thingName[thing]))}{' '}
          <TextButton onClick={() => onReplaceReadOnly(thing, false)}>{t.leaveAlone}</TextButton>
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
          right={
            <Switch hideLabel label={`${plan?.alreadyLinked ? t.updateToggle : t.linkToggle} ${name}`} checked={on} onChange={onToggle} />
          }
        />
    </div>
  );
}

/** Above another login's accounts on the review: says once what each row would otherwise warn. */
function OtherLoginHeading({ count, className = '' }: { count: number; className?: string }) {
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
