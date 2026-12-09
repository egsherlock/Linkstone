// Development only: a small scenario switcher. Never shipped (main.tsx renders
// it only when import.meta.env.DEV is true, so the production build drops it).
import { useState } from 'react';
import { FlaskConical, X } from 'lucide-react';
import { scenarioGroups } from '../api/mock/scenarios';
import { scenarioFromUrl } from '../api';

const screens = ['', 'pick', 'review', 'change', 'working', 'details', 'history', 'undo', 'settings', 'stopSharing', 'changeMain', 'icons'];

export function DevPanel() {
  const params = new URLSearchParams(window.location.search);
  const [open, setOpen] = useState(false);
  if (params.has('shots')) return null;
  const current = scenarioFromUrl();
  const href = (scenario: string, screen = '') => `?scenario=${scenario}${screen ? `&screen=${screen}` : ''}`;
  return (
    <div className="fixed right-3 bottom-3 z-50 text-[12px]">
      {open ? (
        <div className="fade-in flex max-h-[80vh] w-[300px] flex-col rounded-xl border border-line-strong bg-raised shadow-[0_12px_32px_rgb(0_0_0/0.45)]">
          <div className="flex items-center justify-between border-b border-line px-3 py-2">
            <span className="font-semibold text-ink">Mock scenarios</span>
            <button type="button" aria-label="Close" onClick={() => setOpen(false)} className="rounded p-1 text-ink-2 hover:bg-hover hover:text-ink">
              <X size={14} />
            </button>
          </div>
          <div className="min-h-0 overflow-y-auto px-3 py-2">
            <label className="mb-2 flex items-center gap-2 text-ink-2">
              Screen
              <select
                className="h-7 flex-1 rounded border border-line-strong bg-canvas px-1 text-ink"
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
            {scenarioGroups.map((g) => (
              <div key={g.title} className="mb-2">
                <div className="mb-1 font-semibold text-ink-3">{g.title}</div>
                <ul className="flex flex-wrap gap-1">
                  {g.names.map((n) => (
                    <li key={n}>
                      <a
                        href={href(n)}
                        className={`inline-block rounded border px-1.5 py-0.5 ${n === current ? 'border-gold text-ink' : 'border-line text-ink-2 hover:border-line-strong hover:text-ink'}`}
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
