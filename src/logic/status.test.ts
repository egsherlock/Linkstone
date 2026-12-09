import { describe, expect, it } from 'vitest';
import { accountStatus, versionDot, worstStatus } from './status';
import type { AccountStatus, VersionCard } from '../api/types';

describe('worstStatus', () => {
  it('picks the worst status', () => {
    expect(worstStatus(['main', 'upToDate', 'needsUpdate', 'upToDate'])).toBe('needsUpdate');
    expect(worstStatus(['upToDate', 'needsFixing', 'needsUpdate'])).toBe('needsFixing');
    expect(worstStatus(['main', 'upToDate'])).toBe('upToDate');
  });
  it('never lets Not included make things look worse', () => {
    expect(worstStatus(['upToDate', 'notIncluded'])).toBe('upToDate');
    expect(worstStatus(['notIncluded'])).toBe('notIncluded');
  });
  it('is order independent', () => {
    const list: AccountStatus[] = ['needsUpdate', 'main', 'needsFixing', 'notIncluded'];
    expect(worstStatus(list)).toBe(worstStatus([...list].reverse()));
  });
});

describe('accountStatus', () => {
  const base = { isMain: false, include: true, conditions: [] as never[] };
  it('main wins over everything', () => {
    expect(accountStatus({ ...base, isMain: true, conditions: ['broken'] as never[] })).toBe('main');
  });
  it('not included wins over conditions', () => {
    expect(accountStatus({ ...base, include: false, conditions: ['changed'] as never[] })).toBe('notIncluded');
  });
  it('rolls conditions up to the worst one', () => {
    expect(accountStatus({ ...base })).toBe('upToDate');
    expect(accountStatus({ ...base, conditions: ['changed'] as never[] })).toBe('needsUpdate');
    expect(accountStatus({ ...base, conditions: ['notShared'] as never[] })).toBe('needsUpdate');
    expect(accountStatus({ ...base, conditions: ['changed', 'broken'] as never[] })).toBe('needsFixing');
  });
});

describe('versionDot', () => {
  const up: VersionCard = { kind: 'upToDate', count: 3, checkedAt: '' };
  it('shows the worst account', () => {
    expect(versionDot({ card: up, statuses: ['main', 'upToDate'] })).toBe('ok');
    expect(versionDot({ card: up, statuses: ['main', 'upToDate', 'needsUpdate'] })).toBe('attention');
    expect(versionDot({ card: up, statuses: ['main', 'needsUpdate', 'needsFixing'] })).toBe('problem');
    expect(versionDot({ card: up, statuses: ['main', 'upToDate', 'notIncluded'] })).toBe('ok');
  });
  it('is idle for versions with nothing to share', () => {
    expect(versionDot({ card: { kind: 'notSetUp' }, statuses: ['upToDate', 'needsUpdate'] })).toBe('idle');
    expect(versionDot({ card: { kind: 'neverPlayed' }, statuses: [] })).toBe('idle');
    expect(versionDot({ card: { kind: 'onlyOneAccount' }, statuses: ['main'] })).toBe('idle');
  });
  it('flags look-only versions and new licences', () => {
    expect(versionDot({ card: { kind: 'lookOnly', reason: 'safeMode' }, statuses: ['main'] })).toBe('problem');
    expect(versionDot({ card: { kind: 'newLicence', accountId: 'x' }, statuses: ['main', 'upToDate'] })).toBe('attention');
  });
});
