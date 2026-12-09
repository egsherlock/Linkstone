import { t } from '../text/en';

type Reason = 'readOnly' | 'tooLarge' | 'notAPlainFile' | 'composedCheckFailed';
const KNOWN: Record<string, Reason> = {
  readonly: 'readOnly',
  toolarge: 'tooLarge',
  notaplainfile: 'notAPlainFile',
  composedcheckfailed: 'composedCheckFailed',
};

/** A reason read loosely: `readOnly`, `read_only` and `ReadOnly` are the same. Unknown: null. */
export function settingsReason(reason: string): Reason | null {
  return KNOWN[reason.replace(/[_\s-]/g, '').toLowerCase()] ?? null;
}

/** Either spelling of the main flag (`onMain`, formerly `on_main`). */
export const refusedOnMain = (n: object): boolean => !!((n as { onMain?: boolean }).onMain ?? (n as { on_main?: boolean }).on_main);

/**
 * The quiet line for a `settingsFileRefused` note: its own sentence per reason, a plain generic
 * line for a reason this build does not know (never the raw code). `name`: the account, for the
 * finished notes; without it, "this account's" on its review row.
 */
export function settingsRefusedText(n: { reason: string }, name?: string): string {
  const r = settingsReason(n.reason);
  if (refusedOnMain(n)) return r ? t.settingsRefusedMainFor(r) : t.settingsFileRefusedMain;
  return r ? t.settingsRefusedFor(r, name ? `${name}'s` : t.thisAccounts) : t.settingsFileRefused;
}
