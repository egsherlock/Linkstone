import { t } from '../text/en';

export type Stage = 'main' | 'accounts' | 'copy';

const ORDER: Stage[] = ['main', 'accounts', 'copy'];
const LABEL: Record<Stage, string> = { main: t.stageMain, accounts: t.stageAccounts, copy: t.stageCopy };

/**
 * Where the person is in the link flow: the three stages by name, the current one marked
 * (POLISH 8.6). Never numbered: the main stage can be one page or several. Quiet, and not a
 * control; it sits above the steps and stays still while they change.
 */
export function FlowStages({ current }: { current: Stage }) {
  const at = ORDER.indexOf(current);
  return (
    <ol aria-label={t.stagesLabel} className="flex flex-wrap items-center gap-x-2 gap-y-1 text-caption">
      {ORDER.map((s, i) => (
        <li key={s} aria-current={i === at ? 'step' : undefined} className="flex items-center gap-2">
          {i > 0 && <span aria-hidden="true" className="h-px w-4 bg-line-strong" />}
          <span
            aria-hidden="true"
            className={`size-1.5 shrink-0 rounded-full transition-colors duration-[var(--dur-base)] ${
              i === at ? 'bg-accent' : i < at ? 'bg-ink-3' : 'border border-line-strong'
            }`}
          />
          <span className={`transition-colors duration-[var(--dur-base)] ${i === at ? 'font-medium text-ink' : i < at ? 'text-ink-2' : 'text-ink-3'}`}>
            {LABEL[s]}
          </span>
        </li>
      ))}
    </ol>
  );
}
