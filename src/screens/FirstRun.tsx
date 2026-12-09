import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { CircleAlert, Info } from 'lucide-react';
import type { AccountPlan, AccountView, Blocker, LinkSet, MainProposal, Plan, UiError, VersionDetail } from '../api/types';
import { ActionNotice, ReadFailed } from '../components/Failure';
import { toUiError } from '../logic/failure';
import { previewPlan } from '../logic/previewPlan';
import { useApp } from '../state/app';
import { Footer, FooterNote, FocusedLayout, ScreenTitle, StepFooter, VersionEyebrow } from '../components/Layout';
import { Button, TextButton } from '../components/Button';
import { Switch } from '../components/Switch';
import { Expander } from '../components/Expander';
import { InlineNote } from '../components/Notice';
import { AccountCard } from '../components/Account';
import { RadioMark } from '../components/RadioMark';
import { SafePanel } from '../components/SafePanel';
import { accountIsOld, compareAccountsByPlay, displayNames } from '../logic/accounts';
import { losesLine, summaryLine, thingOrder } from '../logic/loses';
import { groupByLogin } from '../logic/groups';
import { labelOf } from '../logic/versions';
import { reasonText, t, thingHint, thingLabel, thingName } from '../text/en';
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
}: {
  /** Back from a run whose plan went stale: say so calmly above the rebuilt review. */
  planChanged?: boolean;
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
                {onCancel ? t.cancel : t.doThisLater}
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
          backLabel={scope || (initialStep === 'review' && onCancel) ? t.cancel : t.back}
          onStart={onStart}
          previewOnly={!!previewOnly}
          planChanged={!!planChanged}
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
}: {
  detail: VersionDetail;
  proposal: MainProposal;
  picked: string;
  onPick: (id: string) => void;
  notice: { text: string; onDismiss: () => void } | null;
  onContinue: () => void;
  onLater: () => void;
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
  const firstKey = suggestionGroup ? (suggestionGroup.kind === 'other' ? `other-${suggestionGroup.n}` : suggestionGroup.kind) : undefined;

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
    return groups.map((g) => (
      <div key={g.key} className="mt-4 first:mt-0">
        {groups.length > 1 && <h2 className="mb-2 text-[13px] font-semibold text-ink-2">{g.title}</h2>}
        <div className="flex flex-col gap-2">
          {g.items.map((a, i) => (
            <PickCard key={a.id} account={a} name={nameOf(a.id)} selected={a.id === picked} onSelect={() => onPick(a.id)} index={i} />
          ))}
        </div>
      </div>
    ));
  };

  return (
    <>
      <StepFooter>
        <Footer
          left={
            <Button variant="quiet" className="-ml-3" onClick={onLater}>
              {t.doThisLater}
            </Button>
          }
          main={
            <Button variant="primary" main onClick={onContinue}>
              {anyway ? t.useAnyway(nameOf(pick.id)) : t.continue}
            </Button>
          }
        />
      </StepFooter>
      {notice && (
        <div className="rise-in mb-5 flex items-center gap-3 rounded-[var(--radius-card)] border border-line-strong bg-raised px-4 py-2.5 text-[14px]">
          <Info size={16} className="shrink-0 text-ink-2" aria-hidden="true" />
          <span className="min-w-0 flex-1">{notice.text}</span>
          <Button size="sm" variant="quiet" onClick={notice.onDismiss}>
            {t.gotIt}
          </Button>
        </div>
      )}
      {previewNote && <ActionNotice className="mb-5" error={{ code: 'notAvailableYet' }} onDismiss={() => setPreviewNote(false)} />}
      <VersionEyebrow code={detail.version.code} label={labelOf(detail.version)} />
      <ScreenTitle>{t.whichMain}</ScreenTitle>
      <p className="mt-2 max-w-[60ch] text-[15px] leading-relaxed text-ink-2">{t.whichMainIntro}</p>
      <p className="mt-3 flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px] text-ink-2">
        <span>{t.safetyLine}</span>
        <TextButton onClick={() => setSafe(true)}>{t.isItSafe}</TextButton>
      </p>

      <div role="radiogroup" aria-label={t.whichMain} className="mt-6">
        {radios(current)}
        {old.length > 0 && (
          <Expander className="mt-3" label={t.moreOldAccounts(old.length)} labelClass="text-[13px] text-ink-2">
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

function PickCard({ account, name, selected, onSelect, index }: { account: AccountView; name: string; selected: boolean; onSelect: () => void; index: number }) {
  const { now } = useApp();
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      onClick={onSelect}
      onKeyDown={(e) => {
        if (!['ArrowDown', 'ArrowRight', 'ArrowUp', 'ArrowLeft'].includes(e.key)) return;
        e.preventDefault();
        const all = [...(e.currentTarget.closest('[role=radiogroup]')?.querySelectorAll<HTMLButtonElement>('[role=radio]') ?? [])].filter(
          (b) => b.offsetParent !== null || b === e.currentTarget,
        );
        const i = all.indexOf(e.currentTarget);
        const next = all[(i + (e.key === 'ArrowDown' || e.key === 'ArrowRight' ? 1 : all.length - 1)) % all.length];
        next?.focus();
        next?.click();
      }}
      tabIndex={selected ? 0 : -1}
      style={{ animationDelay: `${Math.min(index, 5) * 40}ms` }}
      className={`group press w-full rounded-[var(--radius-card)] border px-4 py-3 text-left [&:active:not(:disabled)]:scale-[0.99] ${
        selected ? 'border-accent bg-raised' : 'border-line bg-surface hover:border-line-strong hover:bg-hover'
      }`}
    >
      <AccountCard account={account} name={name} now={now()} lead={<RadioMark selected={selected} />} />
    </button>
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
}: {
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
  const [answers, setAnswers] = useState<Record<string, 'replace' | 'skip'>>({});
  const [blockers, setBlockers] = useState<Blocker[]>([]);
  const [busy, setBusy] = useState(false);
  const [showChange, setShowChange] = useState(openChange);
  const [planError, setPlanError] = useState<UiError | null>(null);
  const [planAttempt, setPlanAttempt] = useState(0);
  const [noticeKey, setNoticeKey] = useState(0);
  const [actionError, setActionError] = useState<UiError | null>(previewOnly || lookOnly ? { code: 'notAvailableYet' } : null);
  const questionRefs = useRef<Record<string, HTMLDivElement | null>>({});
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
    (lookOnly ? Promise.resolve(preview()) : backend.buildPlan({ versionId: detail.version.id, kind: 'link', include: others.map((a) => a.id), link: settings.link, main: mainId, takeOver }))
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
  }, [backend, detail, others, settings.link, mainId, takeOver, scope, planAttempt, lookOnly, now]);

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
  const firstList = others.filter((a) => startedOn.has(a.id));
  const offList = others.filter((a) => !startedOn.has(a.id));
  const unanswered = on.find((a) => planOf(a.id)?.notes.some((n) => n.kind === 'readOnly') && !answers[a.id]);
  const nothingOn = !thingOrder.some((x) => link[x]);
  const hard = blockers.filter((b) => b.kind !== 'gameRunning' && b.kind !== 'battleNetUpdating');
  const soft = blockers.filter((b) => b.kind === 'gameRunning' || b.kind === 'battleNetUpdating');
  const disabledWhy = hard.length
    ? t.cantLinkHere
    : unanswered
      ? t.answerFirst(nameOf(unanswered.id))
      : on.length === 0
        ? t.turnOnOne
        : nothingOn
          ? t.nothingToLink
          : null;

  const start = async () => {
    if (disabledWhy) {
      if (unanswered) questionRefs.current[unanswered.id]?.scrollIntoView({ block: 'center', behavior: 'smooth' });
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
    // A missing list means "not answered yet"; once anything was answered, the list always goes, even empty.
    const answered = Object.keys(answers).length > 0;
    const req = {
      versionId: detail.version.id,
      kind: 'link' as const,
      include: on.map((a) => a.id),
      link,
      main: mainId,
      skipReadOnly: answered
        ? Object.entries(answers)
            .filter(([, v]) => v === 'skip')
            .map(([k]) => k)
        : undefined,
      takeOver,
    };
    let final: Plan;
    try {
      final = await backend.buildPlan(req);
    } catch (e) {
      setBusy(false);
      const err = toUiError(e);
      if (err.code === 'planChanged') setPlanAttempt((n) => n + 1);
      setActionError(err.code === 'planChanged' ? null : err);
      return;
    }
    // The run carries on from this list (MOTION.md 2): it starts where these rows are now.
    const top = listRef.current?.getBoundingClientRect().top;
    onStart({ versionId: detail.version.id, kind: 'link', plan: final, req, firstRun: !scope, continued: top === undefined ? undefined : { listTop: top, dropped: firstList.filter((a) => !include[a.id]).map((a) => a.id), detail } });
  };

  const row = (a: AccountView) => (
    <ReviewRow
      key={a.id}
      account={a}
      name={nameOf(a.id)}
      plan={planOf(a.id)}
      on={!!include[a.id]}
      link={link}
      onToggle={(v) => setInclude((s) => ({ ...s, [a.id]: v }))}
      answer={answers[a.id]}
      onAnswer={(v) => setAnswers((s) => ({ ...s, [a.id]: v }))}
      questionRef={(el) => {
        questionRefs.current[a.id] = el;
      }}
    />
  );

  return (
    <>
      <StepFooter>
        <Footer
          onEscape={onBack}
          left={
            disabledWhy ? (
              <FooterNote tone="answer">{disabledWhy}</FooterNote>
            ) : lookOnly ? (
              <FooterNote tone="hint">{t.previewFooter}</FooterNote>
            ) : (
              <FooterNote tone="safe">{t.footerBackedUp}</FooterNote>
            )
          }
          companion={<Button onClick={onBack}>{backLabel}</Button>}
          main={
            <Button variant="primary" main busy={busy} aria-disabled={!!disabledWhy} className={disabledWhy ? '!bg-raised !text-ink-3 !cursor-not-allowed' : ''} onClick={() => void start()}>
              {t.linkNow}
            </Button>
          }
        />
      </StepFooter>
      <VersionEyebrow code={detail.version.code} label={version} />
      {/* The look-only preview says what would change: it cannot change anything. */}
      <ScreenTitle>{lookOnly ? t.reviewTitlePreview : t.reviewTitle}</ScreenTitle>
      <p className="mt-2 max-w-[62ch] text-[15px] leading-relaxed text-ink-2">
        <span className="text-ink">{summaryLine(on.length, nameOf(mainId), link, lookOnly)}</span>{' '}
        <TextButton aria-expanded={showChange} onClick={() => setShowChange((s) => !s)}>
          {t.change}
        </TextButton>
      </p>
      <div className="reveal" data-open={showChange} inert={!showChange}>
        <div>
          <div className="mt-4 grid grid-cols-2 gap-x-8 gap-y-3 rounded-[var(--radius-card)] border border-line bg-surface px-4 py-4">
            {/* Addon settings are what linking is: no switch for them (IMPROVEMENTS 1.6). */}
            {thingOrder.filter((x) => x !== 'addonSettings').map((thing) => (
              <Switch key={thing} label={thingLabel[thing]} hint={thingHint[thing]} checked={link[thing]} onChange={(v) => setLink((s) => ({ ...s, [thing]: v }))} />
            ))}
          </div>
        </div>
      </div>

      {[...hard, ...soft].map((b) => {
        const text = blockerLine(b, version);
        return text ? (
          <InlineNote key={b.kind} tone="warn" className="rise-in mt-4">
            {text}
          </InlineNote>
        ) : null;
      })}

      {planChanged && <InlineNote className="rise-in mt-4">{t.planChangedReview}</InlineNote>}
      {actionError && (
        <ActionNotice key={noticeKey} className="mt-4" error={actionError} version={version} onDismiss={() => setActionError(null)} />
      )}
      {firstList.length > 0 && (
        <ul ref={listRef} className="mt-5 overflow-hidden rounded-[var(--radius-card)] border border-line bg-surface">
          {firstList.map((a, i) => (
            <li key={a.id} className={i > 0 ? 'border-t border-line' : ''}>
              {row(a)}
            </li>
          ))}
        </ul>
      )}
      {offList.length > 0 && (
        <Expander className="mt-5" label={t.notLinking(offList.length)} defaultOpen={offList.length <= 3}>
          <ul className="mt-2 overflow-hidden rounded-[var(--radius-card)] border border-line">
            {offList.map((a, i) => (
              <li key={a.id} className={i > 0 ? 'border-t border-line' : ''}>
                {row(a)}
              </li>
            ))}
          </ul>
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
  answer,
  onAnswer,
  questionRef,
}: {
  account: AccountView;
  name: string;
  plan?: AccountPlan;
  on: boolean;
  link: LinkSet;
  onToggle: (on: boolean) => void;
  answer?: 'replace' | 'skip';
  onAnswer: (v: 'replace' | 'skip') => void;
  questionRef: (el: HTMLDivElement | null) => void;
}) {
  const { now } = useApp();
  const notes = plan?.notes ?? [];
  const lines: ReactNode[] = [];
  if (on) {
    if (plan?.alreadyLinked) lines.push(<p key="al" className="text-ink-2">{t.alreadyLinked}</p>);
    const loses = plan ? losesLine(plan.loses, link) : t.losesNothing;
    if (!(plan?.alreadyLinked && loses === t.losesNothing)) lines.push(<p key="lo" className="text-ink-2">{loses}</p>);
    for (const n of notes) {
      if (n.kind === 'unexpectedFile') lines.push(<Warn key="uf">{t.unexpectedFile(name)}</Warn>);
      if (n.kind === 'changedMoreRecently') lines.push(<Warn key={`cm${n.thing}`}>{t.changedMoreRecently(name, thingName[n.thing])}</Warn>);
      if (n.kind === 'differentLogin') lines.push(<Warn key="dl">{t.differentLoginRow}</Warn>);
      if (n.kind === 'takesOverOtherTool') lines.push(<p key="to" className="text-ink-2">{t.takesOverOtherTool}</p>);
      // A second account was acting as a main: the one line here where the user should stop and think.
      if (n.kind === 'usedByOthers') lines.push(<Warn key="ubo">{t.usedByOthers(n.count, name)}</Warn>);
      if (n.kind === 'resetByGameUpdate') lines.push(<p key="rgu" className="text-ink-2">{t.resetByGameUpdate}</p>);
      if (n.kind === 'linksInsideKept') lines.push(<p key="lik" className="text-ink-3">{t.linksInsideKept(n.count)}</p>);
      // Other engine notes, and kinds a newer engine adds (`other`), are not shown: never a raw name.
    }
  } else {
    const caseSensitive = notes.some((n) => n.kind === 'caseSensitiveFolder');
    lines.push(
      <p key="why" className="text-ink-3">
        {caseSensitive ? t.caseSensitiveFolder : reasonText[plan?.leftOutReason ?? 'turnedOff']}
      </p>,
    );
  }
  const readOnly = on ? notes.find((n) => n.kind === 'readOnly') : undefined;
  return (
    <div className={`px-4 py-3 transition-colors duration-200 ${on ? '' : 'bg-canvas'}`}>
      <AccountCard
          account={account}
          name={name}
          now={now()}
          under={lines.length > 0 && <div className="mt-1 flex flex-col gap-1 text-[13px] leading-5">{lines}</div>}
          right={
            <label className="flex h-[22px] shrink-0 cursor-pointer items-center gap-2.5 text-[13px] text-ink-2">
              {t.linkToggle}
              <Switch hideLabel label={`${t.linkToggle} ${name}`} checked={on} onChange={onToggle} />
            </label>
          }
        />
      {readOnly && readOnly.kind === 'readOnly' && (
        <div ref={questionRef} className="mt-3 flex items-center gap-4 border-t border-line pt-3">
          <p className="flex min-w-0 flex-1 items-start gap-2.5 text-[13px] leading-snug text-ink">
            <CircleAlert size={16} className="mt-px shrink-0 text-warn" aria-hidden="true" />
            {answer ? (
              <span>
                {answer === 'replace' ? t.willReplace : t.willSkip}{' '}
                <TextButton onClick={() => onAnswer(answer === 'replace' ? 'skip' : 'replace')}>{t.change}</TextButton>
              </span>
            ) : (
              <span>{t.readOnly(name, thingName[readOnly.thing])}</span>
            )}
          </p>
          {!answer && (
            <span className="flex shrink-0 gap-2">
              <Button size="sm" onClick={() => onAnswer('skip')}>
                {t.skip}
              </Button>
              <Button size="sm" onClick={() => onAnswer('replace')}>
                {t.replaceIt}
              </Button>
            </span>
          )}
        </div>
      )}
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
