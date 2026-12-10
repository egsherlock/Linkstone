// Development only: a small scenario switcher. Never shipped: main.tsx imports
// it behind import.meta.env.DEV, so a production build drops it.
import { useState } from 'react';
import { FlaskConical, X } from 'lucide-react';
import { scenarioFromUrl, scenarioGroups } from '../api/mock/scenarios';
import { mockPlatforms, platformFromUrl } from '../api/mock/platform';

// Any command can be made to reject (MockBackend reads ?fail=command:code).
const failCommands = ['', 'scan', 'versionDetail', 'listCharacters', 'history', 'buildPlan', 'applyPlan', 'undo', 'backupEverything', 'backupsOverview', 'backUpNow', 'changeBackupFolder', 'setSettings', 'setAccountPrefs', 'previewUndo'];
const failCodes = ['notAvailableYet', 'unknown', 'fileInUse', 'accessDenied', 'ransomwareProtection', 'notEnoughSpace', 'gameRunning', 'otherWindow', 'busy'];

const screens = ['', 'pick', 'accounts', 'copy', 'linkAll', 'working', 'details', 'backups', 'history', 'undo', 'settings', 'unlinkAll', 'unlink', 'safe', 'changeMain', 'changeMainConfirm', 'icons'];

export function DevPanel() {
  const params = new URLSearchParams(window.location.search);
  const [open, setOpen] = useState(false);
  if (params.has('shots')) return null;
  const current = scenarioFromUrl();
  // `?platform=` keeps the system chosen below across scenarios.
  const platform = platformFromUrl();
  const href = (scenario: string, screen = '') => `?scenario=${scenario}${screen ? `&screen=${screen}` : ''}${platform ? `&platform=${platform}` : ''}`;
  const withPlatform = (p: string) => {
    const q = new URLSearchParams(window.location.search);
    if (p) q.set('platform', p);
    else q.delete('platform');
    window.location.search = q.toString();
  };
  const [failCmd, failCode = 'notAvailableYet'] = (params.get('fail') ?? '').split(':');
  const withFail = (cmd: string, code: string) => {
    const p = new URLSearchParams(window.location.search);
    if (cmd) p.set('fail', `${cmd}:${code}`);
    else p.delete('fail');
    window.location.search = p.toString();
  };
  return (
    <div className="fixed right-3 bottom-3 z-50 text-caption">
      {open ? (
        <div className="fade-in flex max-h-[80vh] w-[300px] flex-col rounded-xl border border-line-strong bg-raised shadow-[0_12px_32px_rgb(0_0_0/0.45)]">
          <div className="flex items-center justify-between border-b border-line px-3 py-2">
            <span className="font-semibold text-ink">Mock scenarios</span>
            <button type="button" aria-label="Close" onClick={() => setOpen(false)} className="rounded-sm p-1 text-ink-2 hover:bg-hover hover:text-ink">
              <X size={14} />
            </button>
          </div>
          <div className="min-h-0 overflow-y-auto px-3 py-2">
            <label className="mb-2 flex items-center gap-2 text-ink-2">
              Screen
              <select
                className="h-7 flex-1 rounded-sm border border-line-strong bg-canvas px-1 text-ink"
                value={params.get('screen') ?? ''}
                onChange={(e) => (window.location.search = href(current, e.target.value))}
              >
                {screens.map((s) => (
                  <option key={s} value={s}>
                    {s || 'start'}
                  </option>
                ))}
              </select>
            </label>
            <label className="mb-2 flex items-center gap-2 text-ink-2">
              System
              <select className="h-7 flex-1 rounded-sm border border-line-strong bg-canvas px-1 text-ink" value={platform ?? ''} onChange={(e) => withPlatform(e.target.value)}>
                <option value="">as the scenario says</option>
                {mockPlatforms.map((p) => (
                  <option key={p} value={p}>
                    {p}
                  </option>
                ))}
              </select>
            </label>
            <label className="mb-2 flex items-center gap-2 text-ink-2">
              Fail
              <select className="h-7 min-w-0 flex-1 rounded-sm border border-line-strong bg-canvas px-1 text-ink" value={failCmd} onChange={(e) => withFail(e.target.value, failCode)}>
                {failCommands.map((c) => (
                  <option key={c} value={c}>
                    {c || 'nothing'}
                  </option>
                ))}
              </select>
              <select className="h-7 min-w-0 flex-1 rounded-sm border border-line-strong bg-canvas px-1 text-ink" value={failCode} disabled={!failCmd} onChange={(e) => withFail(failCmd, e.target.value)}>
                {failCodes.map((c) => (
                  <option key={c} value={c}>
                    {c}
                  </option>
                ))}
              </select>
            </label>
            <button
              type="button"
              className="mb-2 rounded-sm border border-line-strong px-2 py-0.5 text-ink-2 hover:text-ink"
              onClick={() => (window as unknown as { __linkstoneMock?: { fireCloseHeld: () => void } }).__linkstoneMock?.fireCloseHeld()}
            >
              Close while running
            </button>
            {scenarioGroups.map((g) => (
              <div key={g.title} className="mb-2">
                <div className="mb-1 font-semibold text-ink-3">{g.title}</div>
                <ul className="flex flex-wrap gap-1">
                  {g.names.map((n) => (
                    <li key={n}>
                      <a
                        href={href(n)}
                        className={`inline-block rounded-sm border px-1.5 py-0.5 ${n === current ? 'border-accent text-ink' : 'border-line text-ink-2 hover:border-line-strong hover:text-ink'}`}
                      >
                        {n}
                      </a>
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </div>
        </div>
      ) : (
        <button
          type="button"
          onClick={() => setOpen(true)}
          className="flex items-center gap-1.5 rounded-full border border-line-strong bg-raised/90 px-2.5 py-1 text-ink-3 opacity-70 hover:text-ink hover:opacity-100"
        >
          <FlaskConical size={13} />
          {current}
        </button>
      )}
    </div>
  );
}
