// One review for every version (the owner's decision 3, DECISIONS 2026-12-09 late, item 4).
import type { AccountId, LinkSet, Plan, VersionSummary } from '../api/types';
import { beyondAddons } from './loses';
import { isTestVersion, railItems } from './versions';

/**
 * A version with something Linkstone can link from one review: two or more played accounts,
 * and either no main yet, accounts not linked, a new account, settings reset by the game, or
 * accounts found already linked that the copy switches can still bring into line. Not a test
 * version, an old install, or one Linkstone can only look at. In the rail's order.
 */
export function hasSomethingToLink(v: VersionSummary, link: LinkSet): boolean {
  if (v.oldInstall || isTestVersion(v.code) || v.playedAccountCount < 2) return false;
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
 * A question the plan leaves for the person, which only that version's own review can ask
 * (never guessed here): another main already used by the others, a main that looks reset, or
 * a read-only file, for the accounts switched on.
 */
export function needsAnswer(plan: Plan, include: AccountId[]): boolean {
  const on = new Set(include);
  return plan.questions.some(
    (q) =>
      q.kind === 'othersUseAnotherMain' ||
      (q.kind === 'mainLooksReset' && (!q.comparedWith || on.has(q.comparedWith))) ||
      (q.kind === 'replaceReadOnly' && on.has(q.accountId)),
  );
}

/** A blocker only that version's own page can deal with: anything but the game being open. */
export const hardBlocker = (plan: Pick<Plan, 'blockers'>) => plan.blockers.find((b) => b.kind !== 'gameRunning' && b.kind !== 'battleNetUpdating');
