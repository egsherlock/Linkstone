import { useEffect, useRef, type ReactNode } from 'react';
import { AppMark } from './AppMark';

/** One-question screens: first run, working, change main. */
export function FocusedLayout({ children, footer }: { children: ReactNode; footer?: ReactNode }) {
  return (
    <div className="flex h-full flex-col bg-canvas">
      <header className="flex h-14 shrink-0 items-center px-6">
        <AppMark />
      </header>
      <main className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto w-full max-w-[640px] px-6 pt-4 pb-6">{children}</div>
      </main>
      {footer && (
        <footer className="shrink-0 border-t border-line bg-canvas">
          <div className="mx-auto flex w-full max-w-[640px] items-center gap-3 px-6 py-3.5">{footer}</div>
        </footer>
      )}
    </div>
  );
}

/** A screen heading that takes focus when the screen appears, for keyboard and screen-reader users. */
export function ScreenTitle({ children, className = '' }: { children: ReactNode; className?: string }) {
  const ref = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    ref.current?.focus({ preventScroll: true });
  }, []);
  return (
    <h1 ref={ref} tabIndex={-1} className={`text-[24px] leading-tight font-semibold tracking-[-0.01em] text-ink outline-none ${className}`}>
      {children}
    </h1>
  );
}
