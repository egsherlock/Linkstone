import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { FolderSearch, RefreshCw } from 'lucide-react';
import type { Backend } from './api/backend';
import type { AppInfo, RecoveryReport, ScanResult, Settings, VersionDetail, VersionSummary } from './api/types';
import { AppContext, useApp, type AppCtx } from './state/app';
import { FocusedLayout, ScreenTitle } from './components/Layout';
import { Button } from './components/Button';
import { Notice } from './components/Notice';
import { Spinner } from './components/Spinner';
import { FirstRun, type FirstRunStep } from './screens/FirstRun';
import { Working, type Job } from './screens/Working';
import { Shell, VersionPage, type Banner, type Section } from './screens/Home';
import { HistoryPage } from './screens/History';
import { SettingsPage } from './screens/Settings';
import { ChangeMain } from './screens/ChangeMain';
import { IconGallery } from './dev/IconGallery';
import { cardView, type CardAction } from './logic/card';
import { displayName } from './logic/format';
import { versionLabel } from './logic/versions';
import { setTextPlatform, t } from './text/en';

type View =
  | { name: 'loading' }
  | { name: 'runFromZip' }
  | { name: 'notFound'; picked?: 'notWow' }
  | { name: 'firstRun'; versionId: string; step?: FirstRunStep }
  | { name: 'working'; job: Job }
  | { name: 'changeMain'; versionId: string; preselect?: string }
  | { name: 'shell'; versionId: string; section: Section; openAccount?: string; autoConfirm?: boolean; autoOpen?: 'changeMain' | 'stopSharing' }
  | { name: 'icons' };

/** Dev-only deep links for screenshots: ?scenario=…&screen=…&version=…&account=… */
function devParams() {
  if (!import.meta.env.DEV) return {} as Record<string, string | undefined>;
  const p = new URLSearchParams(window.location.search);
  return { screen: p.get('screen') ?? undefined, version: p.get('version') ?? undefined, account: p.get('account') ?? undefined };
}

function isFirstRun(scan: ScanResult): VersionSummary | null {
  const playable = scan.versions.filter((v) => !v.oldInstall);
  const anySetUp = playable.some((v) => !['notSetUp', 'neverPlayed', 'onlyOneAccount'].includes(v.card.kind));
  if (anySetUp) return null;
  return playable.find((v) => v.card.kind === 'notSetUp') ?? null;
}

export function App({ backend, now = () => new Date() }: { backend: Backend; now?: () => Date }) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [settings, setSettingsState] = useState<Settings | null>(null);
  const [scan, setScan] = useState<ScanResult | null>(null);
  const [view, setView] = useState<View>({ name: 'loading' });
  const [showSpinner, setShowSpinner] = useState(false);
  const [banners, setBanners] = useState<Banner[]>([]);
  const [mainMissing, setMainMissing] = useState(false);
  const booted = useRef(false);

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

  const recoveryBanners = useCallback(
    async (report: RecoveryReport, s: ScanResult): Promise<Banner[]> => {
      const out: Banner[] = [];
      const nameIn = async (versionId: string, accountId: string) => {
        const d = await backend.versionDetail({ versionId }).catch(() => null);
        const a = d?.accounts.find((x) => x.id === accountId);
        return a ? displayName(a) : accountId;
      };
      for (const r of report.rolledBack) out.push({ id: `rb-${r.accountId}`, tone: 'info', text: t.interruptedPutBack(await nameIn(r.versionId, r.accountId)), dismissible: true });
      for (const r of report.finished) out.push({ id: `fi-${r.accountId}`, tone: 'info', text: t.interruptedFinished(await nameIn(r.versionId, r.accountId)), dismissible: true });
      for (const v of report.waitingForGame) {
        const code = s.versions.find((x) => x.id === v)?.code ?? 'wow';
        out.push({ id: `wait-${v}`, tone: 'wait', text: t.interruptedGameOpen(versionLabel(code)), dismissible: false });
      }
      return out;
    },
    [backend],
  );

  const goHome = useCallback((s: ScanResult, versionId?: string) => {
    const first = s.versions.find((v) => v.id === versionId) ?? s.versions[0];
    setView({ name: 'shell', versionId: first.id, section: 'version' });
  }, []);

  const route = useCallback(
    (s: ScanResult) => {
      if (s.notFound) {
        setView({ name: 'notFound' });
        return;
      }
      const first = isFirstRun(s);
      if (first) setView({ name: 'firstRun', versionId: first.id });
      else goHome(s);
    },
    [goHome],
  );


  /** Tidying up after an interruption waits for the game, then says what it did. */
  const pollRecovery = (s: ScanResult) => {
    const id = window.setInterval(async () => {
      const report = await backend.recoverPending();
      if (report.waitingForGame.length) return;
      window.clearInterval(id);
      const b = await recoveryBanners(report, s);
      setBanners((old) => [...old.filter((x) => !x.id.startsWith('wait-')), ...b]);
    }, 2000);
  };

  const startJob = (job: Job) => setView({ name: 'working', job });

  /** Dev-only deep links so every screen can be captured without clicking. */
  const applyDevJump = async (s: ScanResult): Promise<boolean> => {
    const { screen, version, account } = devParams();
    if (!screen && !version) return false;
    if (screen === 'icons') {
      setView({ name: 'icons' });
      return true;
    }
    if (s.notFound) return false;
    const v = s.versions.find((x) => x.id === version) ?? isFirstRun(s) ?? s.versions[0];
    const first = isFirstRun(s);
    if (first && (screen === 'pick' || screen === 'review' || screen === 'change' || screen === 'main')) {
      setView({ name: 'firstRun', versionId: first.id, step: screen as FirstRunStep });
      return true;
    }
    if (first && (screen === 'working' || screen === 'finished')) {
      const p = await backend.proposeMain({ versionId: first.id });
      await backend.setMain({ versionId: first.id, accountId: p.accountId, acceptWarning: true });
      const d = await backend.versionDetail({ versionId: first.id });
      const include = d.accounts.filter((a) => a.id !== p.accountId && a.include).map((a) => a.id);
      const req = { versionId: first.id, kind: 'share' as const, include, share: settings?.share ?? (await backend.getSettings()).share };
      startJob({ versionId: first.id, kind: 'share', plan: await backend.buildPlan(req), req });
      return true;
    }
    if (screen === 'working' || screen === 'finished') {
      const d = await backend.versionDetail({ versionId: v.id });
      const c = cardView(d.card, { versionLabel: '', nameOf: (x) => x });
      if (c.primary) {
        await onCardAction(c.primary.action, d);
        return true;
      }
    }
    if (screen === 'changeMain') {
      setMainMissing(new URLSearchParams(window.location.search).get('scenario') === 'changeMainMissing');
      setView({ name: 'changeMain', versionId: v.id, preselect: account });
      return true;
    }
    if (screen === 'history' || screen === 'undo') {
      setView({ name: 'shell', versionId: v.id, section: 'history', autoConfirm: screen === 'undo' });
      return true;
    }
    if (screen === 'settings' || screen === 'stopSharing' || screen === 'changeMainWarn') {
      setView({
        name: 'shell',
        versionId: v.id,
        section: 'settings',
        autoOpen: screen === 'stopSharing' ? 'stopSharing' : screen === 'changeMainWarn' ? 'changeMain' : undefined,
      });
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

  const onCardAction = async (action: CardAction, d: VersionDetail) => {
    const versionId = d.version.id;
    const share = settings?.share ?? (await backend.getSettings()).share;
    const run = async (kind: 'repair' | 'update' | 'share', include: string[]) => {
      const req = { versionId, kind, include, share };
      startJob({ versionId, kind, plan: await backend.buildPlan(req), req });
    };
    switch (action) {
      case 'repair':
        return run('repair', []);
      case 'update':
        return run('update', []);
      case 'shareNew':
        return run('share', d.card.kind === 'newLicence' ? [d.card.accountId] : []);
      case 'shareRest':
        return run(
          'share',
          d.accounts.filter((a) => !a.isMain && a.include && a.conditions.includes('notShared')).map((a) => a.id),
        );
      case 'notNow':
        if (d.card.kind === 'newLicence') await backend.setAccountPrefs({ versionId, accountId: d.card.accountId, include: false });
        else await backend.dismissQuestion({ versionId });
        await refreshScan();
        return;
      case 'setUp':
        setView({ name: 'firstRun', versionId });
        return;
      case 'copyReport':
        try {
          await navigator.clipboard.writeText(await backend.copyReport());
        } catch {
          // A plain browser may refuse the clipboard.
        }
        return;
    }
  };

  // Start: app info, recovery before anything else, settings, then the scan.
  useEffect(() => {
    if (booted.current) return;
    booted.current = true;
    const timer = window.setTimeout(() => setShowSpinner(true), 1000);
    void (async () => {
      const i = await backend.appInfo();
      setTextPlatform(i.platform);
      setInfo(i);
      if (i.runFromZip) {
        window.clearTimeout(timer);
        setView({ name: 'runFromZip' });
        return;
      }
      const report = await backend.recoverPending();
      const st = await backend.getSettings();
      setSettingsState(st);
      const s = await backend.scan({ force: false });
      window.clearTimeout(timer);
      setScan(s);
      const b = await recoveryBanners(report, s);
      if (i.preferencesReadOnly) b.push({ id: 'prefs', tone: 'warn', text: t.preferencesReadOnly(), dismissible: true });
      setBanners(b);
      if (report.waitingForGame.length) pollRecovery(s);
      if (!(await applyDevJump(s))) route(s);
    })();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const ctx: AppCtx | null = useMemo(
    () => (info && settings && scan ? { backend, info, settings, setSettings, scan, refreshScan, now } : null),
    [backend, info, settings, setSettings, scan, refreshScan, now],
  );

  if (view.name === 'runFromZip') {
    return (
      <FocusedLayout>
        <div className="pt-16">
          <ScreenTitle>{t.runFromZip}</ScreenTitle>
        </div>
      </FocusedLayout>
    );
  }

  if (view.name === 'icons') return <IconGallery />;

  if (!ctx || view.name === 'loading') {
    return (
      <div className="flex h-full items-center justify-center bg-canvas">
        {showSpinner && (
          <p role="status" className="fade-in flex items-center gap-3 text-[15px] text-ink-2">
            <Spinner size={18} className="text-gold" />
            {t.findingWow}
          </p>
        )}
      </div>
    );
  }

  return <AppContext.Provider value={ctx}>{renderView()}</AppContext.Provider>;

  function renderView() {
    const s = ctx!.scan;
    switch (view.name) {
      case 'notFound':
        return <NotFound onFound={(r) => route(r)} />;
      case 'firstRun': {
        const others = s.versions.filter((v) => v.id !== view.versionId && !v.oldInstall && v.card.kind === 'notSetUp').map((v) => v.code);
        return (
          <FirstRun
            key={view.versionId}
            versionId={view.versionId}
            laterVersions={others}
            initialStep={view.step}
            onStart={startJob}
            onChangeMain={async (newMain) => {
              const p = await backend.proposeMain({ versionId: view.versionId });
              await backend.setMain({ versionId: view.versionId, accountId: p.accountId, acceptWarning: true });
              setView({ name: 'changeMain', versionId: view.versionId, preselect: newMain });
            }}
          />
        );
      }
      case 'working':
        return (
          <Working
            key={view.job.kind === 'undo' ? view.job.historyId + 'u' : view.job.plan.planId}
            job={view.job}
            onUndo={startJob}
            onDone={async () => {
              const r = await refreshScan();
              goHome(r, view.job.versionId);
            }}
          />
        );
      case 'changeMain':
        return (
          <ChangeMain
            versionId={view.versionId}
            preselect={view.preselect}
            mainSettingsMissing={mainMissing}
            onStart={startJob}
            onCancel={() => goHome(s, view.versionId)}
            onHistory={() => setView({ name: 'shell', versionId: view.versionId, section: 'history' })}
          />
        );
      case 'shell': {
        const current = s.versions.find((v) => v.id === view.versionId) ?? s.versions[0];
        const canChange = !['lookOnly', 'notSetUp', 'neverPlayed', 'onlyOneAccount', 'settingsReset'].includes(current.card.kind);
        return (
          <Shell
            versionId={current.id}
            section={view.section}
            banners={banners}
            onDismissBanner={(id) => setBanners((b) => b.filter((x) => x.id !== id))}
            onSelectVersion={(id) => setView({ name: 'shell', versionId: id, section: 'version' })}
            onSection={(section) => setView({ name: 'shell', versionId: current.id, section })}
          >
            {view.section === 'version' && (
              <VersionPage key={current.id} versionId={current.id} onAction={onCardAction} openAccount={view.openAccount} />
            )}
            {view.section === 'history' && (
              <HistoryPage key={current.id} versionId={current.id} code={current.code} onUndo={startJob} autoConfirm={view.autoConfirm} />
            )}
            {view.section === 'settings' && (
              <SettingsPage
                key={current.id}
                versionId={current.id}
                code={current.code}
                canChange={canChange}
                autoOpen={view.autoOpen}
                onStart={startJob}
                onChangeMain={() => {
                  setMainMissing(new URLSearchParams(window.location.search).get('scenario') === 'changeMainMissing');
                  setView({ name: 'changeMain', versionId: current.id });
                }}
              />
            )}
          </Shell>
        );
      }
      default:
        return null;
    }
  }
}

function NotFound({ onFound }: { onFound: (s: ScanResult) => void }) {
  const { backend, refreshScan } = useApp();
  const [busy, setBusy] = useState<'find' | 'look' | null>(null);
  const [notWow, setNotWow] = useState(false);
  return (
    <FocusedLayout
      footer={
        <>
          <Button
            variant="primary"
            busy={busy === 'find'}
            icon={<FolderSearch size={16} />}
            onClick={async () => {
              setBusy('find');
              const r = await backend.pickFolder();
              setBusy(null);
              if (r.result === 'notWow') setNotWow(true);
              if (r.result === 'root') onFound(await refreshScan());
            }}
          >
            {t.findItMyself}
          </Button>
          <Button
            busy={busy === 'look'}
            icon={<RefreshCw size={16} />}
            onClick={async () => {
              setBusy('look');
              const r = await refreshScan();
              setBusy(null);
              if (!r.notFound) onFound(r);
            }}
          >
            {t.lookAgain}
          </Button>
        </>
      }
    >
      <div className="pt-10">
        <ScreenTitle>{t.notFound()}</ScreenTitle>
        {notWow && (
          <Notice tone="warn" live className="mt-5">
            {t.notWowFolder}
          </Notice>
        )}
      </div>
    </FocusedLayout>
  );
}
