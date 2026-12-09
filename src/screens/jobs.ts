import type { BuildPlanRequest } from '../api/backend';
import type { Plan, PlanKind } from '../api/types';

/** Something the working screen runs: a plan, or an undo from History. */
export type Job =
  | { versionId: string; kind: PlanKind; plan: Plan; req: BuildPlanRequest; firstRun?: boolean }
  | { versionId: string; kind: 'undo'; historyId: string; accountIds: string[]; acceptPartial: boolean };

export const jobAccounts = (job: Job): string[] =>
  job.kind === 'undo' ? job.accountIds : job.plan.accounts.filter((a) => a.include).map((a) => a.accountId);
