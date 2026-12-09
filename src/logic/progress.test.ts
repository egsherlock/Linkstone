import { describe, expect, it } from 'vitest';
import { activeAccount, initialProgress, progressCounts, progressReducer, type ProgressState } from './progress';
import type { ProgressEvent } from '../api/types';

const run = (state: ProgressState, events: ProgressEvent[]) =>
  events.reduce((s, event) => progressReducer(s, { kind: 'event', event }), state);

describe('progress', () => {
  it('starts with every account waiting and counts accounts, not files', () => {
    const s = initialProgress(['a', 'b', 'c', 'd']);
    expect(Object.values(s.rows).every((r) => r.step === 'waiting')).toBe(true);
    expect(progressCounts(s)).toEqual({ total: 4, done: 0, failed: 0 });
  });

  it('steps each account through backup, sharing, checking, done', () => {
    let s = initialProgress(['a', 'b']);
    const seen: string[] = [];
    for (const step of ['savingBackup', 'sharing', 'checking'] as const) {
      s = run(s, [{ kind: 'accountStep', accountId: 'a', step }]);
      seen.push(s.rows.a.step);
      expect(activeAccount(s)).toBe('a');
    }
    s = run(s, [{ kind: 'accountDone', accountId: 'a' }]);
    expect(seen).toEqual(['savingBackup', 'sharing', 'checking']);
    expect(s.rows.a.step).toBe('done');
    expect(s.rows.b.step).toBe('waiting');
    expect(progressCounts(s)).toEqual({ total: 2, done: 1, failed: 0 });
  });

  it('never moves a row backwards', () => {
    let s = run(initialProgress(['a']), [{ kind: 'accountDone', accountId: 'a' }]);
    s = run(s, [{ kind: 'accountStep', accountId: 'a', step: 'sharing' }]);
    expect(s.rows.a.step).toBe('done');
  });

  it('keeps others done when one fails, and "Try again" resets only that one', () => {
    let s = initialProgress(['a', 'b', 'c', 'd']);
    s = run(s, [
      { kind: 'accountDone', accountId: 'a' },
      { kind: 'accountFailed', accountId: 'b', error: { code: 'fileInUse' }, rolledBack: true },
      { kind: 'accountDone', accountId: 'c' },
      { kind: 'accountDone', accountId: 'd' },
      { kind: 'finished', done: 3, failed: 1 },
    ]);
    expect(progressCounts(s)).toEqual({ total: 4, done: 3, failed: 1 });
    expect(s.rows.b.error?.code).toBe('fileInUse');
    expect(s.finished).toBe(true);
    s = progressReducer(s, { kind: 'retry', accountIds: ['b'] });
    expect(s.rows.b.step).toBe('waiting');
    expect(s.rows.a.step).toBe('done');
    expect(s.finished).toBe(false);
    s = run(s, [{ kind: 'accountDone', accountId: 'b' }, { kind: 'finished', done: 1, failed: 0 }]);
    expect(progressCounts(s)).toEqual({ total: 4, done: 4, failed: 0 });
  });

  it('waits for the game and clears the wait when work carries on', () => {
    let s = run(initialProgress(['a']), [{ kind: 'blockedByGame', versionId: 'wow' }]);
    expect(s.blocked).toBe('game');
    s = run(s, [{ kind: 'accountStep', accountId: 'a', step: 'savingBackup' }]);
    expect(s.blocked).toBeNull();
    s = run(s, [{ kind: 'blockedByBattleNet', versionId: 'wow' }]);
    expect(s.blocked).toBe('battleNet');
  });

  it('ignores accounts it was not asked about', () => {
    const s = run(initialProgress(['a']), [{ kind: 'accountDone', accountId: 'zz' }]);
    expect(Object.keys(s.rows)).toEqual(['a']);
  });
});
