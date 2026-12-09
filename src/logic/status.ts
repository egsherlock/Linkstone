import type { AccountCondition, AccountStatus, AccountView, VersionSummary } from '../api/types';
import { t } from '../text/en';

/** Worst first. "Not included" and "Main" never make a version look worse. */
const severity: Record<AccountStatus, number> = {
  needsFixing: 4,
  needsUpdate: 3,
  upToDate: 2,
  main: 1,
  notIncluded: 0,
};

const conditionStatus: Record<AccountCondition, AccountStatus> = {
  broken: 'needsFixing',
  notShared: 'needsUpdate',
  changed: 'needsUpdate',
};

/** The worst of several statuses; `upToDate` when the list is empty. */
export function worstStatus(statuses: AccountStatus[]): AccountStatus {
  return statuses.reduce<AccountStatus>(
    (worst, s) => (severity[s] > severity[worst] ? s : worst),
    'notIncluded',
  );
}

/** One status per account: main and not-included first, then the worst condition. */
export function accountStatus(account: Pick<AccountView, 'isMain' | 'include' | 'conditions'>): AccountStatus {
  if (account.isMain) return 'main';
  if (!account.include) return 'notIncluded';
  if (account.conditions.length === 0) return 'upToDate';
  return worstStatus(account.conditions.map((c) => conditionStatus[c]));
}

export type Dot = 'ok' | 'attention' | 'problem' | 'idle';

/** The left rail's status dot for a version: the worst account wins. */
export function versionDot(summary: Pick<VersionSummary, 'card' | 'statuses'>): Dot {
  switch (summary.card.kind) {
    case 'lookOnly':
      return 'problem';
    case 'accountQuestion':
      return summary.card.question === 'outsideFolder' ? 'attention' : 'problem';
    case 'notSetUp':
    case 'neverPlayed':
    case 'onlyOneAccount':
      return 'idle';
    case 'settingsReset':
      return 'attention';
    default:
      break;
  }
  const worst = worstStatus(summary.statuses);
  if (worst === 'needsFixing') return 'problem';
  if (worst === 'needsUpdate' || summary.card.kind === 'newLicence') return 'attention';
  if (worst === 'upToDate' || worst === 'main') return 'ok';
  return 'idle';
}

export const dotLabel: Record<Dot, string> = {
  ok: t.status.upToDate,
  attention: t.status.needsUpdate,
  problem: t.status.needsFixing,
  idle: t.notSetUp,
};
