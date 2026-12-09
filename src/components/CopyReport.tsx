import { useEffect, useRef, useState } from 'react';
import { Check, ClipboardCopy } from 'lucide-react';
import { useBackend } from '../state/app';
import { t } from '../text/en';
import { Button, type ButtonVariant } from './Button';

/**
 * "Copy report": the label crossfades to "Copied" for 1.6 s, the button keeps
 * its width, and screen readers hear "Report copied" once (MOTION.md 4).
 */
export function CopyReportButton({
  variant = 'secondary',
  size = 'sm',
  main,
  extra,
}: {
  variant?: ButtonVariant;
  size?: 'sm' | 'md';
  main?: boolean;
  /** A line added to the report: the error that was just shown. */
  extra?: string;
}) {
  const backend = useBackend();
  const [state, setState] = useState<'idle' | 'copied' | 'failed'>('idle');
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const label = state === 'copied' ? t.copied : state === 'failed' ? t.couldntCopy : t.copyReport;
  return (
    <Button
      variant={variant}
      size={size}
      main={main}
      icon={state === 'copied' ? <Check size={15} className="text-ok" /> : <ClipboardCopy size={15} />}
      onClick={async () => {
        let ok = true;
        try {
          const report = await backend.copyReport().catch(() => '');
          await navigator.clipboard.writeText([report, extra].filter(Boolean).join('\n\n'));
        } catch {
          ok = false;
        }
        setState(ok ? 'copied' : 'failed');
        window.clearTimeout(timer.current);
        timer.current = window.setTimeout(() => setState('idle'), 1600);
      }}
    >
      <span className="grid">
        <span key={label} className={`fade-in [grid-area:1/1] ${state === 'failed' ? 'text-bad-ink' : ''}`}>
          {label}
        </span>
        {/* Holds the widest label's width so the button never resizes. */}
        <span aria-hidden="true" className="invisible [grid-area:1/1]">
          {t.copyReport}
        </span>
      </span>
      <span className="sr-only" aria-live="polite">
        {state === 'copied' ? t.reportCopied : ''}
      </span>
    </Button>
  );
}
