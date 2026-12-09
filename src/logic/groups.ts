import type { AccountView, LoginGroup } from '../api/types';
import { t } from '../text/en';

export interface LoginGroupOf<T> {
  key: string;
  /** `yours` (this Battle.net login, with any older WoW logins) or `other` (another login). */
  kind: 'yours' | 'other';
  /** "This Battle.net login" or "Another Battle.net login": shown for a `yours` group only when it is not first. */
  title: string;
  items: T[];
}

/**
 * The group an account is listed in. An older WoW login is not a group of its own: it is
 * listed with this login's accounts and marked on its row (the owner, 2026-12-09).
 */
export const loginKey = (g: LoginGroup) => (g.kind === 'other' ? `other-${g.n}` : 'yours');
const orderOf = (key: string) => (key === 'yours' ? 0 : Number(key.slice(6)));

/**
 * Items grouped by Battle.net login, one rule everywhere (Home, pick, review, working): this
 * login first (older WoW logins after its other accounts), then one group per other login.
 * Order inside a group is kept. `yoursFirst` puts that group first instead (the pick, when
 * the suggestion is on another login).
 */
export function groupByLogin<T>(items: T[], loginOf: (x: T) => LoginGroup, yoursFirst?: string): LoginGroupOf<T>[] {
  const groups = new Map<string, LoginGroupOf<T>>();
  const legacy: T[] = [];
  for (const x of items) {
    const g = loginOf(x);
    const key = loginKey(g);
    if (!groups.has(key)) groups.set(key, { key, kind: key === 'yours' ? 'yours' : 'other', title: key === 'yours' ? t.groupYours : t.groupOther, items: [] });
    // Older WoW logins keep their place after this login's other accounts.
    if (g.kind === 'legacy') legacy.push(x);
    else groups.get(key)!.items.push(x);
  }
  groups.get('yours')?.items.push(...legacy);
  const list = [...groups.values()].sort((a, b) => orderOf(a.key) - orderOf(b.key));
  if (yoursFirst) {
    const i = list.findIndex((g) => g.key === yoursFirst);
    if (i > 0) list.unshift(...list.splice(i, 1));
  }
  return list;
}

export const groupAccounts = (accounts: AccountView[]) => groupByLogin(accounts, (a) => a.loginGroup);

/** Accounts in the order the grouped lists show them. */
export const groupedOrder = (accounts: AccountView[]) => groupAccounts(accounts).flatMap((g) => g.items);
