import { describe, expect, it } from 'vitest';
import { checkedWords, isOld, playedWords, timeWords } from './time';

// FLOW 4.6, with "today" and "yesterday" on the local calendar day.
const now = new Date(2026, 11, 9, 12, 0);
const at = (y: number, m: number, d: number, h = 10) => new Date(y, m, d, h).toISOString();

describe('time wording', () => {
  it.each([
    [at(2026, 11, 9, 1), 'Today'],
    [at(2026, 11, 8, 23), 'Yesterday'],
    [at(2026, 11, 5), '4 days ago'],
    [at(2026, 10, 26), '13 days ago'],
    [at(2026, 10, 25), '2 weeks ago'],
    [at(2026, 10, 18), '3 weeks ago'],
    [at(2026, 9, 11), '8 weeks ago'],
    [at(2026, 2, 3), 'March'],
    [at(2026, 0, 3), 'January'],
    [at(2025, 11, 20), 'December'],
    [at(2025, 2, 3), 'March 2025'],
    [at(2025, 0, 3), 'January 2025'],
    [at(2019, 5, 1), '2019'],
  ])('%s reads "%s"', (iso, words) => {
    expect(timeWords(iso, now)).toBe(words);
  });

  it('writes the account line', () => {
    expect(playedWords({ kind: 'at', when: at(2026, 11, 9, 1) }, now)).toBe('Played today');
    expect(playedWords({ kind: 'at', when: at(2026, 11, 8) }, now)).toBe('Played yesterday');
    expect(playedWords({ kind: 'at', when: at(2026, 11, 5) }, now)).toBe('Played 4 days ago');
    expect(playedWords({ kind: 'at', when: at(2026, 2, 3) }, now)).toBe('Played in March');
    expect(playedWords({ kind: 'at', when: at(2019, 5, 1) }, now)).toBe('Played in 2019');
    expect(playedWords({ kind: 'notOnThisPc' }, now)).toBe('Not played on this PC');
    expect(playedWords({ kind: 'unknown' }, now)).toBe('Play time unknown');
  });

  it('calls a character old after a year, and never calls an undated one old', () => {
    expect(isOld({ kind: 'at', when: at(2025, 11, 10) }, now)).toBe(false);
    expect(isOld({ kind: 'at', when: at(2025, 11, 8) }, now)).toBe(true);
    expect(isOld({ kind: 'unknown' }, now)).toBe(false);
    expect(isOld({ kind: 'notOnThisPc' }, now)).toBe(false);
  });

  it('says when it last checked', () => {
    expect(checkedWords(new Date(now.getTime() - 20_000).toISOString(), now)).toBe('Checked just now');
    expect(checkedWords(new Date(now.getTime() - 5 * 60_000).toISOString(), now)).toBe('Checked 5 min ago');
  });
});
