import { useCallback, useEffect, useRef, type ReactNode } from 'react';
import { X } from 'lucide-react';
import { t } from '../text/en';

/**
 * A native <dialog> that animates out as well as in (MOTION.md 2): close sets
 * data-closing, runs the exit animation, then calls close() on animationend,
 * with a 250 ms safety timeout. Escape and backdrop clicks take the same path.
 */
function useAnimatedDialog(onClosed: () => void) {
  const ref = useRef<HTMLDialogElement>(null);
  const closing = useRef(false);
  useEffect(() => {
    const d = ref.current;
    if (d && !d.open) {
      d.showModal();
      // Initial focus on the main button (POLISH 4.11): the one the dialog defaults to.
      d.querySelector<HTMLElement>('[data-main="true"]:not([disabled])')?.focus();
    }
  }, []);
  const close = useCallback(() => {
    const d = ref.current;
    if (!d || closing.current) return;
    closing.current = true;
    d.setAttribute('data-closing', 'true');
    let finished = false;
    const finish = () => {
      if (finished) return;
      finished = true;
      d.close();
      onClosed();
    };
    d.addEventListener('animationend', finish, { once: true });
    window.setTimeout(finish, 250);
  }, [onClosed]);
  return { ref, close };
}

/** Modal, centred, 440 px (FLOW 5.3). Buttons right: [Cancel] [Action]. */
export function Modal({
  title,
  children,
  footer,
  onClose,
  labelledBy = 'modal-title',
}: {
  title: string;
  children: ReactNode;
  /** Receives the animated close, so buttons can use it. */
  footer: (close: () => void) => ReactNode;
  onClose: () => void;
  labelledBy?: string;
}) {
  const { ref, close } = useAnimatedDialog(onClose);
  return (
    <dialog
      ref={ref}
      aria-labelledby={labelledBy}
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
      onClick={(e) => {
        if (e.target === ref.current) close();
      }}
      className="ls-modal m-auto w-[440px] max-w-[calc(100vw-48px)] rounded-dialog border border-line-strong bg-surface p-0 text-ink shadow-[0_18px_48px_rgb(0_0_0/0.5)]"
    >
      {/* With large text or a short window the body scrolls; the buttons always stay in view. */}
      <div className="flex max-h-[calc(100dvh-48px)] flex-col">
        <div className="min-h-0 overflow-y-auto px-6 pt-5 pb-5">
          <h2 id={labelledBy} className="text-title font-semibold text-ink">
            {title}
          </h2>
          <div className="mt-3 text-body text-ink-2">{children}</div>
        </div>
        <div className="flex shrink-0 items-center justify-end gap-2 border-t border-line px-6 py-4">{footer(close)}</div>
      </div>
    </dialog>
  );
}

/** The account Details panel: 400 px from the right, header pinned, bottom bar pinned (FLOW 7.3). */
export function Sheet({
  header,
  children,
  bottom,
  onClose,
}: {
  header: ReactNode;
  children: ReactNode;
  bottom?: ReactNode;
  onClose: () => void;
}) {
  const { ref, close } = useAnimatedDialog(onClose);
  return (
    <dialog
      ref={ref}
      aria-labelledby="details-title"
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
      onClick={(e) => {
        if (e.target === ref.current) close();
      }}
      className="ls-sheet m-0 ml-auto h-full max-h-full w-[400px] max-w-[92vw] border-0 border-l border-line bg-surface p-0 text-ink shadow-[-12px_0_32px_rgb(0_0_0/0.35)]"
    >
      <div className="flex h-full flex-col">
        <div className="relative shrink-0 border-b border-line px-6 pt-5 pb-4">
          {header}
          <button
            type="button"
            onClick={close}
            aria-label={t.close}
            className="press absolute top-4 right-4 flex h-8 w-8 items-center justify-center rounded-control text-ink-2 hover:bg-hover hover:text-ink"
          >
            <X size={18} />
          </button>
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto">{children}</div>
        {bottom && <div className="shrink-0 border-t border-line bg-surface px-6 py-4">{bottom}</div>}
      </div>
    </dialog>
  );
}
