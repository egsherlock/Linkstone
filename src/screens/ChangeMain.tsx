import { useEffect, useState } from 'react';
import type { Plan, VersionDetail } from '../api/types';
import { useApp } from '../state/app';
import { FocusedLayout, ScreenTitle } from '../components/Layout';
import { Button } from '../components/Button';
import { Notice } from '../components/Notice';
import { VersionIcon, VersionName } from '../components/VersionIcon';
import { accountStatus } from '../logic/status';
import { displayName } from '../logic/format';
import { t } from '../text/en';
import { PickCard } from './FirstRun';
import type { Job } from './Working';

/** DESIGN "Change main": pick, then one plain question, then progress. */
export function ChangeMain({
  versionId,
  preselect,
  mainSettingsMissing,
  onCancel,
  onStart,
  onHistory,
}: {
  versionId: string;
  preselect?: string;
  mainSettingsMissing?: boolean;
  onCancel: () => void;
  onStart: (job: Job) => void;
  onHistory: () => void;
}) {
  const { backend, settings } = useApp();
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [pick, setPick] = useState<string | null>(preselect ?? null);
  const [plan, setPlan] = useState<Plan | null>(null);
  const [winner, setWinner] = useState<'current' | 'newMainsOwn'>('current');

  useEffect(() => {
    void backend.versionDetail({ versionId }).then(setDetail);
  }, [backend, versionId]);

  useEffect(() => {
    if (!pick) return;
    let live = true;
    void backend
      .buildPlan({ versionId, kind: 'changeMain', include: [], share: settings.share, newMain: pick })
      .then((p) => live && setPlan(p));
    return () => {
      live = false;
    };
  }, [backend, versionId, pick, settings.share]);

  if (!detail) return <FocusedLayout>{null}</FocusedLayout>;
  const candidates = detail.accounts.filter((a) => !a.isMain);
  const picked = candidates.find((a) => a.id === pick);
  const name = picked ? displayName(picked) : '';
  const needsFixing = picked ? accountStatus(picked) === 'needsFixing' : false;
  const asksWhich = !!plan && plan.newMain === pick && plan.questions.some((q) => q.kind === 'whichSettingsWin');
  const ready = !!picked && !!plan && plan.newMain === pick && !needsFixing;

  const start = (w: 'current' | 'newMainsOwn') => {
    if (!plan || !pick) return;
    onStart({
      versionId,
      kind: 'changeMain',
      plan,
      req: { versionId, kind: 'changeMain', include: [], share: settings.share, newMain: pick, winner: w },
    });
  };

  const footer =
    ready && mainSettingsMissing ? (
      <>
        <Button variant="primary" onClick={() => start('newMainsOwn')}>
          {t.winnerOwn(name)}
        </Button>
        <Button onClick={onHistory}>{t.bringBack}</Button>
        <Button variant="quiet" onClick={onCancel}>
          {t.cancel}
        </Button>
      </>
    ) : (
      <>
        <Button variant="primary" disabled={!ready} onClick={() => start(asksWhich ? winner : 'current')}>
          {t.changeMainButton}
        </Button>
        <Button onClick={onCancel}>{t.cancel}</Button>
      </>
    );

  return (
    <FocusedLayout footer={footer}>
      <div className="mb-3 flex items-center gap-2.5 text-[14px] text-ink-2">
        <VersionIcon code={detail.version.code} size={32} />
        <VersionName code={detail.version.code} />
      </div>
      <ScreenTitle>{t.pickNewMain}</ScreenTitle>
      <div role="radiogroup" aria-label={t.pickNewMain} className="mt-6 grid grid-cols-2 gap-3">
        {candidates.map((a) => (
          <PickCard key={a.id} account={a} selected={a.id === pick} onSelect={() => setPick(a.id)} />
        ))}
      </div>

      {picked && needsFixing && (
        <Notice tone="bad" live className="rise-in mt-4">
          {t.changeMainRefused(name)}
        </Notice>
      )}
      {ready && mainSettingsMissing && (
        <Notice tone="bad" live className="rise-in mt-4">
          {t.mainSettingsMissing(name)}
        </Notice>
      )}
      {ready && !mainSettingsMissing && !asksWhich && (
        <Notice tone="info" live className="rise-in mt-4">
          {t.changeMainSimple(name)}
        </Notice>
      )}
      {ready && !mainSettingsMissing && asksWhich && (
        <fieldset className="rise-in mt-4 rounded-[var(--radius-card)] border border-line-strong bg-raised px-4 py-4">
          <legend className="sr-only">{t.changeMainWhich(name)}</legend>
          <p className="text-[14px] font-medium text-ink" aria-hidden="true">
            {t.changeMainWhich(name)}
          </p>
          <div className="mt-3 flex flex-col gap-2">
            {(['current', 'newMainsOwn'] as const).map((w) => (
              <label
                key={w}
                className={`flex cursor-pointer items-center gap-3 rounded-lg border px-3 py-2.5 text-[14px] ${
                  winner === w ? 'border-gold bg-surface text-ink' : 'border-line bg-surface text-ink-2 hover:border-line-strong'
                }`}
              >
                <input
                  type="radio"
                  name="winner"
                  checked={winner === w}
                  onChange={() => setWinner(w)}
                  className="h-4 w-4 accent-[var(--color-gold)]"
                />
                {w === 'current' ? t.winnerCurrent : t.winnerOwn(name)}
              </label>
            ))}
          </div>
          <p className="mt-3 text-[13px] text-ink-2">{t.otherSetKept}</p>
        </fieldset>
      )}
    </FocusedLayout>
  );
}
