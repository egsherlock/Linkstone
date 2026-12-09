import { useId, type ReactNode } from 'react';
import type { LinkSet, LinkThing } from '../api/types';
import { fileThings, optionThings } from '../logic/loses';
import { t, thingHint, thingLabel } from '../text/en';
import { Switch } from './Switch';

/**
 * What Linkstone copies (COPY-OPTIONS 6, POLISH 5.10.1, 8.4): one switch per row, the three
 * always-useful files first, then the four game options under a quiet caption with the line
 * that says when they take effect. Addon settings are what linking is, so they have no switch.
 * The same rows in Settings and on "Choose what to copy" (POLISH 8.6), which adds under a
 * thing's row the facts and questions about it, read out as that switch's description.
 */
export function CopySwitches({
  link,
  onChange,
  disabled,
  under,
  optionsNote,
}: {
  link: LinkSet;
  onChange: (thing: LinkThing, on: boolean) => void;
  disabled?: boolean;
  /** Under a thing's row, only when something applies to it. */
  under?: Partial<Record<LinkThing, ReactNode>>;
  /** Under the game options' caption: what applies to all four. */
  optionsNote?: ReactNode;
}) {
  const id = useId();
  const row = (thing: LinkThing, i: number) => (
    <li key={thing} className={`px-4 py-3 ${i > 0 ? 'border-t border-line' : ''}`}>
      <Switch
        label={thingLabel[thing]}
        hint={thingHint[thing]}
        checked={link[thing]}
        disabled={disabled}
        describedBy={under?.[thing] ? `${id}-${thing}` : undefined}
        onChange={(on) => onChange(thing, on)}
      />
      {under?.[thing] && (
        <div id={`${id}-${thing}`} className="mt-2.5 flex flex-col gap-2">
          {under[thing]}
        </div>
      )}
    </li>
  );
  return (
    <div className="flex flex-col gap-4">
      <ul className="overflow-hidden rounded-card border border-line bg-surface">{fileThings.map(row)}</ul>
      <div>
        <h3 className="text-small font-medium text-ink-2">{t.gameOptions}</h3>
        <p className="mb-2 max-w-[64ch] text-small text-ink-3">{t.gameOptionsHint}</p>
        {optionsNote && <div className="mb-2 flex flex-col gap-2">{optionsNote}</div>}
        <ul className="overflow-hidden rounded-card border border-line bg-surface">{optionThings.map(row)}</ul>
      </div>
    </div>
  );
}
