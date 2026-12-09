import type { Blocker } from '../api/types';
import { t } from '../text/en';

/** The one line a review says for something that stops a version being linked now (null: said elsewhere). */
export const blockerLine = (b: Blocker, version: string): string | null => {
  switch (b.kind) {
    case 'gameRunning':
      return t.gameOpenLine(version);
    case 'battleNetUpdating':
      return t.battleNetLine(version);
    case 'unsupportedDrive':
      return t.lookOnly('unsupportedDrive', version, [], {});
    case 'cloudFolder':
      return t.lookOnly('cloudFolder', version, [], {});
    case 'movedByAnotherTool':
    case 'restorePointsMoved':
    case 'otherWindowsUser':
    case 'otherWindow':
      return t.lookOnly(b.kind, version, [], {});
    case 'notEnoughSpace':
      return null;
  }
};
