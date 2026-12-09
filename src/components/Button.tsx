import type { ButtonHTMLAttributes, ReactNode } from 'react';
import { Spinner } from './Spinner';

type Variant = 'primary' | 'secondary' | 'quiet' | 'danger';

const variants: Record<Variant, string> = {
  primary:
    'bg-gold text-on-gold font-semibold hover:bg-gold-hover active:bg-gold-press disabled:bg-raised disabled:text-ink-3',
  secondary:
    'border border-line-strong text-ink hover:bg-hover hover:border-[#3a4860] active:bg-raised disabled:text-ink-3 disabled:hover:bg-transparent',
  quiet: 'text-ink-2 hover:text-ink hover:bg-hover active:bg-raised disabled:text-ink-3 disabled:hover:bg-transparent',
  danger:
    'border border-bad/55 text-bad-ink hover:bg-bad/12 hover:border-bad/80 active:bg-bad/18 disabled:text-ink-3 disabled:border-line',
};

export function Button({
  variant = 'secondary',
  size = 'md',
  busy = false,
  icon,
  children,
  className = '',
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: Variant;
  size?: 'sm' | 'md';
  busy?: boolean;
  icon?: ReactNode;
}) {
  const h = size === 'sm' ? 'h-8 px-3 text-[13px]' : 'h-9 px-4 text-[14px]';
  return (
    <button
      type="button"
      {...rest}
      disabled={rest.disabled || busy}
      aria-busy={busy || undefined}
      className={`inline-flex shrink-0 items-center justify-center gap-2 rounded-lg whitespace-nowrap transition-colors duration-150 disabled:cursor-not-allowed ${h} ${variants[variant]} ${className}`}
    >
      {busy ? <Spinner size={14} /> : icon}
      {children}
    </button>
  );
}
