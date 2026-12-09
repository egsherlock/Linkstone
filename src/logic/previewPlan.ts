// The look-only build cannot build a plan (build_plan answers "not yet"), but the
// review can still show, from what the scan already knows, what linking would
// change. Nothing here is sent anywhere.
import type { AccountPlan, AccountView, LinkSet, Plan, VersionDetail } from '../api/types';
import { enabledThings } from './loses';
import { accountIsOld } from './accounts';

/** What a link run would most likely do, worked out from the version as scanned. */
export function previewPlan(detail: VersionDetail, mainId: string, link: LinkSet, now: Date): Plan {
  const things = enabledThings(link);
  const accounts: AccountPlan[] = detail.accounts
    .filter((a) => a.id !== mainId)
    .map((a: AccountView) => {
      const alreadyLinked = a.uses.includes('addonSettings') && !a.conditions.includes('broken');
      const leftOutReason =
        !a.include && a.reason
          ? a.reason
          : // As the core does: an account already linked to the main is offered whatever its login.
            a.loginGroup.kind !== 'yours' && !alreadyLinked
            ? 'differentLogin'
            : accountIsOld(a, now)
              ? 'notPlayedForAYear'
              : null;
      return {
        accountId: a.id,
        include: leftOutReason === null,
        alreadyLinked,
        loses: things.filter((x) => a.ownThings.includes(x) && !(alreadyLinked && x === 'addonSettings')),
        notes: a.loginGroup.kind !== 'yours' ? [{ kind: 'differentLogin' }] : [],
        leftOutReason,
      };
    });
  return {
    planId: 'preview',
    versionId: detail.version.id,
    kind: 'link',
    accounts,
    linkCount: accounts.filter((a) => a.include).length,
    questions: [],
    blockers: [],
  };
}
