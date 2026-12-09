import type { LinkThing, Plan, PlanQuestion } from '../api/types';

export type Reset = Extract<PlanQuestion, { kind: 'mainLooksReset' }>;

/** The main's files that look reset, still unanswered on this request (a missing `copyResetMain` means not asked yet). */
export function resetQuestions(plan: Plan, req: object & { copyResetMain?: LinkThing[] }): Reset[] {
  if (req.copyResetMain !== undefined) return [];
  return plan.questions.filter((q): q is Reset => q.kind === 'mainLooksReset');
}
