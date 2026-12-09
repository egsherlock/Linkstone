import { describe, expect, it } from 'vitest';
import { cardView } from './card';
import type { VersionCard } from '../api/types';

const ctx = { versionLabel: 'Retail', nameOf: (id: string) => ({ a2: 'WoW2', a3: 'WoW3' })[id] ?? id };
const view = (card: VersionCard) => cardView(card, ctx);

describe('version card: one sentence and at most one main button', () => {
  const cases: [VersionCard, string, string | undefined, string | undefined][] = [
    [{ kind: 'upToDate', count: 4, checkedAt: '' }, 'All 4 accounts up to date', undefined, undefined],
    [{ kind: 'patchUndidSharing', count: 1, accountIds: ['a2'] }, 'A game update undid sharing on 1 account', 'Fix now', undefined],
    [{ kind: 'smallFix', count: 1 }, 'Sharing needs a small fix on 1 account', 'Fix now', undefined],
    [{ kind: 'mainChanged', things: ['keybinds'], count: 3 }, "Your main's keybinds changed", 'Update 3 accounts', undefined],
    [{ kind: 'newLicence', accountId: 'a2' }, "New licence found. Share your main's setup with it?", 'Share', 'Not now'],
    [{ kind: 'notSetUp' }, 'Not set up yet', 'Set up', undefined],
    [
      { kind: 'settingsReset' },
      "It looks like Retail's settings were reset. Your old ones are still in the game folder. Set up sharing again?",
      'Set up',
      undefined,
    ],
    [{ kind: 'neverPlayed' }, 'Not played on this PC yet. Play it once, then come back.', undefined, undefined],
    [
      { kind: 'onlyOneAccount' },
      'Only one account found for Retail. Nothing to share yet. Bought another licence? Log in on it once, then come back.',
      undefined,
      undefined,
    ],
    [
      { kind: 'accountQuestion', question: 'playedWhileOff', accountId: 'a2' },
      "WoW2 was played while sharing was off, so it saved its own addon settings. Fixing replaces them with your main's. WoW2's are kept and can be brought back.",
      'Fix now',
      'Not now',
    ],
    [
      { kind: 'accountQuestion', question: 'unpluggedDrive', accountId: 'a2', drive: 'E:' },
      "WoW2 shared addon settings from drive E:, which isn't connected. Share your main's instead?",
      "Share your main's",
      'Not now',
    ],
    [
      { kind: 'accountQuestion', question: 'outsideFolder', accountId: 'a3' },
      "WoW3 shares addon settings with a folder outside this game. Share your main's instead?",
      "Share your main's",
      'Leave it',
    ],
    [{ kind: 'lookOnly', reason: 'otherWindow' }, 'Linkstone is already working on Retail in another window.', undefined, undefined],
    [
      { kind: 'lookOnly', reason: 'historyDamaged' },
      "Linkstone's history file is damaged. Your settings are fine. Nothing will change until this is sorted out.",
      undefined,
      'Copy report',
    ],
  ];
  it.each(cases)('%o', (card, sentence, primary, secondary) => {
    const v = view(card);
    expect(v.sentence).toBe(sentence);
    expect(v.primary?.label).toBe(primary);
    expect(v.secondary?.label).toBe(secondary);
  });

  it('says what a fix puts at stake under the sentence', () => {
    expect(view({ kind: 'patchUndidSharing', count: 1, accountIds: ['a2'] }).meta).toBe(
      "Until it's fixed, WoW2 uses its own addon settings, not your main's. Changes made there won't reach your other accounts.",
    );
  });
  it('shows "Checked just now" when up to date', () => {
    expect(view({ kind: 'upToDate', count: 2, checkedAt: '' }).meta).toBe('Checked just now');
  });
  it('uses singular and plural correctly', () => {
    expect(view({ kind: 'upToDate', count: 1, checkedAt: '' }).sentence).toBe('All 1 account up to date');
    expect(view({ kind: 'mainChanged', things: ['keybinds', 'macros'], count: 1 }).primary?.label).toBe('Update 1 account');
    expect(view({ kind: 'mainChanged', things: ['keybinds', 'macros'], count: 1 }).sentence).toBe("Your main's keybinds and macros changed");
  });
});
