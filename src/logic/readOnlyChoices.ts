import type { ReadOnlyFile } from '../api/types';

/**
 * The read-only files the user chose to replace, per version, for this session: a review opened
 * again keeps them, so nothing asks twice. Nothing listed leaves every read-only file alone.
 */
const choices = new Map<string, ReadOnlyFile[]>();

export const readOnlyChoices = {
  get: (versionId: string): ReadOnlyFile[] => choices.get(versionId) ?? [],
  set: (versionId: string, list: ReadOnlyFile[]) => void choices.set(versionId, list),
  /** Tests: a fresh session. */
  clear: () => choices.clear(),
};
