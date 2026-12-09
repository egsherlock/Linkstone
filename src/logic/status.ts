// One source of truth for status (DIRECTION ruling 5). Rows, the version card,
// the rail dot and the screen-reader text all come from here, so the card is
// never rosier than its worst row and no row claims more than is known.
import type { AccountStatus, AccountView, VersionCard, VersionSummary } from '../api/types';

export interface VersionState {
  /** Linkstone can only look: every row but the main's is "Not checked". */
  lookOnly: boolean;
  /** A main has been chosen. Without one, nothing is linked yet. */
  hasMain: boolean;
}

export function versionState(card: VersionCard, main: string | null): VersionState {
  return { lookOnly: card.kind === 'lookOnly', hasMain: main !== null };
}

/**
 * Linked on disk: it uses something of the main's and the core does not report it as not
 * linked. The Link switch (`include`) is only a wish for the next run and never decides
 * this on its own (IMPROVEMENTS 1.1).
 */
export const linkedOnDisk = (a: Pick<AccountView, 'uses' | 'conditions'>) => (a.uses?.length ?? 0) > 0 && !a.conditions.includes('notLinked');

/** One status per account, from what the core found on disk. */
export function accountStatus(
  a: Pick<AccountView, 'isMain' | 'include' | 'conditions' | 'isNew'> & Partial<Pick<AccountView, 'uses' | 'unlinkedByChoice'>>,
  v: VersionState,
): AccountStatus {
  // The main's row always says Main, in every state (CLARITY fix 1); the others are not checked when Linkstone can only look.
  if (a.isMain) return 'main';
  if (v.lookOnly) return 'notChecked';
  if (!v.hasMain) return 'notLinked';
  if (a.conditions.includes('broken')) return 'needsFixing';
  // Switched off but still linked on disk: it is still linked, whatever the preference says.
  // An account the user unlinked is never "New, not linked yet", whatever preferences are loaded.
  const isNew = a.isNew && !a.unlinkedByChoice;
  if (!a.include && !linkedOnDisk({ uses: a.uses ?? [], conditions: a.conditions })) return isNew ? 'newNotLinked' : 'notLinked';
  if (a.conditions.includes('notLinked')) return isNew ? 'newNotLinked' : 'notLinked';
  if (a.conditions.includes('changed')) return 'needsUpdate';
  return 'linked';
}

/** How much a status asks of the user. Red 3, amber 2, quiet 0. */
export const statusSeverity: Record<AccountStatus, number> = {
  needsFixing: 3,
  needsUpdate: 2,
  newNotLinked: 2,
  linked: 0,
  main: 0,
  notLinked: 0,
  notChecked: 0,
};

export type Tone = 'linked' | 'attention' | 'problem' | 'idle' | 'info';

/** The colour each card tone carries: red 3, amber 2, quiet 0. */
export const toneSeverity: Record<Tone, number> = { problem: 3, attention: 2, linked: 0, idle: 0, info: 0 };

/** The colour family of a status. No green for "fine" (DIRECTION ruling 6). */
export type StatusColour = 'bad' | 'warn' | 'quiet' | 'plain';
export const statusColour: Record<AccountStatus, StatusColour> = {
  needsFixing: 'bad',
  needsUpdate: 'warn',
  newNotLinked: 'warn',
  linked: 'plain',
  main: 'plain',
  notLinked: 'quiet',
  notChecked: 'quiet',
};

export function worstSeverity(statuses: AccountStatus[]): number {
  return statuses.reduce((m, s) => Math.max(m, statusSeverity[s]), 0);
}

export type Dot = 'warn' | 'bad' | null;

/**
 * The rail's dot (FLOW 7.1): only when the version needs the user. Amber for
 * "Needs update" or "Not linked yet" with two or more played accounts, red for
 * "Needs fixing". None when all is well, with one account, or look-only.
 */
export function versionDot(v: Pick<VersionSummary, 'card' | 'statuses' | 'playedAccountCount'>, cardTone: Tone): Dot {
  if (v.card.kind === 'lookOnly' || v.card.kind === 'onlyOneAccount' || v.card.kind === 'neverPlayed') return null;
  const sev = Math.max(worstSeverity(v.statuses), toneSeverity[cardTone]);
  if (sev >= 3) return 'bad';
  if (sev >= 2) return 'warn';
  if (v.card.kind === 'notSetUp' && v.playedAccountCount >= 2 && cardTone === 'attention') return 'warn';
  return null;
}
