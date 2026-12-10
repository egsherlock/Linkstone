import { useEffect, useRef, useState, type ReactNode } from 'react';
import { FolderPlus, ListPlus, ShieldCheck } from 'lucide-react';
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
import { VersionIcon } from '../components/VersionIcon';
import { fullLabelOf, labelOf, railItems, removedVersions } from '../logic/versions';
import { t } from '../text/en';

function Group({ title, hint, children, id, className = '' }: { title: string; hint?: string; children: ReactNode; id: string; className?: string }) {
  return (
    <section aria-labelledby={id} className={`mt-9 ${className}`}>
      {/* Focusable from code only: where focus lands when the section after it goes (R7-7). */}
      <h2 id={id} tabIndex={-1} className="mb-2 text-small font-medium text-ink-2">
        {title}
      </h2>
      {hint && <p className="mb-3 max-w-[64ch] text-small text-ink-3">{hint}</p>}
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
  const { backend, settings, setSettings, refreshScan, info, scan } = useApp();
  // Old installs removed from the list (DECISIONS 2026-12-10), in the rail's order.
  const removed = railItems(removedVersions(scan.versions)).map((r) => r.version);
  const [puttingBack, setPuttingBack] = useState<string | null>(null);
  // After "Put back": focus goes to the next "Put back" (or the one before), or, when the section
  // went with the last, to the heading of the section above it (R7-7).
  const focusAfter = useRef<string | null>(null);
  useEffect(() => {
    const to = focusAfter.current;
    if (!to) return;
    const next = document.querySelector<HTMLElement>(`[data-put-back=${JSON.stringify(to)}]`) ?? (removed.length ? null : document.getElementById('settings-app'));
    if (!next) return;
    next.focus();
    focusAfter.current = null;
  });
  const [safe, setSafe] = useState(autoOpen === 'safe');
  const [added, setAdded] = useState(false);
  // Saving a preference: a rejection is shown once at the top, in plain words.
  const { save, error, setError } = useSavePreference();

  return (
    <div className="fade-in">
      <h1 className="text-display leading-tight font-semibold tracking-[-0.012em] text-ink">{t.settings}</h1>
      {info.platform !== 'windows' && t.previewNote && <InlineNote className="mt-3">{t.previewNote}</InlineNote>}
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

      {/* Only while something is removed; it sits under the folders Linkstone looks in, above Help. */}
      {removed.length > 0 && (
        <Group title={t.removedHeading} hint={t.removedHint()} id="settings-removed">
          {removed.map((v, i) => (
            <Row key={v.id}>
              <div className="flex items-center gap-3">
                <VersionIcon code={v.code} size={24} muted />
                <div className="min-w-0 flex-1">
                  <p className="text-body text-ink-2">{labelOf(v)}</p>
                  <p className="text-small text-ink-3">{t.oldInstall}</p>
                </div>
                <Button
                  size="sm"
                  icon={<ListPlus size={15} />}
                  aria-label={t.putBackVersion(fullLabelOf(v))}
                  data-put-back={v.id}
                  busy={puttingBack === v.id}
                  onClick={() => {
                    if (puttingBack) return;
                    setPuttingBack(v.id);
                    const then = (removed[i + 1] ?? removed[i - 1])?.id ?? 'section';
                    void save(async () => {
                      await backend.setVersionRemoved({ versionId: v.id, removed: false });
                      focusAfter.current = then;
                      await refreshScan();
                    }).finally(() => setPuttingBack(null));
                  }}
                >
                  {t.putBackVersionButton}
                </Button>
              </div>
            </Row>
          ))}
        </Group>
      )}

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
