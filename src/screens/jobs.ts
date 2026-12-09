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
  | { versionId: string; kind: 'undo'; historyId: string; accountIds: string[]; acceptPartial: boolean };

export const jobAccounts = (job: Job): string[] =>
  job.kind === 'undo' ? job.accountIds : job.plan.accounts.filter((a) => a.include).map((a) => a.accountId);
