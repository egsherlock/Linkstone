// Data shapes shared with the Rust core. They mirror the command surface in
// docs/ARCHITECTURE.md section 6.4; when ts-rs bindings exist in src/bindings/,
// these become re-exports of the generated types.

export type VersionId = string;
export type AccountId = string;
export type HistoryId = string;
export type PlanId = string;

/** Battle.net product codes for World of Warcraft (docs/RESEARCH.md). */
export type VersionCode =
  | 'wow'
  | 'wowt'
  | 'wowxptr'
  | 'wow_beta'
  | 'wow_alpha'
  | 'wow_classic'
  | 'wow_classic_ptr'
  | 'wow_classic_era'
  | 'wow_classic_era_ptr'
  | 'wow_anniversary'
  | 'wowf'
  | 'wow_classic_beta'
  | 'wow_classic_titan';

/** The six things that can be shared from the main account. */
export type ShareThing = 'addonSettings' | 'keybinds' | 'macros' | 'hudLayout' | 'gameSettings' | 'chatWindows';

export type ShareSet = Record<ShareThing, boolean>;

/** One status per account; the worst one wins. */
export type AccountStatus = 'main' | 'upToDate' | 'needsUpdate' | 'needsFixing' | 'notIncluded';

/**
 * Conditions the core found on an account; the UI rolls them up into one
 * status. `notShared`: included but never shared (a new licence, or a run that
 * failed for it). `changed`: the main's copied files changed since.
 * `broken`: sharing needs fixing (the reason says why).
 */
export type AccountCondition = 'notShared' | 'changed' | 'broken';

/** Why an account is Not included or Needs fixing (DESIGN "Statuses"). */
export type StatusReason =
  // Not included
  | 'turnedOff'
  | 'differentLogin'
  | 'notPlayedForAYear'
  | 'setUpByAnotherTool'
  | 'managedByAnotherProgram'
  | 'unsupportedFolderSetting'
  // Needs fixing
  | 'sharingBroke'
  | 'gameUpdateUndid'
  | 'playedWhileOff'
  | 'staleCopy'
  | 'sharesThroughAnother';

/** Battle.net login group: the one holding the main, another one, or an old login-name folder. */
export type LoginGroup = { kind: 'yours' } | { kind: 'other'; n: number } | { kind: 'legacy' };

/** Extra lines about an account, shown in Details or on its row. */
export type AccountNote = 'copiesKeepChangingBack' | 'ownAddonSettings';

export interface AccountView {
  id: AccountId;
  /** Folder name, shown small and muted. */
  folder: string;
  /** The in-game licence name, e.g. "WoW2". */
  licenceName: string;
  /** Top characters, most played first (at most three). */
  characters: string[];
  characterCount: number;
  realm: string | null;
  /** ISO timestamp, or null when never played. */
  lastPlayed: string | null;
  nickname: string | null;
  isMain: boolean;
  include: boolean;
  conditions: AccountCondition[];
  reason: StatusReason | null;
  group: LoginGroup;
  /** Things this account holds of its own that sharing would replace. */
  ownThings: ShareThing[];
  /** Things currently shared with this account from the main. */
  shared: ShareThing[];
  notes: AccountNote[];
}

/** Why a version can only be looked at (DESIGN "Home", look only). */
export type LookOnlyReason =
  | 'safeMode'
  | 'otherWindowsUser'
  | 'movedByAnotherTool'
  | 'restorePointsMoved'
  | 'otherWindow'
  | 'historyDamaged'
  | 'newerHistory'
  | 'programFilesNoPermission'
  | 'mainKeptOutside'
  | 'mainFolderMissing'
  | 'twoMains'
  | 'unsupportedDrive'
  | 'cloudFolder';

/** A single sentence with its own buttons, for one account (DESIGN "Messages"). */
export type AccountQuestion =
  | 'sharingBroke'
  | 'playedWhileOff'
  | 'unpluggedDrive'
  | 'outsideFolder';

/** The single sentence on the home screen's version card. */
export type VersionCard =
  | { kind: 'upToDate'; count: number; checkedAt: string }
  | { kind: 'patchUndidSharing'; count: number; accountIds: AccountId[] }
  | { kind: 'smallFix'; count: number }
  | { kind: 'mainChanged'; things: ShareThing[]; count: number }
  | { kind: 'newLicence'; accountId: AccountId }
  | { kind: 'notShared'; count: number }
  | { kind: 'notSetUp' }
  | { kind: 'settingsReset' }
  | { kind: 'neverPlayed' }
  | { kind: 'onlyOneAccount' }
  | { kind: 'accountQuestion'; question: AccountQuestion; accountId: AccountId; drive?: string }
  | { kind: 'lookOnly'; reason: LookOnlyReason; accountIds?: AccountId[] };

export interface VersionSummary {
  id: VersionId;
  code: VersionCode;
  /** Installed, but Battle.net no longer manages it. Hidden unless the user asks. */
  oldInstall: boolean;
  card: VersionCard;
  /** Every account's status, so the left rail can show the worst one. */
  statuses: AccountStatus[];
}

export interface ScanResult {
  versions: VersionSummary[];
  hiddenOldInstalls: number;
  notFound: boolean;
}

export interface VersionDetail {
  version: VersionSummary;
  main: AccountId | null;
  accounts: AccountView[];
  card: VersionCard;
  /** Drive letter (or Mac volume) holding this version, for space messages. */
  drive: string;
}

export type MainWarning = 'noCharacters' | 'littleAddonData' | 'othersShareAnother';

export interface MainProposal {
  accountId: AccountId;
  reason: 'alreadyShared' | 'mostPlayed';
  warning?: MainWarning;
  /** With `othersShareAnother`: the account the user may prefer instead. */
  alternative?: AccountId;
}

export type PlanKind = 'share' | 'repair' | 'update' | 'changeMain' | 'stopSharing';

/** Lines shown on a review row before anything changes. */
export type PlanNote =
  | { kind: 'alreadyShared' }
  | { kind: 'differentLogin' }
  | { kind: 'strayFile' }
  | { kind: 'changedMoreRecently'; thing: ShareThing }
  | { kind: 'readOnly'; thing: ShareThing }
  | { kind: 'ownAddonSettings' };

export interface AccountPlan {
  accountId: AccountId;
  include: boolean;
  /** What this account will lose; empty means "Nothing to replace". */
  loses: ShareThing[];
  notes: PlanNote[];
}

/** What the user must answer before a plan can run. */
export type PlanQuestion =
  | { kind: 'whichSettingsWin'; newMain: AccountId }
  | { kind: 'replaceReadOnly'; accountId: AccountId; thing: ShareThing };

export type Blocker =
  | { kind: 'gameRunning' }
  | { kind: 'battleNetUpdating' }
  | { kind: 'unsupportedDrive' }
  | { kind: 'cloudFolder' }
  | { kind: 'movedByAnotherTool' }
  | { kind: 'restorePointsMoved' }
  | { kind: 'otherWindowsUser' }
  | { kind: 'otherWindow' }
  | { kind: 'notEnoughSpace'; drive: string; neededBytes: number; freeBytes: number };

export interface Plan {
  planId: PlanId;
  versionId: VersionId;
  kind: PlanKind;
  accounts: AccountPlan[];
  questions: PlanQuestion[];
  blockers: Blocker[];
  /** With changeMain: the account that becomes the main. */
  newMain?: AccountId;
}

export type ErrorCode =
  | 'fileInUse'
  | 'accessDenied'
  | 'programFilesNoPermission'
  | 'ransomwareProtection'
  | 'notEnoughSpace'
  | 'gameRunning'
  | 'otherWindow'
  | 'busy'
  | 'unknown';

export interface UiError {
  code: ErrorCode;
  /** With fileInUse: the program holding the file, when known ("CurseForge"). */
  program?: string;
  /** With notEnoughSpace: the drive. */
  drive?: string;
  /** Technical detail, shown only inside "Copy report". */
  detail?: string;
}

export type AccountStep = 'waiting' | 'savingBackup' | 'sharing' | 'puttingBack' | 'checking';

export type ProgressEvent =
  | { kind: 'started'; totalAccounts: number }
  | { kind: 'accountStep'; accountId: AccountId; step: AccountStep }
  | { kind: 'accountDone'; accountId: AccountId }
  | { kind: 'accountFailed'; accountId: AccountId; error: UiError; rolledBack: boolean }
  | { kind: 'blockedByGame'; versionId: VersionId }
  | { kind: 'blockedByBattleNet'; versionId: VersionId }
  | { kind: 'finished'; done: number; failed: number };

/** One-line notes on the finished screen (DESIGN "Messages", finished). */
export type FinishNote =
  | { kind: 'mainHasNoMacros' }
  | { kind: 'mainFileEmpty'; thing: ShareThing }
  | { kind: 'characterKeybinds'; count: number }
  | { kind: 'keybindsBroughtBack'; accountId: AccountId };

export interface ApplyResult {
  historyId: HistoryId | null;
  done: number;
  failed: { accountId: AccountId; error: UiError }[];
  /** Set when the whole run was refused before any account changed. */
  refused?: UiError;
  notes: FinishNote[];
}

export type HistoryKind = 'share' | 'repair' | 'update' | 'changeMain' | 'stopSharing' | 'backup' | 'bringBack';

export type BackupState = { kind: 'ok' } | { kind: 'missing' } | { kind: 'partial'; have: number; total: number };

export interface HistoryEntry {
  id: HistoryId;
  versionId: VersionId;
  when: string;
  kind: HistoryKind;
  /** Accounts changed by this entry. */
  count: number;
  things: ShareThing[];
  undoable: boolean;
  backup: BackupState;
  restorePointBytes: number;
}

export interface HistoryResult {
  entries: HistoryEntry[];
  /** Backups found that another tool made; listed, never touched. */
  olderBackups: number;
}

export type AccountNow = 'sharesMain' | 'ownSettings' | 'notShared';

export interface UndoPreview {
  /** Accounts whose earlier setup comes back. */
  comesBack: AccountId[];
  /** Accounts whose current state is kept as a copy first. */
  keptCopyOf: AccountId[];
  /** What each of those accounts has now. */
  perAccountNow: { accountId: AccountId; now: AccountNow }[];
}

export interface Settings {
  share: ShareSet;
  showHiddenVersions: boolean;
  includeOldAccounts: boolean;
  tellMeAfterUpdate: boolean;
  /** The once-only offer on the finished screen has been shown. */
  updateNoticeOffered: boolean;
  shareAddonsWithTestRealm: boolean;
}

export interface AppInfo {
  version: string;
  platform: 'windows' | 'macos';
  webviewVersion: string | null;
  /** Started from inside a zip file: the app only says to unzip it first. */
  runFromZip: boolean;
  /** Preferences could not be saved; everything else works. */
  preferencesReadOnly: boolean;
}

export interface RecoveryItem {
  versionId: VersionId;
  accountId: AccountId;
}

export interface RecoveryReport {
  finished: RecoveryItem[];
  rolledBack: RecoveryItem[];
  /** Versions whose game was open, so tidying up waits for it to close. */
  waitingForGame: VersionId[];
  needsAttention: string[];
  safeMode: VersionId[];
}

export type PickFolderResult = { path?: string; result: 'root' | 'notWow' | 'cancelled' };
