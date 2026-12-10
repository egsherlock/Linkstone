import type { SystemPage } from '../bindings/SystemPage';
import type {
  AccountId,
  BuildPlanRequest,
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
  BackupResult,
  PartialCounts,
  BackupsOverview,
  BackUpNowResult,
  BackupSettingsChange,
  BackupFolderChange,
} from './types';

export type OnProgress = (event: ProgressEvent) => void;

/** `build_plan`'s request (./types: the generated shape with the `unlink` plan kind added). */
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
  /** `accounts`: bring back only these accounts from that entry; absent means all. */
  previewUndo(req: { historyId: HistoryId; accounts?: AccountId[] }): Promise<UndoPreview>;
  /** Answers name what they answer: the counts shown, the accounts said yes for. */
  undo(
    req: { historyId: HistoryId; acceptPartial?: PartialCounts | PartialCounts[]; accounts?: AccountId[]; acceptChangedLinks?: AccountId[] },
    onProgress: OnProgress,
  ): Promise<ApplyResult>;
  /** Opens the folder picker itself; a cancelled picker returns no `path`. Progress as `backupProgress`. */
  backupEverything(req: { versionId: VersionId }, onProgress: OnProgress): Promise<BackupResult>;
  /** Stops a backup in progress between files; the result then says `cancelled` and `unfinished`. */
  cancelBackup(): Promise<void>;
  getSettings(): Promise<Settings>;
  setSettings(settings: Settings): Promise<Settings>;
  setAccountPrefs(req: { versionId: VersionId; accountId: AccountId; nickname?: string | null; include?: boolean }): Promise<void>;
  pickFolder(): Promise<PickFolderResult>;
  /** "Show in File Explorer" for a History line's backup. */
  openRestorePoint(req: { historyId: HistoryId }): Promise<void>;
  /** "Show the Retail folder", and the older backups another tool made. */
  revealVersionFolder(req: { versionId: VersionId }): Promise<void>;
  /** "Show in File Explorer" for one place that needs a person to look (`Attention.id`). */
  revealAttention(req: { versionId: VersionId; attentionId: string }): Promise<void>;
  /**
   * The system's own settings page for a refusal: "Open Windows Security" (`ransomwareProtection`,
   * Windows only) or "Open System Settings" at Privacy & Security, Files and Folders
   * (`filesAndFolders`, macOS only). Linux has no such page and no button.
   */
  openSystemSettings(req: { page: SystemPage }): Promise<void>;
  copyReport(): Promise<string>;
  setUpdateNotice(req: { on: boolean }): Promise<void>;
  /** "Not now" or "Leave it" on an account question. */
  dismissQuestion(req: { versionId: VersionId }): Promise<void>;
  /** "Got it" on the one-time "found your accounts already linked" note. */
  dismissFoundLinked(req: { versionId: VersionId }): Promise<void>;
  /**
   * "Hide" or "Show" on a version in the list; scan again afterwards to redraw it. Hiding the last
   * version still shown is refused: `unknown`, `detail` starting `lastVersionShown`.
   */
  setVersionHidden(req: { versionId: VersionId; hidden: boolean }): Promise<void>;
  /**
   * "Remove from list" on an old install, and "Put back" in Settings; scan again afterwards.
   * Removing is refused (`unknown`) for a version that is not an old install (`detail` starting
   * `notAnOldInstall`) and for the last version still shown (`lastVersionShown`). Putting back
   * always works.
   */
  setVersionRemoved(req: { versionId: VersionId; removed: boolean }): Promise<void>;
  /**
   * The window event `linkstone://close-held` (CONTRACT "Events"): a close was held because a
   * change is running; the app closes by itself when it ends. Returns the unsubscribe.
   */
  onCloseHeld(listener: (payload: { closesWhenDone: boolean }) => void): () => void;
  /** The Backups page: settings, the backup folder, the sets made. */
  backupsOverview(): Promise<BackupsOverview>;
  /** Backs up these versions (absent: every version not hidden, old installs included) into the backup folder, no picker. Progress as `backupProgress` with `versionId`; `cancelBackup` stops it. */
  backUpNow(req: { versionIds?: VersionId[] }, onProgress: OnProgress): Promise<BackUpNowResult>;
  /** Stores the four values and returns the page. */
  setBackupSettings(settings: BackupSettingsChange): Promise<BackupsOverview>;
  /** Opens the folder picker itself; checks and stores the folder. A cancelled picker returns `changed: false`. */
  changeBackupFolder(): Promise<BackupFolderChange>;
  /** "Show in File Explorer" for the backup folder (one backup: `openRestorePoint` with its id). */
  revealBackupFolder(): Promise<void>;
}

/** True inside the Tauri window, false in a normal browser. */
export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}
