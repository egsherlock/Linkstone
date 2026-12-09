import { describe, expect, it } from 'vitest';
import { accountTitle, relativeDay } from './format';

describe('accounts as players know them', () => {
  it('names the top characters and how many more', () => {
    expect(accountTitle({ nickname: null, characters: ['Thunderhoof', 'Mistweave', 'Embervale'], characterCount: 14, licenceName: 'WoW1' })).toBe(
      'Thunderhoof, Mistweave and 12 more',
    );
    expect(accountTitle({ nickname: null, characters: ['Fennwick', 'Lunarae'], characterCount: 2, licenceName: 'WoW3' })).toBe('Fennwick and Lunarae');
    expect(accountTitle({ nickname: null, characters: ['A', 'B', 'C'], characterCount: 3, licenceName: 'WoW3' })).toBe('A, B and C');
    expect(accountTitle({ nickname: null, characters: [], characterCount: 0, licenceName: 'WoW4' })).toBe('WoW4');
    expect(accountTitle({ nickname: 'Bank alt', characters: ['A'], characterCount: 1, licenceName: 'WoW4' })).toBe('Bank alt');
  });
  it('says when it was last played in plain words', () => {
    const now = new Date(2026, 11, 9, 12);
    expect(relativeDay(new Date(2026, 11, 9, 8).toISOString(), now)).toBe('today');
    expect(relativeDay(new Date(2026, 11, 8, 20).toISOString(), now)).toBe('yesterday');
    expect(relativeDay(new Date(2026, 11, 4).toISOString(), now)).toBe('5 days ago');
    expect(relativeDay(new Date(2026, 10, 18).toISOString(), now)).toBe('3 weeks ago');
    expect(relativeDay(new Date(2025, 6, 1).toISOString(), now)).toBe('in July 2025');
  });
});
