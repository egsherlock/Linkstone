// The term rules (FLOW 2.1): one verb, link. No "share" in any form, and no
// folder words, on any screen.
import { describe, expect, it } from 'vitest';
import { allStrings, t } from './en';

const BANNED = /\b(share|shares|shared|sharing|junction|junctions|symlink|symlinks|savedvariables|wtf|master|slave|sync)\b/i;

describe('words', () => {
  const strings = allStrings();
  it('collects the whole text table', () => {
    expect(strings.length).toBeGreaterThan(250);
  });
  it.each(['share', 'sharing', 'junction', 'symlink', 'SavedVariables', 'WTF'])('never says "%s"', (word) => {
    const re = new RegExp(`\\b${word}`, 'i');
    expect(strings.filter((s) => re.test(s))).toEqual([]);
  });
  it('uses none of the banned words at all', () => {
    expect(strings.filter((s) => BANNED.test(s))).toEqual([]);
  });
  it('names the main action "Link now"', () => {
    expect(t.linkNow).toBe('Link now');
  });
});
