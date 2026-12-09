import { useEffect, useMemo, useState } from 'react';
import { Check, ChevronDown, Info, ShieldCheck } from 'lucide-react';
import type { AccountView, MainProposal, MainWarning, Plan, ShareSet, VersionCode, VersionDetail } from '../api/types';
import { useApp } from '../state/app';
import { FocusedLayout, ScreenTitle } from '../components/Layout';
import { Button } from '../components/Button';
import { Notice } from '../components/Notice';
import { Switch } from '../components/Switch';
import { VersionIcon, VersionName } from '../components/VersionIcon';
import { AccountIds, AccountText } from '../components/AccountText';
import { StatusLabel } from '../components/Status';
import { accountMeta, displayName } from '../logic/format';
import { losesLine, sharedLine, thingOrder } from '../logic/loses';
import { groupAccounts } from '../logic/groups';
import { versionInfo, versionLabel } from '../logic/versions';
import { t, thingHint, thingLabel, thingName } from '../text/en';
import type { Job } from './Working';

export type FirstRunStep = 'main' | 'pick' | 'review' | 'change';

export function FirstRun({
  versionId,
  laterVersions,
  initialStep = 'main',
  onStart,
  onChangeMain,
}: {
  versionId: string;
  laterVersions: VersionCode[];
  initialStep?: FirstRunStep;
  onStart: (job: Job) => void;
  /** "Use WoW3 instead": runs Change main with that account. */
  onChangeMain: (newMain: string) => void;
}) {
  const { backend } = useApp();
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [proposal, setProposal] = useState<MainProposal | null>(null);
  const [mainId, setMainId] = useState<string | null>(null);
  const [step, setStep] = useState<'main' | 'pick' | 'review'>(initialStep === 'change' ? 'review' : initialStep);
  const [warning, setWarning] = useState<MainWarning | null>(null);
  const [acceptWarning, setAcceptWarning] = useState(false);

  useEffect(() => {
    let live = true;
    void Promise.all([backend.versionDetail({ versionId }), backend.proposeMain({ versionId })]).then(([d, p]) => {
      if (!live) return;
      setDetail(d);
      setProposal(p);
      setMainId(p.accountId);
      if (p.warning === 'othersShareAnother' && initialStep === 'main') setWarning('othersShareAnother');
    });
    return () => {
      live = false;
    };
  }, [backend, versionId, initialStep]);

  if (!detail || !proposal || !mainId) return <FocusedLayout>{null}</FocusedLayout>;
  const main = detail.accounts.find((a) => a.id === mainId)!;
  const code = detail.version.code;

  const confirmMain = async (id: string) => {
    const w = await backend.checkMain({ versionId, accountId: id });
    if (w && !acceptWarning) {
      setWarning(w);
      return;
    }
    setWarning(null);
    setStep('review');
  };

  if (step === 'review') {
    return (
      <Review
        detail={detail}
        mainId={mainId}
        laterVersions={laterVersions}
        openChange={initialStep === 'change'}
        onBack={() => setStep('main')}
        onShare={async (include, share, skipReadOnly) => {
          await backend.setMain({ versionId, accountId: mainId, acceptWarning });
          const plan = await backend.buildPlan({ versionId, kind: 'share', include, share, skipReadOnly });
          onStart({ versionId, kind: 'share', plan, req: { versionId, kind: 'share', include, share, skipReadOnly } });
        }}
      />
    );
  }

  const others = detail.accounts;
  const alt = proposal.alternative ? detail.accounts.find((a) => a.id === proposal.alternative) : undefined;
  const lowWarning = warning === 'noCharacters' || warning === 'littleAddonData';

  const footer =
    warning === 'othersShareAnother' && alt ? (
      <>
        <Button variant="primary" onClick={() => setWarning(null)}>
          {t.keepMain(displayName(main))}
        </Button>
        <Button onClick={() => onChangeMain(alt.id)}>{t.useInstead(displayName(alt))}</Button>
      </>
    ) : lowWarning ? (
      <>
        <Button
          variant="primary"
          onClick={() => {
            setWarning(null);
            setStep('pick');
          }}
        >
          {t.pickAnother}
        </Button>
        <Button
          onClick={() => {
            setAcceptWarning(true);
            setWarning(null);
            setStep('review');
          }}
        >
          {t.useItAnyway}
        </Button>
      </>
    ) : (
      <>
        <Button variant="primary" onClick={() => void confirmMain(mainId)}>
          {t.yesContinue}
        </Button>
        {step === 'main' && <Button onClick={() => setStep('pick')}>{t.pickAnother}</Button>}
      </>
    );

  return (
    <FocusedLayout footer={footer}>
      <ScreenTitle>{t.isThisYourMain}</ScreenTitle>
      {step === 'main' ? (
        <MainCard account={main} code={code} />
      ) : (
        <div role="radiogroup" aria-label={t.pickAnother} className="mt-6 grid grid-cols-2 gap-3">
          {others.map((a) => (
            <PickCard
              key={a.id}
              account={a}
              selected={a.id === mainId}
              onSelect={() => {
                setMainId(a.id);
                setWarning(null);
                setAcceptWarning(false);
              }}
            />
          ))}
        </div>
      )}
      {lowWarning && (
        <Notice tone="warn" className="rise-in mt-4" live>
          {t.mainWarning}
        </Notice>
      )}
      {warning === 'othersShareAnother' && (
        <Notice tone="info" className="rise-in mt-4" live>
          {t.alreadyShareMain(displayName(main))}
        </Notice>
      )}
    </FocusedLayout>
  );
}

function MainCard({ account, code }: { account: AccountView; code: VersionCode }) {
  const { now } = useApp();
  const v = versionInfo(code);
  const more = account.characterCount - account.characters.length;
  return (
    <div className="rise-in mt-6 overflow-hidden rounded-[var(--radius-card)] border border-line bg-surface">
      <div className="flex items-center gap-3 border-b border-line px-5 py-3.5">
        <VersionIcon code={code} size={44} ring="var(--color-surface)" />
        <div className="min-w-0">
          <VersionName code={code} className="text-[16px] font-semibold text-ink" />
          {v.subtitle && <div className="text-[13px] text-ink-2">{v.subtitle}</div>}
        </div>
      </div>
      <div className="flex items-start justify-between gap-6 px-5 py-5">
        <div className="min-w-0">
          {account.characters.length ? (
            <ul className="flex flex-col gap-0.5">
              {account.characters.map((c, i) => (
                <li key={c} className={i === 0 ? 'text-[20px] font-semibold text-ink' : 'text-[16px] text-ink'}>
                  {c}
                </li>
              ))}
              {more > 0 && <li className="text-[14px] text-ink-2">{t.andMore(more)}</li>}
            </ul>
          ) : (
            <div className="text-[18px] font-semibold text-ink">{account.licenceName}</div>
          )}
          <p className="mt-3 text-[13px] text-ink-2">{accountMeta(account, now())}</p>
        </div>
        <AccountIds account={account} />
      </div>
    </div>
  );
}

export function PickCard({ account, selected, onSelect }: { account: AccountView; selected: boolean; onSelect: () => void }) {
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
        const radios = [...(e.currentTarget.parentElement?.querySelectorAll<HTMLButtonElement>('[role=radio]') ?? [])];
        const i = radios.indexOf(e.currentTarget);
        const next = radios[(i + (e.key === 'ArrowDown' || e.key === 'ArrowRight' ? 1 : radios.length - 1)) % radios.length];
        next.focus();
        next.click();
      }}
      tabIndex={selected ? 0 : -1}
      className={`relative flex min-h-[92px] flex-col items-start gap-2 rounded-[var(--radius-card)] border px-4 py-3.5 text-left transition-colors duration-150 ${
        selected ? 'border-gold bg-raised' : 'border-line bg-surface hover:border-line-strong hover:bg-hover'
      }`}
    >
      <span className="flex w-full items-start justify-between gap-3">
        <AccountText account={account} now={now()} />
        <span
          className={`mt-0.5 flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded-full border ${
            selected ? 'border-gold bg-gold text-on-gold' : 'border-line-strong'
          }`}
        >
          {selected && <Check size={12} strokeWidth={3} />}
        </span>
      </span>
      <span className="text-2xs text-ink-3">
        <span className="font-medium text-ink-2">{account.licenceName}</span>
        <span className="mx-1.5">·</span>
        {account.folder}
      </span>
    </button>
  );
}

function Review({
  detail,
  mainId,
  laterVersions,
  openChange,
  onBack,
  onShare,
}: {
  detail: VersionDetail;
  mainId: string;
  laterVersions: VersionCode[];
  openChange: boolean;
  onBack: () => void;
  onShare: (include: string[], share: ShareSet, skipReadOnly: string[]) => Promise<void>;
}) {
  const { backend, settings, now } = useApp();
  const [share, setShare] = useState<ShareSet>(settings.share);
  const [changing, setChanging] = useState(openChange);
  const others = useMemo(() => detail.accounts.filter((a) => a.id !== mainId), [detail, mainId]);
  const [include, setInclude] = useState<Record<string, boolean>>(() =>
    Object.fromEntries(others.map((a) => [a.id, a.include])),
  );
  const [plan, setPlan] = useState<Plan | null>(null);
  const [answers, setAnswers] = useState<Record<string, 'replace' | 'skip'>>({});
  const [busy, setBusy] = useState(false);
  const main = detail.accounts.find((a) => a.id === mainId)!;
  const code = detail.version.code;

  useEffect(() => {
    let live = true;
    void backend
      .buildPlan({ versionId: detail.version.id, kind: 'share', include: others.map((a) => a.id), share: settings.share, newMain: mainId })
      .then((p) => live && setPlan(p));
    return () => {
      live = false;
    };
  }, [backend, detail, others, mainId, settings.share]);

  const notesFor = (id: string) => plan?.accounts.find((a) => a.accountId === id)?.notes ?? [];
  const unanswered = others.some(
    (a) => include[a.id] && notesFor(a.id).some((n) => n.kind === 'readOnly') && !answers[a.id],
  );
  const groups = groupAccounts([main, ...others]);
  const nothingOn = !thingOrder.some((x) => share[x]);
  const noneIncluded = !others.some((a) => include[a.id]);

  return (
    <FocusedLayout
      footer={
        <>
          <Button
            variant="primary"
            busy={busy}
            disabled={unanswered || nothingOn || noneIncluded}
            onClick={async () => {
              setBusy(true);
              await onShare(
                others.filter((a) => include[a.id]).map((a) => a.id),
                share,
                Object.entries(answers).filter(([, v]) => v === 'skip').map(([k]) => k),
              );
            }}
          >
            {t.shareNow}
          </Button>
          <Button onClick={onBack}>{t.back}</Button>
          <p className="ml-auto flex max-w-[300px] items-start gap-2 text-2xs leading-snug text-ink-2">
            {unanswered ? (
              <Info size={15} className="mt-px shrink-0 text-warn" aria-hidden="true" />
            ) : (
              <ShieldCheck size={15} className="mt-px shrink-0 text-ok" aria-hidden="true" />
            )}
            {unanswered ? t.answerFirst : t.backedUpFirst}
          </p>
        </>
      }
    >
      <div className="mb-3 flex items-center gap-2.5 text-[14px] text-ink-2">
        <VersionIcon code={code} size={32} />
        <VersionName code={code} />
      </div>
      <ScreenTitle>{t.whatWillHappen}</ScreenTitle>

      <div className="mt-5 rounded-[var(--radius-card)] border border-line bg-surface">
        <div className="flex items-center justify-between gap-4 px-4 py-3">
          <p className="text-[14px] text-ink">{sharedLine(share)}</p>
          <Button
            variant="quiet"
            size="sm"
            aria-expanded={changing}
            onClick={() => setChanging((c) => !c)}
            icon={<ChevronDown size={14} className={`transition-transform duration-150 ${changing ? 'rotate-180' : ''}`} />}
          >
            {t.change}
          </Button>
        </div>
        {changing && (
          <div className="fade-in grid grid-cols-2 gap-x-8 gap-y-3 border-t border-line px-4 py-4">
            {thingOrder.map((thing) => (
              <Switch
                key={thing}
                label={thingLabel[thing]}
                hint={thingHint[thing]}
                checked={share[thing]}
                onChange={(on) => setShare((s) => ({ ...s, [thing]: on }))}
              />
            ))}
          </div>
        )}
      </div>

      <div className="mt-4 overflow-hidden rounded-[var(--radius-card)] border border-line">
        {groups.map((g, gi) => (
          <div key={g.key}>
            {groups.length > 1 && (
              <div
                className={`bg-canvas px-4 pt-2.5 pb-1.5 text-2xs font-semibold tracking-[0.02em] text-ink-3 ${gi > 0 ? 'border-t border-line' : ''}`}
              >
                {g.title}
              </div>
            )}
            {g.accounts.map((a) => a.id === mainId ? (
              <div key={a.id} className={`flex items-center gap-4 bg-surface px-4 py-3 ${groups.length > 1 ? 'border-t border-line' : ''}`}>
                <div className="min-w-0 flex-1">
                  <AccountText account={a} now={now()} />
                </div>
                <span className="flex shrink-0 items-center gap-5">
                  <AccountIds account={a} />
                  <span className="flex w-[52px] justify-center">
                    <StatusLabel status="main" />
                  </span>
                </span>
              </div>
            ) : (
              <ReviewRow
                key={a.id}
                account={a}
                share={share}
                included={include[a.id]}
                onInclude={(on) => setInclude((s) => ({ ...s, [a.id]: on }))}
                notes={notesFor(a.id)}
                answer={answers[a.id]}
                onAnswer={(v) => setAnswers((s) => ({ ...s, [a.id]: v }))}
              />
            ))}
          </div>
        ))}
      </div>

      {laterVersions.length > 0 && (
        <ul className="mt-6 flex flex-col gap-2 border-t border-line pt-4">
          {laterVersions.map((c) => (
            <li key={c} className="flex items-center gap-2.5 text-[13px] text-ink-2">
              <VersionIcon code={c} size={24} />
              {t.setUpLater(versionLabel(c))}
            </li>
          ))}
        </ul>
      )}
    </FocusedLayout>
  );
}

function ReviewRow({
  account,
  share,
  included,
  onInclude,
  notes,
  answer,
  onAnswer,
}: {
  account: AccountView;
  share: ShareSet;
  included: boolean;
  onInclude: (on: boolean) => void;
  notes: Plan['accounts'][number]['notes'];
  answer?: 'replace' | 'skip';
  onAnswer: (v: 'replace' | 'skip') => void;
}) {
  const { now } = useApp();
  const name = displayName(account);
  const already = notes.some((n) => n.kind === 'alreadyShared');
  const lose = already ? t.alreadyShared : losesLine(account.ownThings, share);
  return (
    <div className="flex items-start gap-4 border-t border-line bg-surface px-4 py-3">
      <div className={`min-w-0 flex-1 ${included ? '' : 'opacity-60'}`}>
        <AccountText account={account} now={now()} />
        {included ? (
          <p className="mt-1 text-[13px] text-ink-2">{lose}</p>
        ) : (
          <div className="mt-1">
            <StatusLabel status="notIncluded" align="left" />
          </div>
        )}
        {notes.map((n, i) => {
          if (n.kind === 'alreadyShared' || n.kind === 'ownAddonSettings') return null;
          if (n.kind === 'differentLogin')
            return (
              <p key={i} className="mt-1 text-[13px] text-warn-ink">
                {t.differentLogin}
              </p>
            );
          if (!included) return null;
          if (n.kind === 'strayFile')
            return (
              <p key={i} className="mt-1 text-[13px] text-ink-2">
                {t.strayFile(name)}
              </p>
            );
          if (n.kind === 'changedMoreRecently')
            return (
              <p key={i} className="mt-1 text-[13px] text-warn-ink">
                {t.changedMoreRecently(name, thingName[n.thing])}
              </p>
            );
          return (
            <div key={i} className="mt-2 rounded-lg border border-warn/40 bg-warn/8 px-3 py-2.5">
              <p className="text-[13px] text-ink">{t.readOnly(name, thingName[n.thing])}</p>
              {answer ? (
                <p className="mt-1.5 flex items-center gap-2 text-[13px] text-ink-2">
                  <Check size={14} className="text-ok" aria-hidden="true" />
                  {answer === 'replace' ? t.willReplace : t.willSkip}
                  <button type="button" className="ml-1 text-ink-2 underline underline-offset-2 hover:text-ink" onClick={() => onAnswer(answer === 'replace' ? 'skip' : 'replace')}>
                    {answer === 'replace' ? t.skip : t.replaceIt}
                  </button>
                </p>
              ) : (
                <div className="mt-2 flex gap-2">
                  <Button size="sm" onClick={() => onAnswer('replace')}>
                    {t.replaceIt}
                  </Button>
                  <Button size="sm" variant="quiet" onClick={() => onAnswer('skip')}>
                    {t.skip}
                  </Button>
                </div>
              )}
            </div>
          );
        })}
      </div>
      <span className="flex shrink-0 items-center gap-5 pt-0.5">
        <AccountIds account={account} />
        <span className="flex w-[52px] flex-col items-center gap-1">
          <Switch hideLabel label={`${t.include} ${name}`} checked={included} onChange={onInclude} />
          <span aria-hidden="true" className="text-2xs leading-none text-ink-3">
            {t.include}
          </span>
        </span>
      </span>
    </div>
  );
}
