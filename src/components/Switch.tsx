import { useId } from 'react';

/** An on/off switch with its label; the whole row is clickable. */
export function Switch({
  checked,
  onChange,
  label,
  hint,
  disabled,
  hideLabel,
  extra,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  label: string;
  hint?: string;
  disabled?: boolean;
  hideLabel?: boolean;
  extra?: React.ReactNode;
}) {
  const id = useId();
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
      className={`relative inline-flex h-[22px] w-[38px] shrink-0 items-center rounded-full border transition-colors duration-150 disabled:cursor-not-allowed disabled:opacity-45 ${
        checked ? 'border-gold bg-gold' : 'border-line-strong bg-raised hover:border-[#3a4860]'
      }`}
    >
      <span
        className={`block h-4 w-4 rounded-full transition-transform duration-150 ${
          checked ? 'translate-x-[18px] bg-on-gold' : 'translate-x-[2px] bg-ink-2'
        }`}
      />
    </button>
  );
  if (hideLabel) return knob;
  return (
    <div className="flex items-center justify-between gap-4">
      <label htmlFor={id} className={`min-w-0 ${disabled ? 'text-ink-3' : 'cursor-pointer'}`}>
        <span className="flex items-center gap-2">
          <span className="text-[14px]">{label}</span>
          {extra}
        </span>
        {hint && (
          <span id={`${id}-hint`} className="block text-2xs text-ink-3">
            {hint}
          </span>
        )}
      </label>
      {knob}
    </div>
  );
}
