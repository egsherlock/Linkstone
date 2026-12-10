import { useCallback, useEffect, useId, useMemo, useRef, useState, type ReactNode } from 'react';
import { motion, useReducedMotion } from 'motion/react';
import { Archive, Check, ChevronRight, ChevronUp, Eye, EyeOff, Layers, CircleAlert, CircleDashed, History as HistoryIcon, Info, ListX, OctagonAlert, Settings as SettingsIcon } from 'lucide-react';
import type { AccountView, Attention, UiError, VersionDetail, VersionSummary } from '../api/types';
import { AttentionNotice } from '../components/AttentionNotice';
import { ActionNotice, ReadFailed } from '../components/Failure';
import { toUiError } from '../logic/failure';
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
import { fullLabelOf, hiddenVersions, labelOf, listedVersions, railItems, shownVersions } from '../logic/versions';
import { reasonText, t } from '../text/en';
import { tr } from '../ui/motion';
import { firstSelection, nextSelection, pillsOn, type GroupSelection } from '../logic/railSelection';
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
  const { scan } = useApp();
  // The rail whenever more than one version is found, hidden ones included: the Hidden drawer is
  // the only way back to a hidden version (DECISIONS 2026-12-09, late). A removed one does not
  // count: it is put back from Settings (DECISIONS 2026-12-10).
  const showRail = listedVersions(scan.versions).length > 1;
  // The version the top bar names when there is no rail: the one shown (R7-5).
  const only = shownVersions(scan.versions)[0] ?? listedVersions(scan.versions)[0] ?? scan.versions[0];
  // A remove that leaves one version listed takes the rail, and the focused button with it: focus
  // goes to the top bar's name instead of nowhere (R7-7).
  const topRef = useRef<HTMLButtonElement>(null);
  const hadRail = useRef(showRail);
  useEffect(() => {
    const lost = hadRail.current && !showRail;
    hadRail.current = showRail;
    if (!lost) return;
    const at = document.activeElement;
    if (!at || at === document.body || !at.isConnected) topRef.current?.focus();
  }, [showRail]);
  return (
    <div className="flex h-full bg-canvas">
      {showRail && (
        <Rail
          versions={scan.versions}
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
            <button ref={topRef} type="button" className="press rounded-sm" onClick={() => onSection('version')} aria-label={labelOf(only)}>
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

/** How long a row takes to fold away, or the drawer to leave, before the list is drawn again (MOTION.md 4). */
const FOLD_MS = 260;
const DRAWER_OUT_MS = 120;
const reducedMotion = () => !!window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;

/**
 * A row joining or leaving the version list: its height opens or closes by grid rows and its
 * content fades (MOTION.md 4, 8), so nothing below it jumps. The same elements whether folding or
 * not, so a row's button keeps focus when its fold ends.
 */
function Fold({ state, children }: { state: 'in' | 'joining' | 'leaving'; children: ReactNode }) {
  const [open, setOpen] = useState(state !== 'joining');
  useEffect(() => {
    if (state === 'in') return;
    // One frame in the starting state, then the change: the transition runs from there.
    let inner = 0;
    const outer = requestAnimationFrame(() => {
      inner = requestAnimationFrame(() => setOpen(state === 'joining'));
    });
    return () => {
      cancelAnimationFrame(outer);
      cancelAnimationFrame(inner);
    };
  }, [state]);
  return (
    <div className={state === 'in' ? undefined : 'reveal'} data-open={state === 'in' ? undefined : open}>
      <div>
        <div>{children}</div>
      </div>
    </div>
  );
}

/** The quiet word under an old install's name, and where a row says something could not be saved. */
function RowNote({ children }: { children: ReactNode }) {
  return (
    <p role="status" className="rise-in px-2.5 pt-0.5 pb-1.5 text-caption leading-4 text-ink-3">
      {children}
    </p>
  );
}

/** "Hide", "Remove" or "Show" on a version's row (the owner's picture): icon and word, small and outlined. */
function RowAction({ label, tip, icon, onClick, busy, children }: { label: string; tip?: string; icon: ReactNode; onClick: () => void; busy?: boolean; children: ReactNode }) {
  const tipId = useId();
  return (
    <>
      <button
        type="button"
        // The word on screen begins the name it is known by: "Hide Classic Era".
        aria-label={label}
        // The tooltip shows only to a pointer; the same sentence is the button's description, so
        // keyboard and screen-reader users get it too.
        title={tip}
        aria-describedby={tip ? tipId : undefined}
        onClick={onClick}
        aria-disabled={busy || undefined}
        className="press inline-flex h-7 shrink-0 items-center gap-1.5 rounded-control border border-line-hover bg-surface px-2 text-caption font-medium text-ink-2 hover:border-line-active hover:bg-hover hover:text-ink"
      >
        <span aria-hidden="true">{icon}</span>
        {children}
      </button>
      {tip && (
        <span id={tipId} className="sr-only">
          {tip}
        </span>
      )}
    </>
  );
}

function Rail({
  versions,
  current,
  section,
  onSelect,
  onSection,
  onLinkAll,
}: {
  /** Every version found, hidden and removed ones included. */
  versions: VersionSummary[];
  current: string;
  section: Section;
  onSelect: (id: string) => void;
  onSection: (s: Section) => void;
  onLinkAll?: () => void;
}) {
  const { backend, refreshScan } = useApp();
  const items = railItems(shownVersions(versions));
  const hiddenList = railItems(hiddenVersions(versions)).map((r) => r.version);
  const canHide = items.length > 1;
  const drawerId = useId();

  // Rows that joined the list since the last scan fold open; a row being hidden folds away first.
  const ids = items.map((r) => r.version.id).join(' ');
  const [seen, setSeen] = useState(ids);
  const [joining, setJoining] = useState<string[]>([]);
  if (seen !== ids) {
    const before = new Set(seen.split(' '));
    setSeen(ids);
    setJoining(items.map((r) => r.version.id).filter((id) => !before.has(id)));
  }
  useEffect(() => {
    if (!joining.length) return;
    const id = window.setTimeout(() => setJoining([]), FOLD_MS + 60);
    return () => window.clearTimeout(id);
  }, [joining]);
  const [leaving, setLeaving] = useState<string | null>(null);

  const [drawerState, setDrawer] = useState<'closed' | 'open' | 'closing'>('closed');
  // Nothing left hidden: the line and its drawer go.
  const anyHidden = hiddenList.length > 0;
  const drawer = anyHidden ? drawerState : 'closed';
  const [busy, setBusy] = useState<string | null>(null);
  // What could not be saved, said by the row it was pressed on.
  const [rowError, setRowError] = useState<{ id: string; text: string } | null>(null);
  const lineRef = useRef<HTMLButtonElement>(null);
  const drawerRef = useRef<HTMLDivElement>(null);
  const rowRefs = useRef(new Map<string, HTMLButtonElement>());
  // Where focus goes once the list has been drawn again.
  const [focusNext, setFocusNext] = useState<{ to: 'row'; id: string } | { to: 'line' } | { to: 'firstShow' } | null>(null);

  const closeDrawer = useCallback((focusLine = false) => {
    setDrawer((d) => (d === 'open' ? 'closing' : d));
    window.setTimeout(() => setDrawer((d) => (d === 'closing' ? 'closed' : d)), reducedMotion() ? 0 : DRAWER_OUT_MS);
    if (focusLine) lineRef.current?.focus();
  }, []);

  // Escape, or a press anywhere outside the drawer and its line, closes it.
  useEffect(() => {
    if (drawer !== 'open') return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      closeDrawer(true);
    };
    const onDown = (e: PointerEvent) => {
      const target = e.target as Node | null;
      if (target && (drawerRef.current?.contains(target) || lineRef.current?.contains(target))) return;
      closeDrawer();
    };
    document.addEventListener('keydown', onKey);
    document.addEventListener('pointerdown', onDown);
    return () => {
      document.removeEventListener('keydown', onKey);
      document.removeEventListener('pointerdown', onDown);
    };
  }, [drawer, closeDrawer]);

  useEffect(() => {
    if (!focusNext) return;
    if (focusNext.to === 'firstShow') {
      if (drawer !== 'open') return;
      drawerRef.current?.querySelector<HTMLButtonElement>('button')?.focus();
    } else if (focusNext.to === 'row' && rowRefs.current.get(focusNext.id)) {
      rowRefs.current.get(focusNext.id)?.focus();
    } else if (lineRef.current) {
      lineRef.current.focus();
    } else {
      return;
    }
    setFocusNext(null);
  }, [focusNext, drawer, versions]);

  // "Hide" on most rows; "Remove" on an old install's (DECISIONS 2026-12-10): one action a row, and
  // the row leaves the list the same way for both.
  const hide = async (v: VersionSummary, how: 'hide' | 'remove' = 'hide') => {
    if (busy) return;
    setRowError(null);
    setBusy(v.id);
    try {
      if (how === 'remove') await backend.setVersionRemoved({ versionId: v.id, removed: true });
      else await backend.setVersionHidden({ versionId: v.id, hidden: true });
    } catch (e) {
      const error = toUiError(e);
      const detail = error.code === 'unknown' ? (error.detail ?? '') : '';
      // The last version still shown: the button is not offered then, so this is a race; said quietly.
      // Not an old install any more (Battle.net lists it again since the last scan): also a race.
      const text = detail.startsWith('lastVersionShown') ? (how === 'remove' ? t.lastVersionShownRemove : t.lastVersionShown) : detail.startsWith('notAnOldInstall') ? t.notAnOldInstall : t.notSaved;
      setRowError({ id: v.id, text });
      setBusy(null);
      return;
    }
    const at = items.findIndex((r) => r.version.id === v.id);
    const neighbour = (items[at + 1] ?? items[at - 1])?.version.id;
    // The version open was hidden or removed: the first one still shown opens.
    if (section === 'version' && v.id === current) {
      const first = items.find((r) => r.version.id !== v.id);
      if (first) onSelect(first.version.id);
    }
    setDrawer('closed');
    setLeaving(v.id);
    await new Promise((r) => window.setTimeout(r, reducedMotion() ? 0 : FOLD_MS));
    await refreshScan().catch(() => undefined);
    setLeaving(null);
    setBusy(null);
    // Focus goes where the version went: the Hidden line. A removed one went to Settings, out of
    // reach here, so focus goes to the row next to where it was.
    if (how === 'hide') setFocusNext({ to: 'line' });
    else if (neighbour) setFocusNext({ to: 'row', id: neighbour });
  };

  const show = async (v: VersionSummary) => {
    if (busy) return;
    setRowError(null);
    setBusy(v.id);
    try {
      await backend.setVersionHidden({ versionId: v.id, hidden: false });
    } catch {
      setRowError({ id: v.id, text: t.notSaved });
      setBusy(null);
      return;
    }
    // The last hidden one shown: the drawer closes and the line goes with it.
    if (hiddenList.length === 1) setDrawer('closed');
    await refreshScan().catch(() => undefined);
    setBusy(null);
    setFocusNext({ to: 'row', id: v.id });
  };

  // The selected item's background: one per group, so it slides between two versions or between
  // two pages, but never travels from one group to the other; there it fades out and in (MOTION.md 4).
  const reduced = useReducedMotion() ?? false;
  const versionSelected = section === 'version' ? current : null;
  const pageSelected = section === 'version' ? null : section;
  const [versionPill, setVersionPill] = useState(() => firstSelection(versionSelected));
  const [pagePill, setPagePill] = useState(() => firstSelection(pageSelected));
  const nextVersionPill = nextSelection(versionPill, versionSelected, reduced);
  if (nextVersionPill !== versionPill) setVersionPill(nextVersionPill);
  const nextPagePill = nextSelection(pagePill, pageSelected, reduced);
  if (nextPagePill !== pagePill) setPagePill(nextPagePill);
  // Each rail draws its own: arriving from another screen never slides in from where an old rail had it.
  const railId = useId();
  const pills = (group: 'versions' | 'pages', s: GroupSelection, at: string) =>
    pillsOn(s, at).map((p) => (
      <motion.span
        key={p.gen}
        layoutId={`rail-selection-${railId}-${group}-${p.gen}`}
        data-rail-selection={group}
        data-shown={p.on}
        aria-hidden="true"
        initial={p.gen === 0 ? false : { opacity: 0 }}
        animate={{ opacity: p.on ? 1 : 0 }}
        transition={{ layout: tr.move, opacity: p.on ? tr.fadeIn : tr.fadeOut }}
        className="pointer-events-none absolute inset-0 -z-10 rounded-control bg-raised"
      />
    ));
  const item = (active: boolean) =>
    `press relative isolate flex w-full items-center gap-3 rounded-control px-2.5 text-left ${NARROW_ITEM} ${active ? 'text-ink' : 'text-ink-2 hover:bg-hover hover:text-ink'}`;
  const open = drawer === 'open';
  return (
    // Below 700 px of content width (a small window with larger text) the rail folds to its icons;
    // each name moves to the tooltip and stays the button's accessible name (POLISH 2.13).
    <nav aria-label={t.versions} className="flex w-[260px] shrink-0 flex-col border-r border-line bg-rail max-[940px]:w-[236px] max-[700px]:w-[64px]">
      <div className="flex h-14 shrink-0 items-center px-5 max-[700px]:justify-center max-[700px]:px-0">
        <AppMark nameClass="max-[700px]:hidden" />
      </div>
      {/* The versions: the list scrolls; the Hidden line stays at its foot; the drawer opens over the list. */}
      <div className="relative flex min-h-0 flex-1 flex-col">
        <ul className="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto px-2.5 pt-3 pb-2">
          {items.map(({ version: v, child }) => {
            const active = section === 'version' && v.id === current;
            const card = summaryCard(v);
            const dot = versionDot(v, card.tone);
            const name = labelOf(v);
            const fold = leaving === v.id ? 'leaving' : joining.includes(v.id) ? 'joining' : 'in';
            return (
              <li key={v.id} className={child ? 'pl-4 max-[700px]:pl-0' : ''}>
                <Fold state={fold}>
                  <div className="rail-row relative">
                    <button
                      type="button"
                      ref={(el) => {
                        if (el) rowRefs.current.set(v.id, el);
                        else rowRefs.current.delete(v.id);
                      }}
                      aria-current={active ? 'page' : undefined}
                      onClick={() => onSelect(v.id)}
                      className={`${item(active)} group min-h-[44px] py-[7px]`}
                      title={dot ? t.railNeeds(fullLabelOf(v), card.sentence) : fullLabelOf(v)}
                    >
                      {pills('versions', versionPill, v.id)}
                      <VersionIcon code={v.code} size={child ? 20 : 24} muted={v.oldInstall} />
                      {/* Long names wrap to a second line under themselves, never under the icon (FLOW 3.1). */}
                      <span className="min-w-0 flex-1 max-[700px]:sr-only">
                        <span className={`block leading-[18px] font-medium ${child ? 'text-small' : 'text-body'} ${v.oldInstall ? 'text-ink-3' : ''}`}>{name}</span>
                        {/* An old install says what it is, under its name, greyed (the owner's picture). */}
                        {v.oldInstall && (
                          <span className="block text-caption leading-4 text-ink-3">
                            <span className="sr-only">, </span>
                            {t.oldInstall}
                          </span>
                        )}
                      </span>
                      <span className="off-row flex w-2 shrink-0 justify-center transition-opacity max-[700px]:absolute max-[700px]:top-1.5 max-[700px]:right-1.5">
                        <StatusDot dot={dot} />
                      </span>
                      {dot && <span className="sr-only">{card.sentence}</span>}
                    </button>
                    {/* Hide, or Remove on an old install: not on the last version shown; not in the narrow rail, where it cannot fit. */}
                    {canHide && (
                      <span className="on-row absolute top-1/2 right-1.5 -translate-y-1/2 max-[700px]:hidden">
                        {v.oldInstall ? (
                          <RowAction label={t.removeVersionName(fullLabelOf(v))} tip={t.removeTip()} icon={<ListX size={14} strokeWidth={1.75} />} busy={busy === v.id} onClick={() => void hide(v, 'remove')}>
                            {t.removeVersion}
                          </RowAction>
                        ) : (
                          <RowAction label={t.hideVersion(fullLabelOf(v))} icon={<EyeOff size={14} strokeWidth={1.75} />} busy={busy === v.id} onClick={() => void hide(v)}>
                            {t.hide}
                          </RowAction>
                        )}
                      </span>
                    )}
                  </div>
                </Fold>
                {rowError?.id === v.id && <RowNote>{rowError.text}</RowNote>}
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
        </ul>
        {/* Hidden versions: one quiet line at the foot of the versions, only when something is hidden. */}
        {anyHidden && (
          <>
            <div className="relative z-40 shrink-0 px-2.5 pb-1.5">
              <button
                ref={lineRef}
                type="button"
                aria-expanded={open}
                aria-controls={drawerId}
                title={t.hiddenTip(hiddenList.length)}
                onClick={(e) => {
                  if (open) return closeDrawer();
                  setDrawer('open');
                  // Opened from the keyboard (a click with no pointer): focus goes to the first "Show".
                  if (e.detail === 0) setFocusNext({ to: 'firstShow' });
                }}
                className={`press flex min-h-9 w-full items-center gap-2 rounded-control px-2.5 text-caption text-ink-3 hover:bg-hover hover:text-ink-2 ${open ? 'text-ink-2' : ''} ${NARROW_ITEM} max-[700px]:gap-1`}
              >
                <EyeOff size={15} strokeWidth={1.75} className="hidden shrink-0 max-[700px]:block" aria-hidden="true" />
                <span className="font-medium max-[700px]:sr-only">{t.hiddenLine}</span>
                {' '}
                <span className="tabular-nums">{hiddenList.length}</span>
                <ChevronUp size={14} strokeWidth={1.75} className="turn ml-auto shrink-0 max-[700px]:hidden" data-turned={open} aria-hidden="true" />
              </button>
            </div>
            {drawer !== 'closed' && (
              <div
                ref={drawerRef}
                id={drawerId}
                data-state={drawer}
                inert={drawer === 'closing'}
                // Over the foot of the list, never past its top (so never over the logo); in the
                // narrow rail, a panel beside it, wide enough to read.
                className="drawer absolute inset-x-1.5 bottom-0 z-30 flex max-h-full flex-col rounded-t-card border border-b-0 border-line bg-surface shadow-[0_-10px_24px_-12px_rgb(0_0_0/0.6)] max-[700px]:shadow-[0_12px_32px_-8px_rgb(0_0_0/0.6)] max-[700px]:right-auto max-[700px]:bottom-1.5 max-[700px]:left-full max-[700px]:ml-2 max-[700px]:w-[248px] max-[700px]:rounded-card max-[700px]:border-b"
              >
                <p className="hidden shrink-0 px-3 pt-2.5 text-caption font-medium text-ink-3 max-[700px]:block" aria-hidden="true">
                  {t.hiddenLine}
                </p>
                <ul className="min-h-0 flex-1 overflow-y-auto px-1 pt-1.5 pb-1" aria-label={t.hiddenLine}>
                  {hiddenList.map((v) => {
                    const name = labelOf(v);
                    return (
                      <li key={v.id}>
                        <div className="flex min-h-[44px] items-center gap-3 px-2.5 py-1.5">
                          <VersionIcon code={v.code} size={24} muted />
                          <span className="min-w-0 flex-1">
                            <span className="block text-body leading-[18px] font-medium text-ink-3">{name}</span>
                            {v.oldInstall && <span className="block text-caption leading-4 text-ink-3">{t.oldInstall}</span>}
                          </span>
                          <RowAction label={t.showVersion(fullLabelOf(v))} icon={<Eye size={14} strokeWidth={1.75} />} busy={busy === v.id} onClick={() => void show(v)}>
                            {t.show}
                          </RowAction>
                        </div>
                        {rowError?.id === v.id && <RowNote>{rowError.text}</RowNote>}
                      </li>
                    );
                  })}
                </ul>
                {/* Room for the line, which stays where it was, drawn over the drawer's foot. */}
                <div className="h-[42px] shrink-0 max-[700px]:hidden" aria-hidden="true" />
              </div>
            )}
          </>
        )}
      </div>
      <div className="flex shrink-0 flex-col gap-0.5 border-t border-line px-2.5 py-2.5">
        {pages.map(({ s, label, Icon }) => (
          <button key={s} type="button" aria-current={section === s ? 'page' : undefined} onClick={() => onSection(s)} title={label} className={`${item(section === s)} min-h-9 py-1.5`}>
            {pills('pages', pagePill, s)}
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
            <h1 className="text-display leading-tight font-semibold tracking-[-0.012em] text-ink">{fullLabelOf(summary)}</h1>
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
          {fullLabelOf(v)}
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
