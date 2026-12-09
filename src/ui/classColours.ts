// Class colours on character names (POLISH 3, CHARACTERS.md 8.5). One value per class for
// every surface; Death Knight, Shaman, Demon Hunter and Evoker are lifted (hue kept, lightness
// raised) so each passes 4.5 to 1 as text on every surface of the theme. The values live in
// src/index.css as --class-1 to --class-13 (and --class-7-era), so a light theme swaps one block.
import type { VersionCode } from '../api/types';

/** The class's name, for the Details tooltip and screen readers only (POLISH 3.4). */
export const className: Record<number, string> = {
  1: 'Warrior',
  2: 'Paladin',
  3: 'Hunter',
  4: 'Rogue',
  5: 'Priest',
  6: 'Death Knight',
  7: 'Shaman',
  8: 'Mage',
  9: 'Warlock',
  10: 'Monk',
  11: 'Druid',
  12: 'Demon Hunter',
  13: 'Evoker',
};

const range = (a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
const classicSet = [1, 2, 3, 4, 5, 7, 8, 9, 11];

/** The class IDs each game version has (CHARACTERS.md 8.5). Anything else: no colour. */
export function validClasses(code: VersionCode): number[] {
  switch (code) {
    case 'wow':
    case 'wowt':
    case 'wowxptr':
    case 'wow_beta':
    case 'wowdev':
      return range(1, 13);
    case 'wow_classic':
    case 'wow_classic_ptr':
      return range(1, 11);
    case 'wow_classic_titan':
      return [...range(1, 9), 11];
    default:
      // Forever, its test client, Anniversary, Classic Era and its test realm.
      return classicSet;
  }
}

const era = (code: VersionCode) => code === 'wow_classic_era' || code === 'wow_classic_era_ptr';

/** The colour for a character's name, or null: unknown class, or one this version does not have. */
export function classColour(classId: number | undefined | null, code: VersionCode): string | null {
  if (classId === undefined || classId === null || !validClasses(code).includes(classId)) return null;
  // Classic Era keeps the original pink Shaman.
  if (classId === 7 && era(code)) return 'var(--class-7-era)';
  return `var(--class-${classId})`;
}
