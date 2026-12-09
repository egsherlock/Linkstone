import type { ReactNode } from 'react';
import { RadioMark } from './RadioMark';

/**
 * The one radio choice card (POLISH 4.5): pick your main, change main, which settings win,
 * unlink's two outcomes. `surface` card with a 1 px line; selected: `raised` and an accent
 * edge, never a second ring. The whole card is the hit target; arrow keys move the choice
 * within its `role="radiogroup"` (roving tabindex: only the chosen card, or the first when
 * none is chosen, is in the tab order).
 */
export function RadioCard({
  selected,
  focusable,
  onSelect,
  children,
  label,
}: {
  selected: boolean;
  /** In the tab order: the chosen card, or the first when none is chosen. */
  focusable: boolean;
  onSelect: () => void;
  children: ReactNode;
  /** The accessible name when the content is more than a name. */
  label?: string;
}) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      aria-label={label}
      tabIndex={focusable ? 0 : -1}
      onClick={onSelect}
      onKeyDown={(e) => {
        if (!['ArrowDown', 'ArrowRight', 'ArrowUp', 'ArrowLeft'].includes(e.key)) return;
        e.preventDefault();
        const all = [...(e.currentTarget.closest('[role=radiogroup]')?.querySelectorAll<HTMLButtonElement>('[role=radio]') ?? [])].filter(
          (b) => b.offsetParent !== null || b === e.currentTarget,
        );
        const i = all.indexOf(e.currentTarget);
        const next = all[(i + (e.key === 'ArrowDown' || e.key === 'ArrowRight' ? 1 : all.length - 1)) % all.length];
        next?.focus();
        next?.click();
      }}
      className={`group card-choice flex w-full items-start gap-3 rounded-card border px-4 py-3 text-left transition-colors duration-[var(--dur-fast)] ${
        selected ? 'card-selected border-accent bg-raised' : 'border-line bg-surface hover:border-line-strong hover:bg-hover active:bg-press'
      }`}
    >
      <RadioMark selected={selected} />
      <span className="min-w-0 flex-1">{children}</span>
    </button>
  );
}
