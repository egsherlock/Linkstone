import type { ReactNode } from 'react';
import type { LinkSet, LinkThing } from '../api/types';
import { fileThings, optionThings } from '../logic/loses';
import { t, thingHint, thingLabel } from '../text/en';
import { Switch } from './Switch';

/**
 * What Linkstone copies (COPY-OPTIONS 6, POLISH 5.10.1, 8.4): one switch per row, the three
 * always-useful files first, then the four game options under a quiet caption with the line
 * that says when they take effect. Addon settings are what linking is, so they have no switch.
 * The same rows in Settings and on "Choose what to copy" (POLISH 8.6), which adds `action`
 * ("Select all") at the top right, and under a thing's row the facts and questions about it.
 */
export function CopySwitches({
  link,
  onChange,
  disabled,
  action,
  under,
  optionsNote,
}: {
  link: LinkSet;
  onChange: (thing: LinkThing, on: boolean) => void;
  disabled?: boolean;
  /** At the top right of the list. */
  action?: ReactNode;
  /** Under a thing's row, only when something applies to it. */
  under?: Partial<Record<LinkThing, ReactNode>>;
  /** Under the game options' caption: what applies to all four. */
  optionsNote?: ReactNode;
}) {
  const row = (thing: LinkThing, i: number) => (
    <li key={thing} className={`px-4 py-3 ${i > 0 ? 'border-t border-line' : ''}`}>
      <Switch label={thingLabel[thing]} hint={thingHint[thing]} checked={link[thing]} disabled={disabled} onChange={(on) => onChange(thing, on)} />
      {under?.[thing] && <div className="mt-2.5 flex flex-col gap-2">{under[thing]}</div>}
    </li>
  );
  return (
    <div className="flex flex-col gap-4">
      <div>
        {action && <div className="mb-2 flex min-h-5 items-end justify-end text-small">{action}</div>}
        <ul className="overflow-hidden rounded-card border border-line bg-surface">{fileThings.map(row)}</ul>
      </div>
      <div>
        <h3 className="text-small font-medium text-ink-2">{t.gameOptions}</h3>
        <p className="mb-2 max-w-[64ch] text-small text-ink-3">{t.gameOptionsHint}</p>
        {optionsNote && <div className="mb-2 flex flex-col gap-2">{optionsNote}</div>}
        <ul className="overflow-hidden rounded-card border border-line bg-surface">{optionThings.map(row)}</ul>
      </div>
    </div>
  );
}
