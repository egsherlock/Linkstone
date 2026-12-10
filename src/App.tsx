import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { MotionConfig } from 'motion/react';
import type { Backend } from './api/backend';
import type { AccountView, AppInfo, Attention, RecoveryReport, ScanResult, Settings, UiError, VersionDetail } from './api/types';
import { AppContext, BackendContext, useApp, type AppCtx } from './state/app';
import { ActionNotice } from './components/Failure';
import { CopyReportButton } from './components/CopyReport';
import { errorReport, toUiError } from './logic/failure';
import { Footer, FocusedLayout, ScreenTitle, VersionEyebrow } from './components/Layout';
import { BigMark, Wordmark } from './components/AppMark';
import { Button } from './components/Button';
import { InlineNote } from './components/Notice';
import { Spinner } from './components/Spinner';
import { AccountRowText } from './components/Account';
import { VersionCodeContext } from './ui/versionContext';
import type { UndoReopen } from './screens/jobs';
import { jobAccounts } from './screens/jobs';
import { ResetQuestion } from './components/ResetQuestion';
import { resetQuestions } from './logic/resetQuestions';
import type { LinkThing, Plan } from './api/types';
import { FirstRun, type FirstRunStep } from './screens/FirstRun';
import { Working } from './screens/Working';
import { Shell, VersionPage, type Banner, type Section } from './screens/Home';
import { HistoryPage } from './screens/History';
import { SettingsPage } from './screens/Settings';
import { BackupsPage } from './screens/Backups';
import { ChangeMain } from './screens/ChangeMain';
import { LinkAll, LinkAllRun, type LinkAllItem, type LinkAllMemo } from './screens/LinkAll';
import { offersLinkAll } from './logic/linkAll';
import type { Job } from './screens/jobs';
import { summaryCard, type CardAction } from './logic/card';
import { firstRunVersion, playable } from './logic/firstRun';
import { displayNames } from './logic/accounts';
import { labelOf, railItems, shownVersions } from './logic/versions';
import { setTextPlatform, t } from './text/en';

// Development only: the icon sheet. The import sits behind import.meta.env.DEV,
// so a production build drops it.
const IconGallery = import.meta.env.DEV ? lazy(() => import('./dev/IconGallery')) : null;

type View =
  | { name: 'loading' }
  | { name: 'runFromZip' }
  | { name: 'notFound' }
  | { name: 'onlyOne'; versionId: string }
  | { name: 'tidyWait'; versionId: string }
  | { name: 'readFailed'; error: UiError }
  | {
      name: 'firstRun';
      versionId: string;
      step?: FirstRunStep;
      scope?: string[];
      takeOver?: string[];
      back?: View;
      /** Coming back from a run the look-only build could not do: the pick is kept and a quiet note shows. */
      main?: string;
      /** Coming back from a run: the accounts that were switched on, and the answer about another main. */
      include?: string[];
      /** The page the flow was first opened at, kept across a run that comes back. */
      opened?: FirstRunStep;
      replaceShared?: string;
      previewOnly?: boolean;
      /** Back from a run whose plan went stale: the review is built again, with a calm line. */
      planChanged?: boolean;
      /** The rebuilt plan a plan-changed refusal carried: the review shows it instead of building one. */
      rebuilt?: Plan;
    }
  /** The link flow for every version with something to link (the owner's decision 3). */
  | { name: 'linkAll'; memo?: LinkAllMemo; back: View }
  /** Its run: the versions one after another, then one finished screen for all of them. */
  | { name: 'linkAllRun'; items: LinkAllItem[]; back: View }
  /** `after`: where Done goes when the run was started from a flow that continues (Link all, after a change of main). */
  | { name: 'working'; job: Job; back: View; after?: View }
  /** `back`: where leaving it goes (Home when absent); `after`: where its finished run's Done goes. */
  | { name: 'changeMain'; versionId: string; preselect?: string; step?: 'pick' | 'confirm'; back?: View; after?: View }
  | {
      name: 'shell';
      versionId: string;
      section: Section;
      openAccount?: string;
      autoConfirm?: boolean;
      /** An undo refused with `questionsUnanswered`: its dialog opens again in History. */
      undoReopen?: UndoReopen;
      autoOpen?: 'safe';
      /** History opened from a version's page: that version's filter chosen. */
      historyFilter?: string;
      /** Dev only: open the unlink dialog on arrival, for one account's id or 'all'. */
      autoUnlink?: string;
    }
  | { name: 'icons' };

/** Dev-only deep links for screenshots: ?scenario=…&screen=…&version=…&account=… */
function devParams() {
  if (!import.meta.env.DEV) return {} as Record<string, string | undefined>;
  const p = new URLSearchParams(window.location.search);
  return { screen: p.get('screen') ?? undefined, version: p.get('version') ?? undefined, account: p.get('account') ?? undefined };
}


/** What a run going back to its flow carries: the main, the accounts switched on, the answer about another main. */
function carried(job: Job): { main?: string; include?: string[]; replaceShared?: string } {
  if (job.kind === 'undo') return {};
  return { main: job.req.main ?? undefined, include: job.req.include, replaceShared: job.req.replaceShared ?? undefined };
}

function recoveryText(report: RecoveryReport, nameOf: (versionId: string, accountId: string) => string): string | null {
  const parts = [
    ...report.rolledBack.map((r) => t.interruptedPutBack(nameOf(r.versionId, r.accountId))),
    ...report.finished.map((r) => t.interruptedFinished(nameOf(r.versionId, r.accountId))),
  ];
  return parts.length ? `${t.interrupted} ${parts.join(' ')}` : null;
}

export function App({ backend, now = () => new Date() }: { backend: Backend; now?: () => Date }) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [settings, setSettingsState] = useState<Settings | null>(null);
  const [scan, setScan] = useState<ScanResult | null>(null);
  const [view, setView] = useState<View>(() => (devParams().screen === 'icons' ? { name: 'icons' } : { name: 'loading' }));
  // "Your main's macros look reset": asked before a one-press Update or Fix runs.
  const [resetAsk, setResetAsk] = useState<{ questions: ReturnType<typeof resetQuestions>; nameOf: (id: string) => string; go: (copyResetMain: LinkThing[]) => Promise<void> } | null>(null);
  const [banners, setBanners] = useState<Banner[]>([]);
  // What start-up recovery found that matched nothing: shown on Home until dismissed.
  const [attention, setAttention] = useState<Attention[]>([]);
  const [mainMissing, setMainMissing] = useState(false);
  const booted = useRef(false);
  const lastFocusCheck = useRef(0);

  const refreshScan = useCallback(async () => {
    const s = await backend.scan({ force: true });
    setScan(s);
    return s;
  }, [backend]);

  const setSettings = useCallback(
    async (next: Settings) => {
      setSettingsState(await backend.setSettings(next));
    },
    [backend],
  );

  const nameIn = useCallback(
    async (versionId: string, accountId: string) => {
      const d = await backend.versionDetail({ versionId }).catch(() => null);
      return d ? (displayNames(d.accounts).get(accountId) ?? accountId) : accountId;
    },
    [backend],
  );

  const recoveryBanner = useCallback(
    async (report: RecoveryReport): Promise<Banner | null> => {
      const names = new Map<string, string>();
      for (const r of [...report.rolledBack, ...report.finished]) names.set(`${r.versionId}/${r.accountId}`, await nameIn(r.versionId, r.accountId));
      const text = recoveryText(report, (v, a) => names.get(`${v}/${a}`) ?? a);
      return text ? { id: 'recovered', tone: 'info', text, dismissible: true } : null;
    },
    [nameIn],
  );

  const goHome = useCallback((s: ScanResult, versionId?: string) => {
    // The version asked for (even a hidden one: its page always works), else the first one shown.
    const first = s.versions.find((v) => v.id === versionId) ?? railItems(shownVersions(s.versions))[0]?.version ?? s.versions[0];
    setView({ name: 'shell', versionId: first.id, section: 'version' });
  }, []);

  const route = useCallback(
    (s: ScanResult) => {
      if (s.notFound) return setView({ name: 'notFound' });
      const first = firstRunVersion(s);
      if (first) return setView({ name: 'firstRun', versionId: first.id });
      const list = playable(s);
      const anyLinked = list.some((v) => v.firstRunState === 'linked' || v.firstRunState === 'alreadyLinkedNothingToDecide');
      if (!anyLinked && list.length && list.every((v) => v.playedAccountCount < 2)) {
        const newest = [...list].sort((a, b) => (b.lastPlayed ?? '').localeCompare(a.lastPlayed ?? ''))[0];
        return setView({ name: 'onlyOne', versionId: newest.id });
      }
      goHome(s);
    },
    [goHome],
  );

  const start = useCallback((job: Job, back: View) => setView({ name: 'working', job, back }), []);

  /**
   * A run from one version's flow opened from "Link all versions" ("Review Retail"): its finished
   * screen goes back there for the other versions, with the person's choices, without this one.
   */
  const backToAll = (w: Extract<View, { name: 'working' }>): (() => Promise<void>) | undefined => {
    const flow = w.back;
    if (w.job.kind === 'undo' || flow.name !== 'firstRun' || flow.back?.name !== 'linkAll') return undefined;
    const all = flow.back;
    const rest = all.memo?.versionIds.filter((id) => id !== w.job.versionId);
    if (rest && rest.length === 0) return undefined;
    return async () => {
      await refreshScan().catch(() => undefined);
      setView({ ...all, memo: all.memo && { ...all.memo, versionIds: rest ?? all.memo.versionIds, page: { kind: 'accounts' } } });
    };
  };

  const onCardAction = async (action: CardAction, d: VersionDetail, accountId?: string) => {
    const versionId = d.version.id;
    const link = settings?.link ?? (await backend.getSettings()).link;
    const here: View = { name: 'shell', versionId, section: 'version' };
    const run = async (kind: 'repair' | 'update' | 'link', include: string[]) => {
      const req = { versionId, kind, include, link };
      const plan = await backend.buildPlan(req);
      // The one-press Update and Fix ask about a main that looks reset too, before anything runs.
      const resets = resetQuestions(plan, req as { copyResetMain?: LinkThing[] });
      if (resets.length > 0) {
        const names = displayNames(d.accounts);
        setResetAsk({ questions: resets, nameOf: (id) => names.get(id) ?? id, go: async (copyResetMain) => {
          const r = { ...req, copyResetMain };
          start({ versionId, kind, plan: await backend.buildPlan(r), req: r }, here);
        } });
        return;
      }
      start({ versionId, kind, plan, req }, here);
    };
    const questionAccount = d.card.kind === 'accountQuestion' ? d.card.accountId : undefined;
    switch (action) {
      case 'repair':
        return run('repair', []);
      case 'update':
        return run('update', []);
      // Linking replaces an account's own settings: it always goes through the review, where
      // each account shows what it loses (IMPROVEMENTS 1.2). Update and Fix stay one press.
      case 'linkNew':
        if (d.card.kind === 'newAccount') setView({ name: 'firstRun', versionId, step: 'accounts', scope: [d.card.accountId], back: here });
        return;
      case 'linkRest': {
        // Never an account the user unlinked, whoever's preferences are loaded.
        const ids = d.accounts.filter((a: AccountView) => !a.isMain && a.include && !a.unlinkedByChoice && a.conditions.includes('notLinked')).map((a) => a.id);
        setView({ name: 'firstRun', versionId, step: 'accounts', scope: ids, back: here });
        return;
      }
      case 'linkOne':
        // "Link WoW3" in Details: the review, scoped to that account.
        if (accountId) setView({ name: 'firstRun', versionId, step: 'accounts', scope: [accountId], back: here });
        return;
      case 'linkAll':
        // Every other account offered on the review, switched on (after "Unlink all", all are off).
        setView({ name: 'firstRun', versionId, step: 'accounts', scope: d.accounts.filter((a: AccountView) => !a.isMain).map((a) => a.id), back: here });
        return;
      case 'reviewLinked':
        // "See what will change" on the found-linked note: the page that shows it, with Back to the accounts.
        setView({ name: 'firstRun', versionId, step: 'copy', opened: 'accounts', back: here });
        return;
      case 'notNow':
        if (d.card.kind === 'newAccount') await backend.setAccountPrefs({ versionId, accountId: d.card.accountId, include: false });
        else await backend.dismissQuestion({ versionId });
        await refreshScan();
        return;
      case 'pickMain':
        setView({ name: 'firstRun', versionId, back: here });
        return;
      case 'manage': {
        const id = accountId ?? questionAccount;
        if (id) setView({ name: 'firstRun', versionId, step: 'accounts', scope: [id], takeOver: [id], back: here });
        return;
      }
      case 'changeMain':
        setView({ name: 'changeMain', versionId });
        return;
      case 'history':
        setView({ name: 'shell', versionId, section: 'history' });
        return;
      case 'showFolder':
        await backend.revealVersionFolder({ versionId });
        return;
      case 'copyReport':
      case 'checkAgain':
        return;
    }
  };

  /** Dev-only deep links so every screen can be captured without clicking. */
  const applyDevJump = async (s: ScanResult, st: Settings): Promise<boolean> => {
    const { screen, version, account } = devParams();
    if (!screen && !version) return false;
    if (screen === 'icons') {
      setView({ name: 'icons' });
      return true;
    }
    if (s.notFound) return false;
    const first = firstRunVersion(s);
    const v = s.versions.find((x) => x.id === version) ?? first ?? s.versions[0];
    if (screen === 'linkAll') {
      setView({ name: 'linkAll', back: { name: 'shell', versionId: v.id, section: 'version' } });
      return true;
    }
    if (screen === 'pick' || screen === 'review' || screen === 'accounts' || screen === 'copy') {
      setView({ name: 'firstRun', versionId: v.id, step: screen === 'review' ? 'accounts' : screen });
      return true;
    }
    if (screen === 'working' && first && v.id === first.id) {
      const p = await backend.proposeMain({ versionId: v.id });
      const d = await backend.versionDetail({ versionId: v.id });
      const probe = await backend.buildPlan({ versionId: v.id, kind: 'link', include: d.accounts.map((a) => a.id), link: st.link, main: p.accountId });
      const include = probe.accounts.filter((a) => a.leftOutReason === null).map((a) => a.accountId);
      const req = { versionId: v.id, kind: 'link' as const, include, link: st.link, main: p.accountId };
      start({ versionId: v.id, kind: 'link', plan: await backend.buildPlan(req), req, firstRun: true }, { name: 'firstRun', versionId: v.id });
      return true;
    }
    if (screen === 'working') {
      const d = await backend.versionDetail({ versionId: v.id });
      const c = summaryCard(d.version);
      if (c.primary) {
        await onCardAction(c.primary.action, d);
        return true;
      }
    }
    if (screen === 'manage') {
      const d = await backend.versionDetail({ versionId: v.id });
      await onCardAction('manage', d);
      return true;
    }
    if (screen === 'changeMain' || screen === 'changeMainConfirm') {
      setMainMissing(new URLSearchParams(window.location.search).get('scenario') === 'changeMainMissing');
      setView({ name: 'changeMain', versionId: v.id, preselect: account, step: screen === 'changeMainConfirm' ? 'confirm' : 'pick' });
      return true;
    }
    if (screen === 'history' || screen === 'undo') {
      setView({ name: 'shell', versionId: v.id, section: 'history', autoConfirm: screen === 'undo', historyFilter: version ? v.id : undefined });
      return true;
    }
    if (screen === 'unlinkAll') {
      setView({ name: 'shell', versionId: v.id, section: 'version', autoUnlink: 'all' });
      return true;
    }
    if (screen === 'unlink' && account) {
      setView({ name: 'shell', versionId: v.id, section: 'version', autoUnlink: account });
      return true;
    }
    if (screen === 'backups') {
      setView({ name: 'shell', versionId: v.id, section: 'backups' });
      return true;
    }
    if (screen === 'settings' || screen === 'safe') {
      setView({ name: 'shell', versionId: v.id, section: 'settings', autoOpen: screen === 'settings' ? undefined : screen });
      return true;
    }
    if (screen === 'details') {
      const d = await backend.versionDetail({ versionId: v.id });
      const pick = account ?? d.accounts.find((a) => a.reason || a.notes.length)?.id ?? d.accounts.find((a) => !a.isMain)?.id;
      setView({ name: 'shell', versionId: v.id, section: 'version', openAccount: pick });
      return true;
    }
    setView({ name: 'shell', versionId: v.id, section: 'version' });
    return true;
  };

  /** Start, or start again after a read was rejected. */
  const boot = async () => {
    try {
      const i = await backend.appInfo();
      setTextPlatform(i.platform);
      setInfo(i);
      if (i.runFromZip) return setView({ name: 'runFromZip' });
      const report = await backend.recoverPending();
      setAttention(report.attention ?? []);
      const st = await backend.getSettings();
      setSettingsState(st);
      const s = await backend.scan({ force: false });
      setScan(s);
      const b: Banner[] = [];
      if (i.preferencesReadOnly) b.push({ id: 'prefs', tone: 'warn', text: t.preferencesReadOnly(), dismissible: true });
      if (report.waitingForGame.length) {
        setBanners(b);
        return setView({ name: 'tidyWait', versionId: report.waitingForGame[0] });
      }
      const r = await recoveryBanner(report);
      if (r) b.unshift(r);
      setBanners(b);
      if (!(await applyDevJump(s, st))) route(s);
    } catch (e) {
      setView({ name: 'readFailed', error: toUiError(e) });
    }
  };

  // Start: app info, recovery before anything else, settings, then the scan.
  useEffect(() => {
    if (booted.current) return;
    booted.current = true;
    if (devParams().screen === 'icons') return;
    void Promise.resolve().then(boot);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Look again whenever the window regains focus, at most every 2 s (FLOW 6.3, MOTION 6).
  useEffect(() => {
    const onFocus = () => {
      if (Date.now() - lastFocusCheck.current < 2000) return;
      if (view.name !== 'shell' && view.name !== 'onlyOne') return;
      lastFocusCheck.current = Date.now();
      void refreshScan()
        .then((s) => {
          if (view.name === 'onlyOne' && s.versions.some((v) => v.playedAccountCount >= 2)) route(s);
        })
        // A quiet background check: a failure here leaves the screen as it was.
        .catch(() => undefined);
    };
    window.addEventListener('focus', onFocus);
    return () => window.removeEventListener('focus', onFocus);
  }, [view.name, refreshScan, route]);

  // Waiting to tidy up after an interruption: carries on by itself (FLOW 6.8).
  useEffect(() => {
    if (view.name !== 'tidyWait') return;
    const id = window.setInterval(async () => {
      const report = await backend.recoverPending().catch(() => null);
      if (!report) return;
      if (report.waitingForGame.length) return;
      window.clearInterval(id);
      const r = await recoveryBanner(report);
      if (r) setBanners((old) => [r, ...old]);
      route(await refreshScan());
    }, 1000);
    return () => window.clearInterval(id);
  }, [view.name, backend, recoveryBanner, refreshScan, route]);

  const ctx: AppCtx | null = useMemo(
    () => (info && settings && scan ? { backend, info, settings, setSettings, scan, refreshScan, now } : null),
    [backend, info, settings, setSettings, scan, refreshScan, now],
  );

  return (
    <BackendContext.Provider value={backend}>
      <MotionConfig reducedMotion="user">{renderTop()}</MotionConfig>
    </BackendContext.Provider>
  );

  function renderTop() {
    if (view.name === 'runFromZip') return <RunFromZip />;
    if (view.name === 'readFailed') {
      const error = view.error;
      // The standard blocked layout (POLISH 5.12.3): title, body, buttons in the footer.
      return (
        <FocusedLayout
          footer={
            <Footer
              companion={<CopyReportButton size="md" extra={errorReport(error)} />}
              main={
                <Button
                  variant="primary"
                  main
                  onClick={async () => {
                    setView({ name: 'loading' });
                    await boot();
                  }}
                >
                  {t.tryAgain}
                </Button>
              }
            />
          }
        >
          <ScreenTitle>{t.readFailed(t.readWhat.scan)}</ScreenTitle>
          <p className="mt-2 max-w-[60ch] text-lead text-ink-2">{t.readFailedBody}</p>
        </FocusedLayout>
      );
    }
    if (view.name === 'icons' && IconGallery)
      return (
        <Suspense fallback={null}>
          <IconGallery />
        </Suspense>
      );
    if (!ctx || view.name === 'loading') return <Starting />;
    // The version on screen, for its class colours (Classic Era's Shaman is pink).
    const vid =
      view.name === 'working' ? view.job.versionId : 'versionId' in view ? view.versionId : undefined;
    const code = ctx.scan.versions.find((v) => v.id === vid)?.code ?? 'wow';
    return (
      <AppContext.Provider value={ctx}>
        <VersionCodeContext.Provider value={code}>
          {renderView()}
          {resetAsk && (
            <ResetQuestion
              questions={resetAsk.questions}
              nameOf={resetAsk.nameOf}
              onCancel={() => setResetAsk(null)}
              onDone={(copy) => {
                const ask = resetAsk;
                setResetAsk(null);
                void ask.go(copy);
              }}
            />
          )}
        </VersionCodeContext.Provider>
      </AppContext.Provider>
    );
  }

  function renderView() {
    const s = ctx!.scan;
    switch (view.name) {
      case 'notFound':
        return <NotFound onFound={(r) => route(r)} />;
      case 'onlyOne':
        return <OnlyOne versionId={view.versionId} onFound={(r) => route(r)} />;
      case 'tidyWait': {
        const v = s.versions.find((x) => x.id === view.versionId);
        return <TidyWait label={v ? labelOf(v) : ''} />;
      }
      case 'firstRun': {
        const back = view.back;
        const recovered = banners.find((b) => b.id === 'recovered');
        return (
          <FirstRun
            key={`${view.versionId}-${view.scope?.join() ?? ''}-${view.previewOnly ? 'p' : ''}${view.planChanged ? 'c' : ''}`}
            versionId={view.versionId}
            initialStep={view.step}
            scope={view.scope}
            takeOver={view.takeOver}
            notice={recovered && !back ? { text: recovered.text, onDismiss: () => setBanners((b) => b.filter((x) => x.id !== 'recovered')) } : null}
            initialMain={view.main}
            openedAt={view.opened}
            onlyOf={back?.name === 'linkAll'}
            // A recorded main and another account picked: that is a change of main, its own flow, then back here.
            onChangeMain={(accountId) =>
              setView({ name: 'changeMain', versionId: view.versionId, preselect: accountId, step: 'confirm', back: view, after: { ...view, step: 'accounts', main: undefined, opened: view.opened ?? view.step ?? 'pick' } })
            }
            initialInclude={view.include}
            initialReplaceShared={view.replaceShared}
            previewOnly={view.previewOnly}
            planChanged={view.planChanged}
            rebuilt={view.rebuilt}
            onStart={(job) => start(job, view)}
            onLater={async () => goHome(await refreshScan(), view.versionId)}
            onCancel={back ? () => setView(back) : undefined}
          />
        );
      }
      case 'linkAll':
        return (
          <LinkAll
            memo={view.memo}
            onBack={() => setView(view.back)}
            onChangeMain={(versionId, memo) => setView({ name: 'changeMain', versionId, back: { ...view, memo }, after: { ...view, memo } })}
            onReview={(versionId, main, memo) => setView({ name: 'firstRun', versionId, step: 'accounts', main, back: { ...view, memo } })}
            onStart={(items, memo) => setView({ name: 'linkAllRun', items, back: { ...view, memo } })}
          />
        );
      case 'linkAllRun': {
        const first = view.items[0]?.versionId;
        const home: View = { name: 'shell', versionId: first ?? s.versions[0].id, section: 'version' };
        return (
          <LinkAllRun
            items={view.items}
            onDone={async () => goHome(await refreshScan().catch(() => s), first)}
            onUndo={(job) => start(job, { name: 'shell', versionId: job.versionId, section: 'version' })}
            onHistory={() => setView({ name: 'shell', versionId: home.versionId, section: 'history' })}
            onReview={(versionId, main) => setView({ name: 'firstRun', versionId, step: 'accounts', main, back: { name: 'shell', versionId, section: 'version' } })}
          />
        );
      }
      case 'working':
        return (
          <Working
            key={view.job.kind === 'undo' ? view.job.historyId + 'u' : view.job.plan.planId}
            job={view.job}
            onUndo={(job) => start(job, { name: 'shell', versionId: job.versionId, section: 'version' })}
            onNext={(versionId) => setView({ name: 'firstRun', versionId })}
            onCancelled={() => setView(view.back)}
            onPreviewOnly={() => {
              // The look-only build cannot change anything: back to where the button was, with a quiet note.
              const back = view.back;
              if (back.name === 'firstRun') {
                const job = view.job;
                setView({ ...back, step: 'copy', opened: back.opened ?? back.step ?? 'pick', ...carried(job), previewOnly: true });
              } else {
                setBanners((b) => [...b.filter((x) => x.id !== 'preview'), { id: 'preview', tone: 'info', text: t.previewOnly, dismissible: true }]);
                setView(back);
              }
            }}
            onPlanChanged={(rebuilt) => {
              // Never an error: nothing was done; show what will change now.
              const back = view.back;
              const job = view.job;
              if (back.name === 'firstRun') {
                setView({ ...back, step: 'copy', opened: back.opened ?? back.step ?? 'pick', ...carried(job), planChanged: true, previewOnly: false, rebuilt });
              } else if (job.kind !== 'undo') {
                // The one-press Update or Fix never retries: the review opens on what would change now,
                // for the same accounts, and waits for a fresh press of its main button.
                void refreshScan()
                  .catch(() => undefined)
                  .then(() => setView({ name: 'firstRun', versionId: job.versionId, step: 'copy', scope: jobAccounts(job), back, planChanged: true, rebuilt: rebuilt?.kind === 'link' ? rebuilt : undefined }));
              } else {
                setBanners((b) => [...b.filter((x) => x.id !== 'planChanged'), { id: 'planChanged', tone: 'info', text: t.planChangedHome, dismissible: true }]);
                void refreshScan()
                  .catch(() => undefined)
                  .then(() => setView(back));
              }
            }}
            onCheckAgain={() => {
              const back = view.back;
              const job = view.job;
              void refreshScan()
                .catch(() => undefined)
                .then(() =>
                  setView(back.name === 'firstRun' ? { ...back, step: 'accounts', opened: back.opened ?? back.step ?? 'pick', ...carried(job) } : back),
                );
            }}
            onHistory={() => setView({ name: 'shell', versionId: view.job.versionId, section: 'history' })}
            onUndoQuestions={(reopen) => setView({ name: 'shell', versionId: view.job.versionId, section: 'history', undoReopen: reopen })}
            // An account refused because something about it changed after the review: the review
            // again for that version, with that account on, as "Link WoW3" opens it from Details.
            onReviewAgain={(accountIds) => {
              const job = view.job;
              if (job.kind === 'undo') return;
              void refreshScan()
                .catch(() => undefined)
                .then(() =>
                  setView({
                    name: 'firstRun',
                    versionId: job.versionId,
                    step: 'accounts',
                    scope: accountIds,
                    main: job.req.main ?? undefined,
                    back: { name: 'shell', versionId: job.versionId, section: 'version' },
                  }),
                );
            }}
            onDone={async () => {
              const r = await refreshScan();
              if (view.after) setView(view.after);
              else goHome(r, view.job.versionId);
            }}
            // One version's flow opened from "Link all versions": its finished screen offers the way back for the others.
            onBackToAll={backToAll(view)}
          />
        );
      case 'changeMain':
        return (
          <ChangeMain
            versionId={view.versionId}
            preselect={view.preselect}
            initialStep={view.step}
            mainSettingsMissing={mainMissing}
            onStart={(job) => setView({ name: 'working', job, back: view, after: view.after })}
            onCancel={() => (view.back ? setView(view.back) : goHome(s, view.versionId))}
            onHistory={() => setView({ name: 'shell', versionId: view.versionId, section: 'history' })}
            onFixFirst={async () => {
              const req = { versionId: view.versionId, kind: 'repair' as const, include: [], link: ctx!.settings.link };
              // A rejection here is shown by Change main itself.
              start({ versionId: view.versionId, kind: 'repair', plan: await backend.buildPlan(req), req }, view);
            }}
          />
        );
      case 'shell': {
        // The open version went away: the first one shown, as `goHome` picks it, never a hidden or removed one (R7-4).
        const current = s.versions.find((v) => v.id === view.versionId) ?? railItems(shownVersions(s.versions))[0]?.version ?? s.versions[0];
        return (
          <Shell
            versionId={current.id}
            section={view.section}
            banners={banners}
            onDismissBanner={(id) => setBanners((b) => b.filter((x) => x.id !== id))}
            onSelectVersion={(id) => setView({ name: 'shell', versionId: id, section: 'version' })}
            onSection={(section) => setView({ name: 'shell', versionId: current.id, section })}
            // Only when two or more versions have something to link (the owner's decision 3).
            onLinkAll={offersLinkAll(s.versions, ctx!.settings.link) ? () => setView({ name: 'linkAll', back: view }) : undefined}
          >
            {/* History is one combined list: it does not change with the version selected in the rail. */}
            <div key={view.section === 'history' ? `history-${view.historyFilter ?? ''}` : `${view.section}-${current.id}`} className="section-in">
              {view.section === 'version' && (
                <VersionPage
                  versionId={current.id}
                  onAction={onCardAction}
                  openAccount={view.openAccount}
                  autoUnlink={view.autoUnlink}
                  banners={banners}
                  onDismissBanner={(id) => setBanners((b) => b.filter((x) => x.id !== id))}
                  // Start-up recovery's places carry no version id on the wire (`RecoveryReport.attention`),
                  // so the notice shows on the open page and asks with its version; a refusal is said (R7-1).
                  attention={attention}
                  onDismissAttention={() => setAttention([])}
                  onStart={(job) => start(job, { name: 'shell', versionId: current.id, section: 'version' })}
                  onHistory={() => setView({ name: 'shell', versionId: current.id, section: 'history', historyFilter: current.id })}
                />
              )}
              {view.section === 'history' && (
                <HistoryPage
                  initialFilter={view.historyFilter}
                  onUndo={(job) => start(job, { name: 'shell', versionId: job.versionId, section: 'history' })}
                  onChangeMain={(versionId: string) => setView({ name: 'changeMain', versionId })}
                  autoConfirm={view.autoConfirm}
                  reopen={view.undoReopen}
                />
              )}
              {view.section === 'settings' && (
                <SettingsPage autoOpen={view.autoOpen} />
              )}
              {view.section === 'backups' && <BackupsPage />}
            </div>
          </Shell>
        );
      }
      default:
        return null;
    }
  }
}

/** Screen 1: the mark and name at once; the line only if the scan takes over 600 ms (FLOW 6.3). */
function Starting() {
  const [slow, setSlow] = useState(false);
  const [shown, setShown] = useState(false);
  useEffect(() => {
    // The splash only when the scan takes a while (POLISH 6a): a fast start goes straight to the first screen.
    const a = window.setTimeout(() => setShown(true), 400);
    const b = window.setTimeout(() => setSlow(true), 600);
    return () => {
      window.clearTimeout(a);
      window.clearTimeout(b);
    };
  }, []);
  return (
    <div className={`flex h-full flex-col items-center justify-center gap-5 bg-canvas pb-10 transition-opacity duration-[var(--dur-base)] ${shown ? 'opacity-100' : 'opacity-0'}`}>
      <BigMark />
      <Wordmark className="text-[22px] tracking-[0.1em]" />
      <p role="status" className={`flex h-6 items-center gap-2.5 text-body text-ink-2 transition-opacity duration-200 ${slow ? 'opacity-100' : 'opacity-0'}`}>
        <Spinner size={16} className="text-ink-2" />
        {t.lookingForWow}
      </p>
    </div>
  );
}

function RunFromZip() {
  return (
    <FocusedLayout
      center
      footer={
        <Footer
          main={
            <Button variant="primary" main onClick={() => window.close()}>
              {t.close}
            </Button>
          }
        />
      }
    >
      <ScreenTitle>{t.runFromZip}</ScreenTitle>
      <p className="mt-3 max-w-[56ch] text-lead text-ink-2">{t.runFromZipHow}</p>
    </FocusedLayout>
  );
}

function TidyWait({ label }: { label: string }) {
  return (
    <FocusedLayout center>
      {/* No breathing dot (DIRECTION ruling 14): the title says what is happening. */}
      <ScreenTitle>{t.interruptedGameOpen(label)}</ScreenTitle>
    </FocusedLayout>
  );
}

function NotFound({ onFound }: { onFound: (s: ScanResult) => void }) {
  const { backend, refreshScan } = useApp();
  const [busy, setBusy] = useState<'find' | 'look' | null>(null);
  const [notWow, setNotWow] = useState(false);
  const [error, setError] = useState<UiError | null>(null);
  return (
    <FocusedLayout
      center
      footer={
        <Footer
          companion={
            <Button
              busy={busy === 'look'}
              onClick={async () => {
                setBusy('look');
                setError(null);
                try {
                  const r = await refreshScan();
                  if (!r.notFound) onFound(r);
                } catch (e) {
                  setError(toUiError(e));
                } finally {
                  setBusy(null);
                }
              }}
            >
              {t.lookAgain}
            </Button>
          }
          main={
            <Button
              variant="primary"
              main
              busy={busy === 'find'}
              onClick={async () => {
                setBusy('find');
                setError(null);
                try {
                  const r = await backend.pickFolder();
                  if (r.result === 'notWow') setNotWow(true);
                  if (r.result === 'root') onFound(await refreshScan());
                } catch (e) {
                  setError(toUiError(e));
                } finally {
                  setBusy(null);
                }
              }}
            >
              {t.findItMyself}
            </Button>
          }
        />
      }
    >
      {/* The standard blocked layout: no big mark (the header has it), title left (POLISH 5.12.1). */}
      <div>
        <ScreenTitle>{t.notFoundTitle()}</ScreenTitle>
        <p className="mt-2 max-w-[60ch] text-lead text-ink-2">{t.notFoundBody}</p>
        {notWow && (
          <InlineNote tone="warn" className="rise-in mt-4">
            {t.notWowFolder}
          </InlineNote>
        )}
        {error && <ActionNotice plain className="mt-5 text-left" error={error} onDismiss={() => setError(null)} />}
      </div>
    </FocusedLayout>
  );
}

/** Screen 1b (FLOW 6.3): WoW found, no version with two played accounts. */
function OnlyOne({ versionId, onFound }: { versionId: string; onFound: (s: ScanResult) => void }) {
  const { backend, refreshScan, now } = useApp();
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<UiError | null>(null);
  useEffect(() => {
    backend.versionDetail({ versionId }).then(setDetail, (e) => setError(toUiError(e)));
  }, [backend, versionId]);
  const one = detail?.accounts[0];
  return (
    <FocusedLayout
      center
      footer={
        <Footer
          main={
            <Button
              variant="primary"
              main
              busy={busy}
              onClick={async () => {
                setBusy(true);
                setError(null);
                try {
                  const r = await refreshScan();
                  if (r.versions.some((v) => v.playedAccountCount >= 2)) onFound(r);
                } catch (e) {
                  setError(toUiError(e));
                } finally {
                  setBusy(false);
                }
              }}
            >
              {t.lookAgain}
            </Button>
          }
        />
      }
    >
      {detail && (
        <>
          <VersionEyebrow code={detail.version.code} label={labelOf(detail.version)} />
          <ScreenTitle>{t.onlyOneTitle}</ScreenTitle>
          <p className="mt-3 text-lead text-ink-2">{t.onlyOneBody}</p>
          {error && <ActionNotice plain className="mt-5" error={error} onDismiss={() => setError(null)} />}
          {one && (
            <div className="mt-6 flex h-14 items-center rounded-card border border-line bg-surface px-4">
              <AccountRowText account={one} name={displayNames(detail.accounts).get(one.id) ?? one.licenceName} now={now()} />
            </div>
          )}
        </>
      )}
    </FocusedLayout>
  );
}
