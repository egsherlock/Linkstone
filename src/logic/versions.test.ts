// Where a version shows (DECISIONS 2026-12-09 late, 2026-12-10): one rule, asked everywhere.
import { describe, expect, it } from 'vitest';
import { MockBackend } from '../api/mock/mockBackend';
import type { ScanResult, VersionSummary } from '../api/types';
import { firstRunVersion, playable } from './firstRun';
import { linkAllVersions } from './linkAll';
import { defaultLinkSet } from './loses';
import { hiddenVersions, isShown, listedVersions, removedVersions, shownVersions } from './versions';

const marked = (vs: VersionSummary[], id: string, m: Partial<Pick<VersionSummary, 'hidden' | 'removed'>>) => vs.map((v) => (v.id === id ? { ...v, ...m } : v));
const ids = (vs: VersionSummary[]) => vs.map((v) => v.id);

describe('which versions show where', () => {
  it('shows a version that is neither hidden nor removed; a removed one is in no list but Settings, even when hidden too', () => {
    expect(isShown({ hidden: false, removed: false })).toBe(true);
    expect(isShown({ hidden: true, removed: false })).toBe(false);
    expect(isShown({ hidden: false, removed: true })).toBe(false);
    expect(isShown({ hidden: true, removed: true })).toBe(false);
  });

  it('splits the scan into the list, the Hidden drawer and the removed', async () => {
    let vs = (await new MockBackend('severalHidden', { speed: 0 }).scan()).versions;
    vs = marked(vs, 'wowf-old', { removed: true });
    vs = marked(vs, 'wow-old', { removed: true });
    expect(ids(shownVersions(vs))).toEqual(['wow', 'wowf']);
    expect(ids(hiddenVersions(vs))).toEqual(['wow_classic', 'wow_classic_era']);
    expect(ids(removedVersions(vs))).toEqual(['wow-old', 'wowf-old']);
    expect(ids(listedVersions(vs))).toEqual(['wow', 'wow_classic', 'wow_classic_era', 'wowf']);
  });

  it('leaves a removed version out of first run and "Link all versions", as a hidden one', async () => {
    const scan = await new MockBackend('linkAllTwo', { speed: 0 }).scan();
    expect(ids(linkAllVersions(scan.versions, defaultLinkSet))).toEqual(['wow', 'wowf']);
    // The core sends `removed` only on an old install, which these leave out anyway; the rule does not lean on that.
    expect(ids(linkAllVersions(marked(scan.versions, 'wowf', { removed: true }), defaultLinkSet))).toEqual(['wow']);
    const first: ScanResult = await new MockBackend('firstRun', { speed: 0 }).scan();
    expect(firstRunVersion(first)?.id).toBe('wow');
    const without: ScanResult = { ...first, versions: marked(first.versions, 'wow', { removed: true }) };
    expect(ids(playable(without))).not.toContain('wow');
    expect(firstRunVersion(without)?.id).not.toBe('wow');
  });
});

describe('the mock core, as the contract says', () => {
  it('removes only an old install, never the last one shown, puts back always, and drops removal once every version would go', async () => {
    const b = new MockBackend('oldInstall', { speed: 0 });
    await expect(b.setVersionRemoved({ versionId: 'wow', removed: true })).rejects.toMatchObject({ code: 'unknown', detail: expect.stringMatching(/^notAnOldInstall/) });
    await b.setVersionRemoved({ versionId: 'wow-old', removed: true });
    expect((await b.scan()).versions.find((v) => v.id === 'wow-old')?.removed).toBe(true);
    await b.setVersionRemoved({ versionId: 'wow-old', removed: false });
    await b.setVersionRemoved({ versionId: 'not-there', removed: false });
    expect((await b.scan()).versions.every((v) => !v.removed)).toBe(true);
  });
});
