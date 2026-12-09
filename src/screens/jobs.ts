import type { BuildPlanRequest } from '../api/backend';
import type { AccountId, Plan, PlanKind, UiError, VersionDetail } from '../api/types';

/** Something the working screen runs: a plan, or an undo from History. */
export type Job =
  | {
      versionId: string;
      kind: PlanKind;
      plan: Plan;
      req: BuildPlanRequest;
      firstRun?: boolean;
      /**
       * Display only: every account in a link run was already linked, so the run is worded as an
       * update ("Updating 8 accounts", "Updated."). The request sent is unchanged (`kind: 'link'`).
       */
      wording?: 'update';
      /** Started from the review: where its account list stood, so the run carries on from there (MOTION.md 2). */
      continued?: {
        /** The top of the review's account list, in window coordinates. */
        listTop: number;
        /** Rows that were in that list but are switched off: shown for a moment, then closed. */
        dropped: AccountId[];
        detail: VersionDetail;
        /** The review said once, above its list, what every row loses: the carried rows show no line of their own. */
        sharedLoses?: boolean;
      };
    }
  | {
      versionId: string;
      kind: 'undo';
      historyId: string;
      accountIds: string[];
      /** Every count the partial-backup questions showed that the user said bring back what's there to. */
      acceptPartial?: import('../api/types').PartialCounts[];
      /** Bring back only these accounts from the entry (`undo`'s `accounts`). */
      accounts?: string[];
      /** "Put back what it had before linking": the finished screen says "WoW3 has what it had before 7 Dec." */
      putBack?: { when: string };
      /** The accounts the user said "Undo anyway" for (`changedLinks`). */
      acceptChangedLinks?: string[];
    };

/**
 * How one version's run ended, when it runs as one of several (the all-versions review). The
 * working screen reports it instead of offering its own buttons; the finished screen for all
 * versions says it.
 */
export type RunOutcome =
  | {
      kind: 'finished';
      historyId: string | null;
      /** The accounts the run finished, for that version's own Undo. */
      doneIds: string[];
      failed: import('../api/types').ApplyResult['failed'];
      /** The main's settings folder changed during the run: it stopped (`ApplyResult.mainFolderChanged`). */
      mainFolderChanged: boolean;
      /** The account put back when it stopped that way. */
      putBack: string | null;
      notes: import('../api/types').FinishNote[];
      /** The "left alone" lines for game options files the run did not touch. */
      refusedLines: string[];
      attention?: import('../api/types').Attention[];
    }
  /** Refused as a whole. `nothingChanged`: it said so; otherwise some changes may have been made. */
  | { kind: 'refused'; error: UiError; nothingChanged: boolean }
  | { kind: 'planChanged' }
  | { kind: 'cancelled' }
  | { kind: 'preview' };

export const jobAccounts = (job: Job): string[] =>
  job.kind === 'undo' ? job.accountIds : job.plan.accounts.filter((a) => a.include).map((a) => a.accountId);

/** An undo the backend refused with `questionsUnanswered`: History re-opens its dialog there. */
export type UndoReopen = {
  historyId: string;
  accounts?: string[];
  putBack?: { when: string };
  answers: { partial: import('../api/types').PartialCounts[]; changed: Record<string, boolean> };
  unanswered: import('../api/types').QuestionKind[];
  /** The questions the refusal carried, asked again from the first. */
  questions?: import('../api/types').PlanQuestion[];
};

/** The answers an undo job carried, and what it was refused for, as a re-opened dialog. */
export function reopenFrom(job: Extract<Job, { kind: 'undo' }>, error: import('../api/types').UiError): UndoReopen {
  const questions = error.questions ?? [];
  // The answers given stand, except for what the refusal asks again.
  const changed: Record<string, boolean> = {};
  for (const id of job.acceptChangedLinks ?? []) changed[id] = true;
  for (const q of questions) if (q.kind === 'changedLinks') delete changed[q.accountId];
  return {
    historyId: job.historyId,
    accounts: job.putBack ? job.accounts : undefined,
    putBack: job.putBack,
    // Counts asked again are not carried; the rest stand.
    answers: {
      partial: (job.acceptPartial ?? []).filter((p) => !questions.some((q) => q.kind === 'backupPartial' && q.have === p.have && q.total === p.total)),
      changed,
    },
    unanswered: error.unanswered ?? [],
    questions,
  };
}
