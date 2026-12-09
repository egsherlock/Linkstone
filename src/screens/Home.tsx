import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import { AlertTriangle, CheckCircle2, ChevronLeft, ChevronRight, CircleDashed, History as HistoryIcon, OctagonAlert, Settings as SettingsIcon, X } from 'lucide-react';
import type { AccountView, VersionDetail, VersionSummary } from '../api/types';
import { useApp } from '../state/app';
import { AppMark } from '../components/AppMark';
import { Button } from '../components/Button';
import { Notice } from '../components/Notice';
import { Switch } from '../components/Switch';
import { StatusDot, StatusLabel } from '../components/Status';
import { VersionIcon, VersionName } from '../components/VersionIcon';
import { AccountIds, AccountText } from '../components/AccountText';
import { cardView, type CardAction, type CardTone } from '../logic/card';
import { accountMeta, accountTitle, checkedText, displayName } from '../logic/format';
import { groupAccounts } from '../logic/groups';
import { accountStatus, versionDot } from '../logic/status';
import { thingOrder } from '../logic/loses';
import { versionInfo, versionLabel } from '../logic/versions';
import { reasonText, t, thingLabel } from '../text/en';

export type Section = 'version' | 'history' | 'settings';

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
          <div className="flex h-14 shrink-0 items-center justify-between px-8">
            {section === 'version' ? (
              <AppMark />
            ) : (
              <Button variant="quiet" size="sm" icon={<ChevronLeft size={16} />} onClick={() => onSection('version')}>
                {t.back}
              </Button>
            )}
            <nav className="flex items-center gap-1">
              <Button variant="quiet" size="sm" className={section === 'history' ? 'bg-raised text-ink' : ''} aria-current={section === 'history' ? 'page' : undefined} icon={<HistoryIcon size={16} />} onClick={() => onSection('history')}>
                {t.history}
              </Button>
              <Button variant="quiet" size="sm" className={section === 'settings' ? 'bg-raised text-ink' : ''} aria-current={section === 'settings' ? 'page' : undefined} icon={<SettingsIcon size={16} />} onClick={() => onSection('settings')}>
                {t.settings}
              </Button>
              {scan.hiddenOldInstalls > 0 && (
                <Button variant="quiet" size="sm" onClick={() => onSection('settings')}>
                  {t.oldInstallsHidden(scan.hiddenOldInstalls)}
                </Button>
              )}
            </nav>
          </div>
        )}
        <div className="min-h-0 flex-1 overflow-y-auto">
          <div className={`mx-auto w-full max-w-[760px] px-8 pb-6 max-[940px]:px-5 ${showRail ? 'pt-6' : 'pt-1'}`}>
            {banners.length > 0 && (
              <div className="mb-5 flex flex-col gap-2">
                {banners.map((b) => (
                  <Notice
                    key={b.id}
                    tone={b.tone}
                    live
                    actions={
                      b.dismissible ? (
                        <Button size="sm" variant="quiet" onClick={() => onDismissBanner(b.id)}>
                          {t.dismiss}
                        </Button>
                      ) : undefined
                    }
                  >
                    {b.text}
                  </Notice>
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
  const item = (active: boolean) =>
    `flex w-full items-center gap-3 rounded-lg px-2.5 text-left transition-colors duration-150 ${
      active ? 'bg-raised text-ink' : 'text-ink-2 hover:bg-hover hover:text-ink'
    }`;
  return (
    <nav aria-label={t.versions} className="flex w-[232px] shrink-0 flex-col border-r border-line bg-rail max-[940px]:w-[204px]">
      <div className="flex h-14 shrink-0 items-center px-5">
        <AppMark />
      </div>
      <ul className="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto px-2.5 pt-2">
        {versions.map((v) => {
          const active = section === 'version' && v.id === current;
          const dot = versionDot(v);
          const info = versionInfo(v.code);
          return (
            <li key={v.id}>
              <button
                type="button"
                aria-current={active ? 'page' : undefined}
                onClick={() => onSelect(v.id)}
                className={`${item(active)} min-h-[48px] py-2`}
              >
                <VersionIcon code={v.code} size={32} ring={active ? 'var(--color-raised)' : 'var(--color-rail)'} />
                <span className="min-w-0 flex-1">
                  <VersionName code={v.code} className="text-[14px] leading-snug font-medium" />
                  {v.oldInstall && <span className="block text-2xs text-ink-3">{t.oldInstall}</span>}
                  {!v.oldInstall && info.subtitle && <span className="sr-only">{info.subtitle}</span>}
                </span>
                <StatusDot dot={dot} />
                <span className="sr-only">{cardView(v.card, { versionLabel: versionLabel(v.code), nameOf: (id) => id }).sentence}</span>
              </button>
            </li>
          );
        })}
      </ul>
      <div className="flex shrink-0 flex-col gap-0.5 border-t border-line px-2.5 py-2.5">
        <button type="button" aria-current={section === 'history' ? 'page' : undefined} onClick={() => onSection('history')} className={`${item(section === 'history')} h-9`}>
          <HistoryIcon size={16} aria-hidden="true" />
          {t.history}
        </button>
        <button type="button" aria-current={section === 'settings' ? 'page' : undefined} onClick={() => onSection('settings')} className={`${item(section === 'settings')} h-9`}>
          <SettingsIcon size={16} aria-hidden="true" />
          {t.settings}
        </button>
        {hidden > 0 && (
          <button type="button" onClick={() => onSection('settings')} className="mt-1 px-2.5 py-1 text-left text-2xs text-ink-3 hover:text-ink-2">
            {t.oldInstallsHidden(hidden)}
          </button>
        )}
      </div>
    </nav>
  );
}

const toneIcon: Record<CardTone, ReactNode> = {
  ok: <CheckCircle2 size={20} className="text-ok" />,
  attention: <AlertTriangle size={20} className="text-warn" />,
  problem: <OctagonAlert size={20} className="text-bad" />,
  idle: <CircleDashed size={20} className="text-ink-3" />,
};

export function VersionPage({
  versionId,
  onAction,
  openAccount,
}: {
  versionId: string;
  onAction: (action: CardAction, detail: VersionDetail) => void;
  /** Dev only: open this account's Details on arrival. */
  openAccount?: string;
}) {
  const { backend, scan, refreshScan, now } = useApp();
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [details, setDetails] = useState<string | null>(openAccount ?? null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(() => backend.versionDetail({ versionId }).then(setDetail), [backend, versionId]);
  useEffect(() => {
    void load();
  }, [load, scan]);

  if (!detail || detail.version.id !== versionId) return <div className="h-[200px]" />;
  const code = detail.version.code;
  const info = versionInfo(code);
  const nameOf = (id: string) => {
    const a = detail.accounts.find((x) => x.id === id);
    return a ? displayName(a) : id;
  };
  const card = cardView(detail.card, {
    versionLabel: versionLabel(code),
    nameOf,
    checked: detail.card.kind === 'upToDate' ? checkedText(detail.card.checkedAt, now()) : undefined,
  });
  const groups = groupAccounts(detail.accounts);
  const open = detail.accounts.find((a) => a.id === details) ?? null;

  const act = async (action: CardAction) => {
    setBusy(true);
    try {
      await onAction(action, detail);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fade-in">
      <section aria-labelledby="version-title" className="rounded-[var(--radius-card)] border border-line bg-surface">
        <div className="flex items-center gap-4 px-5 py-3">
          <VersionIcon code={code} size={44} ring="var(--color-surface)" />
          <div className="min-w-0">
            <h1 id="version-title" className="text-[20px] leading-tight font-semibold tracking-[-0.01em] text-ink">
              <VersionName code={code} />
            </h1>
            {info.subtitle && <p className="text-[13px] text-ink-2">{info.subtitle}</p>}
          </div>
        </div>
        <div className="flex min-h-[60px] items-center gap-4 border-t border-line px-5 py-3">
          <span className="shrink-0 self-start pt-px" aria-hidden="true">
            {toneIcon[card.tone]}
          </span>
          <div className="min-w-0 flex-1" role="status">
            <p className={`text-[15px] leading-snug text-ink ${card.sentence.length > 70 ? "" : "font-medium"}`}>{card.sentence}</p>
            {card.meta && <p className="mt-0.5 text-[13px] text-ink-2">{card.meta}</p>}
          </div>
          {(card.primary || card.secondary) && (
            <div className="flex shrink-0 items-center gap-2">
              {card.secondary && (
                <Button variant={card.primary ? 'quiet' : 'secondary'} onClick={() => void act(card.secondary!.action)}>
                  {card.secondary.label}
                </Button>
              )}
              {card.primary && (
                <Button variant="primary" busy={busy} onClick={() => void act(card.primary!.action)}>
                  {card.primary.label}
                </Button>
              )}
            </div>
          )}
        </div>
      </section>

      {detail.accounts.length > 0 && (
        <section className="mt-5" aria-labelledby="accounts-title">
          <h2 id="accounts-title" className="mb-2 text-[13px] font-semibold text-ink-2">
            {t.accounts}
          </h2>
          <div className="overflow-hidden rounded-[var(--radius-card)] border border-line">
            {groups.map((g, gi) => (
              <div key={g.key}>
                {groups.length > 1 && (
                  <div className={`bg-canvas px-4 pt-2 pb-1 text-2xs font-semibold tracking-[0.02em] text-ink-3 ${gi > 0 ? 'border-t border-line' : ''}`}>
                    {g.title}
                  </div>
                )}
                <ul>
                  {g.accounts.map((a, i) => (
                    <li key={a.id} className={i > 0 || groups.length > 1 ? 'border-t border-line' : ''}>
                      <AccountRow account={a} onOpen={() => setDetails(a.id)} />
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </div>
        </section>
      )}

      {open && (
        <Details
          key={open.id}
          account={open}
          detail={detail}
          onClose={() => setDetails(null)}
          onChanged={async () => {
            await refreshScan();
          }}
        />
      )}
    </div>
  );
}

function AccountRow({ account, onOpen }: { account: AccountView; onOpen: () => void }) {
  const { now } = useApp();
  const status = accountStatus(account);
  return (
    <button
      type="button"
      onClick={onOpen}
      aria-haspopup="dialog"
      className="group flex min-h-[54px] w-full items-center gap-4 bg-surface px-4 py-1.5 text-left transition-colors duration-150 hover:bg-hover"
    >
      <span className="min-w-0 flex-1">
        <AccountText account={account} now={now()} />
      </span>
      <AccountIds account={account} />
      <span className="flex w-[168px] shrink-0 justify-end max-[940px]:w-[150px]">
        <StatusLabel status={status} reason={account.reason ? reasonText[account.reason] : null} />
      </span>
      <ChevronRight size={16} className="shrink-0 text-ink-3 transition-transform duration-150 group-hover:translate-x-0.5 group-hover:text-ink-2" aria-hidden="true" />
    </button>
  );
}

function Details({
  account,
  detail,
  onClose,
  onChanged,
}: {
  account: AccountView;
  detail: VersionDetail;
  onClose: () => void;
  onChanged: () => Promise<void>;
}) {
  const { backend, now } = useApp();
  const ref = useRef<HTMLDialogElement>(null);
  const [nick, setNick] = useState(account.nickname ?? '');
  const [saving, setSaving] = useState(false);
  const status = accountStatus(account);
  const name = displayName(account);
  const locked = account.reason === 'setUpByAnotherTool' || account.reason === 'managedByAnotherProgram' || account.reason === 'unsupportedFolderSetting';
  const lookOnly = detail.card.kind === 'lookOnly';

  useEffect(() => {
    const d = ref.current;
    if (d && !d.open) d.showModal();
  }, []);

  const notes: string[] = [];
  switch (account.reason) {
    case 'gameUpdateUndid':
      notes.push(t.stakeUndid(name, false));
      break;
    case 'sharingBroke':
      notes.push(t.stakeBroke(name));
      break;
    case 'playedWhileOff':
      notes.push(t.playedWhileOff(name));
      break;
    case 'staleCopy':
      notes.push(t.staleCopyRow);
      break;
    case 'setUpByAnotherTool':
      notes.push(t.setUpByAnotherToolNote);
      break;
    case 'managedByAnotherProgram':
      notes.push(t.managedByAnotherProgram(name));
      break;
    case 'unsupportedFolderSetting':
      notes.push(t.unsupportedFolderSetting(name));
      break;
    case 'differentLogin':
      notes.push(t.differentLogin);
      break;
    default:
      break;
  }
  if (account.notes.includes('ownAddonSettings')) notes.push(t.ownAddonSettings);
  if (account.notes.includes('copiesKeepChangingBack')) notes.push(t.copiesKeepChangingBack(name));

  return (
    <dialog
      ref={ref}
      aria-labelledby="details-title"
      onClose={onClose}
      onClick={(e) => {
        if (e.target === ref.current) ref.current?.close();
      }}
      className="sheet-in m-0 ml-auto h-full max-h-full w-[400px] max-w-[92vw] border-0 border-l border-line bg-surface p-0 text-ink"
    >
      <div className="flex h-full flex-col">
        <div className="flex items-start gap-3 border-b border-line px-6 pt-5 pb-4">
          <div className="min-w-0 flex-1">
            <h2 id="details-title" tabIndex={-1} autoFocus className="text-[18px] leading-snug font-semibold text-ink outline-none">
              {accountTitle(account)}
            </h2>
            <p className="mt-0.5 text-[13px] text-ink-2">{accountMeta(account, now())}</p>
            <p className="mt-1.5 text-2xs text-ink-3">
              <span className="font-medium text-ink-2">{account.licenceName}</span>
              <span className="mx-1.5">·</span>
              {account.folder}
            </p>
          </div>
          <button
            type="button"
            onClick={() => ref.current?.close()}
            aria-label={t.close}
            className="-mr-2 flex h-8 w-8 items-center justify-center rounded-lg text-ink-2 hover:bg-hover hover:text-ink"
          >
            <X size={18} />
          </button>
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto px-6 py-5">
          <StatusLabel status={status} reason={account.reason ? reasonText[account.reason] : null} align="left" />
          {account.isMain && <p className="mt-2 text-[13px] text-ink-2">{t.isMainNote}</p>}
          {notes.map((n) => (
            <p key={n} className="mt-2.5 text-[13px] leading-snug text-ink-2">
              {n}
            </p>
          ))}

          {!account.isMain && (
            <>
              <h3 className="mt-6 mb-2 text-[13px] font-semibold text-ink-2">{t.sharedWithThisAccount}</h3>
              {account.shared.length === 0 ? (
                <p className="text-[13px] text-ink-3">{t.nothingSharedYet}</p>
              ) : (
                <ul className="grid grid-cols-2 gap-x-4 gap-y-1.5 text-[13px]">
                  {thingOrder.map((x) => {
                    const on = account.shared.includes(x);
                    return (
                      <li key={x} className={`flex items-center gap-2 ${on ? 'text-ink' : 'text-ink-3'}`}>
                        <span aria-hidden="true" className={`h-1.5 w-1.5 rounded-full ${on ? 'bg-ok' : 'bg-line-strong'}`} />
                        {thingLabel[x]}
                        <span className="sr-only">{on ? '' : `(${t.status.notIncluded})`}</span>
                      </li>
                    );
                  })}
                </ul>
              )}
            </>
          )}

          <form
            className="mt-6"
            onSubmit={async (e) => {
              e.preventDefault();
              setSaving(true);
              await backend.setAccountPrefs({ versionId: detail.version.id, accountId: account.id, nickname: nick });
              await onChanged();
              setSaving(false);
            }}
          >
            <label htmlFor="nickname" className="mb-1.5 block text-[13px] font-semibold text-ink-2">
              {t.nickname}
            </label>
            <div className="flex gap-2">
              <input
                id="nickname"
                value={nick}
                maxLength={32}
                onChange={(e) => setNick(e.target.value)}
                placeholder={account.licenceName}
                aria-describedby="nickname-hint"
                className="h-9 min-w-0 flex-1 rounded-lg border border-line-strong bg-canvas px-3 text-[14px] text-ink placeholder:text-ink-3 hover:border-[#3a4860] focus-visible:border-focus"
              />
              <Button type="submit" busy={saving} disabled={nick.trim() === (account.nickname ?? '')}>
                {t.save}
              </Button>
            </div>
            <p id="nickname-hint" className="mt-1.5 text-2xs text-ink-3">
              {t.nicknameHint}
            </p>
          </form>

          {!account.isMain && (
            <div className="mt-6 border-t border-line pt-5">
              <Switch
                label={t.include}
                checked={account.include}
                disabled={locked || lookOnly}
                onChange={async (on) => {
                  await backend.setAccountPrefs({ versionId: detail.version.id, accountId: account.id, include: on });
                  await onChanged();
                }}
              />
            </div>
          )}
        </div>
      </div>
    </dialog>
  );
}
