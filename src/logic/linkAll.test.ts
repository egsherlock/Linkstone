import { describe, expect, it } from 'vitest';
import { MockBackend } from '../api/mock/mockBackend';
import type { ScenarioName } from '../api/mock/scenarios';
import { defaultLinkSet } from './loses';
import { linkAllVersions, needsAnswer, questionFor } from './linkAll';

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
  it('never counts a read-only file: it is left alone unless the person says replace it', async () => {
    const b = new MockBackend('linkAllLook', { speed: 0 });
    const plan = await b.buildPlan({ versionId: 'wow', kind: 'link', include: ['314159265#2', '314159265#3', '314159265#5'], link: defaultLinkSet, main: '314159265#1' });
    expect(plan.questions.map((q) => q.kind)).toContain('replaceReadOnly');
    expect(needsAnswer(plan, ['314159265#2', '314159265#3', '314159265#5'])).toBe(false);
  });

  it('counts a first copy only for the account it is about', () => {
    const plan = { planId: 'p', versionId: 'wow', kind: 'link' as const, accounts: [], linkCount: 0, blockers: [], questions: [{ kind: 'mainLooksReset' as const, thing: 'keybinds' as const, before: 200, now: 2, comparedWith: 'a3' }] };
    expect(questionFor(plan, ['a3'])?.kind).toBe('mainLooksReset');
    expect(questionFor(plan, ['a2'])).toBeNull();
  });
});
