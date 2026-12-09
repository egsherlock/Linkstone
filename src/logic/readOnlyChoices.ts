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

/** The read-only answers, as one comparable value: a plan built for other answers is never the one pressed against. */
export const roKey = (list: ReadOnlyFile[]) =>
  list
    .map((r) => `${r.accountId}/${r.thing}`)
    .sort()
    .join('|');
