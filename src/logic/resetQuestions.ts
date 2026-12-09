import type { LinkThing, Plan, PlanQuestion } from '../api/types';

export type Reset = Extract<PlanQuestion, { kind: 'mainLooksReset' }>;

/** The main's files that look reset, still unanswered on this request (a missing `copyResetMain` means not asked yet). */
export function resetQuestions(plan: Plan, req: object & { copyResetMain?: LinkThing[] }): Reset[] {
  if (req.copyResetMain !== undefined) return [];
  // One question per thing: the answer (`copyResetMain`) is per thing, so a first copy that trips
  // on several accounts asks once, naming the account with the most.
  const all = plan.questions.filter((q): q is Reset => q.kind === 'mainLooksReset');
  const byThing = new Map<LinkThing, Reset>();
  for (const q of all) {
    const had = byThing.get(q.thing);
    if (!had || (q.comparedWith && had.comparedWith && q.before > had.before)) byThing.set(q.thing, q);
  }
  return [...byThing.values()];
}
