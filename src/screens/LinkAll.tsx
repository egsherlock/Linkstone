import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { Gamepad2, Repeat2, Users } from 'lucide-react';
import type { AccountPlan, AccountView, Blocker, BuildPlanRequest, LinkSet, MainProposal, Plan, PlanQuestion, ReadOnlyFile, UiError, VersionCode, VersionDetail, VersionSummary } from '../api/types';
import { readOnlyChoices, roKey } from '../logic/readOnlyChoices';
import { useApp } from '../state/app';
import { Footer, FooterNote, FocusedLayout, ScreenTitle, StepFooter } from '../components/Layout';
import { Button, TextButton } from '../components/Button';
import { Switch } from '../components/Switch';
import { Expander } from '../components/Expander';
import { InlineNote } from '../components/Notice';
import { ActionNotice } from '../components/Failure';
import { VersionIcon } from '../components/VersionIcon';
import { RowGlyph } from '../components/RowGlyph';
import { LinkMark } from '../components/AppMark';
import { AttentionNotice } from '../components/AttentionNotice';
import { Modal } from '../components/Dialog';
import { FlowStages } from '../components/FlowStages';
import { VersionCodeContext } from '../ui/versionContext';
import { displayNames } from '../logic/accounts';
import { beyondAddons, sameLink, thingOrder } from '../logic/loses';
import { groupByLogin } from '../logic/groups';
import { blockerLine } from '../logic/blockers';
import { hardBlocker, linkAllVersions, needsAnswer, questionFor } from '../logic/linkAll';
import { previewPlan } from '../logic/previewPlan';
import { errorText, needsReport } from '../logic/errors';
import { errorReport, toUiError } from '../logic/failure';
import { CopyReportButton } from '../components/CopyReport';
import { formatBytes } from '../logic/time';
import { noteText } from '../logic/finishNotes';
import { labelOf } from '../logic/versions';
import { t, thingName } from '../text/en';
import { OtherLoginHeading, Pick, ReviewRow } from './FirstRun';
import { CopyPage } from './CopyPage';
import { Working } from './Working';
import { UndoConfirmBody } from './UndoConfirm';
import type { Job, RunOutcome } from './jobs';

/** A page of the link flow for every version. */
export type LinkAllPage = { kind: 'pick'; versionId: string; returnTo?: 'accounts' } | { kind: 'accounts' } | { kind: 'copy' };

/** What the flow for every version keeps while one version's own flow is open ("Review Retail"). */
export interface LinkAllMemo {
  /** The versions in this flow, fixed when it opened: what can be linked changes with the switches. */
  versionIds: string[];
  /** A version's own switch, by version id (absent: on). */
  on: Record<string, boolean>;
  /** A main picked in this flow, by version id. */
  mains: Record<string, string>;
  /** Versions whose main page was skipped. */
  skipped: string[];
  /** Account switches, by version id then account id (absent: as the plan starts it). */
  include: Record<string, Record<string, boolean>>;
  /** The page to come back to. */
  page: LinkAllPage;
}

/** One version in the run, in the order the flow showed them. */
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

type Info = { state: 'loaded'; detail: VersionDetail; proposal: MainProposal } | { state: 'failed'; error: UiError };
/** A version's plan, and the main and switches it was built for. */
type Built = { state: 'loaded'; plan: Plan; main: string; link: LinkSet; ro: string } | { state: 'failed'; error: UiError; main: string };

const pageKey = (p: LinkAllPage) => (p.kind === 'pick' ? `pick-${p.versionId}${p.returnTo ? '-r' : ''}` : p.kind);

// ================================================================== the flow

/**
 * The link flow for every version with something to link (the owner's decision 3, POLISH 8.6):
 * "Which account is your main?" for each version with no saved main, one after another; then
 * "Choose accounts to link" with a card per version; then "Choose what to copy", once for all
 * of them. A version that needs an answer, or is blocked, is off and says why; its own flow
 * asks. Runs the versions one after another, each its own change in History.
 */
export function LinkAll({
  memo,
  onBack,
  onReview,
  onStart,
  onChangeMain,
}: {
  memo?: LinkAllMemo;
  onBack: () => void;
  /** "Change" beside a main that is recorded: the Change main flow for that version, coming back here. */
  onChangeMain: (versionId: string, memo: LinkAllMemo) => void;
  /** "Review Retail": that version's own flow, with Back to here. */
  onReview: (versionId: string, main: string, memo: LinkAllMemo) => void;
  onStart: (items: LinkAllItem[], memo: LinkAllMemo) => void;
}) {
  const { backend, scan, settings, info, now } = useApp();
  const lookOnly = !!info.lookOnly;
  const link = settings.link;
  // Fixed as the flow opens: turning a thing off on the last page must not take a version away.
  const [versionIds] = useState(() => memo?.versionIds ?? linkAllVersions(scan.versions, settings.link).map((v) => v.id));
  const versions = useMemo(
    () => versionIds.flatMap((id) => scan.versions.filter((v) => v.id === id)),
    [versionIds, scan.versions],
  );
  const [on, setOn] = useState<Record<string, boolean>>(memo?.on ?? {});
  const [include, setInclude] = useState<Record<string, Record<string, boolean>>>(memo?.include ?? {});
  const [mains, setMains] = useState<Record<string, string>>(memo?.mains ?? {});
  const [skipped, setSkipped] = useState<string[]>(memo?.skipped ?? []);
  const [picks, setPicks] = useState<Record<string, string>>({});
  const [infos, setInfos] = useState<Record<string, Info>>({});
  const [built, setBuilt] = useState<Record<string, Built>>({});
  const [blockers, setBlockers] = useState<Record<string, Blocker[]>>({});
  const [page, setPage] = useState<LinkAllPage | null>(memo?.page ?? null);
  const [dir, setDir] = useState(1);
  const [previewNote, setPreviewNote] = useState(lookOnly);
  // Read-only files the person said to replace, per version (kept for the session, as in one version's flow).
  const [replaceRO, setReplaceROState] = useState<Record<string, ReadOnlyFile[]>>(() => Object.fromEntries(versionIds.map((id) => [id, readOnlyChoices.get(id)])));
  const setReplaceRO = (versionId: string, list: ReadOnlyFile[]) => {
    readOnlyChoices.set(versionId, list);
    setReplaceROState((s) => ({ ...s, [versionId]: list }));
  };
  const roOf = (id: string) => replaceRO[id] ?? [];
  // A version whose plan met `planChanged` is read again from what is recorded, once, and says so.
  const [reread, setReread] = useState<Record<string, number>>({});
  const [attempt, setAttempt] = useState(0);

  // Each version's accounts and the main its pick page would suggest.
  const loadInfo = useCallback(
    async (versionId: string) => {
      try {
        const [detail, proposal] = await Promise.all([backend.versionDetail({ versionId }), backend.proposeMain({ versionId })]);
        setInfos((s) => ({ ...s, [versionId]: { state: 'loaded', detail, proposal } }));
      } catch (e) {
        setInfos((s) => ({ ...s, [versionId]: { state: 'failed', error: toUiError(e) } }));
      }
    },
    [backend],
  );
  useEffect(() => {
    for (const id of versionIds) void loadInfo(id);
  }, [versionIds, loadInfo]);

  const loadedInfo = (id: string) => {
    const x = infos[id];
    return x?.state === 'loaded' ? x : null;
  };
  // The main a version links to: picked here, or saved. None while its main page is ahead or was skipped.
  const mainOf = (id: string): string | null => {
    const x = loadedInfo(id);
    if (!x) return null;
    const picked = mains[id];
    if (picked && x.detail.accounts.some((a) => a.id === picked)) return picked;
    return x.detail.main;
  };
  const allInfo = versionIds.every((id) => infos[id]);
  // A main page for each version with no saved main, in the rail's order (decided once every version is read).
  const [mainPages, setMainPages] = useState<string[] | null>(null);
  useEffect(() => {
    if (!allInfo || mainPages) return;
    const need = versionIds.filter((id) => loadedInfo(id)?.detail.main === null);
    setMainPages(need);
    setPage((p) => p ?? (need[0] ? { kind: 'pick', versionId: need[0] } : { kind: 'accounts' }));
    // Once, when the last version has been read.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [allInfo]);

  // Each version's plan for every other account, built again when its main or the switches change.
  const resolved = versionIds.map((id) => `${id}=${mainOf(id) ?? ''}=${roKey(roOf(id))}`).join('|');
  const generation = useRef(0);
  useEffect(() => {
    const gen = ++generation.current;
    for (const id of versionIds) {
      const x = loadedInfo(id);
      const main = mainOf(id);
      if (!x || !main) continue;
      const preview = () => previewPlan(x.detail, main, link, now());
      const others = x.detail.accounts.filter((a) => a.id !== main).map((a) => a.id);
      const ro = roOf(id);
      (lookOnly
        ? Promise.resolve(preview())
        : backend.buildPlan({ versionId: id, kind: 'link', include: others, link, main, ...(ro.length ? { replaceReadOnly: ro } : {}) }).catch((e) => {
            // A build that only looks answers "not yet": the preview instead, as on one version's flow.
            if (toUiError(e).code === 'notAvailableYet') return preview();
            throw e;
          })
      ).then(
        (plan) => {
          if (gen !== generation.current) return;
          setBuilt((s) => ({ ...s, [id]: { state: 'loaded', plan, main, link, ro: roKey(ro) } }));
          setBlockers((b) => ({ ...b, [id]: plan.blockers }));
        },
        (e) => {
          if (gen !== generation.current) return;
          const error = toUiError(e);
          // The WoW folder changed, or the main is not the one recorded: read the version again from
          // what is recorded (a main picked here is dropped), once, and say so. Never a dead "Try again".
          if (error.code === 'planChanged' && (reread[id] ?? 0) === 0) {
            setReread((r) => ({ ...r, [id]: 1 }));
            setMains((m) => {
              const rest = { ...m };
              delete rest[id];
              return rest;
            });
            void loadInfo(id).then(() => setAttempt((n) => n + 1));
            return;
          }
          setBuilt((s) => ({ ...s, [id]: { state: 'failed', error, main } }));
        },
      );
    }
    // `resolved` stands for every version's main and read-only answers.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [resolved, link, backend, lookOnly, now, attempt]);

  // The game may be opened or closed while this is shown, as on one version's flow.
  useEffect(() => {
    const id = window.setInterval(() => {
      for (const v of versionIds)
        backend
          .blockers({ versionId: v })
          .then((b) => setBlockers((all) => ({ ...all, [v]: [...(all[v] ?? []).filter((x) => x.kind !== 'gameRunning' && x.kind !== 'battleNetUpdating'), ...b] })))
          // A background check: if it fails, the last answer stands.
          .catch(() => undefined);
    }, 2000);
    return () => window.clearInterval(id);
  }, [backend, versionIds]);

  const memoNow = (at: LinkAllPage): LinkAllMemo => ({ versionIds, on, include, mains, skipped, page: at });
  // What the question is, for a version its own flow must ask about.
  const answerLine = (x: CardModel) => {
    const q = x.question;
    if (q?.kind === 'othersUseAnotherMain') return t.allAsksMain(x.label, x.l?.nameOf(q.accountId) ?? '');
    if (q?.kind === 'mainLooksReset') return t.allAsksCopy(x.label, thingName[q.thing], q.comparedWith ? (x.l?.nameOf(q.comparedWith) ?? null) : null);
    return t.allNeedsAnswer(x.label);
  };

  // ---- each card, worked out the way one version's flow works out its own
  const views: CardModel[] = versions.map((v) => {
    const label = labelOf(v);
    const inf = infos[v.id];
    if (!inf) return { v, label, status: 'loading', running: false, ready: false };
    if (inf.state === 'failed') return { v, label, status: 'failed', error: inf.error, running: false, ready: false };
    const { detail } = inf;
    const main = mainOf(v.id);
    const b = built[v.id];
    const names = displayNames(detail.accounts);
    const nameOf = (id: string) => names.get(id) ?? id;
    if (!main) return { v, label, status: 'pick', running: false, ready: false, l: base(detail, null, null, nameOf) };
    // A plan that could not be read keeps the card's main and its "Change".
    if (b?.state === 'failed' && b.main === main) return { v, label, status: 'failed', error: b.error, running: false, ready: false, l: base(detail, main, null, nameOf) };
    const plan = b?.state === 'loaded' && b.main === main ? b.plan : null;
    const l = base(detail, main, plan, nameOf);
    const planOf = l.planOf;
    // As the plan starts them: the same rule as one version's flow (an account already linked is
    // offered whatever its login; one on another login that is not linked starts off).
    const startsOn = (a: AccountView) => planOf(a.id)?.leftOutReason === null;
    const isOn = (a: AccountView) => include[v.id]?.[a.id] ?? startsOn(a);
    const onList = l.others.filter(isOn);
    const alreadyOn = onList.filter((a) => planOf(a.id)?.alreadyLinked).length;
    const all = blockers[v.id] ?? [];
    const hard = hardBlocker({ blockers: all });
    const game = all.find((x) => x.kind === 'gameRunning' || x.kind === 'battleNetUpdating');
    const question = plan ? questionFor(plan, onList.map((a) => a.id)) : null;
    const status: CardStatus = !plan ? 'loading' : hard ? 'hard' : question ? 'answer' : game ? 'game' : 'ready';
    const running = status === 'ready' && (on[v.id] ?? true);
    // Already linked, and nothing but addon settings switched on: this version would change nothing.
    const nothingToCopy = onList.length > 0 && alreadyOn === onList.length && beyondAddons(link).length === 0;
    const ready = !!plan && b?.state === 'loaded' && sameLink(b.link, link) && b.ro === roKey(roOf(v.id));
    return { v, label, status, running, ready, question, l: { ...l, startsOn, isOn, onList, alreadyOn, hard, game, nothingToCopy } };
  });

  const loading = !mainPages || views.some((x) => x.status === 'loading');
  const withAccounts = views.filter((x) => x.running && x.l && x.l.onList.length > 0);
  const contributing = withAccounts.filter((x) => !x.l!.nothingToCopy);
  const count = (list: CardModel[]) => list.reduce((s, x) => s + x.l!.onList.length, 0);
  const countAlready = (list: CardModel[]) => list.reduce((s, x) => s + x.l!.alreadyOn, 0);
  const mainNameOf = (list: CardModel[]) => {
    const set = new Set(list.map((x) => x.l!.nameOf(x.l!.main!)));
    return set.size === 1 ? [...set][0] : null;
  };
  const whereOf = (list: CardModel[]) => (list.length === 1 ? list[0].label : list.length);

  // ---- moving between pages
  const seq: LinkAllPage[] = [...(mainPages ?? []).map((id) => ({ kind: 'pick' as const, versionId: id })), { kind: 'accounts' }, { kind: 'copy' }];
  const indexOf = (p: LinkAllPage) => (p.kind === 'pick' && p.returnTo ? seq.findIndex((x) => x.kind === 'accounts') - 0.5 : seq.findIndex((x) => pageKey(x) === pageKey(p)));
  const goTo = (next: LinkAllPage) => {
    if (page) setDir(indexOf(next) >= indexOf(page) ? 1 : -1);
    setPage(next);
  };
  const after = (p: LinkAllPage) => (p.kind === 'pick' && p.returnTo ? { kind: 'accounts' as const } : seq[seq.findIndex((x) => pageKey(x) === pageKey(p)) + 1]);
  const before = (p: LinkAllPage): LinkAllPage | null => {
    if (p.kind === 'pick' && p.returnTo) return { kind: 'accounts' };
    const i = seq.findIndex((x) => pageKey(x) === pageKey(p));
    return i > 0 ? seq[i - 1] : null;
  };
  const back = () => {
    const prev = page && before(page);
    if (prev) goTo(prev);
    else onBack();
  };
  // A version with a recorded main changes it through Change main (a link for another main is refused);
  // one without picks it on its main page here.
  const pickMain = (versionId: string) =>
    loadedInfo(versionId)?.detail.main ? onChangeMain(versionId, memoNow({ kind: 'accounts' })) : goTo({ kind: 'pick', versionId, returnTo: 'accounts' });

  if (!page || !mainPages) return <FocusedLayout>{null}</FocusedLayout>;

  const stage = page.kind === 'pick' ? 'main' : page.kind;
  let body: ReactNode = null;

  if (page.kind === 'pick') {
    const x = loadedInfo(page.versionId);
    const v = versions.find((y) => y.id === page.versionId);
    if (x && v) {
      const picked = picks[v.id] ?? mainOf(v.id) ?? x.proposal.accountId;
      const done = (main: string | null) => {
        if (main) setMains((s) => ({ ...s, [v.id]: main }));
        else
          setMains((s) => {
            const rest = { ...s };
            delete rest[v.id];
            return rest;
          });
        setSkipped((s) => (main ? s.filter((id) => id !== v.id) : [...new Set([...s, v.id])]));
        goTo(after(page));
      };
      body = (
        <Pick
          key={v.id}
          detail={x.detail}
          proposal={x.proposal}
          picked={picked}
          onPick={(id) => setPicks((s) => ({ ...s, [v.id]: id }))}
          notice={null}
          onContinue={() => done(picked)}
          onLater={back}
          onBack={back}
          // A version with no saved main can be left out here; its card says so and offers the pick again.
          skip={x.detail.main === null ? { label: t.skipVersion(labelOf(v)), onClick: () => done(null) } : undefined}
        />
      );
    }
  } else if (page.kind === 'accounts') {
    const n = count(withAccounts);
    const already = countAlready(withAccounts);
    const summary = loading
      ? ' '
      : n === 0
        ? t.reviewSummaryNone
        : already === n
          ? t.allAccountsLinked(n, whereOf(withAccounts), mainNameOf(withAccounts))
          : t.allSummary(n, whereOf(withAccounts), mainNameOf(withAccounts), lookOnly);
    const why = loading ? null : n === 0 ? t.turnOnOne : null;
    body = (
      <>
        <StepFooter>
          <Footer
            onEscape={back}
            left={why ? <FooterNote tone="hint">{why}</FooterNote> : lookOnly ? <FooterNote tone="hint">{t.previewFooter}</FooterNote> : <FooterNote tone="safe">{t.footerBackedUp}</FooterNote>}
            companion={<Button onClick={back}>{t.back}</Button>}
            main={
              <Button variant="primary" main aria-disabled={loading || !!why} className={loading || why ? 'faded-primary' : ''} onClick={() => !loading && !why && goTo({ kind: 'copy' })}>
                {t.continue}
              </Button>
            }
          />
        </StepFooter>
        <ScreenTitle>{t.accountsTitle}</ScreenTitle>
        <p className="mt-2 max-w-[60ch] text-lead text-ink">{summary}</p>
        {previewNote && <ActionNotice className="mt-4" error={{ code: 'notAvailableYet' }} onDismiss={() => setPreviewNote(false)} />}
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
                      <TextButton aria-label={`${t.changeMain}, ${x.label}`} onClick={() => pickMain(x.v.id)}>
                        {t.change}
                      </TextButton>
                    </span>
                  )}
                  <span className="ml-auto flex shrink-0 items-center">
                    <Switch
                      hideLabel
                      label={`${x.l && x.l.onList && x.l.onList.length > 0 && x.l.alreadyOn === x.l.onList.length ? t.updateToggle : t.linkToggle} ${x.label}`}
                      checked={x.status === 'ready' && x.running}
                      disabled={x.status !== 'ready'}
                      // Off and not available: its reason, the card's line below, is its description.
                      describedBy={x.status !== 'ready' ? `why-${x.v.id}` : undefined}
                      onChange={(val) => setOn((s) => ({ ...s, [x.v.id]: val }))}
                    />
                  </span>
                </header>
                <div id={`why-${x.v.id}`} className="border-t border-line px-4 py-3 text-small leading-5">
                  {(reread[x.v.id] ?? 0) > 0 && x.status !== 'loading' && <InlineNote className="mb-2">{t.cardReread(x.label)}</InlineNote>}
                  {x.status === 'loading' ? (
                    <p className="min-h-5" aria-hidden="true" />
                  ) : x.status === 'failed' ? (
                    <p className="text-ink-2">
                      {t.readFailed(t.readWhat.plan)}.{' '}
                      <TextButton
                        onClick={() => {
                          // Again from what is recorded: a main picked here is dropped, and the version is read afresh.
                          setMains((m) => {
                            const rest = { ...m };
                            delete rest[x.v.id];
                            return rest;
                          });
                          setReread((r) => ({ ...r, [x.v.id]: 0 }));
                          setBuilt((s) => {
                            const rest = { ...s };
                            delete rest[x.v.id];
                            return rest;
                          });
                          void loadInfo(x.v.id).then(() => setAttempt((n) => n + 1));
                        }}
                      >
                        {t.tryAgain}
                      </TextButton>
                    </p>
                  ) : x.status === 'pick' ? (
                    <Blocked line={t.allPickFirst(x.label)} tone="info" action={<Button size="sm" onClick={() => pickMain(x.v.id)}>{t.pickAMain}</Button>} />
                  ) : x.status === 'hard' && x.l?.hard ? (
                    <Blocked line={hardLine(x.l.hard, x.label)} />
                  ) : x.status === 'answer' && x.l?.main ? (
                    <Blocked
                      line={answerLine(x)}
                      action={
                        <Button size="sm" onClick={() => onReview(x.v.id, x.l!.main!, memoNow({ kind: 'accounts' }))}>
                          {t.reviewVersion(x.label)}
                        </Button>
                      }
                    />
                  ) : x.status === 'game' && x.l?.game ? (
                    <Blocked line={x.l.game.kind === 'gameRunning' ? t.allGameOpen(x.label) : t.battleNetLine(x.label)} />
                  ) : x.l && !x.running ? (
                    <p className="text-ink-3">{t.versionLeftOut(x.label)}</p>
                  ) : x.l ? (
                    <CardBody x={x.l} link={link} preview={lookOnly} onToggle={(id, val) => setInclude((s) => ({ ...s, [x.v.id]: { ...s[x.v.id], [id]: val } }))} />
                  ) : null}
                </div>
              </section>
            </VersionCodeContext.Provider>
          ))}
        </div>
      </>
    );
  } else {
    const n = count(contributing);
    const already = countAlready(contributing);
    const anyNothingToCopy = withAccounts.some((x) => x.l!.nothingToCopy);
    const nothingOn = !thingOrder.some((x) => link[x]);
    const stale = contributing.some((x) => !x.ready);
    const why = loading ? null : n === 0 ? (anyNothingToCopy ? t.nothingToCopy : t.turnOnOne) : nothingOn ? t.nothingToLink : null;
    const allAlready = n > 0 && already === n;
    const where = whereOf(contributing);
    const mainName = mainNameOf(contributing);
    const start = () => {
      if (loading || stale || why || lookOnly) return;
      onStart(
        contributing.map((x) => {
          const l = x.l!;
          const ro = roOf(x.v.id);
          return {
            versionId: x.v.id,
            code: x.v.code,
            label: x.label,
            mainName: l.nameOf(l.main!),
            names: Object.fromEntries(l.detail.accounts.map((a) => [a.id, l.nameOf(a.id)])),
            req: { versionId: x.v.id, kind: 'link', include: l.onList.map((a) => a.id), link, main: l.main!, ...(ro.length ? { replaceReadOnly: ro } : {}) },
            ...(l.alreadyOn === l.onList.length ? { wording: 'update' as const } : {}),
          };
        }),
        memoNow({ kind: 'copy' }),
      );
    };
    // Versions switched on that left the run since the accounts page: each with its plain reason.
    const leftWhy = (x: CardModel): string | null =>
      x.status === 'answer'
        ? answerLine(x)
        : x.status === 'game'
          ? x.l?.game?.kind === 'battleNetUpdating'
            ? t.battleNetLine(x.label)
            : t.allGameOpen(x.label)
          : x.status === 'hard' && x.l?.hard
            ? hardLine(x.l.hard, x.label)
            : x.status === 'failed'
              ? t.allPlanFailed(x.label)
              : null;
    const dropped = views.flatMap((x) => {
      const why = (on[x.v.id] ?? true) && x.l?.main ? leftWhy(x) : null;
      return why ? [{ id: x.v.id, why }] : [];
    });
    body = (
      <CopyPage
        runs={contributing.map((x) => {
          const l = x.l!;
          return { versionId: x.v.id, label: x.label, plan: l.plan!, on: l.onList.map((a) => a.id), nameOf: l.nameOf, replaceRO: roOf(x.v.id) }; 
        })}
        summary={t.copySummary(n - already, already, where, mainName, lookOnly)}
        onReadOnly={(a) => {
          const list = roOf(a.versionId);
          setReplaceRO(a.versionId, a.replace ? [...list, { accountId: a.accountId, thing: a.thing }] : list.filter((r) => !(r.accountId === a.accountId && r.thing === a.thing)));
        }}
        top={dropped.map((d) => (
          <InlineNote key={d.id} tone="warn" className="rise-in mt-4">
            {d.why}
          </InlineNote>
        ))}
        footer={(settled) => (
          <Footer
            onEscape={back}
            left={
              why ? (
                <FooterNote tone="hint">{why}</FooterNote>
              ) : lookOnly ? (
                <FooterNote tone="hint">{t.previewFooterKept}</FooterNote>
              ) : (
                <FooterNote tone="safe">{t.footerBackedUp}</FooterNote>
              )
            }
            companion={<Button onClick={back}>{t.back}</Button>}
            main={
              // The look-only build: this page is the preview; there is no button to press.
              lookOnly ? undefined : (
                <Button
                  variant="primary"
                  main
                  aria-disabled={loading || stale || !!why || !settled}
                  className={loading || stale || why || !settled ? 'faded-primary' : ''}
                  // Never against plans built for other switches than the ones on screen, nor a press meant for the page before.
                  onClick={() => settled && start()}
                >
                  {allAlready ? t.updateN(n) : t.linkNow}
                </Button>
              )
            }
          />
        )}
      />
    );
  }

  return (
    <FocusedLayout step={pageKey(page)} dir={dir} progress={<FlowStages current={stage} />}>
      {body}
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

/** A hard blocker's line, as one version's flow says it. */
const hardLine = (b: Blocker, version: string) =>
  blockerLine(b, version) ?? (b.kind === 'notEnoughSpace' ? t.notEnoughSpace(b.drive, formatBytes(b.neededBytes), formatBytes(b.freeBytes)) : t.cantLinkHere);

type CardStatus = 'loading' | 'failed' | 'pick' | 'hard' | 'answer' | 'game' | 'ready';

/** One version's card, worked out from its plan as one version's flow works out its own. */
interface CardModel {
  v: VersionSummary;
  label: string;
  status: CardStatus;
  error?: UiError;
  /** On in this run: ready, and its switch on. */
  running: boolean;
  /** Its plan was built for the switches and read-only answers on screen. */
  ready: boolean;
  /** A question only its own flow can ask. */
  question?: PlanQuestion | null;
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

function base(detail: VersionDetail, main: string | null, plan: Plan | null, nameOf: (id: string) => string): Loaded {
  return {
    detail,
    main,
    plan,
    nameOf,
    planOf: (id) => plan?.accounts.find((a) => a.accountId === id),
    others: main ? detail.accounts.filter((a) => a.id !== main) : [],
    startsOn: () => false,
    isOn: () => false,
    onList: [],
    alreadyOn: 0,
    hard: undefined,
    game: undefined,
    nothingToCopy: false,
  };
}

/**
 * A version's accounts, compact: those already linked in one line with their rows folded;
 * those about to be linked as rows straight away; the rest folded behind "Not linking (n)".
 * The same rows and switches as one version's accounts page, and nothing about what is copied.
 */
function CardBody({ x, link, preview, onToggle }: { x: Loaded; link: LinkSet; preview: boolean; onToggle: (id: string, on: boolean) => void }) {
  const first = x.others.filter(x.startsOn);
  const linkedGroup = first.filter((a) => x.planOf(a.id)?.alreadyLinked);
  const toLink = first.filter((a) => !x.planOf(a.id)?.alreadyLinked);
  const offList = x.others.filter((a) => !x.startsOn(a));
  const row = (a: AccountView, inOtherLogin: boolean) => (
    <ReviewRow account={a} name={x.nameOf(a.id)} plan={x.planOf(a.id)} on={x.isOn(a)} inOtherLogin={inOtherLogin} onToggle={(v) => onToggle(a.id, v)} />
  );
  // Grouped by Battle.net login as every list is; rows run edge to edge inside the card.
  const rows = (list: AccountView[]) =>
    groupByLogin(list, (a) => a.loginGroup).map((g) => (
      <div key={g.key}>
        {g.kind === 'other' && <OtherLoginHeading count={g.items.length} className="mt-3" />}
        <ul className={`-mx-4 border-line ${g.kind === 'other' ? 'border-y' : 'mt-2 border-t'} [&:last-child]:-mb-3 [&:last-child]:border-b-0`}>
          {g.items.map((a, i) => (
            <li key={a.id} className={i > 0 ? 'border-t border-line' : ''}>
              {row(a, g.kind === 'other')}
            </li>
          ))}
        </ul>
      </div>
    ));
  return (
    <div className="flex flex-col gap-3">
      {linkedGroup.length > 0 && (
        <div>
          {/* True to what the copy switches will do: they stay linked, and those on are brought up to date when anything beyond addon settings is copied. */}
          <p className="text-ink-2">{t.allCardAlreadyLinked(linkedGroup.length, beyondAddons(link).length > 0 ? linkedGroup.filter(x.isOn).length : 0)}</p>
          <Expander className="mt-1" label={t.showAccounts(linkedGroup.length)} labelClass="text-small text-ink-2">
            <div className="pb-1">{rows(linkedGroup)}</div>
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
        <Expander label={t.notLinking(offList.length)} labelClass="text-small text-ink-2" defaultOpen={offList.some(x.isOn)}>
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
              for (const f of o.failed) {
                const who = item.names[f.accountId] ?? f.accountId;
                // Something about it changed after the review: not a failure, and the review can be had again.
                if (f.error.code === 'planChanged') {
                  lines.push(t.accountPlanChanged(who));
                  action = <TextButton onClick={review}>{t.reviewVersion(item.label)}</TextButton>;
                } else lines.push(t.interruptedPutBack(who));
              }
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
