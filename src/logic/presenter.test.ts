// The presenter (MOTION.md 3 and 8): minimum display times, never backwards,
// real time wins, lag and padding caps, merged steps for long runs.
import { describe, expect, it } from 'vitest';
import type { ProgressEvent } from '../api/types';
import { initialProgress, progressReducer, type ProgressState } from './progress';
import { present, TIMING, type Phase } from './presenter';

const ev = (s: ProgressState, event: ProgressEvent, at: number) => progressReducer(s, { kind: 'event', event, at });

/** A run whose backend finishes every account at time `at` (instant). */
function instant(ids: string[], at = 0, failId?: string): ProgressState {
  let s = initialProgress(ids);
  s = ev(s, { kind: 'started', totalAccounts: ids.length }, at);
  for (const id of ids) {
    s = ev(s, { kind: 'accountStep', accountId: id, step: 'backingUp' }, at);
    s = ev(s, { kind: 'accountStep', accountId: id, step: 'linking' }, at);
    if (id === failId) {
      s = ev(s, { kind: 'accountFailed', accountId: id, error: { code: 'fileInUse' }, rolledBack: true }, at);
      continue;
    }
    s = ev(s, { kind: 'accountStep', accountId: id, step: 'checking' }, at);
    s = ev(s, { kind: 'accountDone', accountId: id }, at);
  }
  return ev(s, { kind: 'finished', done: ids.length, failed: failId ? 1 : 0 }, at);
}

/** Walk the presenter through time, recording each row's phases in order. */
function walk(p: ProgressState, until = 20_000) {
  const seen: Record<string, Phase[]> = {};
  const times: Record<string, Partial<Record<Phase, number>>> = {};
  let finishedAt: number | null = null;
  for (let ms = 0; ms <= until; ms += 10) {
    const out = present({ progress: p, startAt: 0 }, ms);
    for (const [id, r] of Object.entries(out.rows)) {
      const list = (seen[id] ??= []);
      if (list[list.length - 1] !== r.phase) {
        list.push(r.phase);
        (times[id] ??= {})[r.phase] = ms;
      }
    }
    if (out.finished && finishedAt === null) finishedAt = ms;
  }
  return { seen, times, finishedAt };
}

const order: Phase[] = ['waiting', 'backup', 'linking', 'checking', 'closing', 'done', 'failed'];

describe('presenter', () => {
  it('runs an instant four-account run at MOTION.md\'s cadence', () => {
    const { seen, times, finishedAt } = walk(instant(['a', 'b', 'c', 'd']));
    expect(times.a.backup).toBe(320);
    expect(times.a.linking).toBe(560);
    expect(times.a.checking).toBe(800);
    expect(times.a.closing).toBe(1000);
    expect(times.b.backup).toBe(1120);
    expect(times.a.done).toBe(1240);
    expect(times.d.done).toBe(3640);
    expect(finishedAt).toBe(4040);
    for (const id of 'abcd') expect(seen[id]).toEqual(['waiting', 'backup', 'linking', 'checking', 'closing', 'done']);
  });

  it('never moves a row backwards', () => {
    const { seen } = walk(instant(['a', 'b', 'c']));
    for (const list of Object.values(seen)) {
      const ranks = list.map((p) => order.indexOf(p));
      expect([...ranks].sort((x, y) => x - y)).toEqual(ranks);
    }
  });

  it('adds nothing when a real step is slower than its dwell', () => {
    let s = initialProgress(['a']);
    s = ev(s, { kind: 'accountStep', accountId: 'a', step: 'backingUp' }, 0);
    s = ev(s, { kind: 'accountStep', accountId: 'a', step: 'linking' }, 5000);
    s = ev(s, { kind: 'accountStep', accountId: 'a', step: 'checking' }, 5600);
    s = ev(s, { kind: 'accountDone', accountId: 'a' }, 6000);
    s = ev(s, { kind: 'finished', done: 1, failed: 0 }, 6000);
    const { times, finishedAt } = walk(s);
    expect(times.a.linking).toBe(5000);
    expect(times.a.checking).toBe(5600);
    expect(times.a.closing).toBe(6000);
    expect(finishedAt).toBe(6000 + TIMING.close + TIMING.tick + TIMING.hold);
  });

  it('shows a failure no later than one dwell after it arrives, and never skips it', () => {
    const { seen, times } = walk(instant(['a', 'b'], 0, 'a'));
    expect(seen.a).toEqual(['waiting', 'backup', 'linking', 'failed']);
    expect(times.a.failed! - times.a.linking!).toBeLessThanOrEqual(TIMING.dwell.linking);
    expect(seen.b[seen.b.length - 1]).toBe('done');
  });

  it('merges the busy steps into one for long runs (n = 12)', () => {
    const ids = Array.from({ length: 12 }, (_, i) => `a${i}`);
    const { seen } = walk(instant(ids), 30_000);
    expect(seen.a0).toEqual(['waiting', 'linking', 'closing', 'done']);
  });

  it('caps the time added by dwells at 4 s', () => {
    const ids = Array.from({ length: 30 }, (_, i) => `a${i}`);
    const out = present({ progress: instant(ids), startAt: 0 }, 60_000);
    expect(out.finished).toBe(true);
    expect(out.padding).toBeLessThanOrEqual(TIMING.paddingCap + 600);
  });

  it('keeps the screen within one account of the backend (lag cap)', () => {
    // Backend finished accounts a and b and c at once; c is two ahead of a.
    const { times } = walk(instant(['a', 'b', 'c']));
    const dwell = times.a.linking! - times.a.backup!;
    expect(dwell).toBeLessThanOrEqual(TIMING.dwell.backup);
  });

  it('freezes while blocked by the game and carries on from the same step', () => {
    let s = initialProgress(['a', 'b']);
    s = ev(s, { kind: 'accountStep', accountId: 'a', step: 'backingUp' }, 0);
    s = ev(s, { kind: 'accountStep', accountId: 'a', step: 'linking' }, 0);
    s = ev(s, { kind: 'accountStep', accountId: 'a', step: 'checking' }, 0);
    s = ev(s, { kind: 'accountDone', accountId: 'a' }, 0);
    s = ev(s, { kind: 'blockedByGame', versionId: 'wow' }, 10);
    const frozen = present({ progress: s, startAt: 0 }, 9000);
    expect(frozen.rows.a.phase).toBe('done');
    expect(frozen.rows.b.phase).toBe('waiting');
    expect(frozen.finished).toBe(false);
    s = ev(s, { kind: 'accountStep', accountId: 'b', step: 'backingUp' }, 9000);
    expect(present({ progress: s, startAt: 0 }, 9000).rows.b.phase).toBe('backup');
  });

  it('counts accounts with partial credit, never files', () => {
    const out = present({ progress: instant(['a', 'b']), startAt: 0 }, 1130);
    expect(out.done).toBe(0);
    expect(out.progress).toBeGreaterThan(0.5);
    expect(out.progress).toBeLessThan(1);
  });

  it('says a long real step is still working after 8 s', () => {
    let s = initialProgress(['a']);
    s = ev(s, { kind: 'accountStep', accountId: 'a', step: 'backingUp' }, 0);
    expect(present({ progress: s, startAt: 0 }, 5000).rows.a.slow).toBe(false);
    expect(present({ progress: s, startAt: 0 }, 8500).rows.a.slow).toBe(true);
  });
});

describe('progress events as the core sends them', () => {
  const at = 0;
  const step = (s: ProgressState, e: ProgressEvent) => progressReducer(s, { kind: 'event', event: e, at });
  it('ignores the "waiting" sent for every account after "started", even during a wait for the game', () => {
    let s = initialProgress(['a', 'b']);
    s = step(s, { kind: 'started', totalAccounts: 2 });
    s = step(s, { kind: 'blockedByGame', versionId: 'wow' });
    s = step(s, { kind: 'accountStep', accountId: 'a', step: 'waiting' });
    s = step(s, { kind: 'accountStep', accountId: 'b', step: 'waiting' });
    expect(s.blocked).toBe('game');
    expect(s.rows.a.reached).toEqual({});
  });
  it('takes "bringingBack" (putting an account back after a failure) after checking, then the failure', () => {
    let s = initialProgress(['a']);
    for (const st of ['backingUp', 'linking', 'checking', 'bringingBack'] as const) s = step(s, { kind: 'accountStep', accountId: 'a', step: st });
    expect(s.rows.a.step).toBe('bringingBack');
    s = step(s, { kind: 'accountFailed', accountId: 'a', error: { code: 'fileInUse' }, rolledBack: true });
    expect(s.rows.a.step).toBe('failed');
  });
  it('carries on after one "unblocked"', () => {
    let s = initialProgress(['a']);
    s = step(s, { kind: 'blockedByGame', versionId: 'wow' });
    s = step(s, { kind: 'unblocked', versionId: 'wow' });
    expect(s.blocked).toBeNull();
    expect(s.wasBlocked).toBe(true);
  });
});

describe('status comes from the disk', () => {
  it('reads a linked account as Linked even when its Link switch is off', async () => {
    const { accountStatus } = await import('./status');
    const s = accountStatus({ isMain: false, include: false, conditions: [], isNew: false, uses: ['addonSettings'] }, { lookOnly: false, hasMain: true });
    expect(s).toBe('linked');
    expect(accountStatus({ isMain: false, include: false, conditions: [], isNew: false, uses: [] }, { lookOnly: false, hasMain: true })).toBe('notLinked');
  });
});
