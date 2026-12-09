import type { AccountId, LookOnlyReason, VersionCard, VersionSummary } from '../api/types';
import { isTestVersion, labelOf } from './versions';
import { joinList, t } from '../text/en';
import { thingsText } from './loses';
import type { Tone } from './status';

export type CardAction =
  | 'repair'
  | 'update'
  | 'linkNew'
  | 'linkRest'
  | 'notNow'
  | 'pickMain'
  | 'manage'
  | 'copyReport'
  | 'checkAgain'
  | 'changeMain'
  | 'history'
  | 'showFolder'
  | 'reviewLinked'
  | 'linkAll'
  | 'linkOne';

export interface CardButton {
  label: string;
  action: CardAction;
}

export interface CardView {
  tone: Tone;
  /** The headline. */
  sentence: string;
  /** The rest of the message, in normal weight under the headline. */
  detail?: string;
  /** Under the headline: what is at stake, or when it was checked. */
  meta?: string;
  /** A short how-to when the way out is outside Linkstone (CLARITY fix 2). */
  how?: string;
  /** At most one main button. */
  primary?: CardButton;
  /** A quieter second choice, directly to its left. */
  secondary?: CardButton;
  /** "Check again" sits beside the checked time, not with the buttons. */
  checkAgain?: boolean;
  /** What one press of the main button will do, when it runs without a review (IMPROVEMENTS 1.2). */
  does?: string;
}

export interface CardContext {
  versionLabel: string;
  /** The account's display name (DIRECTION ruling 2). */
  nameOf: (id: AccountId) => string;
  /** "Checked just now", worked out by the caller from the card's time. */
  checked?: string;
  playedAccountCount: number;
  /** The main's display name and how many other accounts are linked to it, for "4 accounts linked to WoW1". */
  mainName?: string;
  linkedOthers?: number;
  /** A test version, or one put off with "Do this later": "not linked yet" is not something to act on. */
  quiet?: boolean;
}

const lookOnlyTone: Record<LookOnlyReason, Tone> = {
  mainFolderMissing: 'problem',
  twoMains: 'attention',
  mainKeptOutside: 'attention',
  unsupportedDrive: 'attention',
  cloudFolder: 'attention',
  safeMode: 'attention',
  programFilesNoPermission: 'attention',
  movedByAnotherTool: 'attention',
  restorePointsMoved: 'attention',
  historyDamaged: 'info',
  otherWindow: 'attention', // asks the user to close the other window (POLISH 5.11.3)
  otherWindowsUser: 'attention', // asks the user to reopen Linkstone normally
  newerHistory: 'info',
  waitingToTidy: 'info',
};

function lookOnlyButtons(reason: LookOnlyReason, version: string): Pick<CardView, 'primary' | 'secondary'> {
  switch (reason) {
    case 'twoMains':
      return { primary: { label: t.chooseMain, action: 'pickMain' } };
    case 'mainFolderMissing':
      return { secondary: { label: t.undoFromHistory, action: 'history' }, primary: { label: t.pickAnotherMain, action: 'changeMain' } };
    case 'mainKeptOutside':
      return { secondary: { label: t.checkAgain, action: 'checkAgain' }, primary: { label: t.pickAnotherMain, action: 'changeMain' } };
    case 'restorePointsMoved':
      return { secondary: { label: t.showGameFolder(version), action: 'showFolder' }, primary: { label: t.checkAgain, action: 'checkAgain' } };
    case 'safeMode':
    case 'historyDamaged':
    case 'programFilesNoPermission':
      return { primary: { label: t.copyReport, action: 'copyReport' } };
    case 'unsupportedDrive':
    case 'cloudFolder':
    case 'otherWindow':
    case 'movedByAnotherTool':
      return { primary: { label: t.checkAgain, action: 'checkAgain' } };
    case 'otherWindowsUser':
    case 'newerHistory':
    case 'waitingToTidy':
      return {};
  }
}

/** The engine's own step for a look-only version (which folder, what to do), when it has one. */
export function recoveryStep(card: VersionCard): string | undefined {
  const step = card.kind === 'lookOnly' ? card.recoveryStep : undefined;
  return step?.trim() || undefined;
}

/** The version card: one sentence, at most one main button, and a quieter one (FLOW 7.2). */
export function cardView(card: VersionCard, ctx: CardContext): CardView {
  switch (card.kind) {
    case 'linked':
      // After "Unlink all" the core may still say `linked` with no other account linked: the card
      // is never rosier than its rows, so it says plainly that none is, and offers to link them.
      if (ctx.linkedOthers === 0)
        return { tone: 'idle', sentence: t.noneLinkedTo(ctx.mainName), primary: { label: t.linkAccounts, action: 'linkAll' } };
      // Only the linked others count, never the main (IMPROVEMENTS 1.4).
      return {
        tone: 'linked',
        sentence: t.linkedTo(ctx.linkedOthers ?? Math.max(0, card.count - 1), ctx.mainName),
        meta: ctx.checked ?? t.checkedJustNow,
        checkAgain: true,
      };
    case 'patchUnlinked': {
      const names = card.accountIds.map(ctx.nameOf);
      return {
        tone: 'problem',
        sentence: t.patchUnlinked(card.count),
        meta: names.length ? t.stakeUnlinked(joinList(names), names.length > 1) : undefined,
        does: t.fixDoes(card.count),
        primary: { label: t.fixNow, action: 'repair' },
      };
    }
    case 'smallFix': {
      const names = card.accountIds.map(ctx.nameOf);
      return {
        tone: 'problem',
        sentence: t.smallFix(card.count),
        meta: names.length ? t.smallFixStake(joinList(names)) : undefined,
        does: t.fixDoes(card.count),
        primary: { label: t.fixNow, action: 'repair' },
      };
    }
    case 'mainChanged':
      return {
        tone: 'attention',
        sentence: t.mainChanged(thingsText(card.things)),
        does: t.updateDoes(thingsText(card.things), card.count),
        primary: { label: t.updateN(card.count), action: 'update' },
      };
    case 'newAccount':
      return {
        tone: 'attention',
        sentence: t.newAccount(ctx.nameOf(card.accountId)),
        secondary: { label: t.notNow, action: 'notNow' },
        primary: { label: t.linkIt, action: 'linkNew' },
      };
    case 'notLinked':
      // The core says `notLinked` when the main is set and no other account is linked: the same
      // words the rows give (they decide), so the card and the list never disagree.
      if (ctx.linkedOthers === 0)
        return { tone: 'idle', sentence: t.noneLinkedTo(ctx.mainName), primary: { label: t.linkAccounts, action: 'linkAll' } };
      return { tone: 'attention', sentence: t.someNotLinked(card.count), primary: { label: t.linkN(card.count), action: 'linkRest' } };
    case 'notSetUp':
      return {
        // Amber only when the user should act: not for a test version or one put off (IMPROVEMENTS 1.11).
        tone: ctx.playedAccountCount >= 2 && !ctx.quiet ? 'attention' : 'idle',
        sentence: t.notLinkedYet,
        primary: { label: t.linkAccounts, action: 'pickMain' },
      };
    case 'settingsReset':
      return { tone: 'attention', sentence: t.settingsReset(ctx.versionLabel), primary: { label: t.linkAgain, action: 'pickMain' } };
    case 'neverPlayed':
      return { tone: 'idle', sentence: t.neverPlayed() };
    case 'onlyOneAccount':
      return { tone: 'idle', sentence: t.onlyOneHome(ctx.versionLabel) };
    case 'accountQuestion': {
      const name = ctx.nameOf(card.accountId);
      switch (card.question) {
        case 'linkBroke':
          return { tone: 'problem', sentence: t.linkBrokeCard(name), meta: t.stakeBroke(name), primary: { label: t.fixNow, action: 'repair' } };
        case 'playedWhileUnlinked':
          return {
            tone: 'problem',
            sentence: t.playedWhileUnlinkedCard(name),
            meta: t.playedWhileUnlinkedStake(name),
            secondary: { label: t.notNow, action: 'notNow' },
            primary: { label: t.fixNow, action: 'repair' },
          };
        case 'unpluggedDrive':
          return {
            tone: 'problem',
            sentence: t.unpluggedDrive(name, card.drive ?? 'E:'),
            meta: t.stakeBroke(name),
            secondary: { label: t.notNow, action: 'notNow' },
            primary: { label: t.linkToMain, action: 'repair' },
          };
        case 'outsideFolder':
          return {
            tone: 'attention',
            sentence: t.outsideFolder(name),
            secondary: { label: t.leaveIt, action: 'notNow' },
            primary: { label: t.manageThis, action: 'manage' },
          };
      }
      break;
    }
    case 'lookOnly': {
      const names = (card.accountIds ?? []).map(ctx.nameOf);
      return {
        tone: lookOnlyTone[card.reason],
        sentence: t.lookOnlyTitle(card.reason, ctx.versionLabel, names),
        detail: t.lookOnlyBody(card.reason, ctx.versionLabel, names, { cloud: card.cloudService, newer: card.linkstoneVersion }) ?? undefined,
        // The engine may send its own precise step (which folder, what to do); it wins over the general how-to.
        how: recoveryStep(card) ?? t.lookOnlyHow(card.reason, ctx.versionLabel, names) ?? undefined,
        ...lookOnlyButtons(card.reason, ctx.versionLabel),
      };
    }
  }
}

/** The card view for a summary, with the context only the summary can give. */
export function summaryCard(
  v: VersionSummary,
  nameOf: (id: string) => string = (id) => id,
  checked?: string,
  extra: Pick<CardContext, 'mainName' | 'linkedOthers'> = {},
): CardView {
  return cardView(v.card, {
    versionLabel: labelOf(v),
    nameOf,
    checked,
    playedAccountCount: v.playedAccountCount,
    quiet: isTestVersion(v.code) || v.firstRunState === 'putOff',
    ...extra,
  });
}
