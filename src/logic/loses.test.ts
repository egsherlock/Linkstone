import { describe, expect, it } from 'vitest';
import { defaultShareSet, losesLine, sharedLine } from './loses';

describe('what an account will lose', () => {
  it('lists only what it holds and what is shared', () => {
    expect(losesLine(['addonSettings', 'macros'], defaultShareSet)).toBe(
      "Its addon settings and macros will be replaced by your main's",
    );
    expect(losesLine(['addonSettings', 'keybinds', 'macros', 'hudLayout', 'gameSettings'], defaultShareSet)).toBe(
      "Its addon settings, keybinds, macros and HUD layout will be replaced by your main's",
    );
  });
  it('says "Nothing to replace" when it holds nothing that is shared', () => {
    expect(losesLine([], defaultShareSet)).toBe('Nothing to replace');
    expect(losesLine(['chatWindows'], defaultShareSet)).toBe('Nothing to replace');
  });
  it('follows the toggles', () => {
    expect(losesLine(['addonSettings', 'macros'], { ...defaultShareSet, macros: false })).toBe(
      "Its addon settings will be replaced by your main's",
    );
    expect(losesLine(['chatWindows'], { ...defaultShareSet, chatWindows: true })).toBe(
      "Its chat windows will be replaced by your main's",
    );
  });
  it('builds the shared line from the toggles', () => {
    expect(sharedLine(defaultShareSet)).toBe('Shared with these accounts: addon settings, keybinds, macros and HUD layout.');
    expect(sharedLine({ ...defaultShareSet, keybinds: false, hudLayout: false })).toBe(
      'Shared with these accounts: addon settings and macros.',
    );
  });
});
