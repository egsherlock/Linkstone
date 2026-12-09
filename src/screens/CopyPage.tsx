import type { ReactNode } from 'react';
import { CircleAlert } from 'lucide-react';
import type { LinkThing } from '../api/types';
import { useApp } from '../state/app';
import { ScreenTitle, StepFooter } from '../components/Layout';
import { TextButton } from '../components/Button';
import { CopySwitches } from '../components/CopySwitches';
import { ActionNotice } from '../components/Failure';
import { copyNotes, type CopyNote, type CopyRun, type ReadOnlyAnswer } from '../logic/copyNotes';
import { fileThings, optionThings } from '../logic/loses';
import { useSavePreference } from '../logic/useSavePreference';
import { t } from '../text/en';

/** Everything with a switch on this page: "Select all" turns them on, "Clear all" off. Addon settings has none. */
const switchable: LinkThing[] = [...fileThings, ...optionThings];

/**
 * "Choose what to copy" (POLISH 8.6): the last page of the link flow, the same for one version
 * and for all of them. The rows are Settings' own, and a switch here writes the same saved
 * setting Settings writes, the same way, so there is one set of choices. Under a thing's row,
 * only when it applies, what is true of it on the accounts in this run.
 */
export function CopyPage({
  runs,
  summary,
  eyebrow,
  top,
  bottom,
  footer,
  onReadOnly,
}: {
  runs: CopyRun[];
  /** The summary sentence, given what every account loses when that is the same for all (null otherwise). */
  summary: (shared: string | null) => string;
  eyebrow?: ReactNode;
  /** Above the list: the game being open, a plan that changed, a refusal. */
  top?: ReactNode;
  /** Under the list, close to the footer. */
  bottom?: ReactNode;
  footer: ReactNode;
  onReadOnly?: (answer: ReadOnlyAnswer) => void;
}) {
  const { settings, setSettings } = useApp();
  const { save, error, setError } = useSavePreference();
  const link = settings.link;
  const notes = copyNotes(runs, link);
  const allOn = switchable.every((x) => link[x]);
  const write = (next: typeof link) => void save(() => setSettings({ ...settings, link: next }));
  const selectAll = () => write({ ...link, ...Object.fromEntries(switchable.map((x) => [x, !allOn])), addonSettings: true });

  const lines = (list: CopyNote[] | undefined) =>
    list?.map((n) => (
      <NoteLine key={n.key} note={n}>
        {n.answer && onReadOnly && (
          <>
            {' '}
            <TextButton onClick={() => onReadOnly(n.answer!)}>{n.answer.replace ? t.replaceAnyway : t.leaveAlone}</TextButton>
          </>
        )}
      </NoteLine>
    ));
  const under = Object.fromEntries(Object.entries(notes.things).map(([thing, list]) => [thing, lines(list)])) as Partial<Record<LinkThing, ReactNode>>;

  return (
    <>
      <StepFooter>{footer}</StepFooter>
      {eyebrow}
      <ScreenTitle>{t.copyTitle}</ScreenTitle>
      <p className="mt-2 max-w-[60ch] text-lead text-ink-2">{t.copyIntro}</p>
      <p className="mt-2 max-w-[62ch] text-body text-ink">{summary(notes.shared)}</p>
      {notes.addon.length > 0 && <div className="mt-3 flex flex-col gap-2">{lines(notes.addon)}</div>}
      {error && <ActionNotice plain className="mt-4" error={error} onDismiss={() => setError(null)} />}
      {top}
      <div className="mt-5">
        <CopySwitches
          link={link}
          onChange={(thing, on) => write({ ...link, [thing]: on })}
          action={<TextButton onClick={selectAll}>{allOn ? t.clearAll : t.selectAll}</TextButton>}
          under={under}
          optionsNote={notes.options.length > 0 ? lines(notes.options) : undefined}
        />
      </div>
      {bottom}
    </>
  );
}

/** One fact under a row: amber for what is worth stopping for, quieter for what is left alone. */
function NoteLine({ note, children }: { note: CopyNote; children?: ReactNode }) {
  if (note.tone === 'warn')
    return (
      <p className="flex items-start gap-2 text-small leading-5 text-ink">
        <CircleAlert size={14} className="mt-[3px] shrink-0 text-warn" aria-hidden="true" />
        <span>
          {note.text}
          {children}
        </span>
      </p>
    );
  return (
    <p className={`text-small leading-5 ${note.tone === 'plain' ? 'text-ink-2' : 'text-ink-3'}`}>
      {note.text}
      {children}
    </p>
  );
}
