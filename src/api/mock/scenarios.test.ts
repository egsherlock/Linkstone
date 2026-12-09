// One source of truth for status (DIRECTION ruling 5, CLARITY fix 1), checked
// over every mock scenario: the card is never rosier than its worst row, a
// look-only version only says "Not checked", a set-up version has exactly one
// Main, and a version with no main has no "Linked" row.
import { describe, expect, it } from 'vitest';
import { MockBackend } from './mockBackend';
import { scenarioNames } from './scenarios';
import { accountStatus, toneSeverity, versionState, worstSeverity } from '../../logic/status';
import { cardView } from '../../logic/card';
import { labelOf } from '../../logic/versions';

describe.each(scenarioNames)('scenario %s', (name) => {
  it('keeps the card and the rows telling the same story', async () => {
    const b = new MockBackend(name, { speed: 0 });
    const scan = await b.scan();
    for (const v of scan.versions) {
      const d = await b.versionDetail({ versionId: v.id });
      const state = versionState(d.card, d.main);
      const rows = d.accounts.map((a) => accountStatus(a, state));
      const card = cardView(d.card, { versionLabel: labelOf(d.version), nameOf: (x) => x, playedAccountCount: d.version.playedAccountCount });
      const where = `${name} / ${v.code}`;

      expect(toneSeverity[card.tone], `${where}: card "${card.sentence}" is rosier than its rows ${rows.join(', ')}`).toBeGreaterThanOrEqual(worstSeverity(rows));
      expect([...rows].sort(), `${where}: the rail must use the same statuses as the rows`).toEqual([...v.statuses].sort());
      if (d.card.kind === 'lookOnly') {
        // CLARITY fix 1: the main's row always says Main; every other row is Not checked.
        expect(
          d.accounts.every((a, i) => rows[i] === (a.isMain ? 'main' : 'notChecked')),
          `${where}: look-only rows must be Main for the main and Not checked for the rest`,
        ).toBe(true);
      } else if (d.main !== null) {
        expect(rows.filter((s) => s === 'main').length, `${where}: a set-up version has exactly one Main`).toBe(1);
      } else {
        expect(rows.includes('linked'), `${where}: nothing is Linked before a main is chosen`).toBe(false);
        expect(rows.includes('main'), `${where}: no Main before one is chosen`).toBe(false);
      }
      if (d.card.kind === 'linked') {
        expect(rows.every((s) => s === 'main' || s === 'linked' || s === 'notLinked'), `${where}: "All linked" over ${rows.join(', ')}`).toBe(true);
      }
    }
  });
});
