import { useEffect, useState, type ReactNode } from 'react';
import { FolderPlus, ShieldCheck, Unlink, UserRoundCog } from 'lucide-react';
import type { Plan, VersionDetail, VersionSummary } from '../api/types';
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

function Group({ title, children, id }: { title: string; children: ReactNode; id: string }) {
  return (
    <section aria-labelledby={id} className="mt-8 first:mt-6">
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
 * Settings in two groups and a separated danger area (FLOW 7.5, CLARITY fix
 * 10, DIRECTION ruling 13): this version, Linkstone, then Unlink.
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
  const versionId = version.id;
  const label = labelOf(version);

  const openUnlink = async () => setUnlink(await backend.buildPlan({ versionId, kind: 'unlinkAll', include: [], link: settings.link }));

  useEffect(() => {
    void backend.versionDetail({ versionId }).then(setDetail);
    if (autoOpen === 'unlinkAll') void backend.buildPlan({ versionId, kind: 'unlinkAll', include: [], link: settings.link }).then(setUnlink);
    // Only on arrival.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const mainName = detail?.main ? (displayNames(detail.accounts).get(detail.main) ?? '') : '';
  const space = unlink?.blockers.find((b) => b.kind === 'notEnoughSpace');

  return (
    <div className="fade-in">
      <h1 className="text-[24px] leading-tight font-semibold tracking-[-0.012em] text-ink">{t.settings}</h1>
      {info.platform === 'macos' && <InlineNote className="mt-3">{t.macPreview}</InlineNote>}

      <Group title={label} id="settings-version">
        <Row>
          <p className="mb-3 text-[13px] text-ink-2">{t.alsoUse}</p>
          <div className="grid grid-cols-2 gap-x-8 gap-y-3">
            {(['gameSettings', 'chatWindows'] as const).map((thing) => (
              <Switch
                key={thing}
                label={thingLabel[thing]}
                hint={thingHint[thing]}
                checked={settings.link[thing]}
                onChange={(on) => void setSettings({ ...settings, link: { ...settings.link, [thing]: on } })}
              />
            ))}
          </div>
        </Row>
        <Row>
          <ActionRow
            label={t.changeMain}
            hint={mainName ? t.changeMainHint(mainName) : undefined}
            action={
              <Button size="sm" icon={<UserRoundCog size={15} />} disabled={!canChange} onClick={onChangeMain}>
                {t.changeMain}
              </Button>
            }
          />
        </Row>
        {version.code === 'wow' && (
          <Row>
            <Switch
              label={t.testRealmAddons}
              checked={false}
              disabled
              onChange={() => {}}
              extra={<span className="rounded-md border border-line-strong px-1.5 text-[12px] leading-[18px] text-ink-3">{t.later}</span>}
            />
          </Row>
        )}
      </Group>

      <Group title={t.groupLinkstone} id="settings-app">
        <Row>
          <Switch
            label={t.tellMe}
            hint={t.tellMeHint()}
            checked={settings.tellMeAfterUpdate}
            onChange={async (on) => {
              await backend.setUpdateNotice({ on });
              await setSettings({ ...settings, tellMeAfterUpdate: on, updateNoticeOffered: true });
            }}
          />
        </Row>
        <Row>
          <Switch
            label={t.showHidden}
            hint={t.showHiddenHint}
            checked={settings.showHiddenVersions}
            onChange={async (on) => {
              await setSettings({ ...settings, showHiddenVersions: on });
              await refreshScan();
            }}
          />
        </Row>
        <Row>
          <Switch
            label={t.includeOld}
            hint={t.includeOldHint}
            checked={settings.includeOldAccounts}
            onChange={async (on) => {
              await setSettings({ ...settings, includeOldAccounts: on });
              await refreshScan();
            }}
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
                onClick={async () => {
                  const r = await backend.pickFolder();
                  if (r.result === 'root') {
                    setAdded(true);
                    await refreshScan();
                  }
                }}
              >
                {t.addFolderButton}
              </Button>
            }
          />
        </Row>
        <Row>
          <ActionRow label={t.copyReport} hint={t.copyReportHint} action={<CopyReportButton />} />
        </Row>
        <Row>
          <ActionRow
            label={t.isItSafe}
            hint={t.safeHint}
            action={
              <Button size="sm" icon={<ShieldCheck size={15} />} onClick={() => setSafe(true)}>
                {t.isItSafe}
              </Button>
            }
          />
        </Row>
      </Group>

      <section aria-labelledby="settings-danger" className="mt-10">
        <h2 id="settings-danger" className="sr-only">
          {t.dangerHeading}
        </h2>
        <div className="rounded-[var(--radius-card)] border border-bad/25 px-4 py-3.5">
          <ActionRow
            label={t.unlinkAll}
            hint={t.unlinkAllHint(label)}
            action={
              <Button size="sm" variant="danger" icon={<Unlink size={15} />} disabled={!canChange} onClick={() => void openUnlink()}>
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
