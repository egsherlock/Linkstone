// The review's summary line and the "On each account" line.
import { describe, expect, it } from 'vitest';
import { defaultLinkSet, sharedLosesLine, summaryLine } from './loses';

const onlyAddons = { ...defaultLinkSet, keybinds: false, macros: false, hudLayout: false };

describe('summaryLine', () => {
  it('says plainly when every account switched on is already linked, and what is still copied', () => {
    expect(summaryLine(8, 'WoW1', defaultLinkSet, false, 8)).toBe(
      '8 accounts are already linked to WoW1. This copies its keybinds, macros and HUD layout to them.',
    );
    expect(summaryLine(1, 'WoW1', defaultLinkSet, false, 1)).toBe(
      '1 account is already linked to WoW1. This copies its keybinds, macros and HUD layout to it.',
    );
    expect(summaryLine(8, 'WoW1', onlyAddons, false, 8)).toBe('8 accounts are already linked to WoW1. Nothing more will be copied.');
    expect(summaryLine(8, 'WoW1', defaultLinkSet, true, 8)).toBe(
      '8 accounts are already linked to WoW1. This would copy its keybinds, macros and HUD layout to them.',
    );
  });

  it('counts the ones to link and the ones already linked when some are', () => {
    expect(summaryLine(8, 'WoW1', defaultLinkSet, false, 5)).toBe(
      '3 accounts will be linked to WoW1 (5 already are). All 8 will use its addon settings, keybinds, macros and HUD layout.',
    );
    expect(summaryLine(2, 'WoW1', defaultLinkSet, true, 1)).toBe(
      '1 account would be linked to WoW1 (1 already is). Both would use its addon settings, keybinds, macros and HUD layout.',
    );
  });

  it("keeps today's sentence when none is already linked", () => {
    expect(summaryLine(3, 'WoW1', defaultLinkSet)).toBe("3 accounts will be linked to WoW1. They'll use its addon settings, keybinds, macros and HUD layout.");
    expect(summaryLine(3, 'WoW1', defaultLinkSet, false, 0)).toBe(summaryLine(3, 'WoW1', defaultLinkSet));
  });
});

describe('sharedLosesLine', () => {
  it('says it once when every row loses the same', () => {
    expect(sharedLosesLine([{ loses: ['macros'] }, { loses: ['macros'] }], defaultLinkSet)).toBe(
      'On each account, only macros are replaced, and kept in a backup.',
    );
    expect(sharedLosesLine([{ loses: ['hudLayout'] }, { loses: ['hudLayout'] }], defaultLinkSet)).toBe(
      'On each account, only HUD layout is replaced, and kept in a backup.',
    );
    expect(sharedLosesLine([{ loses: ['keybinds', 'hudLayout'] }, { loses: ['hudLayout', 'keybinds'] }], defaultLinkSet)).toBe(
      'On each account, only keybinds and HUD layout are replaced, and kept in a backup.',
    );
  });

  it('keeps per-row lines when rows differ, nothing is replaced, there is one row, or merged settings change', () => {
    expect(sharedLosesLine([{ loses: ['macros'] }, { loses: ['keybinds'] }], defaultLinkSet)).toBeNull();
    expect(sharedLosesLine([{ loses: [] }, { loses: [] }], defaultLinkSet)).toBeNull();
    expect(sharedLosesLine([{ loses: ['macros'] }], defaultLinkSet)).toBeNull();
    const camera = { ...defaultLinkSet, camera: true };
    const changes = [{ group: 'camera' as const, changed: 2, added: 0, removed: 0 }];
    expect(sharedLosesLine([{ loses: ['macros'], settingChanges: changes }, { loses: ['macros'], settingChanges: changes }], camera)).toBeNull();
  });

  it('reads the current switches: a thing switched off is not counted', () => {
    const noMacros = { ...defaultLinkSet, macros: false };
    expect(sharedLosesLine([{ loses: ['macros'] }, { loses: ['macros'] }], noMacros)).toBeNull();
  });
});
