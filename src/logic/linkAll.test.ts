import { describe, expect, it } from 'vitest';
import { MockBackend } from '../api/mock/mockBackend';
import type { ScenarioName } from '../api/mock/scenarios';
import { defaultLinkSet } from './loses';
import { linkAllVersions, needsAnswer } from './linkAll';

const ids = async (name: ScenarioName) => linkAllVersions((await new MockBackend(name, { speed: 0 }).scan()).versions, defaultLinkSet).map((v) => v.id);

describe('which versions the review for every version lists', () => {
  it('lists versions with accounts to link or found already linked, in the rail order, never a test version', async () => {
    expect(await ids('linkAllTwo')).toEqual(['wow', 'wowf']);
    expect(await ids('linkAllLook')).toEqual(['wow', 'wow_classic_era', 'wow_anniversary', 'wowf']);
    expect(await ids('linked')).toEqual([]);
    expect(await ids('testVersions')).toEqual([]);
  });

  it('lists accounts found already linked only when something beyond addon settings would be copied', async () => {
    const scan = await new MockBackend('linkAllTwo', { speed: 0 }).scan();
    expect(linkAllVersions(scan.versions, { ...defaultLinkSet, keybinds: false, macros: false, hudLayout: false }).map((v) => v.id)).toEqual(['wowf']);
  });
});

describe("a question only the version's own review can ask", () => {
  it('counts a read-only file only for an account switched on', async () => {
    const b = new MockBackend('linkAllLook', { speed: 0 });
    const plan = await b.buildPlan({ versionId: 'wow', kind: 'link', include: ['314159265#2', '314159265#3', '314159265#5'], link: defaultLinkSet, main: '314159265#1' });
    expect(needsAnswer(plan, ['314159265#2', '314159265#3', '314159265#5'])).toBe(true);
    expect(needsAnswer(plan, ['314159265#2', '314159265#3'])).toBe(false);
  });
});
