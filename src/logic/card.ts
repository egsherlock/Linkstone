import type { AccountId, LookOnlyReason, VersionCard, VersionSummary } from '../api/types';
import { labelOf } from './versions';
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
  | 'showFolder';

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
}

export interface CardContext {
  versionLabel: string;
  /** The account's display name (DIRECTION ruling 2). */
  nameOf: (id: AccountId) => string;
  /** "Checked just now", worked out by the caller from the card's time. */
  checked?: string;
  playedAccountCount: number;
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
  otherWindow: 'info',
  otherWindowsUser: 'info',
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

/**
 * The engine's recovery step for a look-only version. The contract's type has no field
 * for it yet; this reads `recoveryStep` when the core sends it, so it shows as soon as
 * the type catches up, and nothing breaks before.
 */
export function recoveryStep(card: VersionCard): string | undefined {
  const step = (card as { recoveryStep?: unknown }).recoveryStep;
  return typeof step === 'string' && step.trim() ? step.trim() : undefined;
}

/** The version card: one sentence, at most one main button, and a quieter one (FLOW 7.2). */
export function cardView(card: VersionCard, ctx: CardContext): CardView {
  switch (card.kind) {
    case 'linked':
      return { tone: 'linked', sentence: t.allLinked(card.count), meta: ctx.checked ?? t.checkedJustNow, checkAgain: true };
    case 'patchUnlinked': {
      const names = card.accountIds.map(ctx.nameOf);
      return {
        tone: 'problem',
        sentence: t.patchUnlinked(card.count),
        meta: names.length ? t.stakeUnlinked(joinList(names), names.length > 1) : undefined,
        primary: { label: t.fixNow, action: 'repair' },
      };
    }
    case 'smallFix': {
      const names = card.accountIds.map(ctx.nameOf);
      return {
        tone: 'problem',
        sentence: t.smallFix(card.count),
        meta: names.length ? t.smallFixStake(joinList(names)) : undefined,
        primary: { label: t.fixNow, action: 'repair' },
      };
    }
    case 'mainChanged':
      return { tone: 'attention', sentence: t.mainChanged(thingsText(card.things)), primary: { label: t.updateN(card.count), action: 'update' } };
    case 'newAccount':
      return {
        tone: 'attention',
        sentence: t.newAccount(ctx.nameOf(card.accountId)),
        secondary: { label: t.notNow, action: 'notNow' },
        primary: { label: t.linkIt, action: 'linkNew' },
      };
    case 'notLinked':
      return { tone: 'attention', sentence: t.someNotLinked(card.count), primary: { label: t.linkN(card.count), action: 'linkRest' } };
    case 'notSetUp':
      return {
        tone: ctx.playedAccountCount >= 2 ? 'attention' : 'idle',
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
export function summaryCard(v: VersionSummary, nameOf: (id: string) => string = (id) => id, checked?: string): CardView {
  return cardView(v.card, { versionLabel: labelOf(v), nameOf, checked, playedAccountCount: v.playedAccountCount });
}
