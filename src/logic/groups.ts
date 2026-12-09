import type { AccountView } from '../api/types';
import { t } from '../text/en';

export interface AccountGroup {
  key: string;
  title: string;
  accounts: AccountView[];
}

/** Accounts grouped by Battle.net login: yours first, then each other login, then old login names. */
export function groupAccounts(accounts: AccountView[]): AccountGroup[] {
  const groups = new Map<string, AccountGroup>();
  const order = (key: string) => (key === 'yours' ? 0 : key === 'legacy' ? 1e6 : Number(key.slice(6)));
  for (const a of accounts) {
    const key = a.group.kind === 'other' ? `other-${a.group.n}` : a.group.kind;
    const title = a.group.kind === 'yours' ? t.groupYours : a.group.kind === 'legacy' ? t.groupLegacy : t.groupOther;
    if (!groups.has(key)) groups.set(key, { key, title, accounts: [] });
    groups.get(key)!.accounts.push(a);
  }
  return [...groups.values()].sort((a, b) => order(a.key) - order(b.key));
}
