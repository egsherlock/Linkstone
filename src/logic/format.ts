import type { AccountView } from '../api/types';
import { t } from '../text/en';

/** "Thunderhoof, Mistweave and 12 more", or the nickname when there is one. */
export function accountTitle(a: Pick<AccountView, 'nickname' | 'characters' | 'characterCount' | 'licenceName'>): string {
  if (a.nickname) return a.nickname;
  if (a.characterCount === 0 || a.characters.length === 0) return a.licenceName;
  const shown = a.characters.slice(0, 2);
  const more = a.characterCount - shown.length;
  if (more <= 0) return shown.join(' and ');
  if (more === 1 && a.characters.length >= 3) return `${shown.join(', ')} and ${a.characters[2]}`;
  return `${shown.join(', ')} ${t.andMore(more)}`;
}

const DAY = 86_400_000;

/** "today", "yesterday", "3 days ago", "2 weeks ago", "in March", "in March 2024". */
export function relativeDay(iso: string, now: Date): string {
  const then = new Date(iso);
  const startOf = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((startOf(now) - startOf(then)) / DAY);
  if (days <= 0) return 'today';
  if (days === 1) return 'yesterday';
  if (days < 14) return `${days} days ago`;
  if (days < 56) return `${Math.floor(days / 7)} weeks ago`;
  const month = then.toLocaleString('en-GB', { month: 'long' });
  return then.getFullYear() === now.getFullYear() ? `in ${month}` : `in ${month} ${then.getFullYear()}`;
}

/** Second line of an account: realm and when it was last played. */
export function accountMeta(a: Pick<AccountView, 'realm' | 'lastPlayed' | 'characterCount'>, now: Date): string {
  const parts: string[] = [];
  if (a.characterCount === 0) parts.push(t.noCharacters);
  else if (a.realm) parts.push(a.realm);
  parts.push(a.lastPlayed ? t.played(relativeDay(a.lastPlayed, now)) : t.neverPlayedAccount);
  return parts.join(' · ');
}

/** "8 Dec", or "8 Dec 2025" outside the current year. */
export function shortDay(iso: string, now: Date): string {
  const d = new Date(iso);
  const day = d.getDate();
  const month = d.toLocaleString('en-GB', { month: 'short' });
  return d.getFullYear() === now.getFullYear() ? `${day} ${month}` : `${day} ${month} ${d.getFullYear()}`;
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  if (bytes < 1024 ** 3) return `${Math.round(bytes / 1024 ** 2)} MB`;
  return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
}

export function checkedText(iso: string, now: Date): string {
  const mins = Math.floor((now.getTime() - new Date(iso).getTime()) / 60_000);
  if (mins < 1) return t.checkedJustNow;
  if (mins < 60) return t.checkedAgo(`${mins} min ago`);
  return t.checkedAgo(relativeDay(iso, now));
}

/** The name messages use for an account: its nickname, else the licence name. */
export function displayName(a: Pick<AccountView, 'nickname' | 'licenceName'>): string {
  return a.nickname?.trim() || a.licenceName;
}
