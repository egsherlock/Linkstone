import type { AccountView } from '../api/types';
import { accountMeta, accountTitle } from '../logic/format';

/** How players know an account: characters first, realm and last played under. */
export function AccountText({ account, now }: { account: AccountView; now: Date }) {
  return (
    <span className="flex min-w-0 flex-col">
      <span className="truncate text-[14px] font-medium text-ink">{accountTitle(account)}</span>
      <span className="truncate text-[13px] text-ink-2">{accountMeta(account, now)}</span>
    </span>
  );
}

/** The in-game licence name and folder name, small and muted. */
export function AccountIds({ account }: { account: AccountView }) {
  return (
    <span className="flex shrink-0 flex-col items-end text-right leading-tight">
      <span className="text-2xs font-medium text-ink-2">{account.licenceName}</span>
      <span className="text-2xs text-ink-3">{account.folder}</span>
    </span>
  );
}
