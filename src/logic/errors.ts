import type { UiError } from '../api/types';
import { t } from '../text/en';

/** The plain-words reason for a failed account or a refused run (DESIGN "Messages"). */
export function errorText(error: UiError, name: string): string {
  switch (error.code) {
    case 'fileInUse':
      return error.program ? t.fileInUseKnown(name, error.program) : t.fileInUseUnknown;
    case 'accessDenied':
      return t.accessDenied(name);
    case 'programFilesNoPermission':
      return t.programFilesNoPermission;
    case 'ransomwareProtection':
      return t.ransomware;
    case 'notEnoughSpace':
      return t.notEnoughSpace(error.drive ?? 'C:');
    case 'busy':
      return t.busy;
    default:
      return t.unknownError(name);
  }
}
