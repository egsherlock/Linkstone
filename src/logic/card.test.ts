import { describe, expect, it } from 'vitest';
import type { LookOnlyReason, VersionCard } from '../api/types';
import { cardView } from './card';

const ctx = { versionLabel: 'Retail', nameOf: (id: string) => ({ a2: 'WoW2', a3: 'WoW3', a1: 'WoW1' })[id] ?? id, playedAccountCount: 4 };
const view = (card: VersionCard) => cardView(card, ctx);

describe('version card (FLOW 2.3): one sentence, at most one main button', () => {
  it.each<[VersionCard, string, string | undefined, string | undefined]>([
    [{ kind: 'linked', count: 4, checkedAt: '' }, '3 accounts linked', undefined, undefined],
    [{ kind: 'patchUnlinked', count: 1, accountIds: ['a3'] }, 'A game update unlinked 1 account', 'Fix now', undefined],
    [{ kind: 'smallFix', count: 1, accountIds: ['a3'] }, '1 link needs a small fix', 'Fix now', undefined],
    [{ kind: 'mainChanged', things: ['keybinds'], count: 3 }, "Your main's keybinds changed", 'Update 3 accounts', undefined],
    [{ kind: 'newAccount', accountId: 'a2' }, 'New account found: WoW2. Link it to your main?', 'Link it', 'Not now'],
    [{ kind: 'notLinked', count: 2 }, "2 accounts aren't linked yet", 'Link 2 accounts', undefined],
    [{ kind: 'notSetUp' }, 'Not linked yet', 'Link accounts', undefined],
    [{ kind: 'settingsReset' }, "It looks like Retail's settings were reset. Your old ones are still in the game folder. Link your accounts again?", 'Link again', undefined],
    [{ kind: 'neverPlayed' }, 'Not played on this PC yet. Play it once, then come back.', undefined, undefined],
    [{ kind: 'accountQuestion', question: 'unpluggedDrive', accountId: 'a2', drive: 'E:' }, "WoW2 is linked to addon settings on drive E:, which isn't connected. Link it to your main instead?", 'Link to your main', 'Not now'],
    [{ kind: 'accountQuestion', question: 'outsideFolder', accountId: 'a3' }, 'WoW3 is linked to a folder outside this game. Link it to your main instead?', 'Let Linkstone manage this', 'Leave it'],
  ])('%o', (card, sentence, primary, secondary) => {
    const v = view(card);
    expect(v.sentence).toBe(sentence);
    expect(v.primary?.label).toBe(primary);
    expect(v.secondary?.label).toBe(secondary);
  });

  it('says what a fix puts at stake, naming the account', () => {
    expect(view({ kind: 'patchUnlinked', count: 1, accountIds: ['a3'] }).meta).toBe(
      "Until it's fixed, WoW3 uses its own addon settings, not your main's. Changes made there won't reach your other accounts.",
    );
  });

  it('offers "Check again" beside the checked time', () => {
    const v = view({ kind: 'linked', count: 2, checkedAt: '' });
    expect(v.meta).toBe('Checked just now');
    expect(v.checkAgain).toBe(true);
  });

  // CLARITY fix 2 / DIRECTION ruling 10: every card that asks for something carries its button or a how-to.
  const reasons: LookOnlyReason[] = [
    'safeMode', 'otherWindowsUser', 'movedByAnotherTool', 'restorePointsMoved', 'otherWindow', 'historyDamaged', 'newerHistory',
    'programFilesNoPermission', 'mainKeptOutside', 'mainFolderMissing', 'twoMains', 'unsupportedDrive', 'cloudFolder', 'waitingToTidy',
  ];
  it.each(reasons)('look-only %s has a way out', (reason) => {
    const v = view({ kind: 'lookOnly', reason, accountIds: ['a1', 'a3'], linkstoneVersion: '0.4.0' });
    expect(Boolean(v.primary || v.secondary || v.how || reason === 'newerHistory'), reason).toBe(true);
    expect(v.tone).not.toBe('linked');
  });
});

describe('review fixes', () => {
  it('counts only the linked others, by the main\'s name', () => {
    const v = cardView({ kind: 'linked', count: 6, checkedAt: '' }, { ...ctx, mainName: 'WoW1', linkedOthers: 4 });
    expect(v.sentence).toBe('4 accounts linked to WoW1');
  });
  it('keeps a test version or one put off calm: no amber', () => {
    expect(cardView({ kind: 'notSetUp' }, { ...ctx, quiet: true }).tone).toBe('idle');
    expect(cardView({ kind: 'notSetUp' }, ctx).tone).toBe('attention');
  });
});
