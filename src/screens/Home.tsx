import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';
import { motion } from 'motion/react';
import { Check, ChevronRight, CircleAlert, CircleDashed, History as HistoryIcon, Info, OctagonAlert, Settings as SettingsIcon } from 'lucide-react';
import type { AccountView, Attention, UiError, VersionDetail, VersionSummary } from '../api/types';
import { AttentionNotice } from '../components/AttentionNotice';
import { ActionNotice, ReadFailed } from '../components/Failure';
import { toUiError } from '../logic/failure';
import { useApp } from '../state/app';
import { AppMark } from '../components/AppMark';
import { Button, TextButton } from '../components/Button';
import { Notice } from '../components/Notice';
import { StatusDot, StatusLabel } from '../components/Status';
import { VersionIcon } from '../components/VersionIcon';
import { AccountRowText } from '../components/Account';
import { CopyReportButton } from '../components/CopyReport';
import { Expander } from '../components/Expander';
import { Spinner } from '../components/Spinner';
import { summaryCard, type CardAction } from '../logic/card';
import { displayNames, isEmptyAccount } from '../logic/accounts';
import { groupAccounts } from '../logic/groups';
import { accountStatus, linkedOnDisk, versionDot, versionState, type Tone } from '../logic/status';
import { UnlinkDialog } from './Unlink';
import type { Job } from './jobs';
import { checkedWords } from '../logic/time';
import { labelOf, railItems } from '../logic/versions';
import { reasonText, t } from '../text/en';
import { tr } from '../ui/motion';
import { Details } from './Details';

export type Section = 'version' | 'history' | 'settings';

/** Card actions that run a change on game files: the look-only build answers them with its note. */
const CHANGES_GAME = new Set<CardAction>(['repair', 'update', 'manage']);

export interface Banner {
  id: string;
  tone: 'info' | 'warn' | 'wait';
  text: string;
  dismissible: boolean;
}


/** Rail plus main pane, shared by Home, History and Settings. */
export function Shell({
  versionId,
  section,
  onSelectVersion,
  onSection,
  banners,
  onDismissBanner,
  children,
}: {
  versionId: string;
  section: Section;
  onSelectVersion: (id: string) => void;
  onSection: (s: Section) => void;
  banners: Banner[];
  onDismissBanner: (id: string) => void;
  children: ReactNode;
}) {
  const { scan } = useApp();
  const showRail = scan.versions.length > 1;
  return (
    <div className="flex h-full bg-canvas">
      {showRail && (
        <Rail versions={scan.versions} hidden={scan.hiddenOldInstalls} current={versionId} section={section} onSelect={onSelectVersion} onSection={onSection} />
      )}
      <main className="flex min-w-0 flex-1 flex-col">
        {!showRail && (
          <div className="flex h-14 shrink-0 items-center justify-between px-8 max-[940px]:px-6">
            <button type="button" className="press rounded-md" onClick={() => onSection('version')} aria-label={labelOf(scan.versions[0])}>
              <AppMark />
            </button>
            <nav className="flex items-center gap-1">
              <TopLink active={section === 'history'} icon={<HistoryIcon size={16} />} onClick={() => onSection('history')}>
                {t.history}
              </TopLink>
              <TopLink active={section === 'settings'} icon={<SettingsIcon size={16} />} onClick={() => onSection('settings')}>
                {t.settings}
              </TopLink>
            </nav>
          </div>
        )}
        <div className="min-h-0 flex-1 overflow-y-auto" data-scroll-body>
          <div className={`mx-auto w-full max-w-[760px] px-8 pb-10 max-[940px]:px-6 ${showRail ? 'pt-7' : 'pt-2'}`}>
            {banners.length > 0 && (
              <div className="mb-6 flex flex-col gap-2">
                {banners.map((b) => (
                  <div key={b.id} className="rise-in">
                    <Notice
                      tone={b.tone}
                      live
                      actions={
                        b.dismissible ? (
                          <Button size="sm" variant="quiet" onClick={() => onDismissBanner(b.id)}>
                            {t.gotIt}
                          </Button>
                        ) : undefined
                      }
                    >
                      {b.text}
                    </Notice>
                  </div>
                ))}
              </div>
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
      className={`press flex h-8 items-center gap-2 rounded-[var(--radius-control)] px-3 text-[13px] ${active ? 'bg-raised text-ink' : 'text-ink-2 hover:bg-hover hover:text-ink'}`}
    >
      <span aria-hidden="true">{icon}</span>
      {children}
    </button>
  );
}

function Rail({
  versions,
  hidden,
  current,
  section,
  onSelect,
  onSection,
}: {
  versions: VersionSummary[];
  hidden: number;
  current: string;
  section: Section;
  onSelect: (id: string) => void;
  onSection: (s: Section) => void;
}) {
  const items = railItems(versions);
  const pill = <motion.span layoutId="rail-selection" transition={tr.move} className="absolute inset-0 -z-10 rounded-[var(--radius-control)] bg-raised" />;
  const item = (active: boolean) =>
    `press relative isolate flex w-full items-center gap-3 rounded-[var(--radius-control)] px-2.5 text-left ${active ? 'text-ink' : 'text-ink-2 hover:bg-hover hover:text-ink'}`;
  return (
    <nav aria-label={t.versions} className="flex w-[260px] shrink-0 flex-col border-r border-line bg-rail max-[940px]:w-[236px]">
      <div className="flex h-14 shrink-0 items-center px-5">
        <AppMark />
      </div>
      <ul className="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto px-2.5 pt-3">
        {items.map(({ version: v, child }) => {
          const active = section === 'version' && v.id === current;
          const card = summaryCard(v);
          const dot = versionDot(v, card.tone);
          return (
            <li key={v.id} className={child ? 'pl-4' : ''}>
              <button
                type="button"
                aria-current={active ? 'page' : undefined}
                onClick={() => onSelect(v.id)}
                className={`${item(active)} group min-h-[44px] py-[7px]`}
                title={dot ? t.railNeeds(labelOf(v), card.sentence) : undefined}
              >
                {active && pill}
                <VersionIcon code={v.code} size={child ? 24 : 28} />
                {/* Long names wrap to a second line under themselves, never under the icon (FLOW 3.1). */}
                <span className={`min-w-0 flex-1 leading-[18px] font-medium ${child ? 'text-[13px]' : 'text-[14px]'}`}>{labelOf(v)}</span>
                <span className="flex w-2 shrink-0 justify-center">
                  <StatusDot dot={dot} />
                </span>
                {dot && <span className="sr-only">{card.sentence}</span>}
              </button>
            </li>
          );
        })}
      </ul>
      <div className="flex shrink-0 flex-col gap-0.5 border-t border-line px-2.5 py-2.5">
        {(['history', 'settings'] as const).map((s) => (
          <button key={s} type="button" aria-current={section === s ? 'page' : undefined} onClick={() => onSection(s)} className={`${item(section === s)} h-9`}>
            {section === s && pill}
            {s === 'history' ? <HistoryIcon size={16} aria-hidden="true" /> : <SettingsIcon size={16} aria-hidden="true" />}
            <span className="text-[14px]">{s === 'history' ? t.history : t.settings}</span>
          </button>
        ))}
        {hidden > 0 && (
          <button type="button" onClick={() => onSection('settings')} className="press link-button mt-1 self-start rounded-sm px-2.5 py-1 text-[12px] text-ink-3 hover:text-ink-2">
            {t.oldInstallsHidden(hidden)}
          </button>
        )}
      </div>
    </nav>
  );
}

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

/** The rows of one part of the list, with login headings only when more than one login is present. */
function AccountList({ accounts, render }: { accounts: AccountView[]; render: (a: AccountView) => ReactNode }) {
  const groups = groupAccounts(accounts);
  return (
    <div className="overflow-hidden rounded-[var(--radius-card)] border border-line">
      {groups.map((g, gi) => (
        <div key={g.key}>
          {groups.length > 1 && (
            <div className={`bg-canvas px-4 pt-2.5 pb-1.5 text-[12px] font-semibold text-ink-3 ${gi > 0 ? 'border-t border-line' : ''}`}>{g.title}</div>
          )}
          <ul>
            {g.items.map((a, i) => (
              <li key={a.id} className={i > 0 || groups.length > 1 ? 'border-t border-line' : ''}>
                {render(a)}
              </li>
            ))}
          </ul>
        </div>
      ))}
    </div>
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
}: {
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
  const { backend, scan, refreshScan, now, info } = useApp();
  const lookOnly = !!info.lookOnly;
  const [previewSeen, setPreviewSeen] = useState(false);
  const [noticeKey, setNoticeKey] = useState(0);
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [open, setOpen] = useState<string | null>(openAccount ?? null);
  const [busy, setBusy] = useState<CardAction | null>(null);
  const [checking, setChecking] = useState(false);
  // The unlink dialog: one account's id, or 'all'.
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
            <h1 className="text-[20px] leading-tight font-semibold tracking-[-0.01em] text-ink">{labelOf(summary)}</h1>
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
  // Buttons sit at the card's right; under the message, at its right, when the message runs long or has a how-to.
  const stacked = !!card.how || head.length + (rest?.length ?? 0) + (card.meta?.length ?? 0) > (card.secondary ? 90 : 140);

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
  const isLinkedPart = (a: AccountView) => !a.isMain && detail.main !== null && (linkedOnDisk(a) || (a.include && !a.conditions.includes('notLinked')));
  const lookOnlyVersion = detail.card.kind === 'lookOnly';
  const linked = detail.accounts.filter(isLinkedPart);
  const notLinked = detail.accounts.filter((a) => !a.isMain && !isLinkedPart(a));
  const needsUser = notLinked.some((a) => a.isNew || (detail.card.kind === 'accountQuestion' && detail.card.accountId === a.id) || (a.include && detail.main !== null));
  const row = (a: AccountView) => (
    <AccountRow
      account={a}
      name={nameOf(a.id)}
      status={statusOf(a)}
      // Before a main is chosen every row would say "Not linked", which the card above already says once.
      quietStatus={detail.main === null && statusOf(a) === 'notLinked'}
      active={open === a.id}
      onOpen={() => setOpen(a.id)}
      onUnlink={!lookOnlyVersion && detail.main && !a.isMain && linkedOnDisk(a) ? () => setUnlinking(a.id) : undefined}
    />
  );

  return (
    <div className="fade-in">
      <header className="flex items-center gap-4">
        <VersionIcon code={v.code} size={40} />
        <h1 id="version-title" className="text-[20px] leading-tight font-semibold tracking-[-0.01em] text-ink">
          {labelOf(v)}
        </h1>
      </header>

      {detail.showFoundLinkedNote && detail.main && (
        <div className="rise-in mt-5 flex items-center gap-3 rounded-[var(--radius-card)] border border-line-strong bg-raised px-4 py-2.5 text-[14px]">
          <Info size={16} className="shrink-0 text-ink-2" aria-hidden="true" />
          <span className="min-w-0 flex-1">{t.foundLinked(nameOf(detail.main))}</span>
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
        </div>
      )}

      {attention.length > 0 && (
        <AttentionNotice className="mt-5" items={attention} nameOf={(id) => names.get(id) ?? ''} onDismiss={onDismissAttention} />
      )}

      <section aria-labelledby="version-title" className={`mt-5 rounded-[var(--radius-card)] border bg-surface ${toneBorder[card.tone]}`}>
        <div className={`flex gap-x-6 gap-y-4 px-5 py-4 ${stacked ? 'flex-col' : 'items-center'}`}>
          <div className="flex min-w-0 flex-1 items-start gap-3.5">
            <span className="shrink-0 pt-px" aria-hidden="true">
              {toneIcon[card.tone]}
            </span>
            <div className="min-w-0 flex-1" role="status">
              <p className="text-[15px] leading-[22px] font-medium text-ink">{head}</p>
              {rest && <p className="mt-1 max-w-[64ch] text-[14px] leading-[21px] text-ink-2">{rest}</p>}
              {card.meta && (
                <p className="mt-1 flex flex-wrap items-center gap-x-2 text-[13px] leading-5 text-ink-2">
                  {checking ? (
                    <span className="fade-in inline-flex items-center gap-1.5">
                      <Spinner size={12} />
                      {t.checking}
                    </span>
                  ) : (
                    <span>{card.meta}</span>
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
              {card.how && <p className="mt-2 max-w-[64ch] text-[13px] leading-5 text-ink-2">{card.how}</p>}
              {/* Update and Fix run in one press: say what the press does, and that it is backed up. */}
              {card.does && !lookOnly && <p className="mt-1 max-w-[64ch] text-[13px] leading-5 text-ink-2">{card.does}</p>}
            </div>
          </div>
          {(card.primary || card.secondary) && (
            <div className="flex shrink-0 items-center justify-end gap-2">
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
                ) : (
                  <Button variant="primary" busy={busy === card.primary.action} onClick={() => void act(card.primary!.action)}>
                    {card.primary.label}
                  </Button>
                ))}
            </div>
          )}
        </div>
      </section>

      {readError && <ReadFailed quiet className="mt-3" what={t.readWhat.version} error={readError} onRetry={load} />}
      {/* Up front where the card's button would change the game, so nobody presses it to find out. */}
      {!actionError && lookOnly && !previewSeen && card.primary && CHANGES_GAME.has(card.primary.action) && (
        <ActionNotice className="mt-3" error={{ code: 'notAvailableYet' }} onDismiss={() => setPreviewSeen(true)} />
      )}
      {actionError && (
        <ActionNotice
          key={noticeKey}
          className="mt-3"
          error={actionError}
          version={labelOf(v)}
          onDismiss={() => setActionError(null)}
          onHistory={() => onAction('history', detail)}
        />
      )}

      {detail.accounts.length > 0 && (
        <div className="mt-8 flex flex-col gap-7">
          {main.length > 0 && (
            <section aria-label={t.sectionMain}>
              <h2 className="mb-2 text-[13px] font-semibold text-ink-2">{t.sectionMain}</h2>
              <AccountList accounts={main} render={row} />
            </section>
          )}
          {linked.length > 0 && (
            <section aria-label={t.sectionLinked}>
              <h2 className="mb-2 text-[13px] font-semibold text-ink-2">{t.sectionLinked}</h2>
              <AccountList accounts={linked} render={row} />
            </section>
          )}
          {notLinked.length > 0 &&
            (detail.main === null ? (
              <section aria-label={t.sectionAccounts}>
                <h2 className="mb-2 text-[13px] font-semibold text-ink-2">{t.sectionAccounts}</h2>
                <AccountList accounts={notLinked} render={row} />
              </section>
            ) : (
              <Expander key={versionId} label={t.sectionNotLinked(notLinked.length)} defaultOpen={needsUser}>
                <div className="pt-2">
                  <AccountList accounts={notLinked} render={row} />
                </div>
              </Expander>
            ))}
        </div>
      )}

      {/* Unlinking lives with the version (the owner's review): quiet, at the bottom, never red. */}
      {detail.main && linkedOthers > 0 && !lookOnlyVersion && (
        <section aria-labelledby="unlink-heading" className="mt-10 border-t border-line pt-5">
          <h2 id="unlink-heading" className="mb-2 text-[13px] font-semibold text-ink-2">
            {t.unlinkHeading}
          </h2>
          <div className="flex items-center gap-4 rounded-[var(--radius-card)] border border-line bg-surface px-4 py-3">
            <div className="min-w-0 flex-1">
              <p className="text-[14px] text-ink">{t.unlinkAll}</p>
              <p className="text-[13px] text-ink-3">{t.unlinkAllHint(labelOf(v))}</p>
            </div>
            <Button size="sm" onClick={() => setUnlinking('all')}>
              {t.unlinkAll}
            </Button>
          </div>
        </section>
      )}

      <p className="mt-6">
        <TextButton onClick={onHistory}>{t.historyFor(labelOf(v))}</TextButton>
      </p>

      {unlinking && (
        <UnlinkDialog
          detail={detail}
          accountId={unlinking === 'all' ? undefined : unlinking}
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

function AccountRow({
  account,
  name,
  status,
  quietStatus,
  active,
  onOpen,
  onUnlink,
}: {
  account: AccountView;
  name: string;
  status: ReturnType<typeof accountStatus>;
  quietStatus?: boolean;
  active: boolean;
  onOpen: () => void;
  /** A linked account: a quiet "Unlink" where the row's actions live, shown on hover and keyboard focus. */
  onUnlink?: () => void;
}) {
  const { now } = useApp();
  const reason = account.reason && (status === 'notLinked' || status === 'needsFixing') ? reasonText[account.reason] : null;
  return (
    <div className="group/row relative">
      <button
        type="button"
        onClick={onOpen}
        aria-haspopup="dialog"
        className={`group press flex ${isEmptyAccount(account) && !reason ? 'h-11' : 'h-14'} w-full items-center gap-4 px-4 text-left active:bg-press ${active ? 'bg-hover' : 'bg-surface hover:bg-hover'} ${account.isNew ? 'highlight' : ''}`}
      >
        <AccountRowText account={account} name={name} now={now()} />
        {onUnlink && <span className="w-[64px] shrink-0" aria-hidden="true" />}
        {!(quietStatus && !reason) && (
          <span className="flex max-w-[45%] shrink-0 justify-end">
            <StatusLabel status={status} reason={reason} />
          </span>
        )}
        <ChevronRight size={16} className="nudge shrink-0 text-ink-3 group-hover:text-ink-2" aria-hidden="true" />
      </button>
      {onUnlink && (
        <Button
          size="sm"
          variant="quiet"
          aria-label={`${t.unlinkAction} ${name}`}
          onClick={onUnlink}
          className="absolute top-1/2 right-[112px] -translate-y-1/2 opacity-0 transition-opacity group-hover/row:opacity-100 focus-visible:opacity-100"
        >
          {t.unlinkAction}
        </Button>
      )}
    </div>
  );
}
