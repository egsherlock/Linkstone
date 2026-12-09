import { useId, useState, type ReactNode } from 'react';

/**
 * An on/off switch. The knob travels 16 px with ease-in-out; while pressed it
 * widens toward its travel direction (MOTION.md 4). Label sits to its left.
 */
export function Switch({
  checked,
  onChange,
  label,
  hint,
  disabled,
  hideLabel,
  extra,
  describedBy,
  className = '',
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  label: string;
  hint?: ReactNode;
  disabled?: boolean;
  hideLabel?: boolean;
  extra?: ReactNode;
  /** More text that describes this switch, by element id (notes under it, why it is off). */
  describedBy?: string;
  className?: string;
}) {
  const id = useId();
  const [pressed, setPressed] = useState(false);
  const knob = (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={hideLabel ? label : undefined}
      aria-describedby={[hint && !hideLabel ? `${id}-hint` : '', describedBy ?? ''].filter(Boolean).join(' ') || undefined}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      onPointerDown={() => setPressed(true)}
      onPointerUp={() => setPressed(false)}
      onPointerLeave={() => setPressed(false)}
      className={`group/sw switch relative inline-flex h-[22px] w-[38px] shrink-0 items-center rounded-full border transition-colors duration-200 before:absolute before:-inset-x-[3px] before:-inset-y-[5px] before:content-[''] disabled:opacity-45 ${
        checked ? 'border-accent bg-accent' : 'border-line-hover bg-raised hover:border-ink-2'
      }`}
    >
      <span
        aria-hidden="true"
        className="switch-knob block h-4 w-4 rounded-full"
        style={{
          background: checked ? 'var(--color-on-accent)' : 'var(--color-ink-2)',
          transform: `translateX(${checked ? 18 : 2}px) scaleX(${pressed ? 1.18 : 1})`,
          transformOrigin: checked ? 'right center' : 'left center',
          transition: `transform ${pressed ? 'var(--dur-press)' : '200ms'} var(--ease-in-out), background-color 200ms var(--ease-out)`,
        }}
      />
    </button>
  );
  if (hideLabel) return knob;
  return (
    <div className={`flex items-center justify-between gap-4 ${className}`}>
      <label htmlFor={id} className={`min-w-0 ${disabled ? 'text-ink-3' : 'cursor-pointer'}`}>
        <span className="flex items-center gap-2">
          <span className="text-body text-ink">{label}</span>
          {extra}
        </span>
        {hint && (
          <span id={`${id}-hint`} className="block text-small text-ink-3">
            {hint}
          </span>
        )}
      </label>
      {knob}
    </div>
  );
}
