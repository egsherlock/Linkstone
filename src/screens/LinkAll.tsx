import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';
import { Gamepad2, Repeat2, Users } from 'lucide-react';
import type { AccountPlan, AccountView, Blocker, BuildPlanRequest, LinkSet, MainProposal, Plan, UiError, VersionCode, VersionDetail, VersionSummary } from '../api/types';
import { useApp } from '../state/app';
import { Footer, FooterNote, FocusedLayout, ScreenTitle } from '../components/Layout';
import { Button, TextButton } from '../components/Button';
import { Switch } from '../components/Switch';
import { CopyChips } from '../components/CopyChips';
import { Expander } from '../components/Expander';
import { InlineNote } from '../components/Notice';
import { ActionNotice } from '../components/Failure';
import { VersionIcon } from '../components/VersionIcon';
import { RowGlyph } from '../components/RowGlyph';
import { LinkMark } from '../components/AppMark';
import { AttentionNotice } from '../components/AttentionNotice';
import { Modal } from '../components/Dialog';
import { VersionCodeContext } from '../ui/versionContext';
import { displayNames } from '../logic/accounts';
import { beyondAddons, sharedLosesLine, thingOrder, thingsText } from '../logic/loses';
import { groupByLogin } from '../logic/groups';
import { blockerLine } from '../logic/blockers';
import { hardBlocker, linkAllVersions, needsAnswer } from '../logic/linkAll';
import { safeMain } from '../logic/pickNote';
import { previewPlan } from '../logic/previewPlan';
import { errorText, needsReport } from '../logic/errors';
import { errorReport, toUiError } from '../logic/failure';
import { CopyReportButton } from '../components/CopyReport';
import { formatBytes } from '../logic/time';
import { noteText } from '../logic/finishNotes';
import { labelOf } from '../logic/versions';
import { t } from '../text/en';
import { OtherLoginHeading, ReviewRow } from './FirstRun';
import { Working } from './Working';
import { UndoConfirmBody } from './UndoConfirm';
import type { Job, RunOutcome } from './jobs';

/** What the review for every version keeps while the person picks a main or opens one version's review. */
export interface LinkAllMemo {
  link: LinkSet;
  /** A version's own switch, by version id (absent: on). */
  on: Record<string, boolean>;
  /** A main picked from here, by version id. */
  mains: Record<string, string>;
  /** Account switches, by version id then account id (absent: as the plan starts it). */
  include: Record<string, Record<string, boolean>>;
}

/** One version in the run, in the order the review showed them. */
export interface LinkAllItem {
  versionId: string;
  code: VersionCode;
  label: string;
  /** The main's display name. */
  mainName: string;
  /** Every account's display name, for the finished screen's lines. */
  names: Record<string, string>;
  req: BuildPlanRequest;
  /** Every account switched on was already linked: the run is worded as an update. */
  wording?: 'update';
}

type Card =
  | { state: 'loading' }
  | { state: 'failed'; error: UiError }
  | { state: 'loaded'; detail: VersionDetail; proposal: MainProposal; main: string | null; plan: Plan | null };

// ================================================================== the review

/**
 * "Here's what will change" for every version that has something to link (the owner's
 * decision 3): what's copied once, then one card per version with its own main and switch.
 * A version that needs an answer, or is blocked, is off here and says why; its own review
 * asks. Runs the versions one after another, each its own change in History.
 */
export function LinkAll({
  memo,
  onBack,
  onPickMain,
  onReview,
  onStart,
}: {
  memo?: LinkAllMemo;
  onBack: () => void;
  /** "Change" or "Pick a main": that version's pick screen, coming back here. */
  onPickMain: (versionId: string, current: string | null, memo: LinkAllMemo) => void;
  /** "Review Retail": that version's own review, with Back to here. */
  onReview: (versionId: string, main: string, memo: LinkAllMemo) => void;
  onStart: (items: LinkAllItem[], memo: LinkAllMemo) => void;
}) {
  const { backend, scan, settings, info, now } = useApp();
  const lookOnly = !!info.lookOnly;
  const versions = useMemo(() => linkAllVersions(scan.versions, settings.link), [scan.versions, settings.link]);
  const [link, setLink] = useState<LinkSet>(memo?.link ?? settings.link);
  const [on, setOn] = useState<Record<string, boolean>>(memo?.on ?? {});
  const [include, setInclude] = useState<Record<string, Record<string, boolean>>>(memo?.include ?? {});
  const mains = memo?.mains;
  const [cards, setCards] = useState<Record<string, Card>>({});
  const [blockers, setBlockers] = useState<Record<string, Blocker[]>>({});
  const [previewNote, setPreviewNote] = useState(lookOnly);

  // Each version as its own review would start it: its main, then the plan for every other account.
  const load = useCallback(
    async (versionId: string) => {
      try {
        const [detail, proposal] = await Promise.all([backend.versionDetail({ versionId }), backend.proposeMain({ versionId })]);
        const picked = mains?.[versionId];
        const main = picked && detail.accounts.some((a) => a.id === picked) ? picked : safeMain(detail, proposal);
        let plan: Plan | null = null;
        if (main) {
          const preview = () => previewPlan(detail, main, settings.link, now());
          const others = detail.accounts.filter((a) => a.id !== main).map((a) => a.id);
          plan = lookOnly
            ? preview()
            : await backend.buildPlan({ versionId, kind: 'link', include: others, link: settings.link, main }).catch((e) => {
                // A build that only looks answers "not yet": the preview instead, as on the single review.
                if (toUiError(e).code === 'notAvailableYet') return preview();
                throw e;
              });
        }
        setCards((c) => ({ ...c, [versionId]: { state: 'loaded', detail, proposal, main, plan } }));
        setBlockers((b) => ({ ...b, [versionId]: plan?.blockers ?? [] }));
      } catch (e) {
        setCards((c) => ({ ...c, [versionId]: { state: 'failed', error: toUiError(e) } }));
      }
    },
    [backend, mains, settings.link, lookOnly, now],
  );

  useEffect(() => {
    for (const v of versions) void load(v.id);
  }, [versions, load]);

  // The game may be opened or closed while this is shown, as on the single review.
  useEffect(() => {
    const id = window.setInterval(() => {
      for (const v of versions)
        backend
          .blockers({ versionId: v.id })
          .then((b) => setBlockers((all) => ({ ...all, [v.id]: [...(all[v.id] ?? []).filter((x) => x.kind !== 'gameRunning' && x.kind !== 'battleNetUpdating'), ...b] })))
          // A background check: if it fails, the last answer stands.
          .catch(() => undefined);
    }, 2000);
    return () => window.clearInterval(id);
  }, [backend, versions]);

  const memoNow = (): LinkAllMemo => ({ link, on, include, mains: { ...(mains ?? {}) } });

  // ---- each card, worked out the way the single review works out its own
  const views: CardModel[] = versions.map((v) => {
    const label = labelOf(v);
    const card = cards[v.id] ?? { state: 'loading' as const };
    if (card.state !== 'loaded') return { v, label, card, status: card.state, running: false, contributes: false };
    const { detail, main, plan } = card;
    const names = displayNames(detail.accounts);
    const nameOf = (id: string) => names.get(id) ?? id;
    const planOf = (id: string) => plan?.accounts.find((a) => a.accountId === id);
    const others = main ? detail.accounts.filter((a) => a.id !== main) : [];
    // As the plan starts them, except that another Battle.net login is never switched on here (DIRECTION 19).
    const startsOn = (a: AccountView) => planOf(a.id)?.leftOutReason === null && a.loginGroup.kind !== 'other';
    const isOn = (a: AccountView) => include[v.id]?.[a.id] ?? startsOn(a);
    const onList = others.filter(isOn);
    const alreadyOn = onList.filter((a) => planOf(a.id)?.alreadyLinked).length;
    const all = blockers[v.id] ?? [];
    const hard = hardBlocker({ blockers: all });
    const game = all.find((b) => b.kind === 'gameRunning' || b.kind === 'battleNetUpdating');
    const status: CardStatus = !main
      ? 'pick'
      : !plan
        ? 'loading'
        : hard
          ? 'hard'
          : needsAnswer(plan, onList.map((a) => a.id))
            ? 'answer'
            : game
              ? 'game'
              : 'ready';
    const running = status === 'ready' && (on[v.id] ?? true);
    // Already linked, and nothing but addon settings switched on: this version would change nothing.
    const nothingToCopy = onList.length > 0 && alreadyOn === onList.length && beyondAddons(link).length === 0;
    return {
      v,
      label,
      card,
      status,
      running,
      contributes: running && onList.length > 0 && !nothingToCopy,
      l: { detail, main, plan, nameOf, planOf, others, startsOn, isOn, onList, alreadyOn, hard, game, nothingToCopy },
    };
  });

  const loading = views.some((x) => x.status === 'loading');
  const runs = views.flatMap((x) => (x.contributes && x.l ? [{ ...x, ...x.l, main: x.l.main! }] : []));
  const n = runs.reduce((s, x) => s + x.onList.length, 0);
  const already = runs.reduce((s, x) => s + x.alreadyOn, 0);
  const mainNames = new Set(runs.map((x) => x.nameOf(x.main)));
  const mainName = mainNames.size === 1 ? [...mainNames][0] : null;
  const where = runs.length === 1 ? runs[0].label : runs.length;
  const rest = beyondAddons(link);
  const summary =
    n === 0
      ? t.reviewSummaryNone
      : already === n
        ? t.allSummaryLinked(n, where, mainName, rest.length ? thingsText(rest) : null, lookOnly)
        : t.allSummary(n, where, mainName, lookOnly);
  const allAlready = n > 0 && already === n;
  const nothingOn = !thingOrder.some((x) => link[x]);
  const anyNothingToCopy = views.some((x) => x.running && x.l?.nothingToCopy);
  const disabledWhy = loading ? null : n === 0 ? (anyNothingToCopy ? t.nothingToCopy : t.turnOnOne) : nothingOn ? t.nothingToLink : null;

  const start = () => {
    if (loading || disabledWhy || lookOnly) return;
    onStart(
      runs.map((x) => ({
        versionId: x.v.id,
        code: x.v.code,
        label: x.label,
        mainName: x.nameOf(x.main),
        names: Object.fromEntries(x.detail.accounts.map((a) => [a.id, x.nameOf(a.id)])),
        req: { versionId: x.v.id, kind: 'link', include: x.onList.map((a) => a.id), link, main: x.main },
        ...(x.alreadyOn === x.onList.length ? { wording: 'update' as const } : {}),
      })),
      memoNow(),
    );
  };

  return (
    <FocusedLayout
      footer={
        <Footer
          onEscape={onBack}
          left={
            disabledWhy ? (
              <FooterNote tone="hint">{disabledWhy}</FooterNote>
            ) : lookOnly ? (
              <FooterNote tone="hint">{t.previewFooter}</FooterNote>
            ) : (
              <FooterNote tone="safe">{t.footerBackedUp}</FooterNote>
            )
          }
          companion={<Button onClick={onBack}>{t.back}</Button>}
          main={
            // The look-only build: this screen is the preview; there is no button to press.
            lookOnly ? undefined : (
              <Button variant="primary" main aria-disabled={loading || !!disabledWhy} className={loading || disabledWhy ? 'faded-primary' : ''} onClick={start}>
                {allAlready ? t.updateN(n) : t.linkNow}
              </Button>
            )
          }
        />
      }
    >
      <ScreenTitle>{lookOnly ? t.reviewTitlePreview : t.reviewTitle}</ScreenTitle>
      <p className="mt-2 max-w-[60ch] text-lead text-ink">{loading ? ' ' : summary}</p>
      {previewNote && <ActionNotice className="mt-4" error={{ code: 'notAvailableYet' }} onDismiss={() => setPreviewNote(false)} />}
      {/* Once, for every version in this run. */}
      <CopyChips className="mt-5" link={link} onChange={(thing, v) => setLink((s) => ({ ...s, [thing]: v }))} />

      <div className="mt-6 flex flex-col gap-3">
        {views.map((x) => (
          <VersionCodeContext.Provider key={x.v.id} value={x.v.code}>
            <section aria-label={x.label} className="rounded-card border border-line bg-surface">
              <header className="flex min-h-14 flex-wrap items-center gap-x-3 gap-y-1 px-4 py-2.5">
                <VersionIcon code={x.v.code} size={24} />
                <h2 className="text-body font-semibold text-ink">{x.label}</h2>
                {x.l?.main && (
                  <span className="flex min-w-0 flex-wrap items-baseline gap-x-2 text-small text-ink-3">
                    <span>{t.mainIs(x.l.nameOf(x.l.main))}</span>
                    <TextButton aria-label={`${t.changeMain}, ${x.label}`} onClick={() => onPickMain(x.v.id, x.l!.main, memoNow())}>
                      {t.change}
                    </TextButton>
                  </span>
                )}
                <span className="ml-auto flex shrink-0 items-center">
                  <Switch
                    hideLabel
                    label={`${x.l && x.l.onList.length > 0 && x.l.alreadyOn === x.l.onList.length ? t.updateToggle : t.linkToggle} ${x.label}`}
                    checked={x.status === 'ready' && x.running}
                    disabled={x.status !== 'ready'}
                    onChange={(v) => setOn((s) => ({ ...s, [x.v.id]: v }))}
                  />
                </span>
              </header>
              <div className="border-t border-line px-4 py-3 text-small leading-5">
                {x.card.state === 'loading' || x.status === 'loading' ? (
                  <p className="min-h-5" aria-hidden="true" />
                ) : x.card.state === 'failed' ? (
                  <p className="text-ink-2">
                    {t.readFailed(t.readWhat.plan)}.{' '}
                    <TextButton
                      onClick={() => {
                        setCards((c) => ({ ...c, [x.v.id]: { state: 'loading' } }));
                        void load(x.v.id);
                      }}
                    >
                      {t.tryAgain}
                    </TextButton>
                  </p>
                ) : x.status === 'pick' ? (
                  <Blocked line={t.allPickFirst(x.label)} tone="info" action={<Button size="sm" onClick={() => onPickMain(x.v.id, null, memoNow())}>{t.pickAMain}</Button>} />
                ) : x.status === 'hard' && x.l?.hard ? (
                  <Blocked line={hardLine(x.l.hard, x.label)} />
                ) : x.status === 'answer' && x.l?.main ? (
                  <Blocked
                    line={t.allNeedsAnswer(x.label)}
                    action={
                      <Button size="sm" onClick={() => onReview(x.v.id, x.l!.main!, memoNow())}>
                        {t.reviewVersion(x.label)}
                      </Button>
                    }
                  />
                ) : x.status === 'game' && x.l?.game ? (
                  <Blocked line={x.l.game.kind === 'gameRunning' ? t.allGameOpen(x.label) : t.battleNetLine(x.label)} />
                ) : x.l && !x.running ? (
                  <p className="text-ink-3">{t.versionLeftOut(x.label)}</p>
                ) : x.l ? (
                  <CardBody
                    x={x.l}
                    link={link}
                    preview={lookOnly}
                    onToggle={(id, v) => setInclude((s) => ({ ...s, [x.v.id]: { ...s[x.v.id], [id]: v } }))}
                  />
                ) : null}
              </div>
            </section>
          </VersionCodeContext.Provider>
        ))}
      </div>
    </FocusedLayout>
  );
}

/** Why a version is off here, in one plain line, with the one button that helps when there is one. */
function Blocked({ line, action, tone = 'warn' }: { line: string; action?: ReactNode; tone?: 'warn' | 'info' }) {
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
      <InlineNote tone={tone} className="min-w-0 flex-1">
        {line}
      </InlineNote>
      {action && <span className="ml-auto shrink-0">{action}</span>}
    </div>
  );
}

/** A hard blocker's line, as the single review says it. */
const hardLine = (b: Blocker, version: string) =>
  blockerLine(b, version) ?? (b.kind === 'notEnoughSpace' ? t.notEnoughSpace(b.drive, formatBytes(b.neededBytes), formatBytes(b.freeBytes)) : t.cantLinkHere);

type CardStatus = 'loading' | 'failed' | 'pick' | 'hard' | 'answer' | 'game' | 'ready';

/** One version's card, worked out from its plan as the single review works out its own. */
interface CardModel {
  v: VersionSummary;
  label: string;
  card: Card;
  status: CardStatus;
  /** On in this run: ready, and its switch on. */
  running: boolean;
  /** On, with accounts on, and something to copy. */
  contributes: boolean;
  l?: Loaded;
}

interface Loaded {
  detail: VersionDetail;
  main: string | null;
  plan: Plan | null;
  nameOf: (id: string) => string;
  planOf: (id: string) => AccountPlan | undefined;
  others: AccountView[];
  startsOn: (a: AccountView) => boolean;
  isOn: (a: AccountView) => boolean;
  onList: AccountView[];
  alreadyOn: number;
  hard: Blocker | undefined;
  game: Blocker | undefined;
  nothingToCopy: boolean;
}

/**
 * A version's accounts, compact: those already linked in one line (what each loses said once)
 * with their rows folded; those about to be linked as rows straight away; the rest folded
 * behind "Not linking (n)". The same rows and switches as the single review.
 */
function CardBody({ x, link, preview, onToggle }: { x: Loaded; link: LinkSet; preview: boolean; onToggle: (id: string, on: boolean) => void }) {
  const first = x.others.filter(x.startsOn);
  const linkedGroup = first.filter((a) => x.planOf(a.id)?.alreadyLinked);
  const toLink = first.filter((a) => !x.planOf(a.id)?.alreadyLinked);
  const offList = x.others.filter((a) => !x.startsOn(a));
  const sharedText = sharedLosesLine(
    linkedGroup.map((a) => ({ loses: x.planOf(a.id)?.loses ?? [], settingChanges: x.planOf(a.id)?.settingChanges })),
    link,
  );
  const anyLinkedOn = linkedGroup.some(x.isOn);
  const row = (a: AccountView, opts: { inOtherLogin?: boolean; hideLoses?: boolean }) => (
    <ReviewRow
      account={a}
      name={x.nameOf(a.id)}
      plan={x.planOf(a.id)}
      on={x.isOn(a)}
      link={link}
      inOtherLogin={opts.inOtherLogin}
      hideLoses={opts.hideLoses}
      onToggle={(v) => onToggle(a.id, v)}
      // A read-only file is a question for the version's own review: a version with one is not here.
      readOnlyLeft={[]}
      readOnlyReplaced={[]}
      onReplaceReadOnly={() => undefined}
    />
  );
  // Grouped by Battle.net login as every list is; rows run edge to edge inside the card.
  const rows = (list: AccountView[], hideLoses?: boolean) =>
    groupByLogin(list, (a) => a.loginGroup).map((g) => (
      <div key={g.key}>
        {g.kind === 'other' && <OtherLoginHeading count={g.items.length} className="mt-3" />}
        <ul className={`-mx-4 border-line ${g.kind === 'other' ? 'border-y' : 'mt-2 border-t'} [&:last-child]:-mb-3 [&:last-child]:border-b-0`}>
          {g.items.map((a, i) => (
            <li key={a.id} className={i > 0 ? 'border-t border-line' : ''}>
              {row(a, { inOtherLogin: g.kind === 'other', hideLoses })}
            </li>
          ))}
        </ul>
      </div>
    ));
  return (
    <div className="flex flex-col gap-3">
      {linkedGroup.length > 0 && (
        <div>
          <p className="text-ink-2">
            {t.allCardAlready(linkedGroup.length)}
            {sharedText && anyLinkedOn ? ` ${sharedText}` : ''}
          </p>
          <Expander className="mt-1" label={t.showAccounts(linkedGroup.length)} labelClass="text-small text-ink-2">
            <div className="pb-1">{rows(linkedGroup, !!sharedText)}</div>
          </Expander>
        </div>
      )}
      {toLink.length > 0 && (
        <div>
          <p className="text-ink-2">{t.allCardToLink(toLink.filter(x.isOn).length, preview)}</p>
          {rows(toLink)}
        </div>
      )}
      {offList.length > 0 && (
        <Expander label={t.notLinking(offList.length)} labelClass="text-small text-ink-2">
          <div className="pb-1">{rows(offList)}</div>
        </Expander>
      )}
    </div>
  );
}

// ================================================================== the run

/** How a version's turn ended: as the working screen reports it, or stopped before it began. */
export type VersionOutcome =
  | RunOutcome
  | { kind: 'needsAnswer' }
  | { kind: 'blocked'; blocker: Blocker }
  | { kind: 'readFailed'; error: UiError };

const doneClean = (o: VersionOutcome | undefined) => o?.kind === 'finished' && o.failed.length === 0 && !o.mainFolderChanged;

/**
 * The versions run one after another, each as its own job on the working screen, each its own
 * History entry. The first that does not finish cleanly stops the rest: nothing after it starts.
 */
export function LinkAllRun({
  items,
  onDone,
  onUndo,
  onHistory,
  onReview,
}: {
  items: LinkAllItem[];
  onDone: () => void;
  onUndo: (job: Job) => void;
  onHistory: () => void;
  onReview: (versionId: string, main: string) => void;
}) {
  const { backend } = useApp();
  const [at, setAt] = useState(0);
  const [outcomes, setOutcomes] = useState<VersionOutcome[]>([]);
  const [job, setJob] = useState<Job | null>(null);
  const [finished, setFinished] = useState(false);

  const settle = useCallback(
    (o: VersionOutcome) => {
      setOutcomes((list) => {
        const next = [...list];
        next[at] = o;
        return next;
      });
      if (doneClean(o) && at + 1 < items.length) setAt(at + 1);
      else setFinished(true);
    },
    [at, items.length],
  );

  // Each version's plan is built fresh just before it runs, from what the review showed.
  useEffect(() => {
    if (finished) return;
    const item = items[at];
    let live = true;
    backend.buildPlan(item.req).then(
      (plan) => {
        if (!live) return;
        const hard = hardBlocker(plan);
        // Never guessed: a question that appeared since the review stops here, for its own review to ask.
        if (needsAnswer(plan, item.req.include)) settle({ kind: 'needsAnswer' });
        else if (hard) settle({ kind: 'blocked', blocker: hard });
        else setJob({ versionId: item.versionId, kind: 'link', plan, req: item.req, ...(item.wording ? { wording: item.wording } : {}) });
      },
      (e) => {
        if (!live) return;
        const error = toUiError(e);
        settle(error.code === 'planChanged' ? { kind: 'planChanged' } : { kind: 'readFailed', error });
      },
    );
    return () => {
      live = false;
    };
  }, [at, finished, items, backend, settle]);

  // Try again from the finished screen: the version that was refused or cancelled, then the ones not started.
  const resume = () => {
    setOutcomes((list) => list.slice(0, at));
    setJob(null);
    setFinished(false);
  };

  if (finished)
    return <LinkAllFinished items={items} outcomes={outcomes} onDone={onDone} onUndo={onUndo} onHistory={onHistory} onReview={onReview} onTryAgain={resume} />;
  if (!job || job.kind === 'undo') return <FocusedLayout>{null}</FocusedLayout>;
  const index = items.findIndex((i) => i.versionId === job.versionId);
  return (
    <VersionCodeContext.Provider value={items[index].code}>
      <Working
        key={job.plan.planId}
        job={job}
        sequence={{ at: index + 1, of: items.length, onSettled: settle }}
        onPlanChanged={() => settle({ kind: 'planChanged' })}
        onCancelled={() => settle({ kind: 'cancelled' })}
        onPreviewOnly={() => settle({ kind: 'preview' })}
        // A link is never refused for an undo's questions; if it is, it is treated as changed.
        onUndoQuestions={() => settle({ kind: 'planChanged' })}
        onCheckAgain={onDone}
        onDone={onDone}
        onUndo={onUndo}
        onNext={() => undefined}
        onHistory={onHistory}
      />
    </VersionCodeContext.Provider>
  );
}

/** Every version with its result and its own Undo; nothing said that is not true (DIRECTION 23). */
function LinkAllFinished({
  items,
  outcomes,
  onDone,
  onUndo,
  onHistory,
  onReview,
  onTryAgain,
}: {
  items: LinkAllItem[];
  outcomes: VersionOutcome[];
  onDone: () => void;
  onUndo: (job: Job) => void;
  onHistory: () => void;
  onReview: (versionId: string, main: string) => void;
  /** Run the stopped version again, then the rest: only where nothing was changed on it. */
  onTryAgain: () => void;
}) {
  const [undoing, setUndoing] = useState<{ item: LinkAllItem; historyId: string; accountIds: string[] } | null>(null);
  const allClean = items.every((_, i) => doneClean(outcomes[i]));
  const stopAt = outcomes.findIndex((o) => o && !doneClean(o));
  const notStarted = items.length - outcomes.filter(Boolean).length;
  const doneVersions = outcomes.filter(doneClean).length;
  const done = (o: VersionOutcome | undefined) => (o?.kind === 'finished' ? o.doneIds.length : 0);
  const total = items.reduce((s, _, i) => s + done(outcomes[i]), 0);
  const mains = new Set(items.map((i) => i.mainName));
  const main = mains.size === 1 ? [...mains][0] : t.theirMain;
  const headline = allClean ? (items.every((i) => i.wording === 'update') ? t.updatedTitle(total) : t.linkedTitle(total, main)) : t.allPartTitle(doneVersions, items.length);
  const notes = outcomes.flatMap((o, i) => (o?.kind === 'finished' ? [...o.notes.map((n) => ({ i, text: noteText(n, (id) => items[i].names[id] ?? id) })), ...o.refusedLines.map((text) => ({ i, text }))] : []));
  // As the single run's finished screen: an update leaves out the tip about playing two at once.
  const tips = [
    { icon: <Gamepad2 size={16} strokeWidth={1.75} />, text: t.tipLogIn },
    { icon: <Repeat2 size={16} strokeWidth={1.75} />, text: t.tipInStep },
    ...(items.every((i) => i.wording === 'update') ? [] : [{ icon: <Users size={16} strokeWidth={1.75} />, text: t.tipTwoAtOnce }]),
  ];
  const stoppedHere = (o: VersionOutcome | undefined) => !!o && !doneClean(o);
  const anyMayHaveChanged = outcomes.some((o) => o?.kind === 'refused' && !o.nothingChanged);
  const stopped = stopAt >= 0 ? outcomes[stopAt] : undefined;
  // Refused before anything changed, or cancelled while waiting: pressing again can work. A refusal
  // only a person can sort out offers the report instead, as the working screen does.
  const report = stopped?.kind === 'refused' && stopped.nothingChanged && needsReport(stopped.error);
  const canRetry = (stopped?.kind === 'refused' && stopped.nothingChanged && !report) || stopped?.kind === 'cancelled';

  return (
    <FocusedLayout
      footer={
        canRetry ? (
          <Footer
            onEscape={onDone}
            companion={<Button onClick={onDone}>{t.done}</Button>}
            main={
              <Button variant="primary" main autoFocus onClick={onTryAgain}>
                {t.tryAgain}
              </Button>
            }
          />
        ) : (
          <Footer
            onEscape={onDone}
            companion={report ? <CopyReportButton size="md" extra={stopped?.kind === 'refused' ? errorReport(stopped.error) : undefined} /> : !allClean ? <Button onClick={onHistory}>{t.openHistory}</Button> : undefined}
            main={
              <Button variant="primary" main autoFocus onClick={onDone}>
                {t.done}
              </Button>
            }
          />
        )
      }
    >
      <div className="flex items-center gap-3">
        {allClean && total > 0 && <LinkMark size={30} />}
        <h1 className="rise-in text-display leading-tight font-semibold tracking-[-0.012em] text-ink" aria-live="polite">
          {headline}
        </h1>
      </div>
      {!allClean && stopAt >= 0 && <p className="rise-in mt-2 max-w-[62ch] text-lead text-ink-2">{t.allStoppedAt(items[stopAt].label, notStarted)}</p>}
      {!allClean && anyMayHaveChanged && <p className="rise-in mt-2 max-w-[62ch] text-body text-ink-2">{t.stoppedBody}</p>}

      <ul className="mt-5 overflow-hidden rounded-card border border-line bg-surface">
        {items.map((item, i) => {
          const o = outcomes[i];
          const verb = item.wording === 'update' ? 'update' : 'link';
          const lines: ReactNode[] = [];
          let action: ReactNode = null;
          let word = '';
          let phase: 'done' | 'failed' | 'waiting' = 'waiting';
          const review = () => onReview(item.versionId, item.req.main!);
          if (!o) {
            word = t.notStarted;
          } else if (o.kind === 'finished') {
            const n = o.doneIds.length;
            if (doneClean(o)) {
              word = item.wording === 'update' ? t.step.updated : t.step.linked;
              phase = 'done';
              lines.push(item.wording === 'update' ? t.allUpdatedN(n) : t.linkedTo(n, item.mainName));
            } else if (o.mainFolderChanged) {
              phase = 'failed';
              lines.push(t.mainFolderChangedTitle, t.allMainFolderChanged(item.mainName, o.putBack ? (item.names[o.putBack] ?? o.putBack) : null));
            } else {
              // The reasons were on the working screen, with Try again; here, what is true now.
              phase = 'failed';
              const totalHere = n + o.failed.length;
              lines.push(item.wording === 'update' ? t.partUpdated(n, totalHere) : t.partLinked(n, totalHere));
              for (const f of o.failed) lines.push(t.interruptedPutBack(item.names[f.accountId] ?? f.accountId));
            }
          } else {
            phase = 'failed';
            word = t.step.notChanged;
            if (o.kind === 'refused') {
              if (o.nothingChanged) lines.push(`${t.nothingWasChanged} ${o.error.code === 'unknown' ? t.refusedUnknown : errorText(o.error, '', verb, item.label)}`);
              else {
                word = '';
                lines.push(t.stoppedTitle);
              }
            } else if (o.kind === 'planChanged') {
              lines.push(t.allPlanChanged);
              action = <TextButton onClick={review}>{t.reviewVersion(item.label)}</TextButton>;
            } else if (o.kind === 'needsAnswer') {
              lines.push(t.allNowNeedsAnswer);
              action = <TextButton onClick={review}>{t.reviewVersion(item.label)}</TextButton>;
            } else if (o.kind === 'blocked') {
              lines.push(hardLine(o.blocker, item.label));
            } else if (o.kind === 'readFailed') {
              lines.push(`${t.readFailed(t.readWhat.plan)}.`);
              action = <TextButton onClick={review}>{t.reviewVersion(item.label)}</TextButton>;
            } else if (o.kind === 'cancelled') {
              lines.push(t.allCancelled);
            } else {
              lines.push(t.previewOnly);
            }
          }
          const undo = o?.kind === 'finished' && o.historyId && o.doneIds.length > 0 ? { historyId: o.historyId, accountIds: o.doneIds } : null;
          return (
            <li key={item.versionId} className={`flex items-start gap-3 px-4 py-3 ${i > 0 ? 'border-t border-line' : ''}`}>
              <span className="pt-0.5">
                <VersionIcon code={item.code} size={24} />
              </span>
              <div className="min-w-0 flex-1">
                <p className="text-body font-semibold text-ink">{item.label}</p>
                {lines.map((l, k) => (
                  <p key={k} className={`text-small leading-5 ${stoppedHere(o) && k === 0 ? 'text-ink' : 'text-ink-2'}`}>
                    {l}
                  </p>
                ))}
                {action && <p className="mt-1 text-small">{action}</p>}
              </div>
              <span className="flex min-h-6 shrink-0 items-center gap-2.5 text-small font-medium">
                {word && <span className={phase === 'done' ? 'text-ok-ink' : phase === 'failed' ? 'text-bad-ink' : 'text-ink-3'}>{word}</span>}
                <RowGlyph phase={phase} />
              </span>
              {undo && (
                <Button size="sm" variant="quiet" className="-my-1" onClick={() => setUndoing({ item, ...undo })}>
                  {t.undo}
                </Button>
              )}
            </li>
          );
        })}
      </ul>
      {!allClean && <p className="mt-3 text-small text-ink-2">{t.allUndoEach}</p>}

      {outcomes.map((o, i) =>
        o?.kind === 'finished' && o.attention?.length ? (
          <AttentionNotice key={items[i].versionId} afterRun versionId={items[i].versionId} className="mt-5" items={o.attention} nameOf={(id) => items[i].names[id] ?? ''} />
        ) : null,
      )}
      {allClean && total > 0 && (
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
      {notes.length > 0 && (
        <Expander className="rise-in mt-3" label={t.leftAlone(notes.length)} labelClass="text-small text-ink-2">
          <ul className="flex flex-col gap-1.5 pt-1 pl-6 text-small text-ink-2">
            {notes.map((n, k) => (
              <li key={k}>{items.length > 1 ? `${items[n.i].label}: ${n.text}` : n.text}</li>
            ))}
          </ul>
        </Expander>
      )}

      {undoing && (
        <Modal
          title={t.undoTitle}
          onClose={() => setUndoing(null)}
          footer={(close) => (
            <>
              <Button onClick={close}>{t.cancel}</Button>
              <Button
                variant="primary"
                main
                autoFocus
                onClick={() => onUndo({ versionId: undoing.item.versionId, kind: 'undo', historyId: undoing.historyId, accountIds: undoing.accountIds })}
              >
                {t.undo}
              </Button>
            </>
          )}
        >
          <UndoConfirmBody historyId={undoing.historyId} versionId={undoing.item.versionId} />
        </Modal>
      )}
    </FocusedLayout>
  );
}
