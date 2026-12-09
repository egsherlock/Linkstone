import type { AccountId, VersionCard } from '../api/types';
import { joinList, t } from '../text/en';
import { thingsText } from './loses';

export type CardAction = 'repair' | 'update' | 'shareNew' | 'notNow' | 'setUp' | 'shareRest' | 'copyReport';
export type CardTone = 'ok' | 'attention' | 'problem' | 'idle';

export interface CardView {
  tone: CardTone;
  sentence: string;
  /** Small line under the sentence: "Checked just now", or what a fix puts at stake. */
  meta?: string;
  /** At most one main button. */
  primary?: { label: string; action: CardAction };
  /** A quieter second choice ("Not now", "Leave it"). */
  secondary?: { label: string; action: CardAction };
}

export interface CardContext {
  versionLabel: string;
  /** Display name for an account: nickname, else licence name. */
  nameOf: (id: AccountId) => string;
  checked?: string;
}

/** The version card's one sentence and at most one button, per state. */
export function cardView(card: VersionCard, ctx: CardContext): CardView {
  switch (card.kind) {
    case 'upToDate':
      return { tone: 'ok', sentence: t.allUpToDate(card.count), meta: ctx.checked ?? t.checkedJustNow };
    case 'patchUndidSharing': {
      const names = card.accountIds.map(ctx.nameOf);
      return {
        tone: 'problem',
        sentence: t.patchUndid(card.count),
        meta: names.length ? t.stakeUndid(joinList(names), names.length > 1) : undefined,
        primary: { label: t.fixNow, action: 'repair' },
      };
    }
    case 'smallFix':
      return { tone: 'attention', sentence: t.smallFix(card.count), primary: { label: t.fixNow, action: 'repair' } };
    case 'mainChanged':
      return {
        tone: 'attention',
        sentence: t.mainChanged(thingsText(card.things)),
        primary: { label: t.updateN(card.count), action: 'update' },
      };
    case 'newLicence':
      return {
        tone: 'attention',
        sentence: t.newLicence,
        primary: { label: t.share, action: 'shareNew' },
        secondary: { label: t.notNow, action: 'notNow' },
      };
    case 'notShared':
      return { tone: 'attention', sentence: t.notSharedYet(card.count), primary: { label: t.share, action: 'shareRest' } };
    case 'notSetUp':
      return { tone: 'idle', sentence: t.notSetUp, primary: { label: t.setUp, action: 'setUp' } };
    case 'settingsReset':
      return { tone: 'attention', sentence: t.settingsReset(ctx.versionLabel), primary: { label: t.setUp, action: 'setUp' } };
    case 'neverPlayed':
      return { tone: 'idle', sentence: t.neverPlayed() };
    case 'onlyOneAccount':
      return { tone: 'idle', sentence: t.onlyOneAccount(ctx.versionLabel) };
    case 'accountQuestion': {
      const name = ctx.nameOf(card.accountId);
      switch (card.question) {
        case 'sharingBroke':
          return { tone: 'problem', sentence: t.sharingBroke(name), primary: { label: t.fixNow, action: 'repair' } };
        case 'playedWhileOff':
          return {
            tone: 'problem',
            sentence: t.playedWhileOff(name),
            primary: { label: t.fixNow, action: 'repair' },
            secondary: { label: t.notNow, action: 'notNow' },
          };
        case 'unpluggedDrive':
          return {
            tone: 'problem',
            sentence: t.unpluggedDrive(name, card.drive ?? 'E:'),
            primary: { label: t.shareYourMains, action: 'repair' },
            secondary: { label: t.notNow, action: 'notNow' },
          };
        case 'outsideFolder':
          return {
            tone: 'attention',
            sentence: t.outsideFolder(name),
            primary: { label: t.shareYourMains, action: 'repair' },
            secondary: { label: t.leaveIt, action: 'notNow' },
          };
      }
      break;
    }
    case 'lookOnly': {
      const withReport = card.reason === 'historyDamaged' || card.reason === 'programFilesNoPermission';
      return {
        tone: 'problem',
        sentence: t.lookOnly(card.reason, ctx.versionLabel, (card.accountIds ?? []).map(ctx.nameOf)),
        secondary: withReport ? { label: t.copyReport, action: 'copyReport' } : undefined,
      };
    }
  }
}
