import type { AccountId, MainProposal, VersionDetail } from '../api/types';
import { t } from '../text/en';

export interface PickNote {
  tone: 'info' | 'warn';
  text: string;
  /** The main button says "Use WoW4 anyway" instead of Continue. */
  anyway: boolean;
}

/** The one note under the pick list, which follows the pick (FLOW 6.4). */
export function pickNote(detail: VersionDetail, proposal: MainProposal, picked: AccountId, nameOf: (id: AccountId) => string): PickNote | null {
  const pick = detail.accounts.find((a) => a.id === picked);
  if (!pick) return null;
  const richest = detail.accounts.filter((a) => a.addonDataSize === 'normal').sort((a, b) => b.characterCount - a.characterCount)[0];
  if (pick.characterCount === 0 && pick.addonDataSize !== 'normal') return { tone: 'warn', text: t.noteNoCharacters(nameOf(pick.id)), anyway: true };
  if (pick.addonDataSize !== 'normal' && richest && richest.id !== pick.id)
    return { tone: 'warn', text: t.noteFewerSettings(nameOf(pick.id), nameOf(richest.id)), anyway: true };
  if (pick.loginGroup.kind !== 'yours') return { tone: 'warn', text: t.noteOtherLogin(nameOf(pick.id)), anyway: false };
  if (proposal.twoMains) return { tone: 'info', text: t.noteTwoMains(nameOf(proposal.twoMains[0]), nameOf(proposal.twoMains[1])), anyway: false };
  if (proposal.linkedTo)
    return {
      tone: 'info',
      text: pick.id === proposal.linkedTo ? t.noteAlreadyLinked(nameOf(proposal.linkedTo)) : t.noteAlreadyLinkedPickOther(nameOf(proposal.linkedTo), nameOf(pick.id)),
      anyway: false,
    };
  return null;
}

/**
 * The main a version would link to without asking: the saved main, or else the suggestion the
 * pick screen preselects, but only when the pick screen would raise nothing about it (not two
 * mains, not another Battle.net login, not an account with few settings). Null: pick one first.
 */
export function safeMain(detail: VersionDetail, proposal: MainProposal): AccountId | null {
  if (detail.main) return detail.main;
  if (proposal.twoMains) return null;
  if (!detail.accounts.some((a) => a.id === proposal.accountId)) return null;
  return pickNote(detail, proposal, proposal.accountId, (id) => id)?.tone === 'warn' ? null : proposal.accountId;
}
