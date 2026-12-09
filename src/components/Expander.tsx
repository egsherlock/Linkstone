import { useId, useRef, useState, type ReactNode } from 'react';
import { ChevronDown } from 'lucide-react';

/**
 * A folded group: chevron and label, content revealed by grid rows (never by
 * animating height). Expanded content that ends below the view is brought
 * into view after the reveal finishes (MOTION.md 4).
 */
export function Expander({
  label,
  children,
  defaultOpen = false,
  open: controlled,
  onOpenChange,
  className = '',
  labelClass = 'text-[13px] font-semibold text-ink-2',
}: {
  label: ReactNode;
  children: ReactNode;
  defaultOpen?: boolean;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  className?: string;
  labelClass?: string;
}) {
  const id = useId();
  const [inner, setInner] = useState(defaultOpen);
  const open = controlled ?? inner;
  const region = useRef<HTMLDivElement>(null);
  const toggle = () => {
    const next = !open;
    setInner(next);
    onOpenChange?.(next);
    if (next) window.setTimeout(() => region.current?.scrollIntoView({ block: 'nearest', behavior: 'smooth' }), 280);
  };
  return (
    <div className={className}>
      <button
        type="button"
        aria-expanded={open}
        aria-controls={id}
        onClick={toggle}
        className={`press -mx-1.5 flex items-center gap-1.5 rounded-[6px] px-1.5 py-1 hover:text-ink ${labelClass}`}
      >
        <ChevronDown size={15} aria-hidden="true" className="chevron" style={{ transform: open ? 'rotate(0deg)' : 'rotate(-90deg)' }} />
        {label}
      </button>
      <div className="reveal" data-open={open} id={id} ref={region} inert={!open}>
        <div>
          <div>{children}</div>
        </div>
      </div>
    </div>
  );
}
