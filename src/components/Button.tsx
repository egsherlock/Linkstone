import { forwardRef, useEffect, useLayoutEffect, useRef, useState, type ButtonHTMLAttributes, type ReactNode } from 'react';
import { Spinner } from './Spinner';

export type ButtonVariant = 'primary' | 'secondary' | 'quiet' | 'danger' | 'dangerFill';

const variants: Record<ButtonVariant, string> = {
  // The one main button per view.
  primary:
    'bg-accent text-on-accent font-semibold hover:bg-accent-hover active:bg-accent-press disabled:bg-raised disabled:text-ink-3 disabled:hover:bg-raised',
  // Its companion ("Back", "Cancel") and ordinary actions.
  secondary:
    'border border-line-strong text-ink hover:bg-hover hover:border-line-hover active:bg-press disabled:text-ink-3 disabled:border-line disabled:hover:bg-transparent',
  // Tertiary text actions ("Do this later", "Undo"), at the far left of a footer.
  quiet: 'text-ink-2 hover:text-ink hover:bg-hover active:bg-press disabled:text-ink-3 disabled:hover:bg-transparent',
  // Destructive, reached only in Settings.
  danger: 'border border-bad/55 text-bad-ink hover:bg-bad/12 hover:border-bad/80 active:bg-bad/18 disabled:text-ink-3 disabled:border-line',
  dangerFill: 'bg-bad text-on-bad font-semibold hover:brightness-110 active:brightness-95 disabled:bg-raised disabled:text-ink-3',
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
  const h = size === 'sm' ? 'h-8 px-3 text-[13px]' : 'h-9 px-4 text-[14px]';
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
      className={`press inline-flex shrink-0 items-center justify-center gap-2 rounded-[var(--radius-control)] whitespace-nowrap ${h} ${variants[variant]} ${className}`}
    >
      {showSpinner ? <Spinner size={14} /> : icon}
      {children}
    </button>
  );
});

/** A plain text button inside a sentence ("Change", "Check again", "Is it safe?"). */
export function TextButton({ children, className = '', ...rest }: ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button type="button" {...rest} className={`press link-button rounded-sm text-ink-2 hover:text-ink ${className}`}>
      {children}
    </button>
  );
}
