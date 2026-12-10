// One review for every version (the owner's decision 3, DECISIONS 2026-12-09 late, item 4).
import type { AccountId, LinkSet, Plan, PlanQuestion, VersionSummary } from '../api/types';
import { beyondAddons } from './loses';
import { isShown, isTestVersion, railItems } from './versions';

/**
 * A version with something Linkstone can link from one review: two or more played accounts,
 * and either no main yet, accounts not linked, a new account, settings reset by the game, or
 * accounts found already linked that the copy switches can still bring into line. Not a test
 * version, an old install, a hidden or removed version, or one Linkstone can only look at. In the rail's order.
 */
export function hasSomethingToLink(v: VersionSummary, link: LinkSet): boolean {
  if (v.oldInstall || !isShown(v) || isTestVersion(v.code) || v.playedAccountCount < 2) return false;
  switch (v.card.kind) {
    case 'notSetUp':
    case 'settingsReset':
    case 'notLinked':
    case 'newAccount':
      return true;
    case 'linked':
      return v.firstRunState === 'alreadyLinkedNothingToDecide' && beyondAddons(link).length > 0;
    default:
      return false;
  }
}

export const linkAllVersions = (versions: VersionSummary[], link: LinkSet): VersionSummary[] =>
  railItems(versions)
    .map((r) => r.version)
    .filter((v) => hasSomethingToLink(v, link));

/** Home offers the review for every version only when two or more versions have something to link. */
export const offersLinkAll = (versions: VersionSummary[], link: LinkSet) => linkAllVersions(versions, link).length >= 2;

/**
 * A question the plan leaves for the person, which only that version's own flow can ask (never
 * guessed here): another main already used by the others, or a main that looks reset, for the
 * accounts switched on. A read-only file is not one: it is left alone unless "Replace anyway"
 * is pressed on "Choose what to copy", in this flow as in one version's.
 */
export function questionFor(plan: Plan, include: AccountId[]): PlanQuestion | null {
  const on = new Set(include);
  return (
    plan.questions.find(
      (q) => q.kind === 'othersUseAnotherMain' || (q.kind === 'mainLooksReset' && (!q.comparedWith || on.has(q.comparedWith))),
    ) ?? null
  );
}

export const needsAnswer = (plan: Plan, include: AccountId[]): boolean => questionFor(plan, include) !== null;

/** A blocker only that version's own page can deal with: anything but the game being open. */
export const hardBlocker = (plan: Pick<Plan, 'blockers'>) => plan.blockers.find((b) => b.kind !== 'gameRunning' && b.kind !== 'battleNetUpdating');
