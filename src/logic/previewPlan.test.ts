import { describe, expect, it } from 'vitest';
import { MockBackend } from '../api/mock/mockBackend';
import { defaultLinkSet } from './loses';
import { previewPlan } from './previewPlan';
import { recoveryStep } from './card';

describe('the look-only review', () => {
  it('works out from the scan what linking would change, leaving out other logins and old accounts', async () => {
    const b = new MockBackend('realMachine', { speed: 0 });
    const d = await b.versionDetail({ versionId: 'wow' });
    const p = previewPlan(d, 'DRAKEWARDEN', defaultLinkSet, new Date());
    expect(p.accounts.map((a) => a.accountId)).not.toContain('DRAKEWARDEN');
    const other = p.accounts.find((a) => a.accountId === '271828182#1')!;
    expect(other.leftOutReason).toBe('differentLogin');
    expect(other.include).toBe(false);
    expect(p.linkCount).toBe(p.accounts.filter((a) => a.include).length);
    expect(p.accounts.find((a) => a.accountId === '314159265#2')!.loses).toEqual(['addonSettings', 'macros']);
  });
  it('reads the engine\'s recovery step when the card carries one, and nothing otherwise', () => {
    expect(recoveryStep({ kind: 'lookOnly', reason: 'safeMode', recoveryStep: ' Close it. ' } as never)).toBe('Close it.');
    expect(recoveryStep({ kind: 'lookOnly', reason: 'safeMode' })).toBeUndefined();
  });
});
