import { useEffect, useRef, useState, type ReactNode } from 'react';
import { CircleAlert } from 'lucide-react';
import type { LinkSet, LinkThing } from '../api/types';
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
 * How long "Link now" stays unpressable after the page appears, so a press meant for the page
 * before (or a held key) never runs the change.
 */
export const COPY_SETTLE_MS = 400;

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
  only,
  top,
  bottom,
  footer,
  onReadOnly,
}: {
  runs: CopyRun[];
  /** How many accounts on which versions are linked or brought up to date: no more. */
  summary: string;
  eyebrow?: ReactNode;
  /** One version's flow opened from "Link all versions": it says it links that version only. */
  only?: ReactNode;
  /** Above the list: the game being open, a plan that changed, a refusal. */
  top?: ReactNode;
  /** Under the list, close to the footer. */
  bottom?: ReactNode;
  /** The footer, given whether the page has been on screen long enough for its main button to work. */
  footer: (settled: boolean) => ReactNode;
  onReadOnly?: (answer: ReadOnlyAnswer) => void;
}) {
  const { settings, setSettings } = useApp();
  const { save, error, setError } = useSavePreference();
  const link = settings.link;
  const [settled, setSettled] = useState(false);
  useEffect(() => {
    const id = window.setTimeout(() => setSettled(true), COPY_SETTLE_MS);
    return () => window.clearTimeout(id);
  }, []);

  // Each write builds on the one before it, even before that one has come back, so two quick
  // presses never lose the first. Once nothing is on its way, the saved settings are the truth.
  const latest = useRef(settings);
  const pending = useRef(0);
  useEffect(() => {
    if (pending.current === 0) latest.current = settings;
  }, [settings]);
  const write = (change: Partial<LinkSet>) => {
    const next = { ...latest.current, link: { ...latest.current.link, ...change, addonSettings: true } };
    latest.current = next;
    pending.current += 1;
    void save(async () => {
      try {
        await setSettings(next);
      } catch (e) {
        // Not saved: start again from what is saved.
        latest.current = settings;
        throw e;
      } finally {
        pending.current -= 1;
      }
    });
  };

  const notes = copyNotes(runs, link);
  const allOn = switchable.every((x) => link[x]);
  const selectAll = () => write(Object.fromEntries(switchable.map((x) => [x, !allOn])));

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
      <StepFooter>{footer(settled)}</StepFooter>
      {eyebrow}
      <ScreenTitle>{t.copyTitle}</ScreenTitle>
      <p className="mt-2 max-w-[60ch] text-lead text-ink">{summary}</p>
      {only}
      <p className="mt-2 max-w-[60ch] text-body text-ink-2">{t.copyIntro}</p>
      {notes.addon.length > 0 && <div className="mt-2 flex flex-col gap-2">{lines(notes.addon)}</div>}
      {top}
      {/* For the whole page: both lists. Said once that a choice here is kept. */}
      <div className="mt-5 flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 text-small">
        <p className="text-ink-3">{t.copyKept}</p>
        <TextButton aria-label={allOn ? t.clearAllN(switchable.length) : t.selectAllN(switchable.length)} onClick={selectAll}>
          {allOn ? t.clearAll : t.selectAll}
        </TextButton>
      </div>
      {/* A save that failed is said where the switches are. */}
      {error && <ActionNotice plain className="mt-3" error={error} onDismiss={() => setError(null)} />}
      <div className="mt-3">
        <CopySwitches
          link={link}
          onChange={(thing, on) => write({ [thing]: on })}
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
