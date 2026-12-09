import { describe, expect, it } from 'vitest';
import { settingsReason, settingsRefusedText } from './settingsRefused';

describe('settingsFileRefused: a sentence for every reason', () => {
  it('reads the reason loosely', () => {
    expect(settingsReason('readOnly')).toBe('readOnly');
    expect(settingsReason('read_only')).toBe('readOnly');
    expect(settingsReason('composedCheckFailed')).toBe('composedCheckFailed');
  });
  it('words readOnly the same in either spelling, on the row and in the finished notes', () => {
    expect(settingsRefusedText({ reason: 'read_only', onMain: false } as never)).toBe("Game options left alone: this account's game settings file is read-only.");
    expect(settingsRefusedText({ reason: 'readOnly', onMain: false } as never, 'WoW3')).toBe("Game options left alone: WoW3's game settings file is read-only.");
    expect(settingsRefusedText({ reason: 'readOnly', onMain: true } as never)).toBe("Your main's game settings file is read-only; that's fine, it is only read.");
  });
  it('has its own sentence for every reason the bindings list, and never shows a raw code', () => {
    const texts = ['tooLarge', 'notAPlainFile', 'composedCheckFailed', 'readOnly'].map((reason) => settingsRefusedText({ reason, onMain: false } as never));
    expect(new Set(texts).size).toBe(4);
    const unknown = settingsRefusedText({ reason: 'somethingNew', onMain: false } as never);
    expect(unknown).not.toMatch(/somethingNew/);
    expect(unknown).toMatch(/left as they are/);
    expect(settingsRefusedText({ reason: 'on_main_unknown', on_main: true } as never)).toMatch(/^Your main's/);
  });
});
