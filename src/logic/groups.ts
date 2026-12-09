import type { AccountView, LoginGroup } from '../api/types';
import { t } from '../text/en';

export interface LoginGroupOf<T> {
  key: string;
  title: string;
  items: T[];
}

const keyOf = (g: LoginGroup) => (g.kind === 'other' ? `other-${g.n}` : g.kind);
const orderOf = (key: string) => (key === 'yours' ? 0 : key === 'legacy' ? 1e6 : Number(key.slice(6)));
const titleOf = (g: LoginGroup) => (g.kind === 'yours' ? t.groupYours : g.kind === 'legacy' ? t.groupLegacy : t.groupOther);

/**
 * Items grouped by Battle.net login: this one first, then each other login,
 * then older WoW logins (FLOW 6.4). Callers show headings only when there is
 * more than one group. Order inside a group is kept.
 */
export function groupByLogin<T>(items: T[], loginOf: (x: T) => LoginGroup, yoursFirst?: string): LoginGroupOf<T>[] {
  const groups = new Map<string, LoginGroupOf<T>>();
  for (const x of items) {
    const g = loginOf(x);
    const key = keyOf(g);
    if (!groups.has(key)) groups.set(key, { key, title: titleOf(g), items: [] });
    groups.get(key)!.items.push(x);
  }
  const list = [...groups.values()].sort((a, b) => orderOf(a.key) - orderOf(b.key));
  if (yoursFirst) {
    const i = list.findIndex((g) => g.key === yoursFirst);
    if (i > 0) list.unshift(...list.splice(i, 1));
  }
  return list;
}

export const groupAccounts = (accounts: AccountView[]) => groupByLogin(accounts, (a) => a.loginGroup);
