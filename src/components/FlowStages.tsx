import { Check } from 'lucide-react';
import { t } from '../text/en';

export type Stage = 'main' | 'accounts' | 'copy';

const ORDER: Stage[] = ['main', 'accounts', 'copy'];
const LABEL: Record<Stage, string> = { main: t.stageMain, accounts: t.stageAccounts, copy: t.stageCopy };

/** Colours change calmly as the stage moves on; nothing travels, so reduced motion keeps it as is (MOTION 1). */
const CHANGE = 'transition-colors duration-[var(--dur-base)] ease-[var(--ease-out)]';

/**
 * Where the person is in the link flow (POLISH 8.6, DECISIONS 2026-12-10): a progress bar of
 * the three stages in the footer, above the buttons. Each stage is a label over a thin bar: a
 * finished one has a tick, the current one its number and its name in bold, the later ones are
 * quiet. The numbers are the stage's, not the page's: the main stage can be one page or several.
 * Not a control. `FocusedLayout` draws it in its still footer, so it stays put while a page slides.
 */
export function FlowStages({ current }: { current: Stage }) {
  const at = ORDER.indexOf(current);
  return (
    <ol aria-label={t.stagesLabel} className="grid grid-cols-3 gap-1.5 text-caption">
      {ORDER.map((s, i) => {
        const done = i < at;
        const now = i === at;
        return (
          <li key={s} aria-current={now ? 'step' : undefined} data-stage={done ? 'done' : now ? 'current' : 'later'} className="min-w-0">
            <span className="flex min-w-0 items-center gap-1.5">
              {done ? (
                <Check size={11} strokeWidth={3.2} aria-hidden="true" className="fade-in shrink-0 text-accent" />
              ) : (
                <span aria-hidden="true" className="shrink-0 text-ink-3 tabular-nums">
                  {i + 1}
                </span>
              )}
              <span data-stage-name className={`truncate ${CHANGE} ${now ? 'font-semibold text-ink' : done ? 'text-ink-2' : 'text-ink-3'}`}>
                {LABEL[s]}
              </span>
              {done && <span className="sr-only">{t.stageDone}</span>}
            </span>
            <span
              aria-hidden="true"
              className={`mt-[7px] block h-[3px] rounded-[2px] ${CHANGE} ${now ? 'bg-accent' : done ? 'bg-accent/55' : 'bg-line-hover'}`}
            />
          </li>
        );
      })}
    </ol>
  );
}
