import type { LastPlayed } from '../api/types';
import { t } from '../text/en';

const DAY = 86_400_000;

/** Whole local calendar days between two moments (0 = same day). */
export function calendarDays(then: Date, now: Date): number {
  const startOf = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  return Math.round((startOf(now) - startOf(then)) / DAY);
}

/** Whole calendar months between two dates. */
function monthsBetween(then: Date, now: Date): number {
  let m = (now.getFullYear() - then.getFullYear()) * 12 + (now.getMonth() - then.getMonth());
  if (now.getDate() < then.getDate()) m -= 1;
  return m;
}

const monthName = (d: Date) => d.toLocaleString('en-GB', { month: 'long' });

/**
 * FLOW 4.6, the per-character form: "Today", "Yesterday", "4 days ago",
 * "3 weeks ago", "March", "March 2025", "2019".
 */
export function timeWords(iso: string, now: Date): string {
  const then = new Date(iso);
  const days = calendarDays(then, now);
  if (days <= 0) return 'Today';
  if (days === 1) return 'Yesterday';
  if (days < 14) return `${days} days ago`;
  if (days < 60) return `${Math.floor(days / 7)} weeks ago`;
  const months = monthsBetween(then, now);
  if (months < 12) return monthName(then);
  if (months < 24) return `${monthName(then)} ${then.getFullYear()}`;
  return String(then.getFullYear());
}

/** The account meta form: "Played today", "Played 4 days ago", "Played in March", "Played in 2019". */
export function playedWords(lp: LastPlayed, now: Date): string {
  if (lp.kind === 'notOnThisPc') return t.notPlayedHere();
  if (lp.kind === 'unknown') return t.groupUnknown;
  const w = timeWords(lp.when, now);
  if (w === 'Today' || w === 'Yesterday') return t.played(w.toLowerCase());
  if (/ago$/.test(w)) return t.played(w);
  return t.played(`in ${w}`);
}

/** Per character in Details: the time, "Unknown", or nothing for not-on-this-PC. */
export function characterTime(lp: LastPlayed, now: Date): string {
  if (lp.kind === 'at') return timeWords(lp.when, now);
  if (lp.kind === 'unknown') return t.timeUnknown;
  return '';
}

/** Days since a dated last-played time; Infinity when there is none. */
export function ageDays(lp: LastPlayed, now: Date): number {
  return lp.kind === 'at' ? calendarDays(new Date(lp.when), now) : Infinity;
}

/** Played over a year ago (FLOW 4.5). Undated is not "old": it is unknown. */
export function isOld(lp: LastPlayed, now: Date): boolean {
  return lp.kind === 'at' && monthsBetween(new Date(lp.when), now) >= 12;
}

/** "Checked just now", "Checked 5 min ago", "Checked today". */
export function checkedWords(iso: string, now: Date): string {
  const mins = Math.floor((now.getTime() - new Date(iso).getTime()) / 60_000);
  if (mins < 1) return t.checkedJustNow;
  if (mins < 60) return t.checkedAgo(`${mins} min ago`);
  const w = timeWords(iso, now);
  return t.checkedAgo(w === 'Today' || w === 'Yesterday' ? w.toLowerCase() : w);
}

/** "8 Dec, 21:14", or "8 Dec 2025, 21:14" outside the current year. */
export function dayAndTime(iso: string, now: Date): string {
  const d = new Date(iso);
  const day = `${d.getDate()} ${d.toLocaleString('en-GB', { month: 'short' })}`;
  const year = d.getFullYear() === now.getFullYear() ? '' : ` ${d.getFullYear()}`;
  const time = d.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
  return `${day}${year}, ${time}`;
}

/** "8 Dec", or "8 Dec 2025" outside the current year: for "what it had before 8 Dec". */
export function dayMonth(iso: string, now: Date = new Date()): string {
  const d = new Date(iso);
  const year = d.getFullYear() === now.getFullYear() ? '' : ` ${d.getFullYear()}`;
  return `${d.getDate()} ${d.toLocaleString('en-GB', { month: 'short' })}${year}`;
}

/** "21:14". */
export function timeOfDay(iso: string): string {
  return new Date(iso).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
}

/** History's day headings: "Today", "Yesterday", or "8 Dec" ("8 Dec 2025" in another year). */
export function dayHeading(iso: string, now: Date): string {
  const days = calendarDays(new Date(iso), now);
  if (days === 0) return t.today;
  if (days === 1) return t.yesterday;
  return dayMonth(iso, now);
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  if (bytes < 1024 ** 3) return `${Math.round(bytes / 1024 ** 2)} MB`;
  return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
}
