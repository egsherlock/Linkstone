import { useCallback, useState } from 'react';
import type { UiError } from '../api/types';
import { toUiError } from './failure';

/**
 * Saving a preference, one way everywhere it is changed (Settings, "Choose what to copy", the
 * rail's old installs): a rejection is kept to be shown once, in plain words, where it was saved.
 */
export function useSavePreference() {
  const [error, setError] = useState<UiError | null>(null);
  const save = useCallback(async (fn: () => Promise<unknown>) => {
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(toUiError(e));
    }
  }, []);
  return { save, error, setError };
}
