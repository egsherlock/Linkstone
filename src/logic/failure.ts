// Every backend command can be rejected with { code, detail? }. One place
// decides what a rejection means for the person looking at the screen.
import type { ErrorCode, UiError } from '../api/types';

const CODES: ErrorCode[] = [
  'fileInUse',
  'accessDenied',
  'programFilesNoPermission',
  'ransomwareProtection',
  'notEnoughSpace',
  'gameRunning',
  'otherWindow',
  'busy',
  'unknown',
  'notAvailableYet',
  'notBuiltYet',
  'mainChangedSince',
  'planChanged',
  'destinationInsideGame',
  'destinationNotUsable',
  'nothingToBackUp',
  'questionsUnanswered',
  'mainNotUsable',
  'newMainNeedsFixing',
  'backupMissing',
  'notUndoable',
  'lookOnly',
];

/** Whatever was thrown, as a UiError. Anything that is not one keeps its message for the report. */
export function toUiError(e: unknown): UiError {
  if (e && typeof e === 'object' && 'code' in e && typeof (e as { code: unknown }).code === 'string') {
    const err = e as UiError;
    return CODES.includes(err.code) ? err : { ...err, code: 'unknown', detail: `${err.code}${err.detail ? `: ${err.detail}` : ''}` };
  }
  return { code: 'unknown', detail: e instanceof Error ? e.message : String(e) };
}

/**
 * What a rejected action means:
 * - `preview`: the look-only build cannot change anything yet. Not an error.
 * - `refused`: a known reason, refused before anything changed ("Nothing was changed.").
 * - `stopped`: a code the interface does not know. Nothing can be promised, so the
 *   screen points to History and "Copy report".
 */
export type ActionOutcome = 'preview' | 'refused' | 'stopped';

export function actionOutcome(error: UiError): ActionOutcome {
  if (error.code === 'notAvailableYet') return 'preview';
  if (error.code === 'unknown') return 'stopped';
  return 'refused';
}

/** A report line for the error that was just shown, added to "Copy report". */
export const errorReport = (e: UiError | null | undefined) => (e ? `Last error: ${e.code}${e.detail ? ` (${e.detail})` : ''}` : undefined);
