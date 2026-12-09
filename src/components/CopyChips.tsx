import { useId } from 'react';
import { Check } from 'lucide-react';
import type { LinkSet, LinkThing } from '../api/types';
import { fileThings, optionThings } from '../logic/loses';
import { t, thingHint, thingLabel } from '../text/en';

/**
 * What's copied, always showing on the review (the owner's decision 1, POLISH 8.4): one pill
 * button per thing in the link set, the files first, then the game options after a quiet
 * label. It edits the run's own copy of the switches, the same state the folded switches
 * edited. Addon settings are what linking is: shown on, and they cannot be turned off, as
 * there has never been a switch for them.
 */
export function CopyChips({ link, onChange, className = '' }: { link: LinkSet; onChange: (thing: LinkThing, on: boolean) => void; className?: string }) {
  const id = useId();
  const optionsOn = optionThings.some((x) => link[x]);
  const chip = (thing: LinkThing) => {
    const locked = thing === 'addonSettings';
    const on = locked || link[thing];
    return (
      <button
        key={thing}
        type="button"
        aria-pressed={on}
        // Never off, as before: there is nothing to press, so it is not a stop on the way through.
        disabled={locked}
        title={locked ? t.addonSettingsAlways : thingHint[thing]}
        onClick={() => onChange(thing, !on)}
        className={`chip inline-flex min-h-8 items-center gap-1.5 rounded-full border px-3 text-small font-medium transition-colors duration-[var(--dur-fast)] ${
          on ? 'border-accent bg-accent/10 text-ink' : 'border-line-hover text-ink-3 hover:border-line-active hover:text-ink-2'
        } ${locked ? 'cursor-default' : ''}`}
      >
        {on && <Check size={14} strokeWidth={2} className="-ml-0.5 shrink-0 text-accent" aria-hidden="true" />}
        {thingLabel[thing]}
      </button>
    );
  };
  return (
    <div role="group" aria-labelledby={id} className={className}>
      <p id={id} className="text-small text-ink-2">
        {t.whatsCopied}
      </p>
      <div className="mt-2 flex flex-wrap gap-2">{(['addonSettings', ...fileThings] as LinkThing[]).map(chip)}</div>
      <div className="mt-2 flex flex-wrap items-center gap-2">
        <span className="mr-1 text-caption text-ink-3">{t.gameOptions}</span>
        {optionThings.map(chip)}
      </div>
      {/* When game options are copied, the one line that says when they take effect (as under the switches). */}
      {optionsOn && <p className="fade-in mt-2 max-w-[64ch] text-caption text-ink-3">{t.gameOptionsHint}</p>}
    </div>
  );
}
