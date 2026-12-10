import { createContext, useContext, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { AnimatePresence, motion, useIsPresent } from 'motion/react';
import { CircleAlert, Clock, Info, ShieldCheck } from 'lucide-react';
import { stepVariants } from '../ui/motion';
import type { VersionCode } from '../api/types';
import { AppMark } from './AppMark';
import { VersionIcon } from './VersionIcon';

/** Width of the content column on full-window screens; the footer aligns to it. */
const COLUMN = 'mx-auto w-full max-w-[680px] px-6';

const FooterSlot = createContext<HTMLElement | null>(null);
/** True inside a layout whose still footer bar is drawn by the layout itself (it carries the progress bar). */
const InFooterBar = createContext(false);

/**
 * One-question screens: first run, linking, change main. The mark at the top
 * and the footer bar never move between steps; only the body changes
 * (MOTION.md 2). With `step`, the body slides between steps and each step
 * puts its buttons in the still footer through `StepFooter`.
 */
export function FocusedLayout({
  children,
  footer,
  center,
  step,
  dir = 1,
  progress,
}: {
  children: ReactNode;
  footer?: ReactNode;
  center?: boolean;
  /**
   * The first row of the footer bar, above the buttons (the link flow's stages, POLISH 8.6). It belongs to
   * the layout, not to a step: it shows on every step, footer or none, and stays still while they change.
   */
  progress?: ReactNode;
  /** The current step's name: a change slides the body forward (dir 1) or back (dir -1). */
  step?: string;
  dir?: number;
}) {
  const [slot, setSlot] = useState<HTMLDivElement | null>(null);
  const body = useRef<HTMLElement>(null);
  // One top-aligned layout for every screen, blocked and empty ones included (POLISH 5.12). `center` is kept
  // for callers but no longer centres: a calm screen starts where every other one does.
  void center;
  const column = (
    <InFooterBar.Provider value={!!progress}>
      <div className={`${COLUMN} pt-4 pb-8 [@media(max-height:640px)]:pt-2`}>{children}</div>
    </InFooterBar.Provider>
  );
  const slotEl = <div ref={setSlot} className="contents" />;
  // A new step starts at its top, wherever the last one was scrolled to.
  useLayoutEffect(() => {
    if (step !== undefined && body.current) body.current.scrollTop = 0;
  }, [step]);
  return (
    <div className="flex h-full flex-col bg-canvas">
      <header className="flex h-14 shrink-0 items-center px-6 [@media(max-height:640px)]:h-12">
        <AppMark />
      </header>
      <main ref={body} className="relative min-h-0 flex-1 overflow-x-hidden overflow-y-auto" data-scroll-body>
        {step === undefined ? (
          column
        ) : (
          // The leaving and arriving steps share one grid cell, so the new step is drawn where the old one
          // is, never underneath it. Not AnimatePresence's pop-layout mode: that injects a <style> element, which the app's
          // CSP (style-src 'self') blocks, and the arriving step then jumps up when the old one goes.
          // The wrapper fades in once, as the flow first appears (CSS only, no movement).
          <div key="steps" className="fade-in grid">
            <AnimatePresence custom={dir} initial={false}>
              <Step key={step} dir={dir}>
                <FooterSlot.Provider value={slot}>{column}</FooterSlot.Provider>
              </Step>
            </AnimatePresence>
          </div>
        )}
      </main>
      {progress ? (
        // The still footer bar: the progress row, then the step's own row of buttons (`Footer`, drawn without a
        // bar of its own). With no buttons, the progress row keeps the bar's bottom padding.
        <footer className="shrink-0 border-t border-line bg-canvas not-has-[[data-footer-row]]:pb-4">
          <div className={`${COLUMN} pt-3.5 pb-0.5`}>{progress}</div>
          <InFooterBar.Provider value>{footer}</InFooterBar.Provider>
          {slotEl}
        </footer>
      ) : (
        <>
          {footer}
          {slotEl}
        </>
      )}
    </div>
  );
}

/** One step in the shared cell: on its way out it takes no input and is hidden from screen readers. */
function Step({ dir, children }: { dir: number; children: ReactNode }) {
  const present = useIsPresent();
  return (
    <motion.div
      custom={dir}
      variants={stepVariants}
      initial="enter"
      animate="center"
      exit="exit"
      className={`col-start-1 row-start-1 min-w-0 ${present ? '' : 'pointer-events-none'}`}
      aria-hidden={present ? undefined : true}
      inert={!present}
    >
      {children}
    </motion.div>
  );
}

/** A step's footer, drawn in its layout's still footer bar; a step on its way out gives up the bar at once. */
export function StepFooter({ children }: { children: ReactNode }) {
  const slot = useContext(FooterSlot);
  const present = useIsPresent();
  if (!slot || !present) return null;
  return createPortal(children, slot);
}

const isTyping = (el: Element | null) =>
  !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || (el as HTMLElement).isContentEditable);

/**
 * The footer bar (FLOW 5.1): far left a reassurance, the reason the main
 * button is off, or a quiet tertiary action; at the right the companion
 * ("Back", "Cancel") and then the main button, rightmost. Enter presses the
 * main button unless focus is in a text field or on another button; Escape
 * presses the companion when it is Back or Cancel.
 */
export function Footer({
  left,
  companion,
  main,
  onEscape,
}: {
  left?: ReactNode;
  companion?: ReactNode;
  main?: ReactNode;
  onEscape?: () => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const inBar = useContext(InFooterBar);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // A held key repeats: only a fresh press counts, so holding Enter never runs through a flow's pages.
      if (e.defaultPrevented || e.repeat || document.querySelector('dialog[open]')) return;
      const active = document.activeElement;
      if (e.key === 'Enter') {
        if (isTyping(active) || (active && active.tagName === 'BUTTON') || (active as HTMLElement | null)?.getAttribute?.('role') === 'switch') return;
        const btn = ref.current?.querySelector<HTMLButtonElement>('button[data-main="true"]');
        if (btn && !btn.disabled) {
          e.preventDefault();
          btn.click();
        }
      } else if (e.key === 'Escape' && onEscape) {
        if (isTyping(active)) return;
        e.preventDefault();
        onEscape();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onEscape]);
  // Grows with larger text rather than clipping it (POLISH 2.13).
  const row = (
    <div ref={ref} data-footer-row className={`${COLUMN} flex min-h-[72px] items-center gap-2 py-4`}>
      <div className="mr-auto flex min-w-0 items-center">{left}</div>
      {companion}
      {main}
    </div>
  );
  // Inside a layout that draws the bar itself (with the progress row above), only the row.
  return inBar ? row : <footer className="shrink-0 border-t border-line bg-canvas">{row}</footer>;
}

const noteIcon = {
  safe: <ShieldCheck size={16} className="shrink-0 text-ink-2" aria-hidden="true" />,
  wait: <Clock size={16} className="shrink-0 text-ink-2" aria-hidden="true" />,
  answer: <CircleAlert size={16} className="shrink-0 text-warn" aria-hidden="true" />,
  // Why the main button is off when nothing is wrong yet ("Pick an account first."): no alarm colour.
  hint: <Info size={16} className="shrink-0 text-ink-3" aria-hidden="true" />,
} as const;

/** The far-left line of a footer: reassurance (shield), waiting (clock), or "answer first" (amber). Never in a box. */
export function FooterNote({ tone, children, onClick }: { tone: keyof typeof noteIcon; children: ReactNode; onClick?: () => void }) {
  const body = (
    <span className={`flex items-center gap-2.5 text-small leading-snug ${tone === 'hint' ? 'text-ink-2' : 'text-ink'}`}>
      {noteIcon[tone]}
      <span className="min-w-0 max-w-[360px]">{children}</span>
    </span>
  );
  // With onClick it is a real button (it takes the person to what the note is about).
  return (
    <span role="status" aria-live="polite" className="fade-in min-w-0">
      {onClick ? (
        <button type="button" onClick={onClick} className="rounded-sm text-left underline decoration-current/40 underline-offset-[3px] hover:decoration-current">
          {body}
        </button>
      ) : (
        body
      )}
    </span>
  );
}

/** A screen heading that takes focus as the screen appears (screen readers are never kept waiting). */
export function ScreenTitle({ children, className = '' }: { children: ReactNode; className?: string }) {
  const ref = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    ref.current?.focus({ preventScroll: true });
  }, []);
  return (
    <h1 ref={ref} tabIndex={-1} className={`text-display leading-[1.2] font-semibold tracking-[-0.012em] text-ink outline-none ${className}`}>
      {children}
    </h1>
  );
}

/** The version's icon (24 px) and name above a first-run screen's title (FLOW 3.3). */
export function VersionEyebrow({ code, label }: { code: VersionCode; label: string }) {
  return (
    <div className="mb-3 flex min-h-6 items-center gap-2.5 text-body text-ink-2 [@media(max-height:640px)]:mb-2">
      <VersionIcon code={code} size={24} />
      <span>{label}</span>
    </div>
  );
}
