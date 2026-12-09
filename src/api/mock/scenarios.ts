// Named scenarios for the mock backend. Character names, realms, login names
// and folder numbers are invented; none of them belong to anyone.
import type {
  AccountCondition,
  AccountNote,
  AccountQuestion,
  AccountView,
  BackupState,
  FinishNote,
  HistoryKind,
  LoginGroup,
  LookOnlyReason,
  PlanNote,
  RecoveryReport,
  ShareThing,
  StatusReason,
  UiError,
  VersionCode,
} from '../types';

export type MockAccount = Omit<AccountView, 'isMain'> & {
  /** A licence that appeared since the last check. */
  isNew?: boolean;
  /** Lines the review screen shows for this account. */
  planNotes?: PlanNote[];
};

export interface MockVersion {
  id: string;
  code: VersionCode;
  oldInstall: boolean;
  neverPlayed: boolean;
  mainId: string | null;
  accounts: MockAccount[];
  lookOnly: LookOnlyReason | null;
  lookOnlyAccounts?: string[];
  question: { question: AccountQuestion; accountId: string; drive?: string } | null;
  settingsReset: boolean;
  /** What changed on the main since the last copy. */
  changedThings: ShareThing[];
  lastCheck: string;
  drive: string;
}

export interface MockHistorySeed {
  versionId: string;
  daysAgo: number;
  kind: HistoryKind;
  accountIds: string[];
  things?: ShareThing[];
  bytes: number;
  backup?: BackupState;
}

export interface ScenarioData {
  platform: 'windows' | 'macos';
  runFromZip: boolean;
  preferencesReadOnly: boolean;
  notFound: boolean;
  versions: MockVersion[];
  recovery: Partial<RecoveryReport>;
  /** Seconds the game keeps running once something waits for it. */
  gameRunningFor: Record<string, number>;
  battleNetUpdatingFor: Record<string, number>;
  /** Accounts that fail once with this error, then succeed on "Try again". */
  failOnce: Record<string, UiError>;
  /** The first run is refused before anything changes, then works. */
  refuseOnce: UiError | null;
  finishNotes: FinishNote[];
  history: MockHistorySeed[];
  olderBackups: number;
  /** "Stop sharing everything" lacks space: needed and free bytes. */
  stopSharingSpace: { need: number; free: number } | null;
  /** With "Change main": accounts that need fixing first, and a missing main folder. */
  mainSettingsMissing: boolean;
  scanSeconds: number;
}

const DAY = 86_400_000;
export const ago = (days: number, hours = 0) => new Date(Date.now() - days * DAY - hours * 3_600_000).toISOString();
const MB = 1024 ** 2;

const ALL: ShareThing[] = ['addonSettings', 'keybinds', 'macros', 'hudLayout', 'gameSettings', 'chatWindows'];
const SHARED: ShareThing[] = ['addonSettings', 'keybinds', 'macros', 'hudLayout'];

interface AccountSeed {
  n: number;
  login?: string;
  group?: LoginGroup;
  chars: string[];
  count?: number;
  realm?: string;
  played?: number | null;
  own?: ShareThing[];
}

interface AccountState {
  shared?: boolean;
  include?: boolean;
  conditions?: AccountCondition[];
  reason?: StatusReason | null;
  notes?: AccountNote[];
  planNotes?: PlanNote[];
}

function account(seed: AccountSeed, s: AccountState = {}): MockAccount {
  const login = seed.login ?? '123456789';
  const legacy = seed.group?.kind === 'legacy';
  const folder = legacy ? login : `${login}#${seed.n}`;
  return {
    id: folder,
    folder,
    licenceName: legacy ? 'WoW1' : `WoW${seed.n}`,
    characters: seed.chars.slice(0, 3),
    characterCount: seed.count ?? seed.chars.length,
    realm: seed.chars.length ? (seed.realm ?? 'Argent Dawn') : null,
    lastPlayed: seed.played === null || seed.played === undefined ? null : ago(seed.played, 2),
    nickname: null,
    include: s.include ?? true,
    conditions: s.conditions ?? (s.shared ? [] : ['notShared']),
    reason: s.reason ?? null,
    group: seed.group ?? { kind: 'yours' },
    ownThings: seed.own ?? [],
    shared: s.shared ? [...SHARED] : [],
    notes: s.notes ?? [],
    planNotes: s.planNotes,
  };
}

// Retail accounts on the main Battle.net login.
const R1: AccountSeed = { n: 1, chars: ['Thunderhoof', 'Mistweave', 'Embervale'], count: 14, played: 0, own: ALL };
const R2: AccountSeed = { n: 2, chars: ['Kordrak', 'Sablethorn', 'Ysmira'], count: 6, played: 3, own: ['addonSettings', 'macros'] };
const R3: AccountSeed = { n: 3, chars: ['Fennwick', 'Lunarae'], realm: 'Silvermoon', played: 12, own: ['addonSettings', 'keybinds', 'macros', 'hudLayout'] };
const R4: AccountSeed = { n: 4, chars: [], played: null };
const R5: AccountSeed = { n: 5, chars: ['Brannoch', 'Quillon', 'Velloria'], count: 3, realm: 'Draenor', played: 5, own: ['addonSettings', 'macros'] };
const R6: AccountSeed = { n: 6, chars: ['Corvane', 'Halvard'], realm: 'Kazzak', played: 520, own: ['addonSettings', 'keybinds', 'macros'] };
// A family member's Battle.net login on the same PC.
const other1: LoginGroup = { kind: 'other', n: 1 };
const B1: AccountSeed = { n: 1, login: '987654321', group: other1, chars: ['Pipwhistle', 'Mossbeard', 'Tansy'], count: 4, realm: 'Twisting Nether', played: 1, own: ['addonSettings', 'keybinds', 'macros', 'hudLayout'] };
const B2: AccountSeed = { n: 2, login: '987654321', group: other1, chars: ['Wrenna'], realm: 'Twisting Nether', played: 30, own: ['addonSettings'] };
// An old login-name folder.
const L1: AccountSeed = { n: 1, login: 'THORNWICK', group: { kind: 'legacy' }, chars: ['Oakenshade'], realm: 'Argent Dawn', played: 900, own: ['addonSettings', 'macros'] };
// Forever accounts.
const F1: AccountSeed = { n: 1, chars: ['Gravelmaw', 'Ashgrove', 'Thistledown'], count: 5, realm: 'Ashenvale', played: 1, own: ALL };
const F2: AccountSeed = { n: 2, chars: ['Dunmeric', 'Pyrelle'], realm: 'Ashenvale', played: 9, own: ['addonSettings', 'macros'] };
const F3: AccountSeed = { n: 3, chars: ['Orrin'], realm: 'Ashenvale', played: 40, own: ['macros'] };
// Classic accounts.
const C1: AccountSeed = { n: 1, chars: ['Wildmane', 'Juniperra'], count: 3, realm: 'Gehennas', played: 4, own: ALL };
const C2: AccountSeed = { n: 2, chars: ['Stonebrook'], realm: 'Gehennas', played: 20, own: ['addonSettings'] };

const main = (s: AccountSeed) => account(s, { conditions: [] });
const shared = (s: AccountSeed, extra: AccountState = {}) => account(s, { shared: true, ...extra });
const fresh = (s: AccountSeed, extra: AccountState = {}) => account(s, extra);
const excluded = (s: AccountSeed, reason: StatusReason, extra: AccountState = {}) =>
  account(s, { include: false, conditions: [], reason, ...extra });
const broken = (s: AccountSeed, reason: StatusReason, extra: AccountState = {}) =>
  shared(s, { conditions: ['broken'], reason, ...extra });

function version(id: string, code: VersionCode, accounts: MockAccount[], opts: Partial<MockVersion> = {}): MockVersion {
  return {
    id,
    code,
    oldInstall: false,
    neverPlayed: false,
    mainId: null,
    accounts,
    lookOnly: null,
    question: null,
    settingsReset: false,
    changedThings: [],
    lastCheck: new Date().toISOString(),
    drive: 'C:',
    ...opts,
  };
}

const MAIN_ID = '123456789#1';
const retail = (accounts: MockAccount[], opts: Partial<MockVersion> = {}) =>
  version('wow', 'wow', accounts, { mainId: MAIN_ID, ...opts });
const retailFresh = (accounts: MockAccount[], opts: Partial<MockVersion> = {}) => version('wow', 'wow', accounts, opts);
const retail4 = () => [main(R1), shared(R2), shared(R3), shared(R4)];
const forever = () => version('wowf', 'wowf', [main(F1), shared(F2), shared(F3)], { mainId: MAIN_ID });

const retailHistory: MockHistorySeed[] = [
  { versionId: 'wow', daysAgo: 1, kind: 'share', accountIds: ['123456789#2', '123456789#3', '123456789#4'], bytes: 312 * MB },
  { versionId: 'wow', daysAgo: 7, kind: 'backup', accountIds: [], bytes: 845 * MB },
  { versionId: 'wow', daysAgo: 21, kind: 'update', accountIds: ['123456789#2', '123456789#3'], things: ['keybinds'], bytes: 2 * MB },
  { versionId: 'wow', daysAgo: 40, kind: 'repair', accountIds: ['123456789#3'], bytes: 96 * MB },
  { versionId: 'wowf', daysAgo: 3, kind: 'share', accountIds: ['123456789#2', '123456789#3'], bytes: 120 * MB },
];

function base(partial: Partial<ScenarioData>): ScenarioData {
  return {
    platform: 'windows',
    runFromZip: false,
    preferencesReadOnly: false,
    notFound: false,
    versions: [],
    recovery: {},
    gameRunningFor: {},
    battleNetUpdatingFor: {},
    failOnce: {},
    refuseOnce: null,
    finishNotes: [],
    history: retailHistory,
    olderBackups: 0,
    stopSharingSpace: null,
    mainSettingsMissing: false,
    scanSeconds: 0.3,
    ...partial,
  };
}

const firstRunVersions = () => [
  retailFresh([main(R1), fresh(R2), fresh(R3), fresh(R4)]),
  version('wowf', 'wowf', [main(F1), fresh(F2), fresh(F3)]),
];

const lookOnly = (reason: LookOnlyReason, extra: Partial<MockVersion> = {}) => () =>
  base({ versions: [retail(retail4(), { lookOnly: reason, ...extra }), forever()] });

export const scenarios = {
  // ---- First run
  firstRun: () => base({ versions: firstRunVersions(), history: [], scanSeconds: 1.4 }),
  reviewNotes: () =>
    base({
      history: [],
      versions: [
        retailFresh([
          main(R1),
          fresh(R2, { planNotes: [{ kind: 'strayFile' }] }),
          shared(R3, { conditions: ['notShared'], planNotes: [{ kind: 'alreadyShared' }, { kind: 'changedMoreRecently', thing: 'keybinds' }] }),
          fresh(R5, { planNotes: [{ kind: 'readOnly', thing: 'keybinds' }] }),
          excluded(B1, 'differentLogin'),
          excluded(L1, 'differentLogin'),
        ]),
      ],
    }),
  alreadySharedMain: () =>
    base({
      history: [],
      versions: [
        retailFresh([
          main({ ...R1, chars: ['Gorstag'], count: 1, played: 200 }),
          shared(R2, { conditions: ['notShared'] }),
          fresh({ ...R3, chars: ['Fennwick', 'Lunarae', 'Marrowind'], count: 11, played: 0 }),
          fresh(R4),
        ]),
      ],
    }),
  finishNotes: () =>
    base({
      history: [],
      versions: [retailFresh([main(R1), fresh(R2), fresh(R3), fresh(R4)])],
      finishNotes: [
        { kind: 'mainHasNoMacros' },
        { kind: 'mainFileEmpty', thing: 'keybinds' },
        { kind: 'characterKeybinds', count: 12 },
      ],
    }),
  noWow: () => base({ notFound: true, scanSeconds: 1.6, history: [] }),
  oneAccount: () => base({ versions: [retailFresh([main(R1)])], history: [] }),

  // ---- Home states
  upToDate: () =>
    base({
      versions: [
        retail([main(R1), shared(R2), shared(R3), shared(R4), shared(R5), excluded(R6, 'notPlayedForAYear')]),
        forever(),
      ],
    }),
  patchUndid: () =>
    base({ versions: [retail([main(R1), shared(R2), broken(R3, 'gameUpdateUndid'), shared(R4)]), forever()] }),
  sharingBroke: () =>
    base({
      versions: [
        retail([main(R1), broken(R2, 'sharingBroke'), shared(R3), shared(R4)], {
          question: { question: 'sharingBroke', accountId: '123456789#2' },
        }),
        forever(),
      ],
    }),
  smallFix: () =>
    base({
      versions: [
        retail([main(R1), shared(R2), broken(R3, 'sharesThroughAnother'), broken(R4, 'staleCopy')]),
        forever(),
      ],
    }),
  playedWhileOff: () =>
    base({
      versions: [
        retail([main(R1), broken(R2, 'playedWhileOff'), shared(R3), shared(R4)], {
          question: { question: 'playedWhileOff', accountId: '123456789#2' },
        }),
        forever(),
      ],
    }),
  unpluggedDrive: () =>
    base({
      versions: [
        retail([main(R1), shared(R2), broken(R3, 'sharingBroke'), shared(R4)], {
          question: { question: 'unpluggedDrive', accountId: '123456789#3', drive: 'E:' },
        }),
        forever(),
      ],
    }),
  outsideFolder: () =>
    base({
      versions: [
        retail([main(R1), shared(R2), broken(R3, 'sharingBroke'), shared(R4)], {
          question: { question: 'outsideFolder', accountId: '123456789#3' },
        }),
        forever(),
      ],
    }),
  settingsReset: () =>
    base({ versions: [retailFresh([main(R1), fresh(R2), fresh(R3)], { settingsReset: true }), forever()] }),
  mainChanged: () =>
    base({
      versions: [
        retail(
          [
            main(R1),
            shared(R2, { conditions: ['changed'] }),
            shared(R3, { conditions: ['changed'], notes: ['copiesKeepChangingBack'] }),
            shared(R4),
            shared(R5, { conditions: ['changed'] }),
          ],
          { changedThings: ['keybinds'] },
        ),
      ],
    }),
  newLicence: () =>
    base({
      versions: [retail([main(R1), shared(R2), shared(R3), shared(R5), { ...fresh(R4), isNew: true }]), forever()],
    }),
  neverPlayed: () =>
    base({
      versions: [retail(retail4()), version('wow_classic_era', 'wow_classic_era', [], { neverPlayed: true })],
    }),
  oldInstall: () =>
    base({
      versions: [retail(retail4()), forever(), version('wow-old', 'wow', [main(R1), fresh(R2)], { oldInstall: true })],
    }),
  testVersions: () =>
    base({
      versions: [
        retail(retail4()),
        version('wowt', 'wowt', [main(R1), fresh(R2)]),
        version('wowxptr', 'wowxptr', [], { neverPlayed: true }),
        version('wow_beta', 'wow_beta', [main(R1), shared(R2)], { mainId: MAIN_ID }),
        version('wow_alpha', 'wow_alpha', [], { neverPlayed: true }),
        forever(),
        version('wow_classic_beta', 'wow_classic_beta', [main(F1), fresh(F2)]),
      ],
    }),
  allVersions: () =>
    base({
      versions: [
        retail(retail4()),
        version('wow_classic', 'wow_classic', [main(C1), shared(C2)], { mainId: MAIN_ID }),
        version('wow_classic_era', 'wow_classic_era', [main(C1), broken(C2, 'gameUpdateUndid')], { mainId: MAIN_ID }),
        version('wow_classic_era_ptr', 'wow_classic_era_ptr', [main(C1), fresh(C2)]),
        version('wow_anniversary', 'wow_anniversary', [main(C1), shared(C2, { conditions: ['changed'] })], {
          mainId: MAIN_ID,
          changedThings: ['macros'],
        }),
        forever(),
        version('wow_classic_titan', 'wow_classic_titan', [], { neverPlayed: true }),
      ],
    }),
  twoBattleNet: () =>
    base({
      versions: [
        retail([
          main(R1),
          shared(R2),
          shared(R3),
          excluded(B1, 'differentLogin', { notes: ['ownAddonSettings'] }),
          excluded(B2, 'differentLogin'),
          excluded(L1, 'differentLogin'),
        ]),
        forever(),
      ],
    }),
  otherTools: () =>
    base({
      versions: [
        retail([
          main(R1),
          shared(R2),
          excluded(R3, 'setUpByAnotherTool'),
          excluded(R5, 'managedByAnotherProgram'),
          excluded(R6, 'unsupportedFolderSetting'),
          excluded({ ...R4, chars: ['Hollowmere'], played: 60 }, 'turnedOff', { notes: ['ownAddonSettings'] }),
        ]),
        forever(),
      ],
    }),

  // ---- Waiting and failures
  gameRunning: () =>
    base({
      versions: [retail([main(R1), broken(R2, 'gameUpdateUndid'), broken(R3, 'gameUpdateUndid'), shared(R4)]), forever()],
      gameRunningFor: { wow: 6 },
    }),
  battleNetUpdating: () =>
    base({
      versions: [
        retail([main(R1), shared(R2, { conditions: ['changed'] }), shared(R3, { conditions: ['changed'] }), shared(R4)], {
          changedThings: ['keybinds', 'macros'],
        }),
      ],
      battleNetUpdatingFor: { wow: 6 },
    }),
  oneFails: () =>
    base({
      history: [],
      versions: [retailFresh([main(R1), fresh(R2), fresh(R3), fresh(R4), fresh(R5)])],
      failOnce: { '123456789#3': { code: 'fileInUse' } },
    }),
  fileInUseKnown: () =>
    base({
      versions: [
        retail([main(R1), shared(R2, { conditions: ['changed'] }), shared(R3, { conditions: ['changed'] }), shared(R4)], {
          changedThings: ['keybinds'],
        }),
      ],
      failOnce: { '123456789#2': { code: 'fileInUse', program: 'CurseForge' } },
    }),
  accessDenied: () =>
    base({
      versions: [retail([main(R1), shared(R2), broken(R3, 'gameUpdateUndid'), shared(R4)]), forever()],
      failOnce: { '123456789#3': { code: 'accessDenied' } },
    }),
  ransomware: () =>
    base({
      versions: [retail([main(R1), shared(R2), broken(R3, 'gameUpdateUndid'), shared(R4)]), forever()],
      refuseOnce: { code: 'ransomwareProtection' },
    }),
  notEnoughSpace: () =>
    base({
      versions: [retail([main(R1), shared(R2), broken(R3, 'gameUpdateUndid'), shared(R4)]), forever()],
      refuseOnce: { code: 'notEnoughSpace', drive: 'C:' },
    }),
  stopSharingNoSpace: () =>
    base({ versions: [retail([main(R1), shared(R2), shared(R3), shared(R4), shared(R5)])], stopSharingSpace: { need: 480 * MB, free: 210 * MB } }),

  // ---- Change main and History
  changeMain: () =>
    base({
      versions: [retail([main(R1), shared(R2), excluded(R3, 'turnedOff'), broken(R4, 'sharingBroke'), shared(R5)]), forever()],
    }),
  changeMainMissing: () =>
    base({ versions: [retail([main(R1), shared(R2), excluded(R3, 'turnedOff'), shared(R4)])], mainSettingsMissing: true }),
  backupMissing: () =>
    base({
      versions: [retail(retail4()), forever()],
      olderBackups: 3,
      history: [
        { versionId: 'wow', daysAgo: 2, kind: 'update', accountIds: ['123456789#2', '123456789#3'], things: ['keybinds'], bytes: 2 * MB },
        { versionId: 'wow', daysAgo: 9, kind: 'repair', accountIds: ['123456789#3'], bytes: 96 * MB, backup: { kind: 'partial', have: 481, total: 493 } },
        { versionId: 'wow', daysAgo: 30, kind: 'share', accountIds: ['123456789#2', '123456789#3', '123456789#4'], bytes: 0, backup: { kind: 'missing' } },
      ],
    }),

  // ---- App-level notices
  interrupted: () =>
    base({
      versions: [retail(retail4()), forever()],
      recovery: {
        rolledBack: [{ versionId: 'wow', accountId: '123456789#2' }],
        finished: [{ versionId: 'wow', accountId: '123456789#3' }],
      },
    }),
  interruptedGameOpen: () =>
    base({
      versions: [retail(retail4()), forever()],
      recovery: { waitingForGame: ['wow'], rolledBack: [{ versionId: 'wow', accountId: '123456789#2' }] },
      gameRunningFor: { wow: 6 },
    }),
  preferencesReadOnly: () => base({ versions: [retail(retail4()), forever()], preferencesReadOnly: true }),
  runFromZip: () => base({ runFromZip: true }),
  macPreview: () => base({ platform: 'macos', versions: [retail(retail4()), forever()] }),

  // ---- Look only, one per reason
  safeMode: lookOnly('safeMode'),
  otherWindowsUser: lookOnly('otherWindowsUser'),
  movedByAnotherTool: lookOnly('movedByAnotherTool'),
  restorePointsMoved: lookOnly('restorePointsMoved'),
  otherWindow: lookOnly('otherWindow'),
  historyDamaged: lookOnly('historyDamaged'),
  newerHistory: lookOnly('newerHistory'),
  programFiles: lookOnly('programFilesNoPermission'),
  mainKeptOutside: lookOnly('mainKeptOutside'),
  mainFolderMissing: lookOnly('mainFolderMissing'),
  twoMains: lookOnly('twoMains', { lookOnlyAccounts: ['123456789#1', '123456789#3'] }),
  unsupportedDrive: lookOnly('unsupportedDrive'),
  cloudFolder: lookOnly('cloudFolder'),
} satisfies Record<string, () => ScenarioData>;

export type ScenarioName = keyof typeof scenarios;
export const scenarioNames = Object.keys(scenarios) as ScenarioName[];

/** Groups for the dev panel. */
export const scenarioGroups: { title: string; names: ScenarioName[] }[] = [
  { title: 'First run', names: ['firstRun', 'reviewNotes', 'alreadySharedMain', 'finishNotes', 'noWow', 'oneAccount'] },
  {
    title: 'Home',
    names: [
      'upToDate', 'patchUndid', 'sharingBroke', 'smallFix', 'playedWhileOff', 'unpluggedDrive', 'outsideFolder',
      'settingsReset', 'mainChanged', 'newLicence', 'neverPlayed', 'oldInstall', 'testVersions', 'allVersions',
      'twoBattleNet', 'otherTools',
    ],
  },
  {
    title: 'Waiting and failures',
    names: ['gameRunning', 'battleNetUpdating', 'oneFails', 'fileInUseKnown', 'accessDenied', 'ransomware', 'notEnoughSpace', 'stopSharingNoSpace'],
  },
  { title: 'Change main and History', names: ['changeMain', 'changeMainMissing', 'backupMissing'] },
  { title: 'App notices', names: ['interrupted', 'interruptedGameOpen', 'preferencesReadOnly', 'runFromZip', 'macPreview'] },
  {
    title: 'Look only',
    names: [
      'safeMode', 'otherWindowsUser', 'movedByAnotherTool', 'restorePointsMoved', 'otherWindow', 'historyDamaged',
      'newerHistory', 'programFiles', 'mainKeptOutside', 'mainFolderMissing', 'twoMains', 'unsupportedDrive', 'cloudFolder',
    ],
  },
];

export function isScenario(name: string | null): name is ScenarioName {
  return name !== null && Object.prototype.hasOwnProperty.call(scenarios, name);
}
