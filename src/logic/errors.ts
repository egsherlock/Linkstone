import type { UiError } from '../api/types';
import { t } from '../text/en';
import { formatBytes } from './time';

/** The plain-words reason for a failed account or a refused run. */
export function errorText(error: UiError, name: string, verb: 'link' | 'update' | 'fix' | 'change' = 'link', version = 'Retail'): string {
  switch (error.code) {
    case 'fileInUse':
      return error.program ? t.fileInUseKnown(name, error.program, verb) : t.fileInUseUnknown(name, verb);
    case 'accessDenied':
      return t.accessDenied(name);
    case 'programFilesNoPermission':
      return t.programFilesNoPermission;
    case 'ransomwareProtection':
      return `${t.ransomware} ${t.ransomwareHow}`;
    case 'notEnoughSpace':
      return t.notEnoughSpace(error.drive ?? 'C:', formatBytes(error.neededBytes ?? 0), formatBytes(error.freeBytes ?? 0));
    case 'busy':
      return t.busy;
    case 'gameRunning':
      return t.gameRunningRefused(version);
    case 'otherWindow':
      return t.otherWindowRefused;
    case 'notAvailableYet':
      return t.previewOnly;
    case 'notBuiltYet':
      return t.notBuiltYet;
    case 'mainChangedSince':
      return t.mainChangedSince;
    case 'mainNotUsable':
      return t.mainNotUsable;
    case 'newMainNeedsFixing':
      return t.newMainNeedsFixing(name);
    case 'backupMissing':
      return t.backupMissing;
    case 'notUndoable':
      return t.notUndoable;
    case 'lookOnly':
      return t.versionLookOnly(version);
    case 'destinationInsideGame':
      return t.backupInsideGame;
    case 'destinationNotUsable':
      return t.backupDestination(error.detail);
    case 'nothingToBackUp':
      return t.nothingToBackUp(version, error.detail);
    default:
      return t.unknownError(name, verb);
  }
}

/** Errors that "Try again" cannot fix; the screen offers "Copy report" instead. */
export const needsReport = (error: UiError) => error.code === 'accessDenied' || error.code === 'programFilesNoPermission';
