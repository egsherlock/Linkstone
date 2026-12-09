import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import { ClipboardCopy, FolderPlus, UserRoundCog, Unlink } from 'lucide-react';
import type { Plan, VersionCode } from '../api/types';
import { useApp } from '../state/app';
import { Button } from '../components/Button';
import { Notice } from '../components/Notice';
import { Switch } from '../components/Switch';
import { formatBytes } from '../logic/format';
import { versionLabel } from '../logic/versions';
import { t, thingHint, thingLabel } from '../text/en';
import type { Job } from './Working';

function Row({ children }: { children: ReactNode }) {
  return <li className="border-t border-line bg-surface px-4 py-3 first:border-t-0">{children}</li>;
}

function ActionRow({ label, hint, action }: { label: string; hint?: string; action: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-4">
      <div className="min-w-0">
        <p className="text-[14px] text-ink">{label}</p>
        {hint && <p className="text-2xs text-ink-3">{hint}</p>}
      </div>
      {action}
    </div>
  );
}

export function SettingsPage({
  versionId,
  code,
  canChange,
  onChangeMain,
  onStart,
  autoOpen,
}: {
  versionId: string;
  code: VersionCode;
  /** False when the version is look-only or not set up. */
  canChange: boolean;
  onChangeMain: () => void;
  onStart: (job: Job) => void;
  /** Dev only: open one of the confirmations. */
  autoOpen?: 'changeMain' | 'stopSharing';
}) {
  const { backend, settings, setSettings, refreshScan, info } = useApp();
  const [confirm, setConfirm] = useState<'changeMain' | 'stopSharing' | null>(autoOpen ?? null);
  const [stopPlan, setStopPlan] = useState<Plan | null>(null);
  const [copied, setCopied] = useState(false);
  const [added, setAdded] = useState(false);
  const label = versionLabel(code);
  const confirmRef = useRef<HTMLDivElement>(null);

  const openStop = useCallback(async () => {
    setConfirm('stopSharing');
    setStopPlan(await backend.buildPlan({ versionId, kind: 'stopSharing', include: [], share: settings.share }));
  }, [backend, versionId, settings.share]);

  useEffect(() => {
    if (autoOpen === 'stopSharing') {
      void backend.buildPlan({ versionId, kind: 'stopSharing', include: [], share: settings.share }).then(setStopPlan);
    }
    // Only on arrival.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Bring a confirmation into view when it opens.
  useEffect(() => {
    if (confirm) confirmRef.current?.scrollIntoView({ block: 'nearest' });
  }, [confirm, stopPlan]);

  const space = stopPlan?.blockers.find((b) => b.kind === 'notEnoughSpace');

  return (
    <div className="fade-in">
      <h1 className="text-[24px] leading-tight font-semibold tracking-[-0.01em] text-ink">{t.settings}</h1>
      <h2 className="mt-5 mb-2 text-[13px] font-semibold text-ink-2">{t.advanced}</h2>

      <ul className="overflow-hidden rounded-[var(--radius-card)] border border-line">
        <Row>
          <p className="mb-3 text-[13px] text-ink-2">{t.shareWhat}</p>
          <div className="grid grid-cols-2 gap-x-8 gap-y-3">
            {(['gameSettings', 'chatWindows'] as const).map((thing) => (
              <Switch
                key={thing}
                label={thingLabel[thing]}
                hint={thingHint[thing]}
                checked={settings.share[thing]}
                onChange={(on) => void setSettings({ ...settings, share: { ...settings.share, [thing]: on } })}
              />
            ))}
          </div>
        </Row>
        <Row>
          <Switch
            label={t.settingLabel.shareTestRealm}
            checked={false}
            disabled
            onChange={() => {}}
            extra={<span className="rounded-md border border-line-strong px-1.5 text-2xs text-ink-3">{t.later}</span>}
          />
        </Row>
        <Row>
          <Switch
            label={t.settingLabel.showHidden}
            hint={t.settingHint.showHidden}
            checked={settings.showHiddenVersions}
            onChange={async (on) => {
              await setSettings({ ...settings, showHiddenVersions: on });
              await refreshScan();
            }}
          />
        </Row>
        <Row>
          <Switch
            label={t.settingLabel.includeOld}
            hint={t.settingHint.includeOld}
            checked={settings.includeOldAccounts}
            onChange={async (on) => {
              await setSettings({ ...settings, includeOldAccounts: on });
              await refreshScan();
            }}
          />
        </Row>
        <Row>
          <Switch
            label={t.settingLabel.tellMe}
            hint={t.settingHint.tellMe()}
            checked={settings.tellMeAfterUpdate}
            onChange={async (on) => {
              await backend.setUpdateNotice({ on });
              await setSettings({ ...settings, tellMeAfterUpdate: on, updateNoticeOffered: true });
            }}
          />
        </Row>
        <Row>
          <ActionRow
            label={t.settingLabel.addFolder}
            hint={added ? t.folderAdded : t.settingHint.addFolder}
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
                {t.findItMyself}
              </Button>
            }
          />
        </Row>
        <Row>
          <ActionRow
            label={t.settingLabel.changeMain}
            hint={t.forVersion(label)}
            action={
              confirm !== 'changeMain' && (
                <Button size="sm" icon={<UserRoundCog size={15} />} disabled={!canChange} onClick={() => setConfirm('changeMain')}>
                  {t.settingLabel.changeMain}
                </Button>
              )
            }
          />
          {confirm === 'changeMain' && (
            <Notice
              tone="warn"
              className="rise-in mt-3"
              actions={
                <>
                  <Button size="sm" variant="primary" onClick={onChangeMain}>
                    {t.changeMainButton}
                  </Button>
                  <Button size="sm" onClick={() => setConfirm(null)}>
                    {t.cancel}
                  </Button>
                </>
              }
            >
              {t.changeMainWarning(label)}
            </Notice>
          )}
          {confirm === 'changeMain' && <div ref={confirmRef} />}
        </Row>
        <Row>
          <ActionRow
            label={t.settingLabel.stopSharing}
            hint={t.forVersion(label)}
            action={
              confirm !== 'stopSharing' && (
                <Button size="sm" variant="danger" icon={<Unlink size={15} />} disabled={!canChange} onClick={() => void openStop()}>
                  {t.settingLabel.stopSharing}
                </Button>
              )
            }
          />
          {confirm === 'stopSharing' && stopPlan && (
            <Notice
              tone={space ? 'bad' : 'warn'}
              className="rise-in mt-3"
              actions={
                <>
                  <Button
                    size="sm"
                    variant="danger"
                    disabled={!!space}
                    onClick={() =>
                      onStart({
                        versionId,
                        kind: 'stopSharing',
                        plan: stopPlan,
                        req: { versionId, kind: 'stopSharing', include: [], share: settings.share },
                      })
                    }
                  >
                    {t.settingLabel.stopSharing}
                  </Button>
                  <Button size="sm" onClick={() => setConfirm(null)}>
                    {t.cancel}
                  </Button>
                </>
              }
            >
              {space && space.kind === 'notEnoughSpace'
                ? t.notEnoughSpaceStop(
                    stopPlan.accounts.length,
                    formatBytes(space.neededBytes),
                    space.drive,
                    formatBytes(space.freeBytes),
                  )
                : t.stopSharingWarning(label)}
            </Notice>
          )}
          {confirm === 'stopSharing' && <div ref={confirmRef} />}
        </Row>
        <Row>
          <ActionRow
            label={t.settingLabel.copyReport}
            hint={t.settingHint.copyReport}
            action={
              <Button
                size="sm"
                icon={<ClipboardCopy size={15} />}
                onClick={async () => {
                  const text = await backend.copyReport();
                  try {
                    await navigator.clipboard.writeText(text);
                  } catch {
                    // Clipboard can be refused in a plain browser; the report is still built.
                  }
                  setCopied(true);
                  window.setTimeout(() => setCopied(false), 2000);
                }}
              >
                <span aria-live="polite">{copied ? t.copied : t.copyReport}</span>
              </Button>
            }
          />
        </Row>
      </ul>

      {info.platform === 'macos' && <p className="mt-4 text-[13px] text-ink-3">{t.macPreview}</p>}
    </div>
  );
}
