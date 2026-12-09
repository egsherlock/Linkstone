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
  className = '',
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  label: string;
  hint?: ReactNode;
  disabled?: boolean;
  hideLabel?: boolean;
  extra?: ReactNode;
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
      aria-describedby={hint && !hideLabel ? `${id}-hint` : undefined}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      onPointerDown={() => setPressed(true)}
      onPointerUp={() => setPressed(false)}
      onPointerLeave={() => setPressed(false)}
      className={`group/sw relative inline-flex h-[22px] w-[38px] shrink-0 items-center rounded-full border transition-colors duration-200 disabled:opacity-45 ${
        checked ? 'border-accent bg-accent' : 'border-line-strong bg-raised hover:border-line-hover'
      }`}
    >
      <span
        aria-hidden="true"
        className="block h-4 w-4 rounded-full"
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
          <span className="text-[14px] text-ink">{label}</span>
          {extra}
        </span>
        {hint && (
          <span id={`${id}-hint`} className="block text-[13px] text-ink-3">
            {hint}
          </span>
        )}
      </label>
      {knob}
    </div>
  );
}
