import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';
import { motion } from 'motion/react';
import { Archive, Check, ChevronRight, Layers, CircleAlert, CircleDashed, History as HistoryIcon, Info, OctagonAlert, Settings as SettingsIcon } from 'lucide-react';
import type { AccountView, Attention, UiError, VersionDetail, VersionSummary } from '../api/types';
import { AttentionNotice } from '../components/AttentionNotice';
import { ActionNotice, ReadFailed } from '../components/Failure';
import { toUiError } from '../logic/failure';
import { useSavePreference } from '../logic/useSavePreference';
import { useApp } from '../state/app';
import { AppMark } from '../components/AppMark';
import { Button, TextButton } from '../components/Button';
import { InfoCard } from '../components/Notice';
import { StatusDot, StatusLabel } from '../components/Status';
import { VersionIcon } from '../components/VersionIcon';
import { AccountRowText } from '../components/Account';
import { CopyReportButton } from '../components/CopyReport';
import { Expander } from '../components/Expander';
import { Spinner } from '../components/Spinner';
import { summaryCard, type CardAction } from '../logic/card';
import { displayNames, isEmptyAccount } from '../logic/accounts';
import { beyondAddons, thingsText } from '../logic/loses';
import { groupAccounts } from '../logic/groups';
import { accountStatus, linkedOnDisk, versionDot, versionState, type Tone } from '../logic/status';
import { UnlinkDialog } from './Unlink';
import type { Job } from './jobs';
import { checkedWords } from '../logic/time';
import { labelOf, railItems } from '../logic/versions';
import { reasonText, t } from '../text/en';
import { tr } from '../ui/motion';
import { Details } from './Details';

export type Section = 'version' | 'backups' | 'history' | 'settings';

/** Card actions that run a change on game files: the look-only build answers them with its note. */
const CHANGES_GAME = new Set<CardAction>(['repair', 'update', 'manage']);

export interface Banner {
  id: string;
  tone: 'info' | 'warn' | 'wait';
  text: string;
  dismissible: boolean;
}


/** Rail plus main pane, shared by Home, Backups, History and Settings. */
export function Shell({
  versionId,
  section,
  onSelectVersion,
  onSection,
  banners,
  onDismissBanner,
  onLinkAll,
  children,
}: {
  versionId: string;
  section: Section;
  onSelectVersion: (id: string) => void;
  onSection: (s: Section) => void;
  /** "Link all versions" under the version list, when two or more versions have something to link. */
  onLinkAll?: () => void;
  banners: Banner[];
  onDismissBanner: (id: string) => void;
  children: ReactNode;
}) {
  const { scan, settings, setSettings, refreshScan } = useApp();
  const showRail = scan.versions.length > 1;
  // The rail's old installs: shown or hidden there and then, the same way Settings' switch does it.
  const { save, error, setError } = useSavePreference();
  const shownOld = settings.showHiddenVersions ? scan.versions.filter((v) => v.oldInstall).length : 0;
  const setShowHidden = (on: boolean) =>
    void save(async () => {
      await setSettings({ ...settings, showHiddenVersions: on });
      await refreshScan();
    });
  return (
    <div className="flex h-full bg-canvas">
      {showRail && (
        <Rail
          versions={scan.versions}
          hidden={settings.showHiddenVersions ? 0 : scan.hiddenOldInstalls}
          shownOld={shownOld}
          onShowHidden={setShowHidden}
          current={versionId}
          section={section}
          onSelect={onSelectVersion}
          onSection={onSection}
          onLinkAll={onLinkAll}
        />
      )}
      <main className="flex min-w-0 flex-1 flex-col">
        {!showRail && (
          <div className="flex h-14 shrink-0 items-center justify-between px-8 max-[940px]:px-6">
            <button type="button" className="press rounded-sm" onClick={() => onSection('version')} aria-label={labelOf(scan.versions[0])}>
              <AppMark />
            </button>
            <nav className="flex items-center gap-1">
              <TopLink active={section === 'backups'} icon={<Archive size={16} />} onClick={() => onSection('backups')}>
                {t.backups}
              </TopLink>
              <TopLink active={section === 'history'} icon={<HistoryIcon size={16} />} onClick={() => onSection('history')}>
                {t.history}
              </TopLink>
              <TopLink active={section === 'settings'} icon={<SettingsIcon size={16} />} onClick={() => onSection('settings')}>
                {t.settings}
              </TopLink>
            </nav>
          </div>
        )}
        {/* The scrollbar's room is kept whether a page scrolls or not, so a long page (Settings) never moves sideways as it opens. */}
        <div className="min-h-0 flex-1 overflow-y-auto [scrollbar-gutter:stable]" data-scroll-body>
          <div className={`mx-auto w-full max-w-[760px] px-8 pb-10 max-[940px]:px-6 ${showRail ? 'pt-7' : 'pt-2'}`}>
            {error && <ActionNotice plain className="mb-6" error={error} onDismiss={() => setError(null)} />}
            {/* On a version's page the notices sit under its title (POLISH 4.14); elsewhere, here. */}
            {section !== 'version' && banners[0] && (
              <InfoCard
                className="mb-6"
                actions={
                  banners[0].dismissible ? (
                    <Button size="sm" variant="quiet" onClick={() => onDismissBanner(banners[0].id)}>
                      {t.gotIt}
                    </Button>
                  ) : undefined
                }
              >
                {banners[0].text}
              </InfoCard>
            )}
            {children}
          </div>
        </div>
      </main>
    </div>
  );
}

function TopLink({ active, icon, children, onClick }: { active: boolean; icon: ReactNode; children: ReactNode; onClick: () => void }) {
  return (
    <button
      type="button"
      aria-current={active ? 'page' : undefined}
      onClick={onClick}
      className={`press flex h-8 items-center gap-2 rounded-control px-3 text-small ${active ? 'bg-raised text-ink' : 'text-ink-2 hover:bg-hover hover:text-ink'}`}
    >
      <span aria-hidden="true">{icon}</span>
      {children}
    </button>
  );
}

function Rail({
  versions,
  hidden,
  shownOld,
  onShowHidden,
  current,
  section,
  onSelect,
  onSection,
  onLinkAll,
}: {
  versions: VersionSummary[];
  /** Old installs hidden from the list. */
  hidden: number;
  /** Old installs in the list because they were shown. */
  shownOld: number;
  onShowHidden: (on: boolean) => void;
  current: string;
  section: Section;
  onSelect: (id: string) => void;
  onSection: (s: Section) => void;
  onLinkAll?: () => void;
}) {
  const items = railItems(versions);
  const pill = <motion.span layoutId="rail-selection" transition={tr.move} className="absolute inset-0 -z-10 rounded-control bg-raised" />;
  const item = (active: boolean) =>
    `press relative isolate flex w-full items-center gap-3 rounded-control px-2.5 text-left ${NARROW_ITEM} ${active ? 'text-ink' : 'text-ink-2 hover:bg-hover hover:text-ink'}`;
  return (
    // Below 700 px of content width (a small window with larger text) the rail folds to its icons;
    // each name moves to the tooltip and stays the button's accessible name (POLISH 2.13).
    <nav aria-label={t.versions} className="flex w-[260px] shrink-0 flex-col border-r border-line bg-rail max-[940px]:w-[236px] max-[700px]:w-[64px]">
      <div className="flex h-14 shrink-0 items-center px-5 max-[700px]:justify-center max-[700px]:px-0">
        <AppMark nameClass="max-[700px]:hidden" />
      </div>
      <ul className="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto px-2.5 pt-3">
        {items.map(({ version: v, child }) => {
          const active = section === 'version' && v.id === current;
          const card = summaryCard(v);
          const dot = versionDot(v, card.tone);
          // A shown old install beside the version of the same name: named as what it is.
          const name = v.oldInstall ? t.oldInstallName(labelOf(v)) : labelOf(v);
          return (
            <li key={v.id} className={child ? 'pl-4 max-[700px]:pl-0' : ''}>
              <button
                type="button"
                aria-current={active ? 'page' : undefined}
                onClick={() => onSelect(v.id)}
                className={`${item(active)} group min-h-[44px] py-[7px]`}
                title={dot ? t.railNeeds(name, card.sentence) : name}
              >
                {active && pill}
                <VersionIcon code={v.code} size={child ? 20 : 24} />
                {/* Long names wrap to a second line under themselves, never under the icon (FLOW 3.1). */}
                <span className={`min-w-0 flex-1 leading-[18px] font-medium max-[700px]:sr-only ${child ? 'text-small' : 'text-body'}`}>{name}</span>
                <span className="flex w-2 shrink-0 justify-center max-[700px]:absolute max-[700px]:top-1.5 max-[700px]:right-1.5">
                  <StatusDot dot={dot} />
                </span>
                {dot && <span className="sr-only">{card.sentence}</span>}
              </button>
            </li>
          );
        })}
        {/* One quiet way to the review for every version, under the list it covers (the owner's decision 3). */}
        {onLinkAll && (
          <li className="mt-1.5">
            <button type="button" onClick={onLinkAll} title={t.linkAllVersions} className={`${item(false)} min-h-9 py-1.5 text-small`}>
              <Layers size={16} strokeWidth={1.75} className="shrink-0" aria-hidden="true" />
              <span className="max-[700px]:sr-only">{t.linkAllVersions}</span>
            </button>
          </li>
        )}
        {/* Old installs, where the versions are: shown there and then, and hidden again from the same place. */}
        {(hidden > 0 || shownOld > 0) && (
          <li className="mt-1.5 px-2.5 py-1 text-caption text-ink-3 max-[700px]:hidden">
            {hidden > 0 ? (
              <span className="flex flex-wrap items-baseline gap-x-2">
                <span>{t.oldInstallsHidden(hidden)}</span>
                <TextButton className="text-caption" aria-label={t.showOldInstalls(hidden)} onClick={() => onShowHidden(true)}>
                  {t.show}
                </TextButton>
              </span>
            ) : (
              <TextButton className="text-caption" onClick={() => onShowHidden(false)}>
                {t.hideOldInstalls(shownOld)}
              </TextButton>
            )}
          </li>
        )}
      </ul>
      <div className="flex shrink-0 flex-col gap-0.5 border-t border-line px-2.5 py-2.5">
        {pages.map(({ s, label, Icon }) => (
          <button key={s} type="button" aria-current={section === s ? 'page' : undefined} onClick={() => onSection(s)} title={label} className={`${item(section === s)} min-h-9 py-1.5`}>
            {section === s && pill}
            <Icon size={16} strokeWidth={1.75} aria-hidden="true" />
            <span className="text-body max-[700px]:sr-only">{label}</span>
          </button>
        ))}
      </div>
    </nav>
  );
}

/** The pages under the versions, in the rail's order: the same whichever version was open. */
const pages = [
  { s: 'backups', label: t.backups, Icon: Archive },
  { s: 'history', label: t.history, Icon: HistoryIcon },
  { s: 'settings', label: t.settings, Icon: SettingsIcon },
] as const;

/** A rail item when the rail is folded to icons. */
const NARROW_ITEM = 'max-[700px]:justify-center max-[700px]:px-0';

const toneIcon: Record<Tone, ReactNode> = {
  linked: <Check size={18} strokeWidth={2.25} className="text-ink-2" />,
  attention: <CircleAlert size={18} className="text-warn" />,
  problem: <OctagonAlert size={18} className="text-bad" />,
  idle: <CircleDashed size={18} className="text-ink-3" />,
  info: <Info size={18} className="text-ink-2" />,
};

const toneBorder: Record<Tone, string> = {
  linked: 'border-line',
  attention: 'border-warn/30',
  problem: 'border-bad/35',
  idle: 'border-line',
  info: 'border-line',
};

/** One list group: rows divided by lines (POLISH 4.9). */
function AccountList({ accounts, render }: { accounts: AccountView[]; render: (a: AccountView) => ReactNode }) {
  return (
    <ul className="overflow-hidden rounded-card border border-line">
      {accounts.map((a, i) => (
        <li key={a.id} className={i > 0 ? 'border-t border-line' : ''}>
          {render(a)}
        </li>
      ))}
    </ul>
  );
}

export function VersionPage({
  versionId,
  onAction,
  openAccount,
  attention = [],
  onDismissAttention,
  onStart,
  onHistory,
  autoUnlink,
  banners = [],
  onDismissBanner,
}: {
  /** App-level notices: shown under the title, after any action card, one at a time (POLISH 4.14). */
  banners?: Banner[];
  onDismissBanner?: (id: string) => void;
  /** Runs an unlink (or the undo behind "put back what it had before linking"). */
  onStart: (job: Job) => void;
  /** "History for Retail": the combined History with this version's filter chosen. */
  onHistory: () => void;
  /** Dev only: open the unlink dialog on arrival, for one account's id or 'all'. */
  autoUnlink?: string;
  /** What start-up recovery found that matched nothing. */
  attention?: Attention[];
  onDismissAttention?: () => void;
  versionId: string;
  onAction: (action: CardAction, detail: VersionDetail, accountId?: string) => Promise<void> | void;
  /** Dev only: open this account's Details on arrival. */
  openAccount?: string;
}) {
  const { backend, scan, refreshScan, now, info, settings } = useApp();
  const lookOnly = !!info.lookOnly;
  const [previewSeen, setPreviewSeen] = useState(false);
  const [noticeKey, setNoticeKey] = useState(0);
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [open, setOpen] = useState<string | null>(openAccount ?? null);
  const [busy, setBusy] = useState<CardAction | null>(null);
  const [checking, setChecking] = useState(false);
  // The unlink dialog: one account's id, 'pick' to choose one first, or 'all'.
  const [unlinking, setUnlinking] = useState<string | null>(autoUnlink ?? null);

  const [readError, setReadError] = useState<UiError | null>(null);
  const [actionError, setActionError] = useState<UiError | null>(null);
  const load = useCallback(
    () =>
      backend.versionDetail({ versionId }).then(
        (d) => {
          setReadError(null);
          setDetail(d);
        },
        (e) => setReadError(toUiError(e)),
      ),
    [backend, versionId],
  );
  useEffect(() => {
    void load();
  }, [load, scan]);
  const names = useMemo(() => displayNames(detail?.accounts ?? []), [detail]);

  if (readError && (!detail || detail.version.id !== versionId)) {
    const summary = scan.versions.find((x) => x.id === versionId);
    return (
      <div className="fade-in">
        {summary && (
          <header className="flex items-center gap-4">
            <VersionIcon code={summary.code} size={40} />
            <h1 className="text-display leading-tight font-semibold tracking-[-0.012em] text-ink">{labelOf(summary)}</h1>
          </header>
        )}
        <ReadFailed className="mt-5" what={t.readWhat.version} error={readError} onRetry={load} />
      </div>
    );
  }
  if (!detail || detail.version.id !== versionId) return <div className="h-[200px]" />;
  const v = detail.version;
  const nameOf = (id: string) => names.get(id) ?? id;
  const linkedOthers = detail.accounts.filter((a) => !a.isMain && linkedOnDisk(a)).length;
  const card = summaryCard(v, nameOf, detail.card.kind === 'linked' ? checkedWords(detail.card.checkedAt, now()) : undefined, {
    mainName: detail.main ? nameOf(detail.main) : undefined,
    // Only when there is a main: the count comes from the rows, so the card can never be rosier than they are.
    linkedOthers: detail.main ? linkedOthers : undefined,
  });
  const state = versionState(detail.card, detail.main);
  const statusOf = (a: AccountView) => accountStatus(a, state);
  const opened = detail.accounts.find((a) => a.id === open) ?? null;
  // A short plain headline; anything after its first sentence goes under it in normal weight.
  const split = card.detail ? null : splitHeadline(card.sentence);
  const head = split ? split.head : card.sentence;
  const rest = split ? split.rest : card.detail;

  const act = async (action: CardAction, accountId?: string) => {
    setActionError(null);
    if (action === 'checkAgain') {
      setChecking(true);
      const started = Date.now();
      try {
        await refreshScan();
      } catch (e) {
        setReadError(toUiError(e));
      }
      await load();
      // "Checking…" only shows if the check runs past 400 ms (MOTION.md 5).
      window.setTimeout(() => setChecking(false), Math.max(0, 400 - (Date.now() - started)));
      return;
    }
    if (lookOnly && CHANGES_GAME.has(action)) {
      // The look-only build: the button answers with the quiet note, without opening a run that could only say "not yet".
      setOpen(null);
      setPreviewSeen(false);
      setActionError({ code: 'notAvailableYet' });
      setNoticeKey((k) => k + 1);
      return;
    }
    setBusy(action);
    try {
      await onAction(action, detail, accountId);
    } catch (e) {
      // Shown under the version card; a panel that asked for it closes so the answer is seen.
      setOpen(null);
      setActionError(toUiError(e));
    } finally {
      setBusy(null);
    }
  };

  // Three parts (FLOW 7.2), in licence order, never re-sorted by status (DIRECTION ruling 3).
  const main = detail.accounts.filter((a) => a.isMain);
  // What is on disk decides the part, never the Link switch alone (IMPROVEMENTS 1.1).
  const isLinkedPart = (a: AccountView) => !a.isMain && detail.main !== null && (linkedOnDisk(a) || (a.include && !a.unlinkedByChoice && !a.conditions.includes('notLinked')));
  const lookOnlyVersion = detail.card.kind === 'lookOnly';
  const linked = detail.accounts.filter(isLinkedPart);
  const notLinked = detail.accounts.filter((a) => !a.isMain && !isLinkedPart(a));
  const needsUser = notLinked.some((a) => !a.unlinkedByChoice && (a.isNew || (detail.card.kind === 'accountQuestion' && detail.card.accountId === a.id) || (a.include && detail.main !== null)));
  const row = (a: AccountView) => (
    <AccountRow
      account={a}
      name={nameOf(a.id)}
      status={statusOf(a)}
      // Before a main is chosen every row would say "Not linked", which the line above already says once.
      quietStatus={detail.main === null && statusOf(a) === 'notLinked'}
      active={open === a.id}
      onOpen={() => setOpen(a.id)}
    />
  );
  // A box means something to do (POLISH 5.5.1, 4.9): a healthy or idle version with nothing to press
  // reads as one line under its title.
  const quietCard = !card.primary && !card.secondary && !card.how && (card.tone === 'linked' || card.tone === 'idle' || card.tone === 'info');
  const canChangeMain = !!detail.main && !lookOnlyVersion && !lookOnly;
  const linkedAccounts = detail.accounts.filter((a) => !a.isMain && linkedOnDisk(a));
  // At most one info card under the title; the newest wins (POLISH 4.14).
  const infoCard: ReactNode = actionError ? (
    <ActionNotice key={noticeKey} error={actionError} version={labelOf(v)} onDismiss={() => setActionError(null)} onHistory={() => onAction('history', detail)} />
  ) : lookOnly && !previewSeen && card.primary && CHANGES_GAME.has(card.primary.action) ? (
    // The look-only build: the change button is absent (nothing that cannot work looks pressable); this says why.
    <ActionNotice error={{ code: 'notAvailableYet' }} onDismiss={() => setPreviewSeen(true)} />
  ) : detail.showFoundLinkedNote && detail.main ? (
    <InfoCard
      actions={
        <>
          {/* Another tool linked only the addon settings: the review can bring the rest into line (IMPROVEMENTS 1.8). */}
          <Button size="sm" onClick={() => void act('reviewLinked')}>
            {t.reviewLinked}
          </Button>
          <Button
            size="sm"
            variant="quiet"
            onClick={async () => {
              await backend.dismissFoundLinked({ versionId }).catch(() => undefined);
              await load();
            }}
          >
            {t.gotIt}
          </Button>
        </>
      }
    >
      {/* What else the copy switches bring, beyond the addon settings these accounts already use. */}
      {t.foundLinkedShort(beyondAddons(settings.link).length ? thingsText(beyondAddons(settings.link)) : null)}
    </InfoCard>
  ) : banners[0] ? (
    <InfoCard actions={banners[0].dismissible ? <Button size="sm" variant="quiet" onClick={() => onDismissBanner?.(banners[0].id)}>{t.gotIt}</Button> : undefined}>
      {banners[0].text}
    </InfoCard>
  ) : null;

  return (
    <div className="fade-in">
      <header className="flex items-center gap-3">
        <VersionIcon code={v.code} size={32} />
        <h1 id="version-title" className="text-display font-semibold tracking-[-0.012em] text-ink">
          {labelOf(v)}
        </h1>
      </header>

      {quietCard && (
        // The healthy summary: one line, no box (POLISH 5.5.1).
        <p role="status" className="mt-2 flex flex-wrap items-center gap-x-2 text-body text-ink-2">
          <span className="text-ink">{head}</span>
          {rest && <span>{rest}</span>}
          {card.meta && (
            <>
              <span className="text-ink-3" aria-hidden="true">
                ·
              </span>
              {checking ? (
                <span className="fade-in inline-flex items-center gap-1.5">
                  <Spinner size={12} />
                  {t.checking}
                </span>
              ) : (
                <span>{card.meta}</span>
              )}
            </>
          )}
          {card.checkAgain && !checking && (
            <>
              <span className="text-ink-3" aria-hidden="true">
                ·
              </span>
              <TextButton onClick={() => void act('checkAgain')}>{t.checkAgain}</TextButton>
            </>
          )}
        </p>
      )}

      {/* Under the title, in one order: the action card, what Linkstone found, then at most one info card. */}
      <div className="mt-6 flex flex-col gap-3 empty:hidden">
        {!quietCard && (
          <section aria-labelledby="version-title" className={`rounded-card border bg-surface px-5 py-4 ${toneBorder[card.tone]}`}>
            <div className="flex min-w-0 items-start gap-3">
              <span className="shrink-0 pt-[3px]" aria-hidden="true">
                {toneIcon[card.tone]}
              </span>
              <div className="min-w-0 flex-1" role="status">
                <p className="text-title font-semibold text-ink">{head}</p>
                {rest && <p className="mt-1 max-w-[64ch] text-body text-ink-2">{rest}</p>}
                {card.meta && <p className="mt-1 max-w-[64ch] text-body text-ink-2">{card.meta}</p>}
                {card.how && <p className="mt-2 max-w-[64ch] text-small text-ink-2">{card.how}</p>}
                {/* Update and Fix run in one press: say what the press does, and that it is backed up. */}
                {card.does && !lookOnly && <p className="mt-2 max-w-[64ch] text-small text-ink-2">{card.does}</p>}
              </div>
            </div>
            {(card.secondary || (card.primary && !(lookOnly && CHANGES_GAME.has(card.primary.action)))) && (
              // Actions always bottom right, in their own row (POLISH 4.9).
              <div className="mt-4 flex items-center justify-end gap-2">
                {card.secondary &&
                  (card.secondary.action === 'copyReport' ? (
                    <CopyReportButton size="md" />
                  ) : (
                    <Button busy={busy === card.secondary.action} onClick={() => void act(card.secondary!.action)}>
                      {card.secondary.label}
                    </Button>
                  ))}
                {card.primary &&
                  (card.primary.action === 'copyReport' ? (
                    <CopyReportButton size="md" variant="primary" />
                  ) : lookOnly && CHANGES_GAME.has(card.primary.action) ? null : (
                    <Button variant="primary" busy={busy === card.primary.action} onClick={() => void act(card.primary!.action)}>
                      {card.primary.label}
                    </Button>
                  ))}
              </div>
            )}
          </section>
        )}
        {attention.length > 0 && <AttentionNotice items={attention} versionId={versionId} nameOf={(id) => names.get(id) ?? ''} onDismiss={onDismissAttention} />}
        {readError && <ReadFailed quiet what={t.readWhat.version} error={readError} onRetry={load} />}
        {infoCard}
      </div>

      {detail.accounts.length > 0 && (
        <div className="mt-8 flex flex-col gap-8">
          {main.length > 0 && (
            <section aria-label={t.sectionMain}>
              <div className="mb-2 flex items-baseline justify-between">
                <h2 className="text-small font-medium text-ink-2">{t.sectionMain}</h2>
                {/* Change main where the main is (POLISH 8.3). */}
                {canChangeMain && <TextButton onClick={() => void act('changeMain')}>{t.changeShort}</TextButton>}
              </div>
              <AccountList accounts={main} render={row} />
            </section>
          )}
          {linked.length > 0 && <AccountSections label={t.sectionLinked} accounts={linked} render={row} />}
          {notLinked.length > 0 &&
            (detail.main === null ? (
              <AccountSections label={t.sectionAccounts} accounts={notLinked} render={row} />
            ) : (
              <Expander key={versionId} label={t.sectionNotLinked(notLinked.length)} defaultOpen={needsUser}>
                <div className="pt-2">
                  <AccountSections accounts={notLinked} render={row} />
                </div>
              </Expander>
            ))}
        </div>
      )}

      {/* Unlinking lives with the version, found by its word (POLISH 8.1): two quiet rows, never red. */}
      {detail.main && linkedOthers > 0 && !lookOnlyVersion && !lookOnly && (
        <section aria-labelledby="unlink-heading" className="mt-8">
          <h2 id="unlink-heading" className="mb-2 text-small font-medium text-ink-2">
            {t.unlinkHeading}
          </h2>
          <ul className="overflow-hidden rounded-card border border-line bg-surface">
            <li>
              <QuietRow label={t.unlinkOne} hint={t.unlinkOneHint} onClick={() => setUnlinking(linkedAccounts.length === 1 ? linkedAccounts[0].id : 'pick')} />
            </li>
            <li className="border-t border-line">
              <QuietRow label={t.unlinkAll} hint={t.unlinkAllHint(labelOf(v))} onClick={() => setUnlinking('all')} />
            </li>
          </ul>
        </section>
      )}

      <p className="mt-6">
        <TextButton onClick={onHistory}>{t.historyFor(labelOf(v))}</TextButton>
      </p>

      {unlinking && (
        <UnlinkDialog
          detail={detail}
          accountId={unlinking === 'all' || unlinking === 'pick' ? undefined : unlinking}
          choose={unlinking === 'pick'}
          nameOf={nameOf}
          onClose={() => setUnlinking(null)}
          onStart={(job) => {
            setUnlinking(null);
            setOpen(null);
            onStart(job);
          }}
        />
      )}

      {opened && (
        <Details
          key={opened.id}
          account={opened}
          name={nameOf(opened.id)}
          status={statusOf(opened)}
          detail={detail}
          onAction={(action) => act(action, opened.id)}
          onUnlink={() => setUnlinking(opened.id)}
          onLink={() => void act('linkOne', opened.id)}
          onChangeMain={canChangeMain ? () => void act('changeMain') : undefined}
          onClose={() => setOpen(null)}
          onChanged={async () => {
            await refreshScan();
          }}
        />
      )}
    </div>
  );
}

/** "It looks like X. Your old ones... Link again?" -> headline "It looks like X", then the rest. */
function splitHeadline(sentence: string): { head: string; rest?: string } {
  const m = /^(.+?)\.\s+([A-Z].*)$/.exec(sentence);
  return m ? { head: m[1], rest: m[2] } : { head: sentence.replace(/\.$/, '') };
}

/**
 * A part of the list, one list group per Battle.net login (POLISH 5.5.8): this login's accounts
 * (older WoW logins among them, marked on their rows) under the part's own label, then each other
 * login under "Another Battle.net login". Without a label (inside "Not linked (n)") this login's
 * group has no heading.
 */
function AccountSections({ label, accounts, render }: { label?: string; accounts: AccountView[]; render: (a: AccountView) => ReactNode }) {
  const groups = groupAccounts(accounts);
  const heading = (g: (typeof groups)[number], i: number) =>
    g.kind === 'yours' ? (i === 0 ? label : g.title) : i === 0 && label ? `${label} · ${g.title}` : g.title;
  const body = groups.map((g, i) => {
    const h = heading(g, i);
    return (
      <div key={g.key}>
        {h && <h2 className="mb-2 text-small font-medium text-ink-2">{h}</h2>}
        <AccountList accounts={g.items} render={render} />
      </div>
    );
  });
  return label ? (
    <section aria-label={label} className="flex flex-col gap-6">
      {body}
    </section>
  ) : (
    <div className="flex flex-col gap-6">{body}</div>
  );
}

/** A row that opens something quiet: label and hint, chevron, no fill until hovered (the Unlink section). */
function QuietRow({ label, hint, onClick }: { label: string; hint: string; onClick: () => void }) {
  return (
    <button type="button" onClick={onClick} className="row-focus group flex min-h-14 w-full items-center gap-4 px-4 py-2.5 text-left transition-colors hover:bg-hover active:bg-press">
      <span className="min-w-0 flex-1">
        <span className="block text-body font-medium text-ink">{label}</span>
        <span className="block text-small text-ink-3">{hint}</span>
      </span>
      <ChevronRight size={16} strokeWidth={1.75} className="nudge shrink-0 text-ink-3 group-hover:text-ink-2" aria-hidden="true" />
    </button>
  );
}

/** The list row (POLISH 4.10): one account line, status column at the right on the title line, chevron. */
function AccountRow({
  account,
  name,
  status,
  quietStatus,
  active,
  onOpen,
}: {
  account: AccountView;
  name: string;
  status: ReturnType<typeof accountStatus>;
  quietStatus?: boolean;
  active: boolean;
  onOpen: () => void;
}) {
  const { now } = useApp();
  const reason = account.reason && (status === 'notLinked' || status === 'needsFixing') ? reasonText[account.reason] : null;
  return (
    <button
      type="button"
      onClick={onOpen}
      aria-haspopup="dialog"
      className={`row-focus group flex ${isEmptyAccount(account) && !reason ? 'min-h-11' : 'min-h-14'} w-full items-center gap-4 px-4 py-2.5 text-left transition-colors active:bg-press ${active ? 'bg-hover' : 'bg-surface hover:bg-hover'} ${account.isNew ? 'highlight' : ''}`}
    >
      <AccountRowText account={account} name={name} now={now()} />
      {!(quietStatus && !reason) && (
        // A fixed column, so the words line up down a list (POLISH 4.19).
        <span className="flex w-32 shrink-0 justify-end">
          <StatusLabel status={status} reason={reason} />
        </span>
      )}
      <ChevronRight size={16} strokeWidth={1.75} className="nudge shrink-0 text-ink-3 group-hover:text-ink-2" aria-hidden="true" />
    </button>
  );
}
