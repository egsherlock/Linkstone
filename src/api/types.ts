// Data shapes shared with the Rust core. The full contract, one table per
// command and type, is in src/api/CONTRACT.md; keep the two in step. When ts-rs
// bindings exist in src/bindings/, these become re-exports of the generated types.

export type VersionId = string;
export type AccountId = string;
export type CharacterId = string;
export type HistoryId = string;
export type PlanId = string;
/** ISO 8601 time with offset. */
export type Time = string;

/** Battle.net product codes for World of Warcraft (docs/RESEARCH.md). */
export type VersionCode =
  | 'wow'
  | 'wowt'
  | 'wowxptr'
  | 'wow_beta'
  | 'wowdev'
  | 'wow_classic'
  | 'wow_classic_ptr'
  | 'wow_classic_era'
  | 'wow_classic_era_ptr'
  | 'wow_anniversary'
  | 'wowf'
  | 'wow_classic_beta'
  | 'wow_classic_titan';

/** The six things a linked account can use from the main. */
export type LinkThing = 'addonSettings' | 'keybinds' | 'macros' | 'hudLayout' | 'gameSettings' | 'chatWindows';

export type LinkSet = Record<LinkThing, boolean>;

// ---------------------------------------------------------------- characters

export type Playstyle = 'pve' | 'pvp' | 'rp' | 'rppvp' | 'hardcore';

/** Where a character lives: a realm (Retail, Classic family) or a playstyle (Forever). */
export type Place = { kind: 'realm'; name: string } | { kind: 'playstyle'; value: Playstyle };

/**
 * When a character was last played on this PC (docs/CHARACTERS.md 2.3):
 * a time; "not on this PC" (the folder exists but the game never wrote logout
 * files there); or "unknown" (times reset in bulk, or in the future).
 */
export type LastPlayed = { kind: 'at'; when: Time } | { kind: 'notOnThisPc' } | { kind: 'unknown' };

export interface Character {
  id: CharacterId;
  /** Display form. Forever's "First-Surname" folders come with a space. */
  name: string;
  /** Null when nothing is known; never the raw Forever folder number. */
  place: Place | null;
  lastPlayed: LastPlayed;
  /**
   * Best guess that the character is still on the game's own list (its folder
   * was touched in the newest character-select write). False for folders left
   * behind by deleted, renamed or moved characters. Always true when the
   * account's count comes from folders only.
   */
  listed: boolean;
}

/** Whether every character shares one realm or playstyle (FLOW 4.4). */
export type RealmSummary = { kind: 'single'; place: Place } | { kind: 'many' } | { kind: 'none' };

// ---------------------------------------------------------------- accounts

/**
 * One status per account, worked out by the interface from the fields below
 * (src/logic/status.ts) so card, rail and rows always agree.
 */
export type AccountStatus = 'main' | 'linked' | 'needsUpdate' | 'needsFixing' | 'notLinked' | 'newNotLinked' | 'notChecked';

/**
 * Conditions the core found on an account. `notLinked`: wanted but never
 * linked (a new licence, or a run that failed for it). `changed`: the main's
 * keybinds, macros or HUD layout changed since they were last brought over.
 * `broken`: the link needs fixing (the reason says why).
 */
export type AccountCondition = 'notLinked' | 'changed' | 'broken';

/** Why an account is Not linked or Needs fixing. */
export type StatusReason =
  // Not linked
  | 'turnedOff'
  | 'differentLogin'
  | 'notPlayedForAYear'
  | 'setUpByAnotherTool'
  | 'managedByAnotherProgram'
  | 'unsupportedFolderSetting'
  | 'outsideFolder'
  // Needs fixing
  | 'linkBroke'
  | 'gameUpdateUnlinked'
  | 'playedWhileUnlinked'
  | 'oldCopy'
  | 'linkedThroughAnother'
  | 'driveNotConnected';

/** Battle.net login group: the one holding the main, another one, or an old login-name folder. */
export type LoginGroup = { kind: 'yours' } | { kind: 'other'; n: number } | { kind: 'legacy' };

/** Extra lines about an account, shown in Details. */
export type AccountNote = 'copiesKeepChangingBack' | 'ownAddonSettings' | 'timesReset';

export interface AccountView {
  id: AccountId;
  /**
   * The name the game shows at login: "WoW2", or for an old-style account its
   * own name in capitals ("BRAMBLEMOOR"), which takes the place of "WoW1".
   */
  licenceName: string;
  /** The number in "WoW2" (1 for an old-style account); a stable tiebreak and the row order. */
  licenceIndex: number;
  /** An old-style named account (a word, not a number, as its folder). */
  oldStyle: boolean;
  /** Folder name, Details only ("About this account"). */
  folder: string;
  nickname: string | null;
  loginGroup: LoginGroup;
  /** Newest of its characters, or of game-written account files when it has none. */
  lastPlayed: LastPlayed;
  /** From the game's own character list when present, else the folder count. */
  characterCount: number;
  characterCountSource: 'gameList' | 'folders';
  /** Up to three, chosen and ordered per FLOW 4.3 and CHARACTERS rule 3. */
  topCharacters: Character[];
  realmSummary: RealmSummary;
  /** Listed characters last played over a year ago, for Details' folded group. */
  oldCharacterCount: number;
  /** Folders left behind by characters no longer on the game's list. */
  leftoverFolderCount: number;
  isMain: boolean;
  /** The user wants this account linked (the "Link" toggle). */
  include: boolean;
  /** A licence that appeared since the user last answered about it. */
  isNew: boolean;
  conditions: AccountCondition[];
  reason: StatusReason | null;
  /** Things this account holds of its own that linking would replace. */
  ownThings: LinkThing[];
  /** Things this account uses from the main now. */
  uses: LinkThing[];
  /** Things it should use from the main but that are broken now. */
  broken: LinkThing[];
  notes: AccountNote[];
  addonDataSize: 'none' | 'little' | 'normal';
}

// ---------------------------------------------------------------- versions

/** Why a version can only be looked at, not changed. */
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
  | 'cloudFolder'
  | 'waitingToTidy';

/** A single sentence with its own buttons, for one account. */
export type AccountQuestion = 'linkBroke' | 'playedWhileUnlinked' | 'unpluggedDrive' | 'outsideFolder';

/** The status card on the version page. */
export type VersionCard =
  | { kind: 'linked'; count: number; checkedAt: Time }
  | { kind: 'patchUnlinked'; count: number; accountIds: AccountId[] }
  | { kind: 'smallFix'; count: number; accountIds: AccountId[] }
  | { kind: 'mainChanged'; things: LinkThing[]; count: number }
  | { kind: 'newAccount'; accountId: AccountId }
  | { kind: 'notLinked'; count: number }
  | { kind: 'notSetUp' }
  | { kind: 'settingsReset' }
  | { kind: 'neverPlayed' }
  | { kind: 'onlyOneAccount' }
  | { kind: 'accountQuestion'; question: AccountQuestion; accountId: AccountId; drive?: string }
  | {
      kind: 'lookOnly';
      reason: LookOnlyReason;
      /** twoMains: the two mains. mainFolderMissing, mainKeptOutside: the main. */
      accountIds?: AccountId[];
      /** cloudFolder: the service, when known ("OneDrive"). */
      cloudService?: string;
      /** newerHistory: the Linkstone version that wrote it. */
      linkstoneVersion?: string;
    };

export type FirstRunState = 'needsPick' | 'alreadyLinkedNothingToDecide' | 'twoMains' | 'linked' | 'putOff';

/** Which expansion a Classic version currently runs, as a key; the wording lives in src/text/en.ts. */
export type ClassicExpansion = 'classic' | 'burningCrusade' | 'wrath' | 'cataclysm' | 'mistsOfPandaria' | 'warlordsOfDraenor' | 'legion';

export interface VersionSummary {
  id: VersionId;
  code: VersionCode;
  /** Classic and its test realm only: the current expansion when the build says. */
  expansion: ClassicExpansion | null;
  /** Installed, but Battle.net no longer manages it. Hidden unless the user asks. */
  oldInstall: boolean;
  /** Newest last-played time of any account; drives which version first run starts with. */
  lastPlayed: Time | null;
  /** Accounts with at least one character or a game-written file. */
  playedAccountCount: number;
  firstRunState: FirstRunState;
  card: VersionCard;
  /** Every account's status, for the rail dot. Same function as the rows. */
  statuses: AccountStatus[];
  gameRunning: boolean;
  battleNetBusy: boolean;
}

export interface ScanResult {
  versions: VersionSummary[];
  hiddenOldInstalls: number;
  notFound: boolean;
}

export interface VersionDetail {
  version: VersionSummary;
  main: AccountId | null;
  /** In licence order (licenceIndex, then login group). Never re-sorted by status. */
  accounts: AccountView[];
  card: VersionCard;
  /** Drive letter (or Mac volume) holding this version, for space messages. */
  drive: string;
  /** One-time note "Linkstone found your accounts already linked to WoW1" not yet dismissed. */
  showFoundLinkedNote: boolean;
}

export interface MainProposal {
  accountId: AccountId;
  reason: 'alreadyLinked' | 'mostPlayed';
  /** Accounts are already linked to this one. */
  linkedTo?: AccountId;
  /** twoMains: both candidates, most recently played first. */
  twoMains?: [AccountId, AccountId];
}

// ---------------------------------------------------------------- plans

export type PlanKind = 'link' | 'repair' | 'update' | 'changeMain' | 'unlinkAll';

/** Lines shown on a review row before anything changes. */
export type PlanNote =
  | { kind: 'differentLogin' }
  | { kind: 'unexpectedFile' }
  | { kind: 'changedMoreRecently'; thing: LinkThing }
  | { kind: 'readOnly'; thing: LinkThing }
  | { kind: 'takesOverOtherTool' };

export interface AccountPlan {
  accountId: AccountId;
  include: boolean;
  /** Addon settings already the main's (another tool or an earlier link). */
  alreadyLinked: boolean;
  /** What this account will lose; empty means "Nothing to replace". */
  loses: LinkThing[];
  notes: PlanNote[];
  /** Why it starts left out, for the "Not linking" group. */
  leftOutReason: StatusReason | null;
}

/** What the user must answer before a plan can run. */
export type PlanQuestion =
  | { kind: 'whichSettingsWin'; newMain: AccountId }
  | { kind: 'replaceReadOnly'; accountId: AccountId; thing: LinkThing };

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
  /** Accounts in the linking list (include = true), for the summary sentence. */
  linkCount: number;
  questions: PlanQuestion[];
  blockers: Blocker[];
  /** changeMain: the account that becomes the main. */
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
  /** fileInUse: the program holding the file, when known ("CurseForge"). */
  program?: string;
  /** notEnoughSpace: the drive and the sizes. */
  drive?: string;
  neededBytes?: number;
  freeBytes?: number;
  /** Technical detail, shown only inside "Copy report". */
  detail?: string;
}

/** Backend step for one account. `linking` reads "Updating" or "Fixing" by plan kind. */
export type AccountStep = 'waiting' | 'backingUp' | 'linking' | 'bringingBack' | 'checking';

export type ProgressEvent =
  | { kind: 'started'; totalAccounts: number }
  | { kind: 'accountStep'; accountId: AccountId; step: AccountStep }
  | { kind: 'accountDone'; accountId: AccountId }
  | { kind: 'accountFailed'; accountId: AccountId; error: UiError; rolledBack: boolean }
  | { kind: 'blockedByGame'; versionId: VersionId }
  | { kind: 'blockedByBattleNet'; versionId: VersionId }
  | { kind: 'unblocked'; versionId: VersionId }
  | { kind: 'finished'; done: number; failed: number };

/** One-line notes on the finished screen. */
export type FinishNote =
  | { kind: 'mainHasNoMacros' }
  | { kind: 'mainFileEmpty'; thing: LinkThing }
  | { kind: 'characterKeybinds'; count: number }
  | { kind: 'keybindsBroughtBack'; accountId: AccountId };

export interface ApplyResult {
  historyId: HistoryId | null;
  done: number;
  failed: { accountId: AccountId; error: UiError }[];
  /** The whole run was refused before any account changed. */
  refused?: UiError;
  /** The user pressed Cancel while it waited for the game; nothing changed. */
  cancelled?: boolean;
  notes: FinishNote[];
  /** The next version first run should offer ("Next: Forever"), or null. */
  nextVersion: VersionId | null;
}

// ---------------------------------------------------------------- history

export type HistoryKind = 'link' | 'repair' | 'update' | 'changeMain' | 'unlinkAll' | 'backup' | 'bringBack';

export type BackupState = { kind: 'ok' } | { kind: 'missing' } | { kind: 'partial'; have: number; total: number };

export interface HistoryEntry {
  id: HistoryId;
  versionId: VersionId;
  when: Time;
  kind: HistoryKind;
  /** Accounts changed by this entry, in licence order. */
  accountIds: AccountId[];
  things: LinkThing[];
  /** changeMain: the account that became the main. */
  newMain?: AccountId;
  /** bringBack: the entry it undid. */
  undid?: HistoryId;
  /** Already undone by a later entry. */
  undoneBy?: HistoryId;
  undoable: boolean;
  backup: BackupState;
  restorePointBytes: number;
  /** backup: where the copy went, as the user picked it. */
  savedTo?: string;
}

export interface HistoryResult {
  entries: HistoryEntry[];
  /** Backups another tool made; listed, never touched. */
  olderBackups: number;
}

export type AccountNow = 'linkedToMain' | 'ownSettings' | 'notLinked';

export interface UndoPreview {
  /** Accounts whose earlier setup comes back. */
  comesBack: AccountId[];
  /** What each of those accounts has now. */
  perAccountNow: { accountId: AccountId; now: AccountNow }[];
  /** Newer changes to these accounts that undoing this also reverses. */
  alsoUndoesNewer: boolean;
}

// ---------------------------------------------------------------- app

export interface Settings {
  link: LinkSet;
  showHiddenVersions: boolean;
  includeOldAccounts: boolean;
  tellMeAfterUpdate: boolean;
  /** The once-only offer on the finished screen has been shown. */
  updateNoticeOffered: boolean;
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
