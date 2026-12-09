import type { LinkSet, LinkThing } from '../api/types';
import { fileThings, optionThings } from '../logic/loses';
import { t, thingHint, thingLabel } from '../text/en';
import { Switch } from './Switch';

/**
 * What Linkstone copies (COPY-OPTIONS 6, POLISH 5.10.1, 8.4): one switch per row, the three
 * always-useful files first, then the four game options under a quiet caption with the line
 * that says when they take effect. Addon settings are what linking is, so they have no switch.
 * The list in Settings; the review shows the same things as chips (`CopyChips`).
 */
export function CopySwitches({ link, onChange, disabled }: { link: LinkSet; onChange: (thing: LinkThing, on: boolean) => void; disabled?: boolean }) {
  const row = (thing: LinkThing, i: number) => (
    <li key={thing} className={`px-4 py-3 ${i > 0 ? 'border-t border-line' : ''}`}>
      <Switch label={thingLabel[thing]} hint={thingHint[thing]} checked={link[thing]} disabled={disabled} onChange={(on) => onChange(thing, on)} />
    </li>
  );
  return (
    <div className="flex flex-col gap-4">
      <ul className="overflow-hidden rounded-card border border-line bg-surface">{fileThings.map(row)}</ul>
      <div>
        <h3 className="text-small font-medium text-ink-2">{t.gameOptions}</h3>
        <p className="mb-2 max-w-[64ch] text-small text-ink-3">{t.gameOptionsHint}</p>
        <ul className="overflow-hidden rounded-card border border-line bg-surface">{optionThings.map(row)}</ul>
      </div>
    </div>
  );
}
