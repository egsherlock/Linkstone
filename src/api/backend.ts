import type { BuildPlanRequest } from '../bindings/BuildPlanRequest';
import type {
  AccountId,
  AppInfo,
  ApplyResult,
  Blocker,
  Character,
  HistoryId,
  HistoryResult,
  MainProposal,
  PickFolderResult,
  Plan,
  PlanId,
  ProgressEvent,
  RecoveryReport,
  ScanResult,
  Settings,
  UndoPreview,
  VersionDetail,
  VersionId,
} from './types';

export type OnProgress = (event: ProgressEvent) => void;

/** `build_plan`'s request, generated from the Rust type like every shape in ./types. */
export type { BuildPlanRequest };

/** One method per Rust command. Names and shapes: src/api/CONTRACT.md. */
export interface Backend {
  appInfo(): Promise<AppInfo>;
  recoverPending(): Promise<RecoveryReport>;
  scan(req: { force: boolean }): Promise<ScanResult>;
  versionDetail(req: { versionId: VersionId }): Promise<VersionDetail>;
  /** Every character of one account, newest first, for the Details panel. */
  listCharacters(req: { versionId: VersionId; accountId: AccountId }): Promise<Character[]>;
  proposeMain(req: { versionId: VersionId }): Promise<MainProposal>;
  setMain(req: { versionId: VersionId; accountId: AccountId; acceptWarning: boolean }): Promise<void>;
  /** "Do this later" on the pick screen. */
  putOffFirstRun(req: { versionId: VersionId }): Promise<void>;
  buildPlan(req: BuildPlanRequest): Promise<Plan>;
  blockers(req: { versionId: VersionId }): Promise<Blocker[]>;
  applyPlan(req: { planId: PlanId }, onProgress: OnProgress): Promise<ApplyResult>;
  /** Cancel a run that is still waiting for the game, before any account changed. */
  cancelWaiting(req: { planId: PlanId }): Promise<void>;
  history(req: { versionId?: VersionId }): Promise<HistoryResult>;
  previewUndo(req: { historyId: HistoryId }): Promise<UndoPreview>;
  undo(req: { historyId: HistoryId; acceptPartial: boolean }, onProgress: OnProgress): Promise<ApplyResult>;
  backupEverything(req: { versionId: VersionId }, onProgress: OnProgress): Promise<{ path?: string; bytes: number }>;
  getSettings(): Promise<Settings>;
  setSettings(settings: Settings): Promise<Settings>;
  setAccountPrefs(req: { versionId: VersionId; accountId: AccountId; nickname?: string | null; include?: boolean }): Promise<void>;
  pickFolder(): Promise<PickFolderResult>;
  /** "Show in File Explorer" for a History line's backup. */
  openRestorePoint(req: { historyId: HistoryId }): Promise<void>;
  /** "Show the Retail folder", and the older backups another tool made. */
  revealVersionFolder(req: { versionId: VersionId }): Promise<void>;
  /** "Open Windows Security" from the ransomware refusal. */
  openSystemSettings(req: { page: 'ransomwareProtection' }): Promise<void>;
  copyReport(): Promise<string>;
  setUpdateNotice(req: { on: boolean }): Promise<void>;
  /** "Not now" or "Leave it" on an account question. */
  dismissQuestion(req: { versionId: VersionId }): Promise<void>;
  /** "Got it" on the one-time "found your accounts already linked" note. */
  dismissFoundLinked(req: { versionId: VersionId }): Promise<void>;
}

/** True inside the Tauri window, false in a normal browser. */
export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}
