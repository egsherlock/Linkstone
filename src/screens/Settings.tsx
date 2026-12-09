import { useEffect, useState, type ReactNode } from 'react';
import { FolderPlus, ShieldCheck, Unlink, UserRoundCog } from 'lucide-react';
import type { Plan, UiError, VersionDetail, VersionSummary } from '../api/types';
import { ActionNotice } from '../components/Failure';
import { VersionIcon } from '../components/VersionIcon';
import { errorReport, toUiError } from '../logic/failure';
import { useApp } from '../state/app';
import { Button } from '../components/Button';
import { Switch } from '../components/Switch';
import { Modal } from '../components/Dialog';
import { CopyReportButton } from '../components/CopyReport';
import { SafePanel } from '../components/SafePanel';
import { InlineNote } from '../components/Notice';
import { displayNames } from '../logic/accounts';
import { formatBytes } from '../logic/time';
import { labelOf } from '../logic/versions';
import { t, thingHint, thingLabel } from '../text/en';
import type { Job } from './jobs';

function Group({ title, children, id, className = '' }: { title: string; children: ReactNode; id: string; className?: string }) {
  return (
    <section aria-labelledby={id} className={`mt-9 ${className}`}>
      <h2 id={id} className="mb-2 text-[13px] font-semibold text-ink-2">
        {title}
      </h2>
      <ul className="overflow-hidden rounded-[var(--radius-card)] border border-line">{children}</ul>
    </section>
  );
}

function Row({ children }: { children: ReactNode }) {
  return <li className="border-t border-line bg-surface px-4 py-3.5 first:border-t-0">{children}</li>;
}

function ActionRow({ label, hint, action }: { label: ReactNode; hint?: ReactNode; action: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-4">
      <div className="min-w-0">
        <p className="text-[14px] text-ink">{label}</p>
        {hint && <p className="text-[13px] text-ink-3">{hint}</p>}
      </div>
      {action}
    </div>
  );
}

/**
 * Settings (FLOW 7.5, CLARITY fix 10, DIRECTION ruling 13): this version as a
 * card headed by the version itself, then Linkstone, Help, and the separated
 * danger area.
 */
export function SettingsPage({
  version,
  canChange,
  onChangeMain,
  onStart,
  autoOpen,
}: {
  version: VersionSummary;
  /** False when the version is look-only or has no main yet. */
  canChange: boolean;
  onChangeMain: () => void;
  onStart: (job: Job) => void;
  /** Dev only: open a dialog on arrival. */
  autoOpen?: 'unlinkAll' | 'safe';
}) {
  const { backend, settings, setSettings, refreshScan, info } = useApp();
  const [unlink, setUnlink] = useState<Plan | null>(null);
  const [safe, setSafe] = useState(autoOpen === 'safe');
  const [added, setAdded] = useState(false);
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [error, setError] = useState<UiError | null>(null);
  const versionId = version.id;
  const label = labelOf(version);

  const openUnlink = async () => {
    // The look-only build: the button answers with the note (build_plan would only say "not yet").
    if (info.lookOnly) throw { code: 'notAvailableYet' };
    setUnlink(await backend.buildPlan({ versionId, kind: 'unlinkAll', include: [], link: settings.link }));
  };

  // Saving a preference: a rejection is shown once at the top, in plain words.
  const save = async (fn: () => Promise<unknown>) => {
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(toUiError(e));
    }
  };

  useEffect(() => {
    // Only for the main's name; without it the line is simply left out.
    backend.versionDetail({ versionId }).then(setDetail, () => undefined);
    if (autoOpen === 'unlinkAll') void Promise.resolve().then(() => save(openUnlink));
    // Only on arrival.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const mainName = detail?.main ? (displayNames(detail.accounts).get(detail.main) ?? '') : '';
  const space = unlink?.blockers.find((b) => b.kind === 'notEnoughSpace');


  return (
    <div className="fade-in">
      <h1 className="text-[24px] leading-tight font-semibold tracking-[-0.012em] text-ink">{t.settings}</h1>
      {info.platform === 'macos' && <InlineNote className="mt-3">{t.macPreview}</InlineNote>}
      {error && <ActionNotice plain className="mt-4" error={error} version={label} onDismiss={() => setError(null)} />}

      {/* This version: a card of its own, headed by the version itself, so it reads apart from the app-wide settings below. */}
      <section aria-labelledby="settings-version" className="mt-6 overflow-hidden rounded-[var(--radius-card)] border border-line bg-surface">
        <div className="flex items-center gap-3.5 border-b border-line px-4 py-3.5">
          <VersionIcon code={version.code} size={28} />
          <div className="min-w-0 flex-1">
            <h2 id="settings-version" className="text-[15px] leading-[22px] font-semibold text-ink">
              {label}
            </h2>
            {mainName && <p className="text-[13px] text-ink-2">{t.mainIs(mainName)}</p>}
          </div>
          <Button size="sm" icon={<UserRoundCog size={15} />} disabled={!canChange} onClick={onChangeMain}>
            {t.changeMain}
          </Button>
        </div>
        <div className="px-4 py-3.5">
          <p className="text-[13px] leading-5 text-ink-2">{t.alwaysLinked}</p>
          <p className="mt-3 mb-2.5 text-[13px] font-semibold text-ink-2">{t.alsoUse}</p>
          <div className="grid grid-cols-2 gap-x-8 gap-y-3">
            {(['gameSettings', 'chatWindows'] as const).map((thing) => (
              <Switch
                key={thing}
                label={thingLabel[thing]}
                hint={thingHint[thing]}
                checked={settings.link[thing]}
                onChange={(on) => void save(() => setSettings({ ...settings, link: { ...settings.link, [thing]: on } }))}
              />
            ))}
          </div>
        </div>
      </section>

      <Group title={t.groupLinkstone} id="settings-app">
        <Row>
          <Switch
            label={t.tellMe}
            hint={t.tellMeHint()}
            checked={settings.tellMeAfterUpdate}
            onChange={(on) =>
              void save(async () => {
                await backend.setUpdateNotice({ on });
                await setSettings({ ...settings, tellMeAfterUpdate: on, updateNoticeOffered: true });
              })
            }
          />
        </Row>
        <Row>
          <Switch
            label={t.showHidden}
            hint={t.showHiddenHint}
            checked={settings.showHiddenVersions}
            onChange={(on) =>
              void save(async () => {
                await setSettings({ ...settings, showHiddenVersions: on });
                await refreshScan();
              })
            }
          />
        </Row>
        <Row>
          <Switch
            label={t.includeOld}
            hint={t.includeOldHint}
            checked={settings.includeOldAccounts}
            onChange={(on) =>
              void save(async () => {
                await setSettings({ ...settings, includeOldAccounts: on });
                await refreshScan();
              })
            }
          />
        </Row>
        <Row>
          <ActionRow
            label={t.addFolder}
            hint={added ? t.folderAdded : t.addFolderHint}
            action={
              <Button
                size="sm"
                icon={<FolderPlus size={15} />}
                onClick={() =>
                  void save(async () => {
                    const r = await backend.pickFolder();
                    if (r.result === 'root') {
                      setAdded(true);
                      await refreshScan();
                    }
                  })
                }
              >
                {t.addFolderButton}
              </Button>
            }
          />
        </Row>
      </Group>

      <Group title={t.groupHelp} id="settings-help">
        <Row>
          <ActionRow
            label={t.isItSafe}
            hint={t.safeHint}
            action={
              <Button size="sm" icon={<ShieldCheck size={15} />} onClick={() => setSafe(true)}>
                {t.show}
              </Button>
            }
          />
        </Row>
        <Row>
          <ActionRow label={t.copyReport} hint={t.copyReportHint} action={<CopyReportButton extra={errorReport(error)} />} />
        </Row>
      </Group>

      {/* The danger area: apart from everything else, under its own heading, reached only through its dialog. */}
      <section aria-labelledby="settings-danger" className="mt-12 border-t border-line pt-6">
        <h2 id="settings-danger" className="mb-2 text-[13px] font-semibold text-bad-ink">
          {t.dangerHeading}
        </h2>
        <div className="rounded-[var(--radius-card)] border border-bad/30 px-4 py-3.5">
          <ActionRow
            label={t.unlinkAll}
            hint={t.unlinkAllHint(label)}
            action={
              <Button size="sm" variant="danger" icon={<Unlink size={15} />} disabled={!canChange} onClick={() => void save(openUnlink)}>
                {t.unlinkAll}
              </Button>
            }
          />
        </div>
      </section>

      {unlink && (
        <Modal
          title={t.unlinkAllTitle(label)}
          onClose={() => setUnlink(null)}
          footer={(close) => (
            <>
              <Button autoFocus onClick={close}>
                {t.cancel}
              </Button>
              <Button
                variant="dangerFill"
                disabled={!!space}
                onClick={() => onStart({ versionId, kind: 'unlinkAll', plan: unlink, req: { versionId, kind: 'unlinkAll', include: [], link: settings.link } })}
              >
                {t.unlinkAllButton}
              </Button>
            </>
          )}
        >
          <p>{t.unlinkAllBody}</p>
          {space && space.kind === 'notEnoughSpace' && (
            <InlineNote tone="bad" className="mt-3">
              {t.notEnoughSpaceUnlink(unlink.accounts.length, formatBytes(space.neededBytes), space.drive, formatBytes(space.freeBytes))}
            </InlineNote>
          )}
        </Modal>
      )}
      {safe && <SafePanel onClose={() => setSafe(false)} />}
    </div>
  );
}
