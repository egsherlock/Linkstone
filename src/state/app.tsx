import { createContext, useContext } from 'react';
import type { Backend } from '../api/backend';
import type { AppInfo, ScanResult, Settings } from '../api/types';

export interface AppCtx {
  backend: Backend;
  info: AppInfo;
  settings: Settings;
  setSettings: (s: Settings) => Promise<void>;
  scan: ScanResult;
  refreshScan: () => Promise<ScanResult>;
  /** "Now" for relative dates; fixed in tests. */
  now: () => Date;
}

export const AppContext = createContext<AppCtx | null>(null);

export function useApp(): AppCtx {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error('useApp outside AppContext');
  return ctx;
}

/** The backend alone, available from the first frame (before the scan), for "Copy report" on a failed start. */
export const BackendContext = createContext<Backend | null>(null);

export function useBackend(): Backend {
  const b = useContext(BackendContext);
  if (!b) throw new Error('useBackend outside BackendContext');
  return b;
}
