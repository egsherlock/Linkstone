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
