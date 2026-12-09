import { useState } from 'react';
import type { BackupResult, UiError } from '../api/types';
import { useApp } from '../state/app';
import { toUiError } from './failure';

type Progress = { filesDone: number; filesTotal: number; bytesDone: number; bytesTotal: number };

/**
 * "Back up everything now": the extra copy of everything for people who want one. The core
 * opens the folder picker itself; a cancelled picker returns no path and nothing is said.
 * While it runs: one compact line with a thin bar, the counts, and Cancel. After: where it
 * went and how many files, or that it stopped before the end. Refusals in plain words.
 * Works in the look-only build too (it never writes under a game folder).
 */
export function useBackup(versionId: string, onFinished?: () => void) {
  const { backend } = useApp();
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [result, setResult] = useState<BackupResult | null>(null);
  const [error, setError] = useState<UiError | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const start = async () => {
    setRunning(true);
    setProgress(null);
    setResult(null);
    setError(null);
    setCancelling(false);
    try {
      const r = await backend.backupEverything({ versionId }, (e) => {
        if (e.kind === 'backupProgress') setProgress({ filesDone: e.filesDone, filesTotal: e.filesTotal, bytesDone: e.bytesDone, bytesTotal: e.bytesTotal });
      });
      if (r.path) setResult(r);
      onFinished?.();
    } catch (e) {
      setError(toUiError(e));
    } finally {
      setRunning(false);
    }
  };
  const cancel = () => {
    setCancelling(true);
    void backend.cancelBackup().catch(() => undefined);
  };
  return { running, progress, result, error, cancelling, start, cancel, clearError: () => setError(null), clear: () => setResult(null) };
}

export type BackupState = ReturnType<typeof useBackup>;

