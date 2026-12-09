// What the backend has done, account by account. The presenter
// (./presenter.ts) decides when the screen catches up; this reducer stays the
// source of truth.
import type { AccountId, AccountStep, ProgressEvent, UiError } from '../api/types';

export type RowStep = AccountStep | 'done' | 'failed';

export interface ProgressRow {
  step: RowStep;
  error?: UiError;
  /** When the backend reached each step, in ms on the caller's clock. */
  reached: Partial<Record<RowStep, number>>;
}

export interface ProgressState {
  order: AccountId[];
  rows: Record<AccountId, ProgressRow>;
  blocked: 'game' | 'battleNet' | null;
  /** The backend said it was blocked at some point and has since carried on. */
  wasBlocked: boolean;
  running: boolean;
  finished: boolean;
  finishedAt: number | null;
}

export type ProgressAction =
  | { kind: 'event'; event: ProgressEvent; at: number }
  /** Start again for just these accounts; the others keep their result. */
  | { kind: 'retry'; accountIds: AccountId[] };

export function initialProgress(accountIds: AccountId[]): ProgressState {
  return {
    order: accountIds,
    rows: Object.fromEntries(accountIds.map((id) => [id, { step: 'waiting' as RowStep, reached: {} }])),
    blocked: null,
    wasBlocked: false,
    running: true,
    finished: false,
    finishedAt: null,
  };
}

/** Steps only move forward; a late or repeated event never moves a row back. */
export const stepRank: Record<RowStep, number> = {
  waiting: 0,
  backingUp: 1,
  linking: 2,
  // An account being put back after a failure: it can follow linking or checking.
  bringingBack: 3,
  checking: 3,
  done: 4,
  failed: 4,
};

export function progressReducer(state: ProgressState, action: ProgressAction): ProgressState {
  if (action.kind === 'retry') {
    const rows = { ...state.rows };
    for (const id of action.accountIds) rows[id] = { step: 'waiting', reached: {} };
    return { ...state, rows, blocked: null, running: true, finished: false, finishedAt: null };
  }
  const { event: e, at } = action;
  const setRow = (id: AccountId, step: RowStep, error?: UiError): ProgressState => {
    const row = state.rows[id];
    if (!row) return state;
    if (stepRank[step] < stepRank[row.step]) return state;
    const reached = { ...row.reached, [step]: row.reached[step] ?? at };
    return {
      ...state,
      blocked: null,
      wasBlocked: state.wasBlocked || state.blocked !== null,
      rows: { ...state.rows, [id]: { step, error, reached } },
    };
  };
  switch (e.kind) {
    case 'started':
      return { ...state, running: true, finished: false };
    case 'accountStep':
      // The core sends `waiting` for every account right after `started`: nothing to show,
      // and it must not end a wait for the game.
      if (e.step === 'waiting') return state;
      return setRow(e.accountId, e.step);
    case 'accountDone':
      return setRow(e.accountId, 'done');
    case 'accountFailed':
      return setRow(e.accountId, 'failed', e.error);
    case 'blockedByGame':
      return { ...state, blocked: 'game' };
    case 'blockedByBattleNet':
      return { ...state, blocked: 'battleNet' };
    case 'unblocked':
      return { ...state, blocked: null, wasBlocked: state.wasBlocked || state.blocked !== null };
    case 'finished':
      return { ...state, blocked: null, running: false, finished: true, finishedAt: at };
    case 'backupProgress':
      // The backup job's own counter; a linking run's rows do not move on it.
      return state;
  }
}

export function progressCounts(state: ProgressState) {
  const steps = state.order.map((id) => state.rows[id].step);
  return {
    total: steps.length,
    done: steps.filter((s) => s === 'done').length,
    failed: steps.filter((s) => s === 'failed').length,
  };
}

/** No account has started yet: cancelling now changes nothing. */
export function nothingStarted(state: ProgressState): boolean {
  return state.order.every((id) => state.rows[id].step === 'waiting');
}
