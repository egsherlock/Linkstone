// How an account and its characters are shown (FLOW section 4, refined by
// docs/CHARACTERS.md): titles, the character line at row size, card lines,
// and the grouped list in Details.
import type { AccountView, Character, LastPlayed, Place } from '../api/types';
import { joinList, playstyleName, t } from '../text/en';
import { ageDays, characterTime, isOld, playedWords } from './time';

// ------------------------------------------------------------- ordering

/** Dated first, newest first; then unknown; then not played on this PC. Ties by name, A to Z. */
const rank = (lp: LastPlayed) => (lp.kind === 'at' ? 0 : lp.kind === 'unknown' ? 1 : 2);

export function compareCharacters(a: Pick<Character, 'name' | 'lastPlayed'>, b: Pick<Character, 'name' | 'lastPlayed'>): number {
  const r = rank(a.lastPlayed) - rank(b.lastPlayed);
  if (r !== 0) return r;
  if (a.lastPlayed.kind === 'at' && b.lastPlayed.kind === 'at') {
    const d = new Date(b.lastPlayed.when).getTime() - new Date(a.lastPlayed.when).getTime();
    if (d !== 0) return d;
  }
  return a.name.localeCompare(b.name, 'en', { sensitivity: 'base' });
}

export function sortCharacters<T extends Pick<Character, 'name' | 'lastPlayed'>>(list: T[]): T[] {
  return [...list].sort(compareCharacters);
}

/**
 * Up to three characters for rows and cards. Listed characters only when any
 * are listed. Characters with a time (or an unknown one) lead; characters never
 * played on this PC fill the line only when no other kind exists (CHARACTERS rule 3).
 */
export function pickTopCharacters(all: Character[], n = 3): Character[] {
  const pool = all.some((c) => c.listed) ? all.filter((c) => c.listed) : all;
  const sorted = sortCharacters(pool);
  const played = sorted.filter((c) => c.lastPlayed.kind !== 'notOnThisPc');
  return (played.length ? played : sorted).slice(0, n);
}

// ------------------------------------------------------------- names

export function placeText(place: Place | null): string {
  if (!place) return '';
  return place.kind === 'realm' ? place.name : playstyleName[place.value];
}

type Named = Pick<AccountView, 'id' | 'nickname' | 'licenceName' | 'loginGroup'>;

/**
 * The one name used for an account in every row, card, message and History
 * line (DIRECTION ruling 2): the nickname, else the licence name. When two
 * accounts would read the same ("WoW1" on two logins), the one not on your
 * login says which.
 */
export function displayNames(accounts: Named[]): Map<string, string> {
  const out = new Map<string, string>();
  const counts = new Map<string, number>();
  for (const a of accounts) {
    const base = a.nickname?.trim() || a.licenceName;
    counts.set(base, (counts.get(base) ?? 0) + 1);
  }
  for (const a of accounts) {
    const base = a.nickname?.trim() || a.licenceName;
    if ((counts.get(base) ?? 0) > 1 && a.loginGroup.kind !== 'yours') {
      out.set(a.id, `${base} (${a.loginGroup.kind === 'legacy' ? t.oldLoginSuffix : t.otherLoginSuffix})`);
    } else out.set(a.id, base);
  }
  return out;
}

/** The title and, with a nickname, the licence name beside it in muted text (FLOW 4.2). */
export function titleParts(a: Pick<AccountView, 'nickname' | 'licenceName'>, display: string): { title: string; muted: string | null } {
  return a.nickname?.trim() ? { title: display, muted: a.licenceName } : { title: display, muted: null };
}

// ------------------------------------------------------------- row size

/** "Gorstag", "Fennwick and Lunarae", "A, B and C", "A, B, C and 61 more". */
export function namesText(names: string[], more: number): string {
  if (more <= 0) return joinList(names);
  if (names.length === 0) return '';
  return `${names.join(', ')} ${t.andMore(more)}`;
}

export interface RowLineInput {
  names: string[];
  count: number;
  place: string;
  played: string | null;
}

export function rowLineInput(a: AccountView, now: Date, withPlayed = true): RowLineInput {
  return {
    names: a.topCharacters.map((c) => c.name),
    count: a.characterCount,
    place: a.realmSummary.kind === 'single' ? placeText(a.realmSummary.place) : '',
    played: withPlayed ? playedWords(a.lastPlayed, now) : null,
  };
}

/**
 * The row's second line at a given width (FLOW 4.7): drop names from the end
 * and raise "and N more" to match; never cut a name. With one name and still
 * too long, drop the realm part.
 */
export function fitRowLine(input: RowLineInput, fits: (text: string) => boolean): string {
  const tail = (withPlace: boolean) => [withPlace ? input.place : '', input.played ?? ''].filter(Boolean);
  if (input.count === 0) return [t.noCharactersYet, ...tail(true)].join(' · ');
  if (input.names.length === 0) {
    // "none on this PC" only when the line does not already say it was never played here.
    const count = input.played === t.notPlayedHere() ? t.charactersCount(input.count) : t.charactersNotHere(input.count);
    return [count, ...tail(true)].join(' · ');
  }
  let last = '';
  for (let k = input.names.length; k >= 1; k--) {
    last = [namesText(input.names.slice(0, k), input.count - k), ...tail(true)].join(' · ');
    if (fits(last)) return last;
  }
  const bare = [namesText(input.names.slice(0, 1), input.count - 1), ...tail(false)].join(' · ');
  return fits(bare) ? bare : last.length < bare.length ? last : bare;
}


// ------------------------------------------------------------- card size

export interface CardLines {
  /** One realm or playstyle for the whole account, written once under the title. */
  place: string;
  lines: { name: string; place: string; old: boolean }[];
  more: number;
  empty: boolean;
}

export function cardLines(a: AccountView, now: Date): CardLines {
  const many = a.realmSummary.kind === 'many';
  return {
    place: a.realmSummary.kind === 'single' ? placeText(a.realmSummary.place) : '',
    lines: a.topCharacters.map((c) => ({ name: c.name, place: many ? placeText(c.place) : '', old: isOld(c.lastPlayed, now) })),
    more: Math.max(0, a.characterCount - a.topCharacters.length),
    empty: a.characterCount === 0,
  };
}

/** Nothing to show yet: no characters on this PC. Such an account is one quiet line, not two. */
export const isEmptyAccount = (a: Pick<AccountView, 'characterCount'>) => a.characterCount === 0;

/** The whole account reads as old: newest play over a year ago (FLOW 4.5). */
export function accountIsOld(a: Pick<AccountView, 'lastPlayed'>, now: Date): boolean {
  return isOld(a.lastPlayed, now);
}

// ------------------------------------------------------------- details size

export interface CharacterGroup {
  key: 'recent' | 'earlier' | 'old' | 'unknown' | 'notHere' | 'leftover' | 'all' | 'found';
  heading: string | null;
  /** Starts folded; the heading shows the count. */
  folded: boolean;
  explain?: string;
  items: { character: Character; place: string; time: string; old: boolean }[];
}

/**
 * Every character, grouped by when played (FLOW 4.7 details size, with the
 * folded "Older characters on this PC" group from docs/CHARACTERS.md 4).
 * A search shows matches from every group under one "{n} found" heading.
 */
export function characterGroups(all: Character[], now: Date, query = ''): CharacterGroup[] {
  const item = (c: Character) => ({ character: c, place: placeText(c.place), time: characterTime(c.lastPlayed, now), old: isOld(c.lastPlayed, now) || c.lastPlayed.kind === 'notOnThisPc' || !c.listed });
  const q = query.trim().toLocaleLowerCase();
  if (q) {
    const hits = sortCharacters(all).filter((c) => c.name.toLocaleLowerCase().includes(q) || placeText(c.place).toLocaleLowerCase().includes(q));
    return [{ key: 'found', heading: hits.length ? t.found(hits.length) : t.noMatch, folded: false, items: hits.map(item) }];
  }
  const listed = sortCharacters(all.filter((c) => c.listed));
  const leftover = sortCharacters(all.filter((c) => !c.listed));
  const by = (pred: (c: Character) => boolean) => listed.filter(pred).map(item);
  const age = (c: Character) => ageDays(c.lastPlayed, now);
  const groups: CharacterGroup[] = [
    { key: 'recent', heading: t.groupRecent, folded: false, items: by((c) => age(c) < 30) },
    { key: 'earlier', heading: t.groupEarlier, folded: false, items: by((c) => c.lastPlayed.kind === 'at' && age(c) >= 30 && !isOld(c.lastPlayed, now)) },
    { key: 'old', heading: t.groupOld, folded: true, items: by((c) => isOld(c.lastPlayed, now)) },
    { key: 'unknown', heading: t.groupUnknown, folded: false, items: by((c) => c.lastPlayed.kind === 'unknown') },
    { key: 'notHere', heading: t.groupNotHere(), folded: true, items: by((c) => c.lastPlayed.kind === 'notOnThisPc') },
    { key: 'leftover', heading: t.groupLeftover(), folded: true, explain: t.leftoverExplain, items: leftover.map(item) },
  ].filter((g) => g.items.length > 0) as CharacterGroup[];
  if (groups.length === 1 && groups[0].key !== 'leftover') {
    return [{ key: 'all', heading: null, folded: false, items: groups[0].items }];
  }
  return groups;
}

/** A search field appears for more than 20 characters (FLOW 4.7). */
export const SEARCH_FROM = 21;

/** Accounts by last played, newest first; undated after; ties by licence number (FLOW 6.4). */
export function compareAccountsByPlay(a: Pick<AccountView, 'lastPlayed' | 'licenceIndex'>, b: Pick<AccountView, 'lastPlayed' | 'licenceIndex'>): number {
  const r = rank(a.lastPlayed) - rank(b.lastPlayed);
  if (r !== 0) return r;
  if (a.lastPlayed.kind === 'at' && b.lastPlayed.kind === 'at') {
    const d = new Date(b.lastPlayed.when).getTime() - new Date(a.lastPlayed.when).getTime();
    if (d !== 0) return d;
  }
  return a.licenceIndex - b.licenceIndex;
}
