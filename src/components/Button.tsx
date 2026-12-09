import { forwardRef, useEffect, useLayoutEffect, useRef, useState, type ButtonHTMLAttributes, type ReactNode } from 'react';
import { Spinner } from './Spinner';

export type ButtonVariant = 'primary' | 'secondary' | 'quiet';

// One recipe per variant (POLISH 4.1, 2.9, 2.10). Every variant has a 1 px border, transparent
// where it is not seen, so Windows High Contrast draws an edge round every button.
const variants: Record<ButtonVariant, string> = {
  // The one main button per view. Disabled: the same button faded, not a grey look-alike.
  primary:
    'border border-transparent bg-accent text-on-accent font-semibold hover:bg-accent-hover active:bg-accent-press disabled:bg-[color-mix(in_srgb,var(--color-accent)_35%,var(--color-canvas))] disabled:text-on-accent/60',
  // Its companion ("Back", "Cancel") and ordinary actions.
  secondary:
    'border border-line-hover text-ink font-medium hover:bg-hover hover:border-line-active active:bg-press disabled:text-ink-3 disabled:border-line disabled:hover:bg-transparent',
  // Tertiary actions ("Do this later", "Undo") at the far left of a footer, and "Got it".
  quiet: 'border border-transparent text-ink-2 font-medium hover:text-ink hover:bg-hover active:bg-press disabled:text-ink-3 disabled:hover:bg-transparent',
};

/** Shown only if the action takes over 150 ms; once shown, stays at least 400 ms (MOTION.md 4). */
function useBusyShown(busy: boolean) {
  const [shown, setShown] = useState(false);
  const since = useRef(0);
  useEffect(() => {
    if (busy) {
      const id = window.setTimeout(() => {
        since.current = Date.now();
        setShown(true);
      }, 150);
      return () => window.clearTimeout(id);
    }
    if (!shown) return;
    const left = Math.max(0, 400 - (Date.now() - since.current));
    const id = window.setTimeout(() => setShown(false), left);
    return () => window.clearTimeout(id);
  }, [busy, shown]);
  return shown;
}

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: 'sm' | 'md';
  busy?: boolean;
  icon?: ReactNode;
  /** Marks the view's main button: Enter presses it (see Footer). */
  main?: boolean;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { variant = 'secondary', size = 'md', busy = false, icon, children, className = '', main, style, ...rest },
  ref,
) {
  const inner = useRef<HTMLButtonElement | null>(null);
  const showSpinner = useBusyShown(busy);
  const [lockWidth, setLockWidth] = useState<number | undefined>();
  // Lock the idle width while busy so nothing beside it jumps.
  useLayoutEffect(() => {
    if (busy && inner.current) setLockWidth(inner.current.offsetWidth);
    if (!busy) setLockWidth(undefined);
  }, [busy]);
  // md: 36 px, at least 88 wide so "Back" and "Done" never look like chips; sm: 32 px.
  const h = size === 'sm' ? 'min-h-8 px-3 text-small' : 'min-h-9 min-w-[88px] px-4 text-body';
  return (
    <button
      type="button"
      {...rest}
      ref={(el) => {
        inner.current = el;
        if (typeof ref === 'function') ref(el);
        else if (ref) ref.current = el;
      }}
      data-main={main ? 'true' : undefined}
      disabled={rest.disabled || busy}
      aria-busy={busy || undefined}
      style={{ ...style, minWidth: lockWidth }}
      className={`press inline-flex shrink-0 items-center justify-center gap-2 rounded-control whitespace-nowrap ${h} ${variants[variant]} ${className}`}
    >
      {showSpinner ? <Spinner size={14} /> : icon}
      {children}
    </button>
  );
});

/** A plain text button inside a sentence ("Change", "Check again", "Is it safe?"). */
export function TextButton({ children, className = '', ...rest }: ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    // 24 px hit area by padding, pulled back by margin so the line of text does not move (POLISH 4.2).
    <button type="button" {...rest} className={`link-button -my-[3px] rounded-sm py-[3px] text-ink-2 transition-colors hover:text-ink ${className}`}>
      {children}
    </button>
  );
}
