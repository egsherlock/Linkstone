import { useEffect, useMemo, useState } from 'react';
import type { AccountView, Plan, UiError, VersionDetail } from '../api/types';
import { ActionNotice, ReadFailed } from '../components/Failure';
import { toUiError } from '../logic/failure';
import { useApp } from '../state/app';
import { Footer, FooterNote, FocusedLayout, ScreenTitle, StepFooter, VersionEyebrow } from '../components/Layout';
import { Button, TextButton } from '../components/Button';
import { InlineNote } from '../components/Notice';
import { AccountCard } from '../components/Account';
import { RadioMark } from '../components/RadioMark';
import { accountStatus, versionState } from '../logic/status';
import { compareAccountsByPlay, displayNames } from '../logic/accounts';
import { labelOf } from '../logic/versions';
import { t } from '../text/en';
import type { Job } from './jobs';

/** Change main (FLOW 5.4): pick, then confirm, then the run. */
export function ChangeMain({
  versionId,
  preselect,
  initialStep = 'pick',
  mainSettingsMissing,
  onCancel,
  onStart,
  onHistory,
  onFixFirst,
}: {
  versionId: string;
  preselect?: string;
  initialStep?: 'pick' | 'confirm';
  mainSettingsMissing?: boolean;
  onCancel: () => void;
  onStart: (job: Job) => void;
  onHistory: () => void;
  onFixFirst: (accountId: string) => Promise<void> | void;
}) {
  const { backend, settings, now, info } = useApp();
  // The look-only build cannot build this plan: the screens stay, and the last button answers with the note.
  const lookOnly = !!info.lookOnly;
  const [previewKey, setPreviewKey] = useState(0);
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [pick, setPick] = useState<string | null>(preselect ?? null);
  const [plan, setPlan] = useState<Plan | null>(null);
  const [winner, setWinner] = useState<'current' | 'newMainsOwn'>('current');
  const [step, setStep] = useState<'pick' | 'confirm'>(preselect ? initialStep : 'pick');
  const [dir, setDir] = useState(1);
  const [readError, setReadError] = useState<{ what: string; error: UiError } | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [actionError, setActionError] = useState<UiError | null>(null);
  const fixFirst = (id: string) => {
    setActionError(null);
    void Promise.resolve(onFixFirst(id)).catch((e) => setActionError(toUiError(e)));
  };

  useEffect(() => {
    backend.versionDetail({ versionId }).then(setDetail, (e) => setReadError({ what: t.readWhat.version, error: toUiError(e) }));
  }, [backend, versionId, attempt]);

  useEffect(() => {
    if (!pick || lookOnly) return;
    let live = true;
    backend.buildPlan({ versionId, kind: 'changeMain', include: [], link: settings.link, newMain: pick }).then(
      (p) => live && setPlan(p),
      (e) => live && setReadError({ what: t.readWhat.plan, error: toUiError(e) }),
    );
    return () => {
      live = false;
    };
  }, [backend, versionId, pick, settings.link, attempt, lookOnly]);

  const names = useMemo(() => displayNames(detail?.accounts ?? []), [detail]);
  if (readError)
    return (
      <FocusedLayout footer={<Footer onEscape={onCancel} companion={<Button onClick={onCancel}>{t.cancel}</Button>} />}>
        <ScreenTitle>{t.changeMainTitle}</ScreenTitle>
        <ReadFailed
          className="mt-6"
          what={readError.what}
          error={readError.error}
          onRetry={() => {
            setReadError(null);
            setAttempt((n) => n + 1);
          }}
        />
      </FocusedLayout>
    );
  if (!detail) return <FocusedLayout>{null}</FocusedLayout>;
  const nameOf = (id: string) => names.get(id) ?? id;
  const state = versionState(detail.card, detail.main);
  const candidates = detail.accounts.filter((a) => !a.isMain).sort(compareAccountsByPlay);
  const picked = candidates.find((a) => a.id === pick);
  const name = picked ? nameOf(picked.id) : '';
  const mainName = detail.main ? nameOf(detail.main) : '';
  const needsFixing = picked ? accountStatus(picked, state) === 'needsFixing' : false;
  const asksWhich = !!plan && plan.newMain === pick && plan.questions.some((q) => q.kind === 'whichSettingsWin');
  const ready = !!picked && !needsFixing && (lookOnly || (!!plan && plan.newMain === pick));
  const version = labelOf(detail.version);

  const start = (w: 'current' | 'newMainsOwn') => {
    if (lookOnly) {
      setActionError({ code: 'notAvailableYet' });
      setPreviewKey((k) => k + 1);
      return;
    }
    if (!plan || !pick) return;
    onStart({ versionId, kind: 'changeMain', plan, req: { versionId, kind: 'changeMain', include: [], link: settings.link, newMain: pick, winner: w } });
  };
  const go = (s: 'pick' | 'confirm') => {
    setDir(s === 'confirm' ? 1 : -1);
    setStep(s);
  };

  const pickFooter = (
    <Footer
      onEscape={onCancel}
      left={
        !picked ? (
          <FooterNote tone="hint">{t.pickFirst}</FooterNote>
        ) : needsFixing ? (
          <FooterNote tone="answer">
            {t.changeMainRefused(name)}{' '}
            <TextButton onClick={() => fixFirst(picked.id)}>{t.fixFirst(name)}</TextButton>
          </FooterNote>
        ) : undefined
      }
      companion={<Button onClick={onCancel}>{t.cancel}</Button>}
      main={
        <Button variant="primary" main disabled={!ready} onClick={() => go('confirm')}>
          {t.continue}
        </Button>
      }
    />
  );
  const confirmFooter = mainSettingsMissing ? (
    <Footer
      onEscape={() => go('pick')}
      left={
        <Button variant="quiet" className="-ml-3" onClick={onHistory}>
          {t.undoFromHistory}
        </Button>
      }
      companion={<Button onClick={() => go('pick')}>{t.back}</Button>}
      main={
        <Button variant="primary" main onClick={() => start('newMainsOwn')}>
          {t.useOwnSettings(name)}
        </Button>
      }
    />
  ) : (
    <Footer
      onEscape={() => go('pick')}
      companion={<Button onClick={() => go('pick')}>{t.back}</Button>}
      main={
        <Button variant="primary" main disabled={!ready} onClick={() => start(asksWhich ? winner : 'current')}>
          {t.changeMain}
        </Button>
      }
    />
  );

  return (
    <FocusedLayout step={step} dir={dir}>
        {step === 'pick' ? (
          <>
            <StepFooter>{pickFooter}</StepFooter>
            <VersionEyebrow code={detail.version.code} label={version} />
            <ScreenTitle>{t.changeMainTitle}</ScreenTitle>
            {mainName && <p className="mt-2 text-[15px] text-ink-2">{t.changeMainNow(mainName)}</p>}
            <div role="radiogroup" aria-label={t.changeMainTitle} className="mt-6 flex flex-col gap-2">
              {candidates.map((a, i) => (
                <Choice key={a.id} account={a} name={nameOf(a.id)} selected={a.id === pick} focusable={a.id === pick || (!picked && i === 0)} onSelect={() => setPick(a.id)} now={now()} />
              ))}
            </div>
            {picked && needsFixing && (
              <div className="rise-in mt-4 flex items-center gap-4">
                <InlineNote tone="warn" className="flex-1">
                  {t.changeMainRefused(name)}
                </InlineNote>
                <Button size="sm" onClick={() => fixFirst(picked.id)}>
                  {t.fixFirst(name)}
                </Button>
              </div>
            )}
            {actionError && <ActionNotice className="mt-4" error={actionError} name={name} version={version} onDismiss={() => setActionError(null)} onHistory={onHistory} />}
          </>
        ) : (
          <>
            <StepFooter>{confirmFooter}</StepFooter>
            <VersionEyebrow code={detail.version.code} label={version} />
            {lookOnly && <ActionNotice key={previewKey} className="mb-5" error={{ code: 'notAvailableYet' }} />}
            <ScreenTitle>{t.confirmTitle(name)}</ScreenTitle>
            {mainSettingsMissing ? (
              <p className="mt-3 max-w-[60ch] text-[15px] leading-relaxed text-ink">{t.mainSettingsMissing(mainName, name)}</p>
            ) : asksWhich ? (
              <fieldset className="mt-5">
                <legend className="text-[15px] leading-relaxed text-ink">{t.changeMainWhich(name)}</legend>
                <div className="mt-3 flex flex-col gap-2">
                  {(['current', 'newMainsOwn'] as const).map((w) => (
                    <label
                      key={w}
                      className={`press flex cursor-pointer items-center gap-3 rounded-[var(--radius-card)] border px-4 py-3 text-[14px] ${
                        winner === w ? 'border-accent bg-raised text-ink' : 'border-line bg-surface text-ink-2 hover:border-line-strong hover:bg-hover'
                      }`}
                    >
                      <input type="radio" name="winner" checked={winner === w} onChange={() => setWinner(w)} className="h-4 w-4 accent-[var(--color-accent)]" />
                      {w === 'current' ? t.winnerCurrent(mainName) : t.winnerOwn(name)}
                    </label>
                  ))}
                </div>
                <p className="mt-3 text-[13px] text-ink-2">{t.otherSetKept}</p>
              </fieldset>
            ) : (
              <p className="mt-3 max-w-[60ch] text-[15px] leading-relaxed text-ink">{t.changeMainSimple(name)}</p>
            )}
            <p className="mt-6 text-[13px] text-ink-2">{t.footerBackedUp}</p>
          </>
        )}
    </FocusedLayout>
  );
}

function Choice({ account, name, selected, focusable, onSelect, now }: { account: AccountView; name: string; selected: boolean; focusable: boolean; onSelect: () => void; now: Date }) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      tabIndex={focusable ? 0 : -1}
      onClick={onSelect}
      onKeyDown={(e) => {
        if (!['ArrowDown', 'ArrowRight', 'ArrowUp', 'ArrowLeft'].includes(e.key)) return;
        e.preventDefault();
        const all = [...(e.currentTarget.closest('[role=radiogroup]')?.querySelectorAll<HTMLButtonElement>('[role=radio]') ?? [])];
        const i = all.indexOf(e.currentTarget);
        const next = all[(i + (e.key === 'ArrowDown' || e.key === 'ArrowRight' ? 1 : all.length - 1)) % all.length];
        next?.focus();
        next?.click();
      }}
      className={`group press w-full rounded-[var(--radius-card)] border px-4 py-3 text-left [&:active:not(:disabled)]:scale-[0.99] ${
        selected ? 'border-accent bg-raised' : 'border-line bg-surface hover:border-line-strong hover:bg-hover'
      }`}
    >
      <AccountCard account={account} name={name} now={now} lead={<RadioMark selected={selected} />} />
    </button>
  );
}
