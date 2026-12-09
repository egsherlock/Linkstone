import { useState, type ReactNode } from 'react';
import { FolderPlus, ShieldCheck } from 'lucide-react';
import { ActionNotice } from '../components/Failure';
import { errorReport } from '../logic/failure';
import { useSavePreference } from '../logic/useSavePreference';
import { UPDATE_NOTICE_BUILT } from '../logic/features';
import { useApp } from '../state/app';
import { Button } from '../components/Button';
import { Switch } from '../components/Switch';
import { CopySwitches } from '../components/CopySwitches';
import { CopyReportButton } from '../components/CopyReport';
import { SafePanel } from '../components/SafePanel';
import { InlineNote } from '../components/Notice';
import { t } from '../text/en';

function Group({ title, children, id, className = '' }: { title: string; children: ReactNode; id: string; className?: string }) {
  return (
    <section aria-labelledby={id} className={`mt-9 ${className}`}>
      <h2 id={id} className="mb-2 text-small font-medium text-ink-2">
        {title}
      </h2>
      <ul className="overflow-hidden rounded-card border border-line">{children}</ul>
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
        <p className="text-body text-ink">{label}</p>
        {hint && <p className="text-small text-ink-3">{hint}</p>}
      </div>
      {action}
    </div>
  );
}

/**
 * Settings (FLOW 7.5, CLARITY fix 10): the same page whichever version was last open. What is
 * copied for every version, Linkstone and Help. A version's main is changed on its own page
 * ("Change" beside the main); unlinking lives there too, with its own dialog.
 */
export function SettingsPage({ autoOpen }: { /** Dev only: open a dialog on arrival. */ autoOpen?: 'safe' }) {
  const { backend, settings, setSettings, refreshScan, info } = useApp();
  const [safe, setSafe] = useState(autoOpen === 'safe');
  const [added, setAdded] = useState(false);
  // Saving a preference: a rejection is shown once at the top, in plain words.
  const { save, error, setError } = useSavePreference();

  return (
    <div className="fade-in">
      <h1 className="text-display leading-tight font-semibold tracking-[-0.012em] text-ink">{t.settings}</h1>
      {info.platform === 'macos' && <InlineNote className="mt-3">{t.macPreview}</InlineNote>}
      {error && <ActionNotice plain className="mt-4" error={error} onDismiss={() => setError(null)} />}

      {/* One value for every version (Settings.link), so it never sits inside one version's card (IMPROVEMENTS 1.5). */}
      <section aria-labelledby="settings-copies" className="mt-6">
        <h2 id="settings-copies" className="mb-2 text-small font-medium text-ink-2">
          {t.copiesHeading}
        </h2>
        <p className="mb-3 max-w-[64ch] text-small text-ink-3">{t.copiesHint}</p>
        <CopySwitches link={settings.link} onChange={(thing, on) => void save(() => setSettings({ ...settings, link: { ...settings.link, [thing]: on } }))} />
      </section>

      <Group title={t.groupLinkstone} id="settings-app">
        {UPDATE_NOTICE_BUILT && (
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
        )}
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

      {safe && <SafePanel onClose={() => setSafe(false)} />}
    </div>
  );
}
