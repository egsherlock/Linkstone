import { CircleAlert } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import type { BackupState, HistoryEntry, PartialCounts, PlanQuestion, QuestionKind, UiError, UndoPreview, VersionDetail } from '../api/types';
import { Button } from '../components/Button';
import { Modal } from '../components/Dialog';
import { ReadFailed } from '../components/Failure';
import { toUiError } from '../logic/failure';
import { useApp } from '../state/app';
import { displayNames } from '../logic/accounts';
import { dayAndTime } from '../logic/time';
import { joinList, t } from '../text/en';

/**
 * What an undo brings back, what each account has right now, and that the
 * current setup is backed up first (CLARITY fix 11). The body of the
 * "Undo this change?" dialog.
 */
export function UndoConfirmBody({
  historyId,
  versionId,
  entry,
  onMainChangedSince,
  accounts,
  at,
  onQuestions,
  current,
  stepOf,
}: {
  /**
   * The blocking questions the preview asks: the accounts whose links changed (`changedLinks`,
   * the caller makes "Leave X as it is" its main button) and a partial backup (`backupPartial`,
   * the caller's main button becomes "Undo with what's left").
   */
  onQuestions?: (steps: UndoStep[]) => void;
  /** The question being asked now (the dialog asks them one at a time). */
  current?: UndoStep;
  /** "Question 1 of 2", when there is more than one. */
  stepOf?: { at: number; of: number };
  /** Bring back only these accounts from the entry (unlink: "put back what it had before linking"). */
  accounts?: string[];
  /** The entry's time, when the caller has no entry at hand. */
  at?: string;
  /** The core refused: this was done before a later change of main. The caller says so calmly. */
  onMainChangedSince?: () => void;
  historyId: string;
  versionId: string;
  backup?: BackupState;
  entry?: HistoryEntry;
}) {
  const { backend, now } = useApp();
  const [preview, setPreview] = useState<UndoPreview | null>(null);
  const [detail, setDetail] = useState<VersionDetail | null>(null);
  const [error, setError] = useState<UiError | null>(null);
  const [attempt, setAttempt] = useState(0);
  // Accounts this change found already linked (another tool's link): an undo leaves them linked.
  // From the entry when the caller has it; otherwise looked up quietly (a failure just leaves the line out).
  const [found, setFound] = useState<string[] | null>(entry ? (entry.adopted ?? []) : null);
  useEffect(() => {
    if (entry) return;
    let live = true;
    backend.history({ versionId }).then(
      (r) => live && setFound(r.entries.find((e) => e.id === historyId)?.adopted ?? []),
      () => live && setFound([]),
    );
    return () => {
      live = false;
    };
  }, [backend, entry, historyId, versionId]);

  useEffect(() => {
    let live = true;
    Promise.all([backend.previewUndo(accounts?.length ? { historyId, accounts } : { historyId }), backend.versionDetail({ versionId })]).then(
      ([p, d]) => {
        if (!live) return;
        setPreview(p);
        setDetail(d);
        // In a fixed order: the partly missing backup first, then each account's changed links.
        const steps: UndoStep[] = [
          ...p.questions.filter((q): q is Extract<UndoStep, { kind: 'backupPartial' }> => q.kind === 'backupPartial'),
          ...p.questions.filter((q): q is Extract<UndoStep, { kind: 'changedLinks' }> => q.kind === 'changedLinks'),
        ];
        onQuestions?.(steps);
      },
      (e) => {
        if (!live) return;
        const err = toUiError(e);
        if (err.code === 'mainChangedSince' && onMainChangedSince) onMainChangedSince();
        else setError(err);
      },
    );
    return () => {
      live = false;
    };
    // The callback is read once per attempt; a new one from the caller does not ask again.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [backend, historyId, versionId, attempt]);

  if (error)
    return (
      <ReadFailed
        quiet
        className="mt-3"
        what={t.readWhat.undo}
        error={error}
        onRetry={() => {
          setError(null);
          setAttempt((n) => n + 1);
        }}
      />
    );
  if (!preview || !detail) return <div className="h-[96px]" />;
  const names = displayNames(detail.accounts);
  const nameOf = (id: string) => names.get(id) ?? id;
  const when = entry ? dayAndTime(entry.when, now()) : at ? dayAndTime(at, now()) : '';
  const comes = preview.comesBack.map(nameOf);
  const staying = preview.comesBack.filter((id) => found?.includes(id)).map(nameOf);

  return (
    <div className="fade-in flex flex-col gap-3">
      <p className="text-ink">
        {when ? (comes.length === 1 ? t.undoComesBackOne(comes[0], when) : t.undoComesBack(joinList(comes), when)) : t.undoComesBack(joinList(comes), 'this change')}
      </p>
      {staying.length > 0 && <p className="text-small text-ink-2">{t.undoStaysLinked(t.undoNames(staying, comes.length), staying.length > 1)}</p>}
      {preview.perAccountNow.length > 0 && (
        <div className="text-small">
          <p className="text-ink-3">{t.rightNow}</p>
          <ul className="mt-1 flex flex-col gap-0.5 text-ink-2">
            {preview.perAccountNow.map((p) => (
              <li key={p.accountId}>{t.accountNow(nameOf(p.accountId), p.now)}</li>
            ))}
          </ul>
        </div>
      )}
      {preview.alsoUndoesNewer && <p className="text-small text-warn-ink">{t.alsoUndoesNewer}</p>}
      {/* A blocking question, asked here before anything runs: the safe answer is the main button. */}
      {/* Accounts that will not come back, and why, in one line each. */}
      {(preview.notBroughtBack ?? []).map((n) => (
        <p key={n.accountId} className="text-small text-ink-2">
          {n.notes.some((x) => x.kind === 'backupHoldsLinks')
            ? t.backupHoldsLinks(nameOf(n.accountId))
            : n.notes.some((x) => x.kind === 'backupDamaged')
              ? t.backupDamaged(nameOf(n.accountId))
              : t.notBroughtBack(nameOf(n.accountId))}
        </p>
      ))}
      {/* One blocking question at a time; its safe answer is the main button. */}
      {current && (
        <div key={current.kind === 'changedLinks' ? current.accountId : 'partial'} className="fade-in rounded-card border border-warn/35 px-3.5 py-3">
          {stepOf && stepOf.of > 1 && <p className="mb-1 text-caption text-ink-3">{t.questionOf(stepOf.at, stepOf.of)}</p>}
          <p className="flex items-start gap-2.5 text-body text-ink">
            <CircleAlert size={16} strokeWidth={1.75} className="mt-[3px] shrink-0 text-warn" aria-hidden="true" />
            <span>
              {current.kind === 'backupPartial'
                ? t.backupPartialQ(current.have, current.total)
                : current.reason === 'recordDamaged'
                  ? t.changedLinksDamaged(nameOf(current.accountId))
                  : t.changedLinksIntoGame(nameOf(current.accountId))}
            </span>
          </p>
        </div>
      )}
      <p className="text-small text-ink-2">{t.undoKeepsCopy}</p>
    </div>
  );
}

/** A blocking question an undo asks before it runs. */
export type UndoStep = Extract<PlanQuestion, { kind: 'backupPartial' } | { kind: 'changedLinks' }>;

/** The answers so far: the partial backup, and each account's changed links (true: undo anyway). */
export type UndoAnswers = { partial: PartialCounts[]; changed: Record<string, boolean> };

/** What a finished set of answers runs: each answer names what it answers (the counts shown, the accounts said yes for). */
export type UndoRun = { accounts?: string[]; acceptPartial?: PartialCounts[]; acceptChangedLinks?: string[] };

/**
 * The undo dialog, for History's Undo and for "put back what it had before linking". When the
 * preview asks more than one question, they come one after another in a fixed order (the partly
 * missing backup first, then each account's changed links), each with its safe answer as the
 * main button, answers carried forward; "Back" returns to the one before; only then does it run.
 * Re-opened after a `questionsUnanswered` refusal, it starts at the first question still to answer.
 */
export function UndoDialog({
  title,
  historyId,
  versionId,
  entryAccounts,
  accounts,
  backup,
  entry,
  at,
  mainLabel,
  onMainChangedSince,
  onRun,
  onClose,
  reopen,
  body,
}: {
  title: string;
  historyId: string;
  versionId: string;
  /** Every account the entry would bring back. */
  entryAccounts: string[];
  /** Only these (put back for one account). */
  accounts?: string[];
  backup?: BackupState;
  entry?: HistoryEntry;
  at?: string;
  /** The main button when there is nothing to ask ("Undo", "Unlink"). */
  mainLabel: string;
  onMainChangedSince?: () => void;
  onRun: (run: UndoRun) => void;
  onClose: () => void;
  /** After a `questionsUnanswered` refusal: the answers given, and the questions the backend sent back. */
  reopen?: { answers: UndoAnswers; questions?: PlanQuestion[]; unanswered: QuestionKind[] };
  /** Lines above the undo summary (the unlink dialog's own sentence). */
  body?: ReactNode;
}) {
  const { backend } = useApp();
  const [steps, setSteps] = useState<UndoStep[] | null>(null);
  const [i, setI] = useState(0);
  const [answers, setAnswers] = useState<UndoAnswers>(reopen?.answers ?? { partial: [], changed: {} });
  const [names, setNames] = useState<Map<string, string>>(new Map());
  useEffect(() => {
    let live = true;
    backend.versionDetail({ versionId }).then((d) => live && setNames(displayNames(d.accounts)), () => undefined);
    return () => {
      live = false;
    };
  }, [backend, versionId]);
  const nameOf = (id: string) => names.get(id) ?? id;
  const base = accounts?.length ? accounts : entryAccounts;

  const finish = (a: UndoAnswers, close: () => void) => {
    const run = base.filter((id) => a.changed[id] !== false);
    if (!run.length) return close();
    const yes = run.filter((id) => a.changed[id] === true);
    onRun({
      accounts: accounts?.length || run.length < base.length ? run : undefined,
      // Every count the user said yes to, as the questions showed them (one per count).
      ...(a.partial.length ? { acceptPartial: a.partial } : {}),
      ...(yes.length ? { acceptChangedLinks: yes } : {}),
    });
  };
  const answer = (step: UndoStep, yes: boolean, close: () => void) => {
    const next: UndoAnswers =
      step.kind === 'backupPartial'
        ? {
            ...answers,
            partial: [...answers.partial.filter((p) => p.have !== step.have || p.total !== step.total), ...(yes ? [{ have: step.have, total: step.total }] : [])],
          }
        : { ...answers, changed: { ...answers.changed, [step.accountId]: yes } };
    setAnswers(next);
    // The safe answer to a partly missing backup is not to bring anything back.
    if (step.kind === 'backupPartial' && !yes) return close();
    if (steps && i + 1 < steps.length) setI(i + 1);
    else finish(next, close);
  };
  const current = steps && i < steps.length ? steps[i] : undefined;

  return (
    <Modal
      title={title}
      onClose={onClose}
      footer={(close) => {
        const back = i > 0 ? <Button onClick={() => setI(i - 1)}>{t.back}</Button> : <Button onClick={close}>{t.cancel}</Button>;
        if (current?.kind === 'backupPartial')
          return (
            <>
              {back}
              <Button onClick={() => answer(current, true, close)}>{t.bringBackWhatsThere}</Button>
              <Button key={`m${i}`} variant="primary" main autoFocus onClick={() => answer(current, false, close)}>
                {t.dontBringBack}
              </Button>
            </>
          );
        if (current?.kind === 'changedLinks')
          return (
            <>
              {back}
              <Button onClick={() => answer(current, true, close)}>{t.undoAnyway}</Button>
              <Button key={`m${i}`} variant="primary" main autoFocus onClick={() => answer(current, false, close)}>
                {t.leaveAsItIs(nameOf(current.accountId))}
              </Button>
            </>
          );
        return (
          <>
            <Button onClick={close}>{t.cancel}</Button>
            <Button variant="primary" main autoFocus disabled={steps === null} onClick={() => finish(answers, close)}>
              {mainLabel}
            </Button>
          </>
        );
      }}
    >
      {body}
      <UndoConfirmBody
        historyId={historyId}
        versionId={versionId}
        backup={backup}
        entry={entry}
        at={at}
        accounts={accounts}
        onMainChangedSince={onMainChangedSince}
        current={current}
        stepOf={steps ? { at: i + 1, of: steps.length } : undefined}
        onQuestions={(fromPreview) => {
          // Re-opened after a refusal: the questions the backend sent back are the ones to ask.
          const sent = (reopen?.questions ?? []).filter((q): q is UndoStep => q.kind === 'backupPartial' || q.kind === 'changedLinks');
          const s = sent.length ? [...sent.filter((q) => q.kind === 'backupPartial'), ...sent.filter((q) => q.kind === 'changedLinks')] : fromPreview;
          setSteps(s);
          // Re-opened after a refusal: start at the first question still to answer.
          if (reopen) {
            const first = s.findIndex((q) => reopen.unanswered.includes(q.kind));
            setI(first < 0 ? 0 : first);
          }
        }}
      />
    </Modal>
  );
}
