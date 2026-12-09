import type { BuildPlanRequest } from '../api/backend';
import type { AccountId, Plan, PlanKind, VersionDetail } from '../api/types';

/** Something the working screen runs: a plan, or an undo from History. */
export type Job =
  | {
      versionId: string;
      kind: PlanKind;
      plan: Plan;
      req: BuildPlanRequest;
      firstRun?: boolean;
      /** Started from the review: where its account list stood, so the run carries on from there (MOTION.md 2). */
      continued?: {
        /** The top of the review's account list, in window coordinates. */
        listTop: number;
        /** Rows that were in that list but are switched off: shown for a moment, then closed. */
        dropped: AccountId[];
        detail: VersionDetail;
      };
    }
  | {
      versionId: string;
      kind: 'undo';
      historyId: string;
      accountIds: string[];
      acceptPartial: boolean;
      /** Bring back only these accounts from the entry (`undo`'s `accounts`). */
      accounts?: string[];
      /** "Put back what it had before linking": the finished screen says "WoW3 has what it had before 7 Dec." */
      putBack?: { when: string };
      /** Answers `changedLinks` with "Undo anyway". */
      acceptChangedLinks?: boolean;
    };

export const jobAccounts = (job: Job): string[] =>
  job.kind === 'undo' ? job.accountIds : job.plan.accounts.filter((a) => a.include).map((a) => a.accountId);

/** An undo the backend refused with `questionsUnanswered`: History re-opens its dialog there. */
export type UndoReopen = {
  historyId: string;
  accounts?: string[];
  putBack?: { when: string };
  answers: { partial?: boolean; changed: Record<string, boolean> };
  unanswered: import('../api/types').QuestionKind[];
};

/** The answers an undo job carried, and what it was refused for, as a re-opened dialog. */
export function reopenFrom(job: Extract<Job, { kind: 'undo' }>, unanswered: import('../api/types').QuestionKind[]): UndoReopen {
  const changed: Record<string, boolean> = {};
  for (const id of job.accountIds) changed[id] = !!job.acceptChangedLinks;
  return {
    historyId: job.historyId,
    accounts: job.putBack ? job.accounts : undefined,
    putBack: job.putBack,
    answers: { partial: job.acceptPartial || undefined, changed },
    unanswered,
  };
}
