// Named scenarios for the mock backend. Character names, login names and
// folder numbers are invented; none of them belong to anyone.
import type {
  BackupFolderView,
  BackupReason,
  BackupRecordState,
  BackupSetState,
  QuestionKind,
  AccountCondition,
  Attention,
  AccountNote,
  AccountQuestion,
  BackupState,
  ClassicExpansion,
  Character,
  FinishNote,
  HistoryKind,
  LinkThing,
  LoginGroup,
  LookOnlyReason,
  PlanNote,
  RecoveryReport,
  StatusReason,
  UiError,
  VersionCode,
} from '../types';
import { daysAgo, makeCharacters, REALMS, realm, style, type CharacterPlan } from './characters';
import type { MockFailure } from './mockBackend';

export interface MockAccount {
  id: string;
  folder: string;
  licenceName: string;
  licenceIndex: number;
  legacyName: string | null;
  loginGroup: LoginGroup;
  nickname: string | null;
  characters: Character[];
  countSource: 'gameList' | 'folders';
  /** A game-list count with no character folders at all (docs/CHARACTERS.md). */
  listOnlyCount?: number;
  /** When the licence was last played, for an account with no character folders to tell. */
  playedAt?: string;
  include: boolean;
  isNew: boolean;
  conditions: AccountCondition[];
  reason: StatusReason | null;
  ownThings: LinkThing[];
  uses: LinkThing[];
  broken: LinkThing[];
  notes: AccountNote[];
  addonDataSize: 'none' | 'little' | 'normal';
  /** Lines the review screen shows for this account. */
  planNotes?: PlanNote[];
  /** `AccountView.unlinkedByChoice`: its latest change in this install's history was an unlink. */
  unlinkedByChoice?: boolean;
}

export interface MockVersion {
  id: string;
  code: VersionCode;
  expansion: ClassicExpansion | null;
  oldInstall: boolean;
  mainId: string | null;
  accounts: MockAccount[];
  lookOnly: LookOnlyReason | null;
  lookOnlyAccounts?: string[];
  cloudService?: string;
  newerLinkstone?: string;
  /** The engine's precise recovery step for a look-only version, when it has one. */
  recoveryStep?: string;
  question: { question: AccountQuestion; accountId: string; drive?: string } | null;
  settingsReset: boolean;
  /** The other accounts already follow this account (picked up from an earlier tool or run). */
  linkedTo: string | null;
  /** Two mains found during first run. */
  twoMains: [string, string] | null;
  putOff: boolean;
  foundLinkedNote: boolean;
  /** What changed on the main since the last copy. */
  changedThings: LinkThing[];
  lastCheck: string;
  drive: string;
}

export interface MockHistorySeed {
  versionId: string;
  daysAgo: number;
  kind: HistoryKind;
  accountIds: string[];
  things?: LinkThing[];
  bytes: number;
  backup?: BackupState;
  newMain?: string;
  adopted?: string[];
  movedBackDaysAgo?: number;
  /** The main when this entry was made (for an undo across a change of main). */
  mainThen?: string;
}

export interface ScenarioData {
  platform: 'windows' | 'macos' | 'linux';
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
  /** The first run of this version (by id) is refused before anything changes, then works. */
  refuseOnceFor?: Record<string, UiError>;
  finishNotes: FinishNote[];
  history: MockHistorySeed[];
  olderBackups: number;
  /** "Unlink all accounts" lacks space: needed and free bytes. */
  unlinkSpace: { need: number; free: number } | null;
  mainSettingsMissing: boolean;
  scanSeconds: number;
  /** Commands that always reject, as in the look-only build (added to any in the URL). */
  fail?: MockFailure[];
  /** `AppInfo.lookOnly`: the build that cannot change game files. */
  lookOnlyBuild: boolean;
  /** How Back up everything now goes: the picker cancelled, a refusal, files it could not copy, a stop part way, or slow. */
  backup?: { pickerCancelled?: boolean; refuse?: UiError; notCopied?: number; stopAt?: number; slow?: boolean };
  /** The main's settings folder changes while this account is being changed. */
  mainFolderChangesAt?: string;
  /** What a run met that matched nothing (`ApplyResult.attention`). */
  runAttention?: Attention[];
  /** The others are already linked by another tool to this account (no Linkstone history). */
  sharedMain?: string;
  /** `UndoPreview.notBroughtBack`: accounts of an entry that will not come back, and why. */
  notBroughtBack?: { accountId: string; notes: PlanNote[] }[];
  /** Undo or put back meets changed links on this account (`changedLinks`). */
  changedLinks?: { accountId: string; reason: 'recordDamaged' | 'leadsIntoGame' }[];
  /** Versions the person hid (`setVersionHidden`), by id, as the core's app settings file would hold them. */
  hidden?: string[];
  /** Old installs the person removed from the list (`setVersionRemoved`), by id, as the core's app settings file would hold them. */
  removed?: string[];
  /** A partly missing backup with a different count per account: one `backupPartial` question each. */
  partialCounts?: { have: number; total: number }[];
  /** The next undo is refused once with `questionsUnanswered` for these kinds, answered or not. */
  undoRefuseOnce?: QuestionKind[];
  /** A first copy where the main has far fewer: the main's count, and each account's own (by id). */
  /** `versionId`: only on that version (absent: every version). */
  firstCopyFewer?: { thing: LinkThing; main: number; accounts: Record<string, number>; versionId?: string };
  /** The main's file looks reset (`PlanQuestion` mainLooksReset): how many entries it had before. */
  mainLooksReset?: { thing: LinkThing; before: number };
  /** `HistoryResult.storedBytes`. */
  storedBytes?: number;
  /** The Backups page: the folder, the record, the sets made, and how "Back up now" goes. */
  backups?: MockBackups;
}

/** One version of a seeded full backup. */
export interface MockBackupSeedVersion {
  versionId: string;
  bytes: number;
  files: number;
  state?: BackupSetState;
  first?: boolean;
  gameStarted?: boolean;
  /** How it was named then, for a version no longer installed. */
  label?: string;
}

export interface MockBackupSeed {
  daysAgo: number;
  /** Hours past midnight, for a believable time of day. */
  hour?: number;
  reason?: BackupReason;
  versions: MockBackupSeedVersion[];
}

export interface MockBackups {
  /** Over the default: the default folder, not made yet. */
  folder?: Partial<BackupFolderView>;
  record?: BackupRecordState;
  sets?: MockBackupSeed[];
  elsewhere?: MockBackupSeed[];
  /** This version's game is opened part-way through its backup (`gameStarted`). */
  gameOpensDuring?: string;
  /** This version has too little room (`notEnoughSpace`). */
  noSpaceFor?: string;
  /** This version has nothing to back up (`nothingToBackUp`). */
  nothingFor?: string;
}

const MB = 1024 ** 2;
const ALL: LinkThing[] = ['addonSettings', 'keybinds', 'macros', 'hudLayout', 'camera', 'nameplates', 'chatOptions', 'gameplayOptions'];
const LINKED: LinkThing[] = ['addonSettings', 'keybinds', 'macros', 'hudLayout'];
const LOGIN = '314159265';
const OTHER_LOGIN = '271828182';

// ------------------------------------------------------------- accounts

interface Seed {
  n: number;
  login?: string;
  group?: LoginGroup;
  legacyName?: string;
  chars: CharacterPlan | null;
  countSource?: 'gameList' | 'folders';
  listOnlyCount?: number;
  playedDaysAgo?: number;
  own?: LinkThing[];
  data?: 'none' | 'little' | 'normal';
  notes?: AccountNote[];
}

interface State {
  linked?: boolean;
  include?: boolean;
  isNew?: boolean;
  conditions?: AccountCondition[];
  reason?: StatusReason | null;
  notes?: AccountNote[];
  planNotes?: PlanNote[];
  broken?: LinkThing[];
  nickname?: string;
}

function account(seed: Seed, s: State = {}): MockAccount {
  const login = seed.login ?? LOGIN;
  const folder = seed.legacyName ?? `${login}#${seed.n}`;
  const characters = seed.chars ? makeCharacters(seed.chars) : [];
  return {
    id: folder,
    folder,
    licenceName: seed.legacyName ?? `WoW${seed.n}`,
    licenceIndex: seed.n,
    legacyName: seed.legacyName ?? null,
    loginGroup: seed.group ?? { kind: 'yours' },
    nickname: s.nickname ?? null,
    characters,
    countSource: seed.countSource ?? 'gameList',
    listOnlyCount: seed.listOnlyCount,
    playedAt: seed.playedDaysAgo === undefined ? undefined : daysAgo(seed.playedDaysAgo),
    include: s.include ?? true,
    isNew: s.isNew ?? false,
    conditions: s.conditions ?? (s.linked ? [] : ['notLinked']),
    reason: s.reason ?? null,
    ownThings: seed.own ?? [],
    uses: s.linked ? [...LINKED] : [],
    broken: s.broken ?? [],
    notes: [...(seed.notes ?? []), ...(s.notes ?? [])],
    addonDataSize: seed.data ?? (seed.own?.includes('addonSettings') ? 'normal' : seed.chars ? 'little' : 'none'),
    planNotes: s.planNotes,
  };
}

// Retail, on the main Battle.net login.
/** 64 characters on 38 realms; most folders never played on this PC (CHARACTERS 2.2, account A). */
const R1: Seed = {
  n: 1,
  own: ALL,
  chars: {
    seed: 11,
    names: ['Thunderhoof', 'Mistweave', 'Embervale'],
    realms: REALMS,
    recent: [1, 6],
    earlier: 4,
    notHere: 58,
  },
};
/** 140 folders, 29 on the game's list: most are left over (CHARACTERS 2.2, account B). */
const R2: Seed = {
  n: 2,
  own: ['addonSettings', 'macros'],
  chars: {
    seed: 22,
    names: ['Ravelin', 'Ostara', 'Duskmantle'],
    places: [realm('Twisting Nether'), realm('Draenor'), realm('Twisting Nether')],
    realms: REALMS.slice(0, 14),
    recent: [2, 9, 20],
    earlier: 25,
    old: 1,
    leftoverOld: 7,
    leftoverNotHere: 104,
  },
};
/** Three characters on one realm; no list file, so counted from folders. */
const R3: Seed = {
  n: 3,
  own: ['addonSettings', 'keybinds', 'macros', 'hudLayout'],
  countSource: 'folders',
  chars: { seed: 33, names: ['Fennwick', 'Lunarae', 'Brisketh'], realms: ['Silvermoon'], recent: [13, 15, 26] },
};
/** A licence never played on this PC. */
const R4: Seed = { n: 4, chars: null, data: 'none' };
/** Play times reset in bulk: every time is Unknown. */
const R5: Seed = {
  n: 5,
  own: ['addonSettings', 'macros'],
  notes: ['timesReset'],
  chars: { seed: 55, names: ['Brannoch', 'Quillon', 'Velloria'], realms: ['Draenor'], unknown: 3 },
};
/** Not played for over a year. */
const R6: Seed = {
  n: 6,
  own: ['addonSettings', 'keybinds', 'macros'],
  chars: { seed: 66, names: ['Corvane', 'Halvard'], realms: ['Kazzak'], old: 2 },
};
/** 19 characters on the game's list and no character folders at all. */
const R7: Seed = { n: 7, chars: null, listOnlyCount: 19, own: ['addonSettings'], data: 'little' };
const R8: Seed = {
  n: 8,
  own: ['addonSettings', 'macros'],
  chars: { seed: 88, names: ['Gorstag'], realms: ['Argent Dawn'], recent: [40] },
};
/** An old-style named account: the game shows its own name, in capitals, where WoW1 would be. Same login as WoW2 onwards. */
const LEGACY1: Seed = {
  n: 1,
  legacyName: 'BRAMBLEMOOR',
  own: ['addonSettings', 'macros', 'keybinds'],
  chars: { seed: 91, names: ['Oakenshade', 'Wrenfeather'], realms: ['Argent Dawn', 'Silvermoon'], recent: [3], earlier: 1, notHere: 6 },
};

// Another Battle.net login on the same PC (a family member).
const other1: LoginGroup = { kind: 'other', n: 1 };
const B1: Seed = {
  n: 1,
  login: OTHER_LOGIN,
  group: other1,
  own: ['addonSettings', 'keybinds', 'macros', 'hudLayout'],
  chars: { seed: 101, names: ['Pipwhistle', 'Mossbeard', 'Tansy'], realms: ['Twisting Nether'], recent: [1, 4], notHere: 2 },
};
const B2: Seed = {
  n: 2,
  login: OTHER_LOGIN,
  group: other1,
  own: ['addonSettings'],
  chars: { seed: 102, names: ['Wrenna'], realms: ['Twisting Nether'], earlier: 1 },
};
/** Another old-style account whose Battle.net login is not known. */
const L1: Seed = {
  n: 1,
  legacyName: 'HOLLOWAY',
  group: { kind: 'legacy' },
  own: ['addonSettings', 'macros'],
  chars: { seed: 111, names: ['Quenwyn'], realms: ['Argent Dawn'], old: 1 },
};

/** An old-style account whose login is not known, played recently (the found-linked case). */
const EMBERWICK: Seed = {
  n: 1,
  legacyName: 'EMBERWICK',
  group: { kind: 'legacy' },
  own: ['addonSettings', 'macros'],
  chars: { seed: 121, names: ['Kestrelle', 'Brannigan'], realms: ['Argent Dawn'], recent: [5], earlier: 1 },
};
/** The same account, holding only addon settings and macros of its own. */
const macrosOnly = (s: Seed): Seed => ({ ...s, own: ['addonSettings', 'macros'] });

// Shaped like a real install seen on 2026-12-09 (every name invented): an old-style
// account in capitals, WoW2 to WoW7, five of nine accounts with nothing to show, one
// whose game list counts 19 characters but has no character folders here, and a
// second Battle.net login in the middle of the list.
const M1: Seed = {
  n: 1,
  legacyName: 'DRAKEWARDEN',
  own: ALL,
  chars: { seed: 401, names: ['Velmorra', 'Sorrowind', 'Kettlebrand'], realms: ['Argent Dawn', 'Silvermoon', 'Argent Dawn'], recent: [1, 3], earlier: 9, old: 22, notHere: 31 },
};
const M2: Seed = { n: 2, own: ['addonSettings', 'macros'], chars: { seed: 402, names: ['Ashgrove', 'Liriel'], realms: ['Argent Dawn'], recent: [6], earlier: 1 } };
const M3: Seed = { n: 3, chars: null, data: 'none' };
const M4: Seed = { n: 4, chars: null, data: 'none' };
const M5: Seed = { n: 5, chars: null, listOnlyCount: 19, playedDaysAgo: 300, own: ['addonSettings'], data: 'little' };
const M6: Seed = { n: 6, chars: null, data: 'none' };
const M7: Seed = { n: 7, chars: null, data: 'none' };
const MB1: Seed = {
  n: 1,
  login: OTHER_LOGIN,
  group: other1,
  own: ['addonSettings', 'keybinds'],
  chars: { seed: 411, names: ['Brindlepaw'], realms: ['Kazzak'], earlier: 1, notHere: 3 },
};
const MB2: Seed = { n: 2, login: OTHER_LOGIN, group: other1, chars: null, data: 'none' };

// Forever: playstyles, two-word names, one playstyle unknown.
const F1: Seed = {
  n: 1,
  own: ALL,
  chars: { seed: 201, classes: 'classic', names: ['Ashwin Thorne', 'Mara Vell', 'Tobin Ashgrove'], places: [style('pvp'), style('rp'), style('pvp')], realms: null, recent: [3, 5], notHere: 1 },
};
const F2: Seed = {
  n: 2,
  own: ['addonSettings', 'macros'],
  chars: { seed: 202, classes: 'classic', names: ['Corin Ashdown', 'Tamsin Reed'], places: [style('pvp'), style('pvp')], realms: null, recent: [9], notHere: 1 },
};
const F3: Seed = {
  n: 3,
  own: ['macros'],
  chars: { seed: 203, classes: 'classic', names: ['Orrin Vale', 'Elsbeth Moor'], places: [null, null], realms: null, recent: [12, 30] },
};

// Classic family.
const C1: Seed = {
  n: 1,
  own: ALL,
  chars: { seed: 301, classes: 'classic', names: ['Wildmane', 'Juniperra', 'Hestorn'], realms: ['Gehennas', 'Firemaw', 'Gehennas'], recent: [4, 8], earlier: 1 },
};
const C2: Seed = { n: 2, own: ['addonSettings'], chars: { seed: 302, classes: 'classic', names: ['Stonebrook'], realms: ['Gehennas'], recent: [20] } };

const main = (s: Seed) => account(s, { conditions: [] });
const linked = (s: Seed, extra: State = {}) => account(s, { linked: true, ...extra });
const fresh = (s: Seed, extra: State = {}) => account(s, extra);
const off = (s: Seed, reason: StatusReason, extra: State = {}) => account(s, { include: false, conditions: [], reason, ...extra });
const broken = (s: Seed, reason: StatusReason, extra: State = {}) =>
  linked(s, { conditions: ['broken'], reason, broken: ['addonSettings'], ...extra });

function version(id: string, code: VersionCode, accounts: MockAccount[], opts: Partial<MockVersion> = {}): MockVersion {
  return {
    id,
    code,
    expansion: null,
    oldInstall: false,
    mainId: null,
    accounts,
    lookOnly: null,
    question: null,
    settingsReset: false,
    linkedTo: null,
    twoMains: null,
    putOff: false,
    foundLinkedNote: false,
    changedThings: [],
    lastCheck: new Date().toISOString(),
    drive: 'C:',
    ...opts,
  };
}

const id = (s: Seed) => s.legacyName ?? `${s.login ?? LOGIN}#${s.n}`;
const MAIN = id(R1);
const retail = (accounts: MockAccount[], opts: Partial<MockVersion> = {}) => version('wow', 'wow', accounts, { mainId: MAIN, ...opts });
const retailNew = (accounts: MockAccount[], opts: Partial<MockVersion> = {}) => version('wow', 'wow', accounts, opts);
const retail5 = () => [main(R1), linked(R2), linked(R3), linked(R4), linked(R5), off(R6, 'notPlayedForAYear')];
const forever = () => version('wowf', 'wowf', [main(F1), linked(F2), linked(F3)], { mainId: id(F1) });

const retailHistory: MockHistorySeed[] = [
  { versionId: 'wow', daysAgo: 1, kind: 'link', accountIds: [id(R2), id(R3), id(R4), id(R5)], bytes: 312 * MB },
  { versionId: 'wow', daysAgo: 7, kind: 'backup', accountIds: [], bytes: 845 * MB },
  { versionId: 'wow', daysAgo: 21, kind: 'update', accountIds: [id(R2), id(R3)], things: ['keybinds'], bytes: 2 * MB },
  { versionId: 'wow', daysAgo: 40, kind: 'repair', accountIds: [id(R3)], bytes: 96 * MB },
  { versionId: 'wow', daysAgo: 60, kind: 'changeMain', accountIds: [id(R1)], newMain: id(R1), bytes: 40 * MB },
  { versionId: 'wowf', daysAgo: 3, kind: 'link', accountIds: [id(F2), id(F3)], bytes: 120 * MB },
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
    unlinkSpace: null,
    mainSettingsMissing: false,
    scanSeconds: 0.3,
    lookOnlyBuild: false,
    ...partial,
  };
}

const firstRunVersions = () => [
  retailNew([fresh(R1), fresh(R2), fresh(R3), fresh(R4), off(R6, 'notPlayedForAYear')]),
  version('wowf', 'wowf', [fresh(F1), fresh(F2), fresh(F3)]),
];

const lookOnly = (reason: LookOnlyReason, extra: Partial<MockVersion> = {}) => () =>
  base({ versions: [retail(retail5(), { lookOnly: reason, ...extra }), forever()] });

export const scenarios = {
  // ---- First run
  firstRun: () => base({ versions: firstRunVersions(), history: [], scanSeconds: 1.4 }),
  reviewNotes: () =>
    base({
      history: [],
      versions: [
        retailNew([
          fresh(R1),
          fresh(R2, { planNotes: [{ kind: 'unexpectedFile' }] }),
          linked(R3, {
            conditions: ['notLinked'],
            planNotes: [
              { kind: 'changedMoreRecently', thing: 'macros' },
              { kind: 'changedMoreRecently', thing: 'keybinds' },
            ],
          }),
          fresh(R5, { planNotes: [{ kind: 'readOnly', thing: 'keybinds' }] }),
          off(B1, 'differentLogin'),
          off(B2, 'differentLogin'),
          off(L1, 'differentLogin'),
          off(R6, 'notPlayedForAYear'),
        ]),
      ],
    }),
  alreadyLinkedMain: () =>
    base({
      history: [],
      versions: [
        retailNew([fresh(R1), linked(R2, { conditions: ['notLinked'] }), fresh(R3), fresh(R4)], { linkedTo: id(R2) }),
      ],
    }),
  twoMainsFirstRun: () =>
    base({
      history: [],
      versions: [retailNew([fresh(R1), fresh(R2), fresh(R3), fresh(R4)], { twoMains: [id(R1), id(R3)] })],
    }),
  eightLicences: () =>
    base({
      history: [],
      versions: [
        retailNew([
          fresh(LEGACY1),
          fresh({ ...R2 }),
          fresh(R3),
          fresh(R4),
          fresh(R5),
          off(R6, 'notPlayedForAYear'),
          fresh(R7),
          fresh(R8),
        ]),
        version('wowf', 'wowf', [fresh(F1), fresh(F2)]),
      ],
    }),
  foundLinked: () =>
    base({ history: [], versions: [retail(retail5(), { foundLinkedNote: true }), forever()] }),
  // The owner's case (2026-12-09): every other account already linked to the main by another tool,
  // each losing only its macros; one on another Battle.net login, one older WoW login, and one whose
  // macros were changed more recently than the main's.
  foundLinkedMixed: () =>
    base({
      history: [],
      versions: [
        retail(
          [
            main(R1),
            linked(macrosOnly(R2), { planNotes: [{ kind: 'changedMoreRecently', thing: 'macros' }] }),
            linked(macrosOnly(R3)),
            linked(macrosOnly(R5)),
            linked(macrosOnly(R8)),
            linked(macrosOnly(B1)),
            linked(EMBERWICK),
          ],
          { foundLinkedNote: true },
        ),
        forever(),
      ],
    }),
  gameOpenReview: () => base({ history: [], versions: firstRunVersions(), gameRunningFor: { wow: 8 } }),
  finishNotes: () =>
    base({
      history: [],
      versions: firstRunVersions(),
      finishNotes: [{ kind: 'mainHasNoMacros' }, { kind: 'mainFileEmpty', thing: 'keybinds' }, { kind: 'characterKeybinds', count: 12 }],
    }),
  noWow: () => base({ notFound: true, scanSeconds: 1.6, history: [] }),
  oneAccount: () => base({ versions: [retailNew([fresh(R1)])], history: [] }),

  // ---- Home states
  linked: () => base({ versions: [retail(retail5()), forever()] }),
  patchUnlinked: () =>
    base({ versions: [retail([main(R1), linked(R2), broken(R3, 'gameUpdateUnlinked'), linked(R4), linked(R5)]), forever()] }),
  linkBroke: () =>
    base({
      versions: [
        retail([main(R1), broken(R2, 'linkBroke'), linked(R3), linked(R4)], { question: { question: 'linkBroke', accountId: id(R2) } }),
        forever(),
      ],
    }),
  smallFix: () =>
    base({
      versions: [retail([main(R1), linked(R2), broken(R3, 'linkedThroughAnother'), broken(R4, 'oldCopy')]), forever()],
    }),
  playedWhileUnlinked: () =>
    base({
      versions: [
        retail([main(R1), broken(R2, 'playedWhileUnlinked'), linked(R3), linked(R4)], {
          question: { question: 'playedWhileUnlinked', accountId: id(R2) },
        }),
        forever(),
      ],
    }),
  unpluggedDrive: () =>
    base({
      versions: [
        retail([main(R1), linked(R2), broken(R3, 'driveNotConnected'), linked(R4)], {
          question: { question: 'unpluggedDrive', accountId: id(R3), drive: 'E:' },
        }),
        forever(),
      ],
    }),
  outsideFolder: () =>
    base({
      versions: [
        retail([main(R1), linked(R2), off(R3, 'outsideFolder'), linked(R4)], {
          question: { question: 'outsideFolder', accountId: id(R3) },
        }),
        forever(),
      ],
    }),
  settingsReset: () => base({ versions: [retail([main(R1), fresh(R2), fresh(R3)], { settingsReset: true }), forever()] }),
  mainChanged: () =>
    base({
      versions: [
        retail(
          [
            main(R1),
            linked(R2, { conditions: ['changed'] }),
            linked(R3, { conditions: ['changed'], notes: ['copiesKeepChangingBack'] }),
            linked(R4),
            linked(R5, { conditions: ['changed'] }),
          ],
          { changedThings: ['keybinds'] },
        ),
      ],
    }),
  backupNotCopied: () => base({ versions: [retail(retail5()), forever()], backup: { notCopied: 4 } }),
  backupStopped: () => base({ versions: [retail(retail5()), forever()], backup: { stopAt: 0.4 } }),
  backupSlow: () => base({ versions: [retail(retail5()), forever()], backup: { slow: true } }),
  backupPickerCancelled: () => base({ versions: [retail(retail5()), forever()], backup: { pickerCancelled: true } }),
  backupInsideGame: () => base({ versions: [retail(retail5()), forever()], backup: { refuse: { code: 'destinationInsideGame' } } }),
  backupNothing: () => base({ versions: [retail(retail5()), forever()], backup: { refuse: { code: 'nothingToBackUp', detail: 'noSettingsFolder' } } }),
  // ---- The Backups page (`&screen=backups`). Sample folders only: never a real person's.
  backupsNone: () => base({ versions: [retail(retail5()), forever()] }),
  backupsSeveral: () =>
    base({
      versions: [retail(retail5()), forever()],
      backups: {
        folder: { willBeMade: false, bytesUsed: 2_160 * MB, freeBytes: 182 * 1024 * MB },
        sets: [
          { daysAgo: 0, hour: 14, versions: [{ versionId: 'wow', bytes: 318 * MB, files: 3310 }, { versionId: 'wowf', bytes: 94 * MB, files: 1180 }] },
          { daysAgo: 3, hour: 21, versions: [{ versionId: 'wow', bytes: 301 * MB, files: 1204, state: { kind: 'unfinished', have: 1204, total: 3290 } }] },
          { daysAgo: 6, hour: 19, versions: [{ versionId: 'wow', bytes: 309 * MB, files: 3281 }, { versionId: 'wowf', bytes: 90 * MB, files: 1162 }] },
          { daysAgo: 12, hour: 20, versions: [{ versionId: 'wow', bytes: 298 * MB, files: 3240, first: true }, { versionId: 'wowf', bytes: 88 * MB, files: 1150, first: true }] },
        ],
      },
    }),
  backupsFolderMissing: () =>
    base({
      versions: [retail(retail5()), forever()],
      backups: {
        folder: { path: 'E:\\WoW backups', isDefault: false, willBeMade: false, state: 'missing', warnings: [{ kind: 'removable' }] },
        sets: [{ daysAgo: 9, hour: 18, versions: [{ versionId: 'wow', bytes: 305 * MB, files: 3270, first: true, state: { kind: 'missing' } }] }],
      },
    }),
  backupsFolderWarnings: () =>
    base({
      versions: [retail(retail5()), forever()],
      backups: {
        folder: {
          // The default, in a Documents folder that OneDrive has taken over.
          path: 'C:\\Users\\Player\\OneDrive\\Documents\\Linkstone backups',
          isDefault: true,
          willBeMade: false,
          bytesUsed: 412 * MB,
          freeBytes: 96 * 1024 * MB,
          warnings: [{ kind: 'cloudSynced', service: 'OneDrive' }, { kind: 'sameDriveAsGame' }],
        },
        sets: [{ daysAgo: 1, hour: 9, versions: [{ versionId: 'wow', bytes: 318 * MB, files: 3310, first: true }, { versionId: 'wowf', bytes: 94 * MB, files: 1180, first: true }] }],
      },
    }),
  backupsFolderNotUsable: () =>
    base({
      versions: [retail(retail5()), forever()],
      backups: { folder: { path: 'D:\\Games\\World of Warcraft\\Backups', isDefault: false, willBeMade: false, state: 'notUsable', refused: 'insideGame' } },
    }),
  backupsRecordDamaged: () =>
    base({
      versions: [retail(retail5()), forever()],
      backups: {
        record: 'damaged',
        folder: { willBeMade: false, bytesUsed: 318 * MB, freeBytes: 182 * 1024 * MB },
        sets: [{ daysAgo: 0, hour: 10, versions: [{ versionId: 'wow', bytes: 318 * MB, files: 3310, state: { kind: 'damaged' } }] }],
      },
    }),
  backupsGameRunning: () => base({ versions: [retail(retail5()), forever()], gameRunningFor: { wowf: 600 } }),
  backupsGameOpened: () => base({ versions: [retail(retail5()), forever()], backups: { gameOpensDuring: 'wow' } }),
  // One version has too little room: the outcome names the drive on Windows, no place on macOS and Linux.
  backupsNoSpace: () => base({ versions: [retail(retail5()), forever()], backups: { noSpaceFor: 'wowf' } }),
  backupsElsewhere: () =>
    base({
      versions: [retail(retail5()), forever()],
      backups: {
        folder: { path: 'F:\\Backups\\Linkstone', isDefault: false, willBeMade: false, bytesUsed: 412 * MB, freeBytes: 1_400 * 1024 * MB },
        sets: [{ daysAgo: 0, hour: 15, versions: [{ versionId: 'wow', bytes: 318 * MB, files: 3310 }, { versionId: 'wowf', bytes: 94 * MB, files: 1180 }] }],
        elsewhere: [
          { daysAgo: 20, hour: 22, versions: [{ versionId: 'wow', bytes: 290 * MB, files: 3201, first: true }, { versionId: 'wowf', bytes: 85 * MB, files: 1120, first: true }] },
          { daysAgo: 45, hour: 17, versions: [{ versionId: 'wow_classic', bytes: 120 * MB, files: 990, label: 'Cataclysm Classic', first: true }] },
        ],
      },
    }),
  backupsBusy: () => base({ versions: [retail(retail5()), forever()], fail: [{ command: 'backUpNow', code: 'busy' }] }),
  // The card names what changed (macros); the question is about the same thing, which looks reset.
  mainLooksReset: (): ScenarioData => {
    const d = scenarios.mainChanged();
    for (const v of d.versions) if (v.changedThings) v.changedThings = ['macros'];
    return { ...d, mainLooksReset: { thing: 'macros', before: 53 } };
  },
  // WoW3 was unlinked on purpose; its saved preference says include (another copy's preferences), and it is new here.
  unlinkedByChoice: () => {
    const d = base({ versions: [retail([main(R1), linked(R2), off(R3, 'turnedOff'), linked(R4), linked(R5)]), forever()] });
    const a = d.versions[0].accounts.find((x) => x.id === id(R3))!;
    Object.assign(a, { unlinkedByChoice: true, include: true, isNew: true, reason: null });
    return d;
  },
  // Another tool linked WoW2 to WoW5 to WoW1; the user may pick WoW2 as the main.
  sharedByAnotherTool: () =>
    base({
      history: [],
      sharedMain: id(R1),
      versions: [retailNew([fresh(R1), linked(R2), linked(R3), linked(R4), linked(R5)])],
    }),
  changedLinksUndo: (): ScenarioData => ({ ...scenarios.unlinkAdopted(), changedLinks: [{ accountId: id(R2), reason: 'recordDamaged' }] }),
  changedLinksPutBack: (): ScenarioData => ({ ...scenarios.linked(), changedLinks: [{ accountId: id(R2), reason: 'leadsIntoGame' }] }),
  // One undo, two questions: changed links on WoW2 and on WoW4.
  undoTwoQuestions: (): ScenarioData => ({
    ...scenarios.unlinkAdopted(),
    changedLinks: [
      { accountId: id(R2), reason: 'recordDamaged' },
      { accountId: id(R4), reason: 'leadsIntoGame' },
    ],
  }),
  // One undo, three questions: a partly missing backup, then changed links on WoW2 and WoW4.
  undoThreeQuestions: (): ScenarioData => {
    const d = scenarios.undoTwoQuestions();
    d.history = [{ ...d.history[0], backup: { kind: 'partial', have: 3, total: 5 } }];
    return d;
  },
  // The backend refuses the first undo for changed links even though it was answered: the dialog re-opens there.
  // The one-press Update meets a plan that changed: the review opens, nothing is re-sent.
  planChangedUpdate: (): ScenarioData => ({ ...scenarios.mainChanged(), refuseOnce: { code: 'planChanged' } }),
  // Two accounts' backups are missing different amounts: two `backupPartial` questions.
  undoTwoPartials: (): ScenarioData => ({ ...scenarios.undoThreeQuestions(), changedLinks: [], partialCounts: [{ have: 3, total: 5 }, { have: 7, total: 9 }] }),
  undoRefused: (): ScenarioData => ({ ...scenarios.changedLinksUndo(), undoRefuseOnce: ['changedLinks'] }),
  // Undo of the first link: WoW3's backup is damaged, so it would not come back (`notBroughtBack`).
  backupNotes: (): ScenarioData => ({ ...scenarios.linked(), notBroughtBack: [{ accountId: id(R3), notes: [{ kind: 'backupDamaged', accountId: id(R3) }] }] }),
  moreRowNotes: () =>
    base({
      history: [],
      versions: [
        retailNew([
          fresh(R1),
          fresh(R2, { planNotes: [{ kind: 'linkTargetNotAFolder', target: 'D:/Addons/Shared.lua' }] }),
          fresh(R3, { planNotes: [{ kind: 'sameFolderAsAnother' }] }),
          fresh(R4, { planNotes: [{ kind: 'heldBack', thing: 'macros', reason: 'mainLooksReset' }] }),
        ]),
      ],
    }),
  // WoW3 keeps its game settings file read-only on purpose: its game options are left alone, nothing asked.
  lockedGameSettings: () =>
    base({
      history: [],
      versions: [retailNew([fresh(R1), fresh(R2), fresh(R3, { planNotes: [{ kind: 'settingsFileRefused', onMain: false, reason: 'readOnly' }] }), fresh(R4)])],
    }),
  tempItemLeft: () =>
    base({
      history: [],
      versions: firstRunVersions(),
      runAttention: [{ id: 'att-t', kind: { kind: 'unexpectedTempItem' }, path: '_retail_/Linkstone/working/3', nothingLost: true, help: '' }],
    }),
  firstCopyFewer: () => base({ versions: firstRunVersions(), history: [], firstCopyFewer: { thing: 'keybinds', main: 2, accounts: { [id(R3)]: 200 } } }),
  linkNotRecreated: () => base({ versions: [retail([main(R1), fresh(R2), fresh(R3), fresh(R5)]), forever()], finishNotes: [{ kind: 'linkNotRecreated', accountId: id(R3) }] }),
  newAccount: () =>
    base({
      versions: [retail([main(R1), linked(R2), linked(R3), linked(R5), fresh(R4, { isNew: true }), off(R6, 'notPlayedForAYear')]), forever()],
    }),
  someNotLinked: () =>
    base({ versions: [retail([main(R1), linked(R2), fresh(R3), fresh(R5), linked(R4)]), forever()] }),
  neverPlayed: () => base({ versions: [retail(retail5()), version('wow_classic_era', 'wow_classic_era', [])] }),
  oldInstall: () =>
    base({ versions: [retail(retail5()), forever(), version('wow-old', 'wow', [main(R1), fresh(R2)], { oldInstall: true, mainId: MAIN })] }),
  // Hidden versions (DECISIONS 2026-12-09, late): one hidden, under the "Hidden 1" line.
  oneHidden: () =>
    base({
      versions: [retail(retail5()), forever(), version('wow_classic_era', 'wow_classic_era', [main(C1), linked(C2)], { mainId: id(C1) })],
      hidden: ['wow_classic_era'],
    }),
  // Several hidden, an old install among them; an old install still shown in the list.
  severalHidden: () =>
    base({
      versions: [
        retail(retail5()),
        version('wow_classic', 'wow_classic', [main(C1), linked(C2)], { mainId: id(C1), expansion: 'mistsOfPandaria' }),
        version('wow_classic_era', 'wow_classic_era', [main(C1), linked(C2)], { mainId: id(C1) }),
        forever(),
        version('wow-old', 'wow', [main(R1), fresh(R2)], { oldInstall: true, mainId: MAIN }),
        version('wowf-old', 'wowf', [main(F1), fresh(F2)], { oldInstall: true, mainId: id(F1) }),
      ],
      hidden: ['wow_classic', 'wow_classic_era', 'wow-old'],
    }),
  // Only one version shown and one hidden: "Hide" is not offered on the one shown.
  oneShown: () => base({ versions: [retail(retail5()), forever()], hidden: ['wowf'] }),
  // An old install removed from the list (DECISIONS 2026-12-10): in Settings only, to put back.
  oneRemoved: () =>
    base({
      versions: [retail(retail5()), forever(), version('wow-old', 'wow', [main(R1), fresh(R2)], { oldInstall: true, mainId: MAIN })],
      removed: ['wow-old'],
    }),
  // A removed old install whose link broke: it needs the person, so it is in the list again (R7-1),
  // with "Remove" on its row; the stored mark comes back once it is fixed.
  removedNeedsYou: () =>
    base({
      versions: [
        retail(retail5()),
        forever(),
        version('wow-old', 'wow', [main(R1), broken(R2, 'linkBroke')], { oldInstall: true, mainId: MAIN, question: { question: 'linkBroke', accountId: id(R2) } }),
      ],
      removed: ['wow-old'],
    }),
  // The old install is the only version shown (Retail hidden): neither "Hide" nor "Remove" is offered on it.
  onlyOldInstallShown: () =>
    base({
      versions: [retail(retail5()), version('wow-old', 'wow', [main(R1), fresh(R2)], { oldInstall: true, mainId: MAIN })],
      hidden: ['wow'],
    }),
  testVersions: () =>
    base({
      versions: [
        retail(retail5()),
        version('wowt', 'wowt', [fresh(R1), fresh(R2)]),
        version('wowxptr', 'wowxptr', []),
        version('wow_beta', 'wow_beta', [main(R1), linked(R2)], { mainId: MAIN }),
        version('wowdev', 'wowdev', []),
        forever(),
        version('wow_classic_beta', 'wow_classic_beta', [fresh(F1), fresh(F2)]),
      ],
    }),
  allVersions: () =>
    base({
      versions: [
        retail(retail5()),
        version('wow_classic', 'wow_classic', [main(C1), linked(C2)], { mainId: id(C1), expansion: 'mistsOfPandaria' }),
        version('wow_classic_ptr', 'wow_classic_ptr', [fresh(C1), fresh(C2)], { expansion: 'mistsOfPandaria' }),
        version('wow_classic_era', 'wow_classic_era', [main(C1), broken(C2, 'gameUpdateUnlinked')], { mainId: id(C1) }),
        version('wow_classic_era_ptr', 'wow_classic_era_ptr', [fresh(C1), fresh(C2)]),
        version('wow_anniversary', 'wow_anniversary', [main(C1), linked(C2, { conditions: ['changed'] })], {
          mainId: id(C1),
          changedThings: ['macros'],
        }),
        forever(),
        version('wow_classic_beta', 'wow_classic_beta', [main(F1)], { mainId: id(F1) }),
        version('wow_classic_titan', 'wow_classic_titan', []),
      ],
    }),
  classicNoExpansion: () =>
    base({ versions: [retail(retail5()), version('wow_classic', 'wow_classic', [main(C1), linked(C2)], { mainId: id(C1) })] }),
  twoBattleNet: () =>
    base({
      versions: [
        retail([
          main(R1),
          linked(R2),
          linked(R3),
          off(B1, 'differentLogin', { notes: ['ownAddonSettings'] }),
          off(B2, 'differentLogin'),
          off(L1, 'differentLogin'),
        ]),
        forever(),
      ],
    }),
  otherTools: () =>
    base({
      versions: [
        retail([
          main(R1),
          linked(R2),
          off(R3, 'setUpByAnotherTool'),
          off(R5, 'managedByAnotherProgram'),
          off(R6, 'unsupportedFolderSetting'),
          off(R8, 'turnedOff', { notes: ['ownAddonSettings'] }),
        ]),
        forever(),
      ],
    }),
  eightLinked: () =>
    base({
      versions: [
        version(
          'wow',
          'wow',
          [
            main(LEGACY1),
            linked(R2),
            linked(R3, { nickname: 'Raid alt' }),
            linked(R4),
            linked(R5),
            off(R6, 'notPlayedForAYear'),
            linked(R7),
            off(B1, 'differentLogin'),
            off(L1, 'differentLogin'),
          ],
          { mainId: 'BRAMBLEMOOR' },
        ),
        forever(),
      ],
    }),

  realMachine: () =>
    base({
      history: [],
      versions: [
        retailNew([fresh(M1), fresh(M2), fresh(M3), fresh(M4), fresh(M5), fresh(M6), fresh(M7), fresh(MB1), fresh(MB2)], { putOff: true }),
        version('wow_classic_era', 'wow_classic_era', [fresh(C1), fresh(C2)], { putOff: true }),
      ],
      // The look-only build (CONTRACT "Two builds"): these commands say "not yet".
      lookOnlyBuild: true,
      fail: (['buildPlan', 'applyPlan', 'cancelWaiting', 'previewUndo', 'undo', 'setUpdateNotice'] as const).map((command) => ({
        command,
        code: 'notAvailableYet' as const,
      })),
    }),

  // ---- One review for every version (the owner's decision 3)
  // Retail found already linked (as the owner's), Forever with no main yet: its suggestion, WoW1, is safe.
  linkAllTwo: () =>
    base({
      history: [],
      versions: [
        retail(
          [
            main(R1),
            linked(macrosOnly(R2), { planNotes: [{ kind: 'changedMoreRecently', thing: 'macros' }] }),
            linked(macrosOnly(R3)),
            linked(macrosOnly(R5)),
            linked(macrosOnly(R8)),
            linked(macrosOnly(B1)),
            linked(EMBERWICK),
          ],
          { foundLinkedNote: true },
        ),
        version('wowf', 'wowf', [fresh(F1), fresh(F2, { planNotes: [{ kind: 'changedMoreRecently', thing: 'keybinds' }, { kind: 'changedMoreRecently', thing: 'macros' }] })]),
      ],
    }),
  // A read-only file on Retail (left alone unless "Replace anyway", never blocking), a first copy to
  // answer on Classic Era, two mains on the Anniversary realm, the game open on Forever.
  linkAllLook: () =>
    base({
      history: [],
      versions: [
        retail([main(R1), linked(R2), fresh(R3), fresh(R5, { planNotes: [{ kind: 'readOnly', thing: 'keybinds' }] })]),
        version('wow_classic_era', 'wow_classic_era', [main(C1), fresh(C2)], { mainId: id(C1) }),
        version('wow_anniversary', 'wow_anniversary', [fresh(C1), fresh(C2)], { twoMains: [id(C1), id(C2)] }),
        version('wowf', 'wowf', [main(F1), fresh(F2), linked(F3)], { mainId: id(F1) }),
      ],
      gameRunningFor: { wowf: 600 },
      firstCopyFewer: { versionId: 'wow_classic_era', thing: 'keybinds', main: 2, accounts: { [id(C2)]: 200 } },
    }),
  // Three versions; the second is refused (the game was started meanwhile), so the third never starts.
  linkAllFails: () =>
    base({
      history: [],
      versions: [
        retail([main(R1), linked(R2), fresh(R3), fresh(R5)]),
        version('wow_classic_era', 'wow_classic_era', [main(C1), fresh(C2)], { mainId: id(C1) }),
        version('wowf', 'wowf', [main(F1), fresh(F2), linked(F3)], { mainId: id(F1) }),
      ],
      refuseOnceFor: { wow_classic_era: { code: 'gameRunning' } },
    }),

  // ---- Waiting and failures
  gameRunning: () =>
    base({
      versions: [retail([main(R1), broken(R2, 'gameUpdateUnlinked'), broken(R3, 'gameUpdateUnlinked'), linked(R4)]), forever()],
      gameRunningFor: { wow: 6 },
    }),
  battleNetUpdating: () =>
    base({
      versions: [
        retail([main(R1), linked(R2, { conditions: ['changed'] }), linked(R3, { conditions: ['changed'] }), linked(R4)], {
          changedThings: ['keybinds', 'macros'],
        }),
      ],
      battleNetUpdatingFor: { wow: 6 },
    }),
  // One account is refused because a file of its was locked after the review (`planChanged` on that account); the others link.
  accountChanged: () =>
    base({
      history: [],
      versions: firstRunVersions(),
      failOnce: { [id(R3)]: { code: 'planChanged', detail: 'WTF/Account/*/macros-cache.txt' } },
    }),
  oneFails: () =>
    base({
      history: [],
      versions: [retailNew([fresh(R1), fresh(R2), fresh(R3), fresh(R4), fresh(R5)])],
      failOnce: { [id(R3)]: { code: 'fileInUse' } },
    }),
  fileInUseKnown: () =>
    base({
      versions: [
        retail([main(R1), linked(R2, { conditions: ['changed'] }), linked(R3, { conditions: ['changed'] }), linked(R4)], {
          changedThings: ['keybinds'],
        }),
      ],
      failOnce: { [id(R2)]: { code: 'fileInUse', program: 'CurseForge' } },
    }),
  accessDenied: () =>
    base({
      versions: [retail([main(R1), linked(R2), broken(R3, 'gameUpdateUnlinked'), linked(R4)]), forever()],
      failOnce: { [id(R3)]: { code: 'accessDenied' } },
    }),
  ransomware: () =>
    base({
      versions: [retail([main(R1), linked(R2), broken(R3, 'gameUpdateUnlinked'), linked(R4)]), forever()],
      refuseOnce: { code: 'ransomwareProtection' },
    }),
  notEnoughSpace: () =>
    base({
      versions: [retail([main(R1), linked(R2), broken(R3, 'gameUpdateUnlinked'), linked(R4)]), forever()],
      refuseOnce: { code: 'notEnoughSpace', drive: 'C:', neededBytes: 120 * MB, freeBytes: 40 * MB },
    }),
  planChanged: () =>
    base({ history: [], versions: firstRunVersions(), refuseOnce: { code: 'planChanged' } }),
  busyRefused: () =>
    base({
      versions: [retail([main(R1), linked(R2), broken(R3, 'gameUpdateUnlinked'), linked(R4)]), forever()],
      refuseOnce: { code: 'busy' },
    }),
  refusedUnknown: () =>
    base({
      versions: [retail([main(R1), linked(R2), broken(R3, 'gameUpdateUnlinked'), linked(R4)]), forever()],
      refuseOnce: { code: 'unknown', detail: 'recovery has not run yet' },
    }),
  mainFolderChanged: () =>
    base({ history: [], versions: [retailNew([fresh(R1), fresh(R2), fresh(R3), fresh(R4), fresh(R5)])], mainFolderChangesAt: id(R3) }),
  runAttention: () =>
    base({
      history: [],
      versions: firstRunVersions(),
      runAttention: [
        {
          id: 'att-1',
          kind: { kind: 'copiedFile', file: 'bindings-cache.wtf' },
          accountId: id(R3),
          path: '_retail_/WTF/Account/314159265#3/bindings-cache.wtf',
          other: '_retail_/Linkstone/backups/1/314159265#3',
          nothingLost: true,
          help: "Open WoW3's folder and delete the extra copy of its keybinds file. The one in the backup stays.",
        },
      ],
    }),
  recoveryAttention: () =>
    base({
      versions: [retail(retail5()), forever()],
      recovery: {
        attention: [
          {
            id: 'att-2',
            kind: { kind: 'settingsInTwoPlaces' },
            accountId: id(R2),
            path: '_retail_/WTF/Account/314159265#2/SavedVariables',
            other: '_retail_/Linkstone/backups/3/314159265#2',
            nothingLost: true,
            help: "Keep the copy of WoW2's addon settings you want, then press Check again. Linkstone left both where they are.",
          },
        ],
      },
    }),
  reviewMoreNotes: () =>
    base({
      history: [],
      versions: [
        retailNew([
          fresh(R1),
          fresh(R2, { planNotes: [{ kind: 'usedByOthers', count: 2 }] }),
          fresh(R3, { planNotes: [{ kind: 'resetByGameUpdate' }, { kind: 'linksInsideKept', count: 2 }] }),
          fresh(R5, { planNotes: [{ kind: 'other', name: 'somethingNewer' }] }),
          off(R8, 'unsupportedFolderSetting', { planNotes: [{ kind: 'caseSensitiveFolder' }] }),
        ]),
      ],
    }),
  // After "Unlink all": every other account switched off and none linked, while the core's card may still say `linked`.
  allUnlinked: () =>
    base({
      versions: [
        retail([main(R1), off(R2, 'turnedOff'), off(R3, 'turnedOff'), off(R4, 'turnedOff'), off(R5, 'turnedOff')]),
        forever(),
      ],
    }),
  unlinkAdopted: () =>
    base({
      versions: [retail(retail5()), forever()],
      history: [
        { versionId: 'wow', daysAgo: 30, kind: 'link', accountIds: [id(R2), id(R3), id(R4), id(R5)], bytes: 300 * MB, adopted: [id(R3)] },
      ],
    }),
  historyThree: () =>
    base({
      versions: [
        retail(retail5()),
        version('wowf', 'wowf', [main(F1), linked(F2, { nickname: 'Healer' }), linked(F3)], { mainId: id(F1) }),
        version('wow_classic_era', 'wow_classic_era', [main(C1), linked(C2)], { mainId: id(C1) }),
      ],
      history: [
        { versionId: 'wow', daysAgo: 0, kind: 'update', accountIds: [id(R2), id(R3)], things: ['keybinds'], bytes: 2 * MB },
        { versionId: 'wowf', daysAgo: 0, kind: 'link', accountIds: [id(F2), id(F3)], bytes: 120 * MB },
        { versionId: 'wow_classic_era', daysAgo: 1, kind: 'link', accountIds: [id(C2)], bytes: 60 * MB },
        { versionId: 'wow', daysAgo: 6, kind: 'link', accountIds: [id(R2), id(R3), id(R4), id(R5)], bytes: 312 * MB },
        // A test realm that has since been uninstalled: its backups went with its folder.
        { versionId: 'wowt', daysAgo: 40, kind: 'link', accountIds: [id(R2)], bytes: 90 * MB, backup: { kind: 'missing' } },
      ],
    }),
  undoAcrossMain: () =>
    base({
      versions: [retail(retail5()), forever()],
      history: [
        { versionId: 'wow', daysAgo: 3, kind: 'changeMain', accountIds: [id(R1)], newMain: id(R1), bytes: 40 * MB },
        { versionId: 'wow', daysAgo: 20, kind: 'link', accountIds: [id(R2), id(R3)], bytes: 300 * MB, adopted: [id(R3)], mainThen: id(R4) },
        { versionId: 'wow', daysAgo: 45, kind: 'repair', accountIds: [id(R4)], bytes: 90 * MB, backup: { kind: 'missing' }, movedBackDaysAgo: 30 },
      ],
      storedBytes: Math.round(1.9 * 1024 ** 3),
    }),
  heldFolder: () =>
    base({
      versions: [retail([main(R1), linked(R2, { conditions: ['changed'] }), linked(R3, { conditions: ['changed'] }), linked(R4)], { changedThings: ['keybinds'] })],
      failOnce: { [id(R2)]: { code: 'fileInUse', program: 'CurseForge, WowUp' }, [id(R3)]: { code: 'fileInUse' } },
    }),
  unlinkNoSpace: () =>
    base({ versions: [retail([main(R1), linked(R2), linked(R3), linked(R4), linked(R5)])], unlinkSpace: { need: 480 * MB, free: 210 * MB } }),
  manyAccountsRun: () =>
    base({
      history: [],
      versions: [
        version('wow', 'wow', [main(LEGACY1), fresh(R2), fresh(R3), fresh(R4), fresh(R5), fresh(R6), fresh(R7), fresh(R8)], {
          mainId: 'BRAMBLEMOOR',
        }),
      ],
    }),

  // ---- Change main and History
  changeMain: () =>
    base({
      versions: [retail([main(R1), linked(R2), off(R3, 'turnedOff'), broken(R4, 'linkBroke'), linked(R5)]), forever()],
    }),
  changeMainMissing: () =>
    base({ versions: [retail([main(R1), linked(R2), off(R3, 'turnedOff'), linked(R4)])], mainSettingsMissing: true }),
  backupMissing: () =>
    base({
      versions: [retail(retail5()), forever()],
      olderBackups: 3,
      history: [
        { versionId: 'wow', daysAgo: 2, kind: 'update', accountIds: [id(R2), id(R3)], things: ['keybinds'], bytes: 2 * MB },
        { versionId: 'wow', daysAgo: 9, kind: 'repair', accountIds: [id(R3)], bytes: 96 * MB, backup: { kind: 'partial', have: 481, total: 493 } },
        { versionId: 'wow', daysAgo: 30, kind: 'link', accountIds: [id(R2), id(R3), id(R4)], bytes: 0, backup: { kind: 'missing' } },
      ],
    }),

  // ---- App-level notices
  interrupted: () =>
    base({
      versions: [retail(retail5()), forever()],
      recovery: { rolledBack: [{ versionId: 'wow', accountId: id(R2) }], finished: [{ versionId: 'wow', accountId: id(R3) }] },
    }),
  interruptedFirstRun: () =>
    base({
      history: [],
      versions: firstRunVersions(),
      recovery: { rolledBack: [{ versionId: 'wow', accountId: id(R2) }] },
    }),
  interruptedGameOpen: () =>
    base({
      versions: [retail(retail5()), forever()],
      recovery: { waitingForGame: ['wow'], rolledBack: [{ versionId: 'wow', accountId: id(R2) }] },
      gameRunningFor: { wow: 6 },
    }),
  preferencesReadOnly: () => base({ versions: [retail(retail5()), forever()], preferencesReadOnly: true }),
  runFromZip: () => base({ runFromZip: true }),
  runFromZipMac: () => base({ runFromZip: true, platform: 'macos' }),
  macPreview: () => base({ platform: 'macos', versions: [retail(retail5()), forever()] }),

  // ---- Look only, one per reason
  safeMode: lookOnly('safeMode', {
    recoveryStep:
      "WoW3's addon settings are both in its own folder and in Linkstone's backup from yesterday. Keep the copy you want in WoW3's folder, then press Check again.",
  }),
  otherWindowsUser: lookOnly('otherWindowsUser'),
  movedByAnotherTool: lookOnly('movedByAnotherTool'),
  restorePointsMoved: lookOnly('restorePointsMoved'),
  otherWindow: lookOnly('otherWindow'),
  historyDamaged: lookOnly('historyDamaged'),
  newerHistory: lookOnly('newerHistory', { newerLinkstone: '0.4.0' }),
  programFiles: lookOnly('programFilesNoPermission'),
  mainKeptOutside: lookOnly('mainKeptOutside', { lookOnlyAccounts: [MAIN] }),
  mainFolderMissing: lookOnly('mainFolderMissing', { lookOnlyAccounts: [MAIN] }),
  twoMains: lookOnly('twoMains', { lookOnlyAccounts: [MAIN, id(R3)], twoMains: [MAIN, id(R3)] }),
  unsupportedDrive: lookOnly('unsupportedDrive'),
  cloudFolder: lookOnly('cloudFolder', { cloudService: 'OneDrive' }),
  waitingToTidy: lookOnly('waitingToTidy'),
  mainFolderStep: lookOnly('mainFolderMissing', {
    lookOnlyAccounts: [MAIN],
    recoveryStep: "WoW1's addon settings are on drive D:, which isn't connected. Connect drive D:, then press Check again, or pick another main.",
  }),
} satisfies Record<string, () => ScenarioData>;

export type ScenarioName = keyof typeof scenarios;
export const scenarioNames = Object.keys(scenarios) as ScenarioName[];

/** Groups for the dev panel. */
export const scenarioGroups: { title: string; names: ScenarioName[] }[] = [
  {
    title: 'First run',
    names: ['firstRun', 'reviewNotes', 'alreadyLinkedMain', 'twoMainsFirstRun', 'eightLicences', 'foundLinked', 'foundLinkedMixed', 'gameOpenReview', 'finishNotes', 'noWow', 'oneAccount'],
  },
  {
    title: 'Home',
    names: [
      'linked', 'patchUnlinked', 'linkBroke', 'smallFix', 'playedWhileUnlinked', 'unpluggedDrive', 'outsideFolder', 'settingsReset',
      'mainChanged', 'newAccount', 'someNotLinked', 'neverPlayed', 'oldInstall', 'oneHidden', 'severalHidden', 'oneShown', 'oneRemoved', 'removedNeedsYou', 'onlyOldInstallShown', 'testVersions', 'allVersions', 'classicNoExpansion',
      'twoBattleNet', 'otherTools', 'eightLinked', 'realMachine',
    ],
  },
  {
    title: 'Waiting and failures',
    names: [
      'gameRunning', 'battleNetUpdating', 'oneFails', 'accountChanged', 'fileInUseKnown', 'heldFolder', 'accessDenied', 'ransomware', 'notEnoughSpace', 'unlinkNoSpace',
      'manyAccountsRun', 'planChanged', 'busyRefused', 'refusedUnknown', 'mainFolderChanged', 'runAttention', 'recoveryAttention', 'reviewMoreNotes',
    ],
  },
  { title: 'All versions', names: ['linkAllTwo', 'linkAllLook', 'linkAllFails'] },
  {
    title: 'Backups',
    names: [
      'backupsNone', 'backupsSeveral', 'backupsFolderMissing', 'backupsFolderWarnings', 'backupsFolderNotUsable', 'backupsRecordDamaged',
      'backupsGameRunning', 'backupsGameOpened', 'backupsNoSpace', 'backupsElsewhere', 'backupsBusy',
    ],
  },
  { title: 'Change main and History', names: ['changeMain', 'changeMainMissing', 'backupMissing', 'undoAcrossMain', 'historyThree', 'unlinkAdopted', 'allUnlinked'] },
  { title: 'App notices', names: ['interrupted', 'interruptedFirstRun', 'interruptedGameOpen', 'preferencesReadOnly', 'runFromZip', 'macPreview'] },
  {
    title: 'Look only',
    names: [
      'safeMode', 'otherWindowsUser', 'movedByAnotherTool', 'restorePointsMoved', 'otherWindow', 'historyDamaged', 'newerHistory',
      'programFiles', 'mainKeptOutside', 'mainFolderMissing', 'mainFolderStep', 'twoMains', 'unsupportedDrive', 'cloudFolder', 'waitingToTidy',
    ],
  },
];

export function isScenario(name: string | null): name is ScenarioName {
  return name !== null && Object.prototype.hasOwnProperty.call(scenarios, name);
}

/** The scenario named in the URL (`?scenario=…`), or the first-run default. */
export function scenarioFromUrl(search = window.location.search): ScenarioName {
  const name = new URLSearchParams(search).get('scenario');
  return isScenario(name) ? name : 'firstRun';
}
