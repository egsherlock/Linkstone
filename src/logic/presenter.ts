// The presenter (MOTION.md section 3): decides what the linking screen shows
// and when, given what the backend has done. The backend may finish an
// account in milliseconds; each step is still shown long enough to read.
//
// A pure replay: from the run's start and the times the backend reached each
// step, it works out every row's presented phase at `now`, and the time of the
// next change. Same input, same output, so it can be tested with a fake clock.
import type { AccountId } from '../api/types';
import { type ProgressState, type RowStep } from './progress';

export type Phase = 'waiting' | 'backup' | 'linking' | 'checking' | 'closing' | 'done' | 'failed';

export const TIMING = {
  /** First row becomes active this long after the run starts (screen entrance). */
  firstRow: 320,
  dwell: { backup: 240, linking: 240, checking: 200 } as Record<'backup' | 'linking' | 'checking', number>,
  /** The ring closes, then the tick lands. */
  close: 240,
  /** The next row becomes active this far into the close. */
  overlap: 120,
  tick: 200,
  /** After the last tick, before the finished state. */
  hold: 200,
  floor: 120,
  paddingCap: 4000,
  slowAfter: 8000,
} as const;

export interface PresentedRow {
  phase: Phase;
  /** When this phase began on screen. */
  since: number;
  /** A real step has run over 8 s: "Large backup, still working". */
  slow?: boolean;
}

export interface Presented {
  rows: Record<AccountId, PresentedRow>;
  /** Accounts whose tick has landed. */
  done: number;
  failed: number;
  /** 0 to 1, accounts with partial credit for the active row; only increases. */
  progress: number;
  /** The finished state may start (after the last tick and the hold). */
  finished: boolean;
  /** The screen-time of the next presented change, or null when it waits for the backend. */
  nextChange: number | null;
  /** Total time added by dwells beyond the backend's own pace. */
  padding: number;
}

export interface PresenterInput {
  progress: ProgressState;
  /** When the run (or a retry) started on screen. */
  startAt: number;
  /** Rows already settled before a retry: they keep their phase and never move. */
  frozen?: Record<AccountId, Phase>;
}

const credit: Record<Phase, number> = { waiting: 0, backup: 0.2, linking: 0.55, checking: 0.85, closing: 1, done: 1, failed: 1 };
const terminal = (s: RowStep | undefined) => s === 'done' || s === 'failed';
const BUSY = ['backup', 'linking', 'checking'] as const;
type Busy = (typeof BUSY)[number];

export function present(input: PresenterInput, now: number): Presented {
  const { progress: p, startAt } = input;
  const frozen = input.frozen ?? {};
  const order = p.order;
  const live = order.filter((id) => !frozen[id]);
  const n = live.length;
  const merged = n >= 7; // MOTION rule 5: at the floor, one "Linking" step
  const scale = n > 4 ? 4 / n : 1;
  const seq: readonly Busy[] = merged ? ['linking'] : BUSY;

  const rows: Record<AccountId, PresentedRow> = {};
  let nextChange: number | null = null;
  const soon = (at: number) => {
    if (at > now) nextChange = nextChange === null ? at : Math.min(nextChange, at);
  };
  let padding = 0;
  let free = startAt + TIMING.firstRow; // earliest moment the next row may become active
  let lastSettle = -Infinity;
  let stopped = false;

  /** When the backend reached the given phase, or any later one. */
  const reachedAt = (id: AccountId, phase: Busy | 'closing' | 'failed'): number | undefined => {
    const r = p.rows[id].reached;
    const later: RowStep[] =
      phase === 'failed'
        ? ['failed']
        : phase === 'closing'
          ? ['done']
          : phase === 'backup'
            ? ['backingUp', 'linking', 'bringingBack', 'checking', 'done', 'failed']
            : phase === 'linking'
              ? ['linking', 'bringingBack', 'checking', 'done', 'failed']
              : ['checking', 'done', 'failed'];
    const times = later.map((s) => r[s]).filter((x): x is number => x !== undefined);
    return times.length ? Math.min(...times) : undefined;
  };

  for (let i = 0; i < order.length; i++) {
    const id = order[i];
    if (frozen[id]) {
      rows[id] = { phase: frozen[id], since: -Infinity };
      continue;
    }
    if (stopped) {
      rows[id] = { phase: 'waiting', since: startAt };
      continue;
    }
    const back = p.rows[id];
    const first = reachedAt(id, 'backup');
    if (first === undefined) {
      rows[id] = { phase: 'waiting', since: startAt };
      stopped = true;
      continue;
    }
    let since = Math.max(free, first);
    if (since > now) {
      rows[id] = { phase: 'waiting', since: startAt };
      soon(since);
      stopped = true;
      continue;
    }
    // Lag cap (rule 4): the backend settled account i+2 or later while the
    // screen was already presenting, so the screen has fallen behind. A backend
    // that finished everything before the first row appeared is the instant
    // case MOTION.md times at 800 ms an account, so it does not count.
    const lagging = order.slice(i + 2).some((x) => {
      const r = p.rows[x];
      const at = r.reached.done ?? r.reached.failed;
      return at !== undefined && at <= since && at > startAt + TIMING.firstRow;
    });
    const dwell = (b: Busy) => {
      if (padding >= TIMING.paddingCap) return 0;
      if (lagging) return TIMING.floor;
      if (merged) return TIMING.dwell.linking;
      return Math.max(TIMING.floor, TIMING.dwell[b] * scale);
    };

    let phase: Phase = seq[0];
    let k = 0;
    for (;;) {
      if (phase === 'closing') {
        const doneAt = since + TIMING.close;
        free = since + TIMING.overlap;
        if (doneAt > now) {
          rows[id] = { phase: 'closing', since };
          soon(doneAt);
        } else {
          rows[id] = { phase: 'done', since: doneAt };
          lastSettle = Math.max(lastSettle, doneAt + TIMING.tick);
        }
        break;
      }
      if (phase === 'failed') {
        rows[id] = { phase: 'failed', since, slow: false };
        free = since + TIMING.overlap;
        lastSettle = Math.max(lastSettle, since + TIMING.tick);
        break;
      }
      // A busy phase: move on once its dwell has passed and the backend is further.
      const failedAt = back.reached.failed;
      const nextBusy = seq[k + 1];
      let target: Phase;
      let reach: number | undefined;
      const reachedBusy = (busy: Busy) => {
        const r = back.reached;
        const steps: RowStep[] = busy === 'backup' ? ['backingUp'] : busy === 'linking' ? ['linking', 'bringingBack'] : ['checking'];
        return steps.some((x) => r[x] !== undefined);
      };
      if (failedAt !== undefined && (nextBusy === undefined || !reachedBusy(nextBusy))) {
        target = 'failed';
        reach = failedAt;
      } else if (nextBusy !== undefined) {
        target = nextBusy;
        reach = reachedAt(id, nextBusy);
      } else {
        target = 'closing';
        reach = back.reached.done;
      }
      const d = dwell(phase as Busy);
      if (reach === undefined) {
        // Waiting for the backend. Real time wins: nothing is added.
        const lastReal = Math.max(...Object.values(back.reached).filter((x): x is number => x !== undefined));
        const slow = p.running && now - Math.max(lastReal, since) > TIMING.slowAfter;
        if (!slow && p.running) soon(Math.max(lastReal, since) + TIMING.slowAfter);
        rows[id] = { phase, since, slow };
        stopped = true;
        break;
      }
      const at = Math.max(since + d, reach);
      padding += Math.max(0, at - Math.max(reach, since));
      if (at > now) {
        rows[id] = { phase, since };
        soon(at);
        stopped = true;
        break;
      }
      since = at;
      phase = target;
      if (target !== 'failed' && target !== 'closing') k += 1;
    }
  }

  const presented = order.map((id) => rows[id]);
  const done = presented.filter((r) => r.phase === 'done').length;
  const failed = presented.filter((r) => r.phase === 'failed').length;
  const allSettled = order.every((id) => rows[id].phase === 'done' || rows[id].phase === 'failed');
  let finished = false;
  if (allSettled && p.finished && order.every((id) => terminal(p.rows[id].step) || frozen[id])) {
    const at = (Number.isFinite(lastSettle) ? lastSettle : startAt) + TIMING.hold;
    if (at <= now) finished = true;
    else soon(at);
  }
  const progress = order.length ? presented.reduce((s, r) => s + credit[r.phase], 0) / order.length : 0;
  return { rows, done, failed, progress, finished, nextChange, padding };
}
