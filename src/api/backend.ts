import type {
  AccountId,
  AppInfo,
  ApplyResult,
  Blocker,
  HistoryId,
  HistoryResult,
  MainProposal,
  MainWarning,
  PickFolderResult,
  Plan,
  PlanId,
  PlanKind,
  ProgressEvent,
  RecoveryReport,
  ScanResult,
  Settings,
  ShareSet,
  UndoPreview,
  VersionDetail,
  VersionId,
} from './types';

export type OnProgress = (event: ProgressEvent) => void;

export interface BuildPlanRequest {
  versionId: VersionId;
  kind: PlanKind;
  include: AccountId[];
  share: ShareSet;
  newMain?: AccountId;
  /** With changeMain: whose addon settings everyone uses. */
  winner?: 'current' | 'newMainsOwn';
  /** Read-only files the user chose to skip rather than replace. */
  skipReadOnly?: AccountId[];
}

/** One method per Rust command (docs/ARCHITECTURE.md 6.4). */
export interface Backend {
  appInfo(): Promise<AppInfo>;
  recoverPending(): Promise<RecoveryReport>;
  scan(req: { force: boolean }): Promise<ScanResult>;
  versionDetail(req: { versionId: VersionId }): Promise<VersionDetail>;
  proposeMain(req: { versionId: VersionId }): Promise<MainProposal>;
  /** The warning for a main the user picked by hand (not in ARCHITECTURE 6.4 yet). */
  checkMain(req: { versionId: VersionId; accountId: AccountId }): Promise<MainWarning | null>;
  setMain(req: { versionId: VersionId; accountId: AccountId; acceptWarning: boolean }): Promise<void>;
  buildPlan(req: BuildPlanRequest): Promise<Plan>;
  blockers(req: { versionId: VersionId }): Promise<Blocker[]>;
  applyPlan(req: { planId: PlanId }, onProgress: OnProgress): Promise<ApplyResult>;
  history(req: { versionId?: VersionId }): Promise<HistoryResult>;
  previewUndo(req: { historyId: HistoryId }): Promise<UndoPreview>;
  undo(
    req: { historyId: HistoryId; accounts?: AccountId[]; acceptPartial: boolean },
    onProgress: OnProgress,
  ): Promise<ApplyResult>;
  backupEverything(req: { versionId: VersionId }, onProgress: OnProgress): Promise<{ path?: string; bytes: number }>;
  getSettings(): Promise<Settings>;
  setSettings(settings: Settings): Promise<Settings>;
  setAccountPrefs(req: {
    versionId: VersionId;
    accountId: AccountId;
    nickname?: string | null;
    include?: boolean;
  }): Promise<void>;
  pickFolder(): Promise<PickFolderResult>;
  openRestorePoint(req: { restorePointId: string }): Promise<void>;
  copyReport(): Promise<string>;
  setUpdateNotice(req: { on: boolean }): Promise<void>;
  /** "Not now" or "Leave it" on an account question (not in ARCHITECTURE 6.4 yet). */
  dismissQuestion(req: { versionId: VersionId }): Promise<void>;
}

/** True inside the Tauri window, false in a normal browser. */
export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}
