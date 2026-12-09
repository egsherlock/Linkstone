// Invented characters for the mock backend. Every name is made up from
// syllables; none belongs to anyone. Realm names are WoW server names or
// invented ones; Forever uses playstyles, as the game does.
import type { Character, LastPlayed, Place, Playstyle } from '../types';

const DAY = 86_400_000;
export const daysAgo = (days: number, hours = 2): string => new Date(Date.now() - days * DAY - hours * 3_600_000).toISOString();

/** Small seeded generator, so every load of a scenario shows the same names. */
function rng(seed: number) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let x = a;
    x = Math.imul(x ^ (x >>> 15), x | 1);
    x ^= x + Math.imul(x ^ (x >>> 7), x | 61);
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

const HEADS = [
  'Ash', 'Bram', 'Cael', 'Dor', 'Ela', 'Fen', 'Gor', 'Hal', 'Isk', 'Jor', 'Kael', 'Lun', 'Mor', 'Nym', 'Ost', 'Pell',
  'Quil', 'Rav', 'Syl', 'Thal', 'Ul', 'Vex', 'Wren', 'Yor', 'Zan', 'Bel', 'Cor', 'Dusk', 'Ember', 'Grim', 'Hollow',
  'Iron', 'Moss', 'Oak', 'Pyre', 'Storm', 'Thorn', 'Vale', 'Wild', 'Briar',
];
const TAILS = [
  'wick', 'mantle', 'ara', 'enn', 'oth', 'ira', 'ane', 'ryn', 'ith', 'ora', 'dris', 'wyn', 'moor', 'lin', 'vane', 'tusk',
  'hide', 'brook', 'stag', 'gale', 'ric', 'eth', 'orn', 'ys', 'ula', 'ion', 'mir', 'dain', 'ael', 'ost',
];

export const REALMS = [
  'Argent Dawn', 'Silvermoon', 'Kazzak', 'Draenor', 'Twisting Nether', 'Emberfall', 'Stormhollow', 'Duskwater',
  'Thornbrook', 'Greymantle', 'Highvale', 'Mirelight', 'Ravencrest Keep', 'Ashenreach', 'Glimmerdeep', 'Frostmere',
  'Hollowmarch', 'Sunwake', 'Brightwater', 'Moonfen', 'Ironhold', 'Wyrmrest Hollow', 'Deepbriar', 'Starfall Coast',
  'Coldharbour', 'Saltmarsh', 'Windrise', 'Oakensong', 'Blackreed', 'Lanternfall', 'Kingsmoor', 'Copperdeep',
  'Mistral Vale', 'Redcliff', 'Dawnspire', 'Eventide Isle', 'Westmarch', 'Cinderveil',
];

export const realm = (name: string): Place => ({ kind: 'realm', name });
export const style = (value: Playstyle): Place => ({ kind: 'playstyle', value });

export interface CharacterPlan {
  /** Names to use first; the rest are generated. */
  names?: string[];
  /** Places for the named ones, by index; otherwise a realm from `realms`. */
  places?: (Place | null)[];
  realms: string[] | null;
  /** Listed characters by when they were last played. */
  recent?: number[]; // days ago, one per character
  earlier?: number;
  old?: number;
  unknown?: number;
  notHere?: number;
  /** Folders left behind by characters no longer on the list. */
  leftoverOld?: number;
  leftoverNotHere?: number;
  seed: number;
  /** Which class table to draw from: a Classic-family version has no Death Knight, Monk, Demon Hunter or Evoker. */
  classes?: 'retail' | 'classic';
}

/**
 * A list of characters to match the research's shapes (docs/CHARACTERS.md):
 * a few played recently, some earlier, many never played on this PC, and
 * folders left over from characters that have gone.
 */
export function makeCharacters(plan: CharacterPlan): Character[] {
  const r = rng(plan.seed);
  const used = new Set<string>(plan.names ?? []);
  const named = [...(plan.names ?? [])];
  const nextName = () => {
    if (named.length) return named.shift()!;
    for (;;) {
      const n = HEADS[Math.floor(r() * HEADS.length)] + TAILS[Math.floor(r() * TAILS.length)];
      if (!used.has(n)) {
        used.add(n);
        return n;
      }
    }
  };
  let i = 0;
  const out: Character[] = [];
  const add = (lastPlayed: LastPlayed, listed: boolean) => {
    const idx = i++;
    const placeFromPlan = plan.places && idx < plan.places.length ? plan.places[idx] : undefined;
    const place =
      placeFromPlan !== undefined
        ? placeFromPlan
        : plan.realms === null
          ? null
          : realm(plan.realms[idx < plan.realms.length ? idx : Math.floor(r() * plan.realms.length)]);
    // A believable spread of classes; about one in seven unknown (never played here, or no Adventure Guide filter set).
    const pool = plan.classes === 'classic' ? [1, 2, 3, 4, 5, 7, 8, 9, 11] : [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];
    const roll = r();
    const classId = lastPlayed.kind === 'notOnThisPc' || roll < 0.14 ? undefined : pool[Math.floor(r() * pool.length)];
    out.push({ id: `c${plan.seed}-${idx}`, name: nextName(), place, lastPlayed, listed, ...(classId ? { classId } : {}) });
  };
  for (const d of plan.recent ?? []) add({ kind: 'at', when: daysAgo(d) }, true);
  for (let k = 0; k < (plan.earlier ?? 0); k++) add({ kind: 'at', when: daysAgo(31 + Math.floor(r() * 300)) }, true);
  for (let k = 0; k < (plan.old ?? 0); k++) add({ kind: 'at', when: daysAgo(400 + Math.floor(r() * 1500)) }, true);
  for (let k = 0; k < (plan.unknown ?? 0); k++) add({ kind: 'unknown' }, true);
  for (let k = 0; k < (plan.notHere ?? 0); k++) add({ kind: 'notOnThisPc' }, true);
  for (let k = 0; k < (plan.leftoverOld ?? 0); k++) add({ kind: 'at', when: daysAgo(400 + Math.floor(r() * 1800)) }, false);
  for (let k = 0; k < (plan.leftoverNotHere ?? 0); k++) add({ kind: 'notOnThisPc' }, false);
  return out;
}
