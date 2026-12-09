import type { AccountId, AccountStep, ProgressEvent, UiError } from '../api/types';

export type RowStep = AccountStep | 'done' | 'failed';

export interface ProgressRow {
  step: RowStep;
  error?: UiError;
}

export interface ProgressState {
  order: AccountId[];
  rows: Record<AccountId, ProgressRow>;
  blocked: 'game' | 'battleNet' | null;
  running: boolean;
  finished: boolean;
}

export type ProgressAction =
  | { kind: 'event'; event: ProgressEvent }
  /** Start again for just these accounts; the others keep their result. */
  | { kind: 'retry'; accountIds: AccountId[] };

export function initialProgress(accountIds: AccountId[]): ProgressState {
  return {
    order: accountIds,
    rows: Object.fromEntries(accountIds.map((id) => [id, { step: 'waiting' as RowStep }])),
    blocked: null,
    running: true,
    finished: false,
  };
}

/** Steps only move forward; a late or repeated event never moves a row back. */
const rank: Record<RowStep, number> = {
  waiting: 0,
  savingBackup: 1,
  sharing: 2,
  puttingBack: 2,
  checking: 3,
  done: 4,
  failed: 4,
};

export function progressReducer(state: ProgressState, action: ProgressAction): ProgressState {
  if (action.kind === 'retry') {
    const rows = { ...state.rows };
    for (const id of action.accountIds) rows[id] = { step: 'waiting' };
    return { ...state, rows, blocked: null, running: true, finished: false };
  }
  const e = action.event;
  const setRow = (id: AccountId, row: ProgressRow) => {
    if (!(id in state.rows)) return state;
    if (rank[row.step] < rank[state.rows[id].step]) return state;
    return { ...state, blocked: null, rows: { ...state.rows, [id]: row } };
  };
  switch (e.kind) {
    case 'started':
      return { ...state, running: true, finished: false };
    case 'accountStep':
      return setRow(e.accountId, { step: e.step });
    case 'accountDone':
      return setRow(e.accountId, { step: 'done' });
    case 'accountFailed':
      return setRow(e.accountId, { step: 'failed', error: e.error });
    case 'blockedByGame':
      return { ...state, blocked: 'game' };
    case 'blockedByBattleNet':
      return { ...state, blocked: 'battleNet' };
    case 'finished':
      return { ...state, blocked: null, running: false, finished: true };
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

/** The account currently being worked on, if any. */
export function activeAccount(state: ProgressState): AccountId | null {
  return state.order.find((id) => rank[state.rows[id].step] > 0 && rank[state.rows[id].step] < 4) ?? null;
}
