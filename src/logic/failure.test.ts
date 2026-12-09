import { describe, expect, it } from 'vitest';
import { actionOutcome, errorReport, toUiError } from './failure';

describe('a rejected command', () => {
  it('keeps a UiError as it is', () => {
    expect(toUiError({ code: 'fileInUse', program: 'CurseForge' })).toEqual({ code: 'fileInUse', program: 'CurseForge' });
  });
  it('turns a code it does not know, or anything else thrown, into "unknown" with the detail kept for the report', () => {
    expect(toUiError({ code: 'diskOnFire', detail: 'x' })).toEqual({ code: 'unknown', detail: 'diskOnFire: x' });
    expect(toUiError(new Error('boom'))).toEqual({ code: 'unknown', detail: 'boom' });
    expect(toUiError('plain')).toEqual({ code: 'unknown', detail: 'plain' });
  });
  it('reads "not yet" as the preview, a known code as refused, and unknown as stopped', () => {
    expect(actionOutcome({ code: 'notAvailableYet' })).toBe('preview');
    expect(actionOutcome({ code: 'ransomwareProtection' })).toBe('refused');
    expect(actionOutcome({ code: 'unknown' })).toBe('stopped');
  });
  it('adds the error to the report', () => {
    expect(errorReport({ code: 'unknown', detail: 'io' })).toBe('Last error: unknown (io)');
    expect(errorReport(null)).toBeUndefined();
  });
});

describe('the refusal codes from the bring-back and question mapping', () => {
  it('keeps each code and gives it a plain sentence, never the unknown one', async () => {
    const { errorText } = await import('./errors');
    for (const code of ['mainNotUsable', 'newMainNeedsFixing', 'backupMissing', 'notUndoable', 'lookOnly', 'questionsUnanswered'] as const) {
      expect(toUiError({ code }).code).toBe(code);
      if (code !== 'questionsUnanswered') expect(errorText({ code }, 'WoW3', 'link', 'Retail')).not.toMatch(/something went wrong|Couldn't/i);
    }
    expect(errorText({ code: 'newMainNeedsFixing' }, 'WoW3')).toBe('WoW3 needs fixing before it can be the main.');
  });
});
