// In-memory backend for designing and testing the interface in a normal
// browser. Behaviour follows docs/DESIGN.md and docs/ux/FLOW.md; timings are
// simulated and scaled by `speed` (0 in tests). Never part of a production
// build (src/api/index.ts loads it only in development).
import type { Backend, BuildPlanRequest, OnProgress } from '../backend';
import { forPlatform, localDrive, localPath, platformFromUrl, sampleGameFolder, type MockPlatform } from './platform';
import type {
  BackupResult,
  BackupSettings,
  BackupSettingsChange,
  BackupsOverview,
  BackUpNowResult,
  BackupFolderChange,
  BackupFolderView,
  BackupSet,
  BackupState,
  PartialCounts,
  AccountId,
  AccountPlan,
  AccountView,
  ApplyResult,
  Blocker,
  Character,
  ErrorCode,
  FinishNote,
  FirstRunState,
  HistoryEntry,
  HistoryKind,
  HistoryResult,
  LastPlayed,
  LinkThing,
  MainProposal,
  Plan,
  PlanNote,
  PlanQuestion,
  RealmSummary,
  ScanResult,
  Settings,
  UiError,
  UndoPreview,
  VersionCard,
  VersionDetail,
  VersionSummary,
} from '../types';
import { accountStatus, versionState } from '../../logic/status';
import { defaultLinkSet, enabledThings } from '../../logic/loses';
import { pickTopCharacters, sortCharacters } from '../../logic/accounts';
import { isOld } from '../../logic/time';
import { isTestVersion, versionLabel } from '../../logic/versions';
import { scenarios, type MockAccount, type MockBackupSeed, type MockVersion, type ScenarioData, type ScenarioName } from './scenarios';

interface Snapshot {
  mainId: string | null;
  accounts: MockAccount[];
  changedThings: LinkThing[];
  question: MockVersion['question'];
  settingsReset: boolean;
}

interface MockHistory extends HistoryEntry {
  snapshot: Snapshot | null;
  /** Scenario seed: the main when this entry was made, when it differs from the snapshot's. */
  mainThenSeed?: string;
}

const clone = <T>(x: T): T => structuredClone(x);

/** A command made to reject: `?fail=applyPlan:notAvailableYet,history:unknown:once` in the URL, or `opts.fail` in tests. */
export interface MockFailure {
  command: keyof Backend;
  code: ErrorCode;
  /** Only the first call fails; "Try again" then works. */
  once?: boolean;
}

export function failuresFromUrl(search = typeof window === 'undefined' ? '' : window.location.search): MockFailure[] {
  const raw = new URLSearchParams(search).get('fail');
  if (!raw) return [];
  return raw.split(',').map((part) => {
    const [command, code = 'unknown', once] = part.split(':');
    return { command: command as keyof Backend, code: code as ErrorCode, once: once === 'once' };
  });
}
const placeKey = (c: Character) => (c.place ? JSON.stringify(c.place) : null);

export class MockBackend implements Backend {
  private w: ScenarioData;
  private settings: Settings;
  /** Like the core's app settings file: the versions the person hid (`setVersionHidden`). */
  private hiddenVersions = new Set<string>();
  /** The old installs the person removed from the list (`setVersionRemoved`), stored like hidden ones. */
  private removedVersions = new Set<string>();
  private plans = new Map<string, { plan: Plan; req: BuildPlanRequest }>();
  private historyList: MockHistory[] = [];
  private gameClosesAt: Record<string, number> = {};
  private battleNetDoneAt: Record<string, number> = {};
  private cancelled = new Set<string>();
  private seq = 0;
  private finishNotesShown = false;
  private readonly speed: number;

  readonly scenario: ScenarioName;

  constructor(scenario: ScenarioName, opts: { speed?: number; fail?: MockFailure[]; lookOnly?: boolean; platform?: MockPlatform } = {}) {
    this.scenario = scenario;
    this.w = scenarios[scenario]();
    // `?platform=macos` (or `linux`, `windows`) in the URL shows any scenario as that system, as its backend would send it.
    this.w = forPlatform(this.w, opts.platform ?? platformFromUrl() ?? this.w.platform);
    // `?lookOnly=1` in the URL shows any scenario as the look-only build.
    const lookOnly = opts.lookOnly ?? (typeof window !== 'undefined' && new URLSearchParams(window.location.search).get('lookOnly') === '1' ? true : undefined);
    if (lookOnly !== undefined) this.w.lookOnlyBuild = lookOnly;
    this.speed = opts.speed ?? 1;
    this.hiddenVersions = new Set(this.w.hidden ?? []);
    this.removedVersions = new Set(this.w.removed ?? []);
    this.settings = {
      link: { ...defaultLinkSet },
      includeOldAccounts: false,
      tellMeAfterUpdate: false,
      updateNoticeOffered: false,
    };
    for (const seed of this.w.history) {
      const v = this.w.versions.find((x) => x.id === seed.versionId);
      // A version no longer installed still has its lines (the core keeps its journal); nothing to bring back.
      this.historyList.push({
        id: this.nextId('h'),
        versionId: seed.versionId,
        when: new Date(Date.now() - seed.daysAgo * 86_400_000 - 3 * 3_600_000).toISOString(),
        kind: seed.kind,
        accountIds: seed.accountIds,
        things: seed.things ?? enabledThings(defaultLinkSet),
        newMain: seed.newMain,
        // A change of main is undone by changing the main back, not from History (CONTRACT).
        undoable: !!v && seed.kind !== 'backup' && seed.kind !== 'changeMain' && !this.w.lookOnlyBuild,
        backup: seed.backup ?? { kind: 'ok' },
        restorePointBytes: seed.bytes,
        savedTo: seed.kind === 'backup' ? this.path('D:\\WoW backups') : undefined,
        adopted: seed.adopted,
        mainThenSeed: seed.mainThen,
        movedBack:
          seed.movedBackDaysAgo === undefined ? undefined : [{ by: 'h-earlier', when: new Date(Date.now() - seed.movedBackDaysAgo * 86_400_000).toISOString(), files: 12 }],
        snapshot: seed.kind === 'backup' || !v ? null : this.guessSnapshot(v, seed.kind, seed.accountIds),
      });
    }
    // Dev: the panel's "Close while running" fires the held-close event; `?closeHeld=ms` fires it after that long.
    if (typeof window !== 'undefined') {
      (window as unknown as { __linkstoneMock?: MockBackend }).__linkstoneMock = this;
      const at = Number(new URLSearchParams(window.location.search).get('closeHeld') ?? '');
      if (at > 0) setTimeout(() => this.fireCloseHeld(), at);
    }
    // Any command can be made to reject with a chosen code, to see and test the failure paths.
    for (const f of [...(this.w.fail ?? []), ...(opts.fail ?? failuresFromUrl())]) this.failWith(f);
  }

  private failWith({ command, code, once }: MockFailure) {
    const real = (this as unknown as Record<string, (...a: unknown[]) => Promise<unknown>>)[command];
    if (typeof real !== 'function') return;
    let left = once ? 1 : Infinity;
    (this as unknown as Record<string, unknown>)[command] = async (...args: unknown[]) => {
      if (left <= 0) return real.apply(this, args);
      left -= 1;
      await this.delay(120);
      throw { code, detail: `mock: ${command} rejected with ${code}` } satisfies UiError;
    };
  }

  // ---- helpers

  /** A Windows sample path in this system's form. */
  private path(winPath: string) {
    return localPath(this.w.platform, winPath);
  }

  private nextId(prefix: string) {
    this.seq += 1;
    return `${prefix}${this.seq}`;
  }

  private delay(ms: number) {
    return new Promise<void>((resolve) => setTimeout(resolve, ms * this.speed));
  }

  private version(id: string): MockVersion {
    const v = this.w.versions.find((x) => x.id === id);
    if (!v) throw { code: 'unknown', detail: `no version ${id}` } satisfies UiError;
    return v;
  }

  private account(v: MockVersion, id: AccountId): MockAccount {
    const a = v.accounts.find((x) => x.id === id);
    if (!a) throw { code: 'unknown', detail: `no account ${id}` } satisfies UiError;
    return a;
  }

  private snapshot(v: MockVersion): Snapshot {
    return clone({ mainId: v.mainId, accounts: v.accounts, changedThings: v.changedThings, question: v.question, settingsReset: v.settingsReset });
  }

  /** A plausible "before" state for seeded history, so its Undo does something. */
  private guessSnapshot(v: MockVersion, kind: HistoryKind, ids: AccountId[]): Snapshot {
    const snap = this.snapshot(v);
    for (const a of snap.accounts) {
      if (!ids.includes(a.id)) continue;
      if (kind === 'link') {
        a.uses = [];
        a.conditions = [];
        a.include = false;
        a.reason = 'turnedOff';
      } else if (kind === 'repair') {
        a.conditions = ['broken'];
        a.reason = 'gameUpdateUnlinked';
      } else if (kind === 'update') {
        a.conditions = ['changed'];
      }
    }
    if (kind === 'update') snap.changedThings = ['keybinds'];
    return snap;
  }

  private lastPlayedOf(a: MockAccount): LastPlayed {
    const pool = a.characters.filter((c) => c.listed).length ? a.characters.filter((c) => c.listed) : a.characters;
    const top = sortCharacters(pool)[0];
    if (!top) return a.playedAt ? { kind: 'at', when: a.playedAt } : { kind: 'notOnThisPc' };
    return top.lastPlayed;
  }

  private view(v: MockVersion, a: MockAccount): AccountView {
    const listed = a.characters.filter((c) => c.listed);
    const counted = a.countSource === 'folders' ? a.characters : listed;
    const places = new Set(counted.map(placeKey).filter((x) => x !== null));
    const realmSummary: RealmSummary =
      places.size === 0
        ? { kind: 'none' }
        : places.size === 1 && counted.every((c) => c.place)
          ? { kind: 'single', place: counted[0].place! }
          : places.size === 1
            ? { kind: 'none' }
            : { kind: 'many' };
    const now = new Date();
    return {
      id: a.id,
      licenceName: a.licenceName,
      licenceIndex: a.licenceIndex,
      oldStyle: a.legacyName !== null,
      folder: a.folder,
      nickname: a.nickname,
      loginGroup: a.loginGroup,
      lastPlayed: this.lastPlayedOf(a),
      characterCount: a.listOnlyCount ?? counted.length,
      characterCountSource: a.countSource,
      topCharacters: clone(pickTopCharacters(a.characters)),
      realmSummary,
      oldCharacterCount: counted.filter((c) => isOld(c.lastPlayed, now)).length,
      leftoverFolderCount: a.characters.length - listed.length,
      isMain: a.id === v.mainId,
      include: a.include,
      isNew: a.isNew,
      ...(a.unlinkedByChoice ? { unlinkedByChoice: true } : {}),
      conditions: [...a.conditions],
      reason: a.reason,
      ownThings: [...a.ownThings],
      uses: [...a.uses],
      broken: [...a.broken],
      notes: [...a.notes],
      addonDataSize: a.addonDataSize,
      beforeLinking: this.beforeLinking(v, a),
    };
  }

  /**
   * Like the core: the restore point from before Linkstone first linked this account, when
   * it still exists and could be brought back for it alone. None for an adopted account.
   */
  private beforeLinking(v: MockVersion, a: MockAccount): AccountView['beforeLinking'] {
    if (a.id === v.mainId || a.uses.length === 0) return undefined;
    const first = this.historyList
      .filter((h) => h.versionId === v.id && h.kind === 'link' && h.accountIds.includes(a.id))
      .sort((x, y) => x.when.localeCompare(y.when))[0];
    if (!first || first.adopted?.includes(a.id) || first.backup.kind === 'missing' || !first.snapshot || first.undoneBy) return undefined;
    if (this.mainChangedSince(first)) return undefined;
    return { historyId: first.id, when: first.when };
  }

  private played(a: MockAccount) {
    return a.characters.length > 0 || (a.listOnlyCount ?? 0) > 0;
  }

  private card(v: MockVersion): VersionCard {
    if (v.accounts.length === 0) return { kind: 'neverPlayed' };
    if (v.lookOnly) {
      return {
        kind: 'lookOnly',
        reason: v.lookOnly,
        accountIds: v.lookOnlyAccounts,
        cloudService: v.cloudService,
        linkstoneVersion: v.newerLinkstone,
        recoveryStep: v.recoveryStep,
      };
    }
    if (v.accounts.filter((a) => this.played(a)).length < 2) return { kind: 'onlyOneAccount' };
    if (v.settingsReset) return { kind: 'settingsReset' };
    if (!v.mainId) return { kind: 'notSetUp' };
    if (v.question) return { kind: 'accountQuestion', ...v.question };
    const others = v.accounts.filter((a) => a.id !== v.mainId);
    const brokenBy = (...reasons: string[]) => others.filter((a) => a.conditions.includes('broken') && reasons.includes(a.reason ?? ''));
    const unlinked = brokenBy('gameUpdateUnlinked', 'linkBroke', 'playedWhileUnlinked', 'driveNotConnected');
    if (unlinked.length) return { kind: 'patchUnlinked', count: unlinked.length, accountIds: unlinked.map((a) => a.id) };
    const small = brokenBy('oldCopy', 'linkedThroughAnother');
    if (small.length) return { kind: 'smallFix', count: small.length, accountIds: small.map((a) => a.id) };
    // An account the user unlinked is never nudged to link again, whatever its preferences say.
    const fresh = others.find((a) => a.isNew && a.conditions.includes('notLinked') && !a.unlinkedByChoice);
    if (fresh) return { kind: 'newAccount', accountId: fresh.id };
    const notLinked = others.filter((a) => a.include && a.conditions.includes('notLinked') && !a.unlinkedByChoice);
    if (notLinked.length) return { kind: 'notLinked', count: notLinked.length };
    const changed = others.filter((a) => a.include && a.conditions.includes('changed'));
    if (changed.length) return { kind: 'mainChanged', things: v.changedThings, count: changed.length };
    const count = others.filter((a) => a.include && a.uses.length).length + 1;
    return { kind: 'linked', count, checkedAt: v.lastCheck };
  }

  private firstRunState(v: MockVersion): FirstRunState {
    if (v.foundLinkedNote) return 'alreadyLinkedNothingToDecide';
    if (v.mainId) return 'linked';
    if (v.twoMains) return 'twoMains';
    if (v.putOff) return 'putOff';
    return 'needsPick';
  }

  /**
   * A version that needs the person is shown whatever was stored (review R7-1), by the core's
   * own list (`view::needs_you`): a link that went (the patch and small-fix cards, and the
   * account questions about a link), an unfinished run, Linkstone's own record damaged or
   * moved, the main's folder missing, or recovery holding it. Not a settings reset, the
   * "outside folder" question, or anything that only offers something. The stored hidden or
   * removed mark is kept and applies again once that is settled.
   */
  private needsPerson(v: MockVersion): boolean {
    const r = this.w.recovery;
    if (r.safeMode?.includes(v.id) || r.waitingForGame?.includes(v.id)) return true;
    const card = this.card(v);
    if (card.kind === 'lookOnly')
      return ['waitingToTidy', 'historyDamaged', 'restorePointsMoved', 'mainFolderMissing'].includes(card.reason) || !!card.recoveryStep;
    if (card.kind === 'accountQuestion') return card.question !== 'outsideFolder';
    return card.kind === 'patchUnlinked' || card.kind === 'smallFix';
  }

  /**
   * Like the core's `Hiding::of`: removed only while it is an old install; a version that needs
   * the person is neither (R7-1). Then the list is never empty: if nothing would be shown, no
   * version is sent as hidden; only if still nothing would be, none is sent as removed (R7-6).
   */
  private marks(id: string): { hidden: boolean; removed: boolean } {
    const stored = (v: MockVersion) => {
      const free = !this.needsPerson(v);
      return { hidden: free && this.hiddenVersions.has(v.id), removed: free && v.oldInstall && this.removedVersions.has(v.id) };
    };
    const all = this.w.versions.map(stored);
    const shown = (m: { hidden: boolean; removed: boolean }) => !m.hidden && !m.removed;
    const keepHidden = all.some(shown);
    const keepRemoved = keepHidden || all.some((m) => !m.removed);
    const m = stored(this.version(id));
    return { hidden: keepHidden && m.hidden, removed: keepRemoved && m.removed };
  }

  /** Shown in the list as the core counts it: neither hidden nor removed. */
  private shownNow(id: string) {
    const m = this.marks(id);
    return !m.hidden && !m.removed;
  }

  private summary(v: MockVersion): VersionSummary {
    const card = this.card(v);
    const state = versionState(card, v.mainId);
    const dated = v.accounts.map((a) => this.lastPlayedOf(a)).filter((l) => l.kind === 'at').map((l) => (l as { when: string }).when);
    return {
      id: v.id,
      code: v.code,
      expansion: v.expansion,
      oldInstall: v.oldInstall,
      ...this.marks(v.id),
      lastPlayed: dated.sort().at(-1) ?? null,
      playedAccountCount: v.accounts.filter((a) => this.played(a)).length,
      firstRunState: this.firstRunState(v),
      card,
      statuses: v.accounts.map((a) => accountStatus({ ...a, isMain: a.id === v.mainId }, state)),
      gameRunning: this.gameRunning(v.id),
      battleNetBusy: this.battleNetBusy(v.id),
    };
  }

  private gameRunning(versionId: string): boolean {
    if (this.w.gameRunningFor[versionId] === undefined) return false;
    const closes = this.gameClosesAt[versionId];
    return closes === undefined || Date.now() < closes;
  }

  private battleNetBusy(versionId: string): boolean {
    if (this.w.battleNetUpdatingFor[versionId] === undefined) return false;
    const done = this.battleNetDoneAt[versionId];
    return done === undefined || Date.now() < done;
  }

  /** The mock "closes" the game a few seconds after something starts waiting for it. */
  private startClock(versionId: string) {
    const g = this.w.gameRunningFor[versionId];
    if (g !== undefined && this.gameClosesAt[versionId] === undefined) this.gameClosesAt[versionId] = Date.now() + g * 1000 * this.speed;
    const b = this.w.battleNetUpdatingFor[versionId];
    if (b !== undefined && this.battleNetDoneAt[versionId] === undefined) this.battleNetDoneAt[versionId] = Date.now() + b * 1000 * this.speed;
  }

  /** Checked right before each account; waits and carries on by itself. False when cancelled. */
  private async waitUntilClear(versionId: string, planId: string, onProgress: OnProgress): Promise<boolean> {
    // Like the core: only the game blocks a run (Battle.net is never reported), and
    // `unblocked` is sent once per wait.
    let said: 'game' | null = null;
    for (;;) {
      if (this.cancelled.has(planId)) return false;
      if (this.gameRunning(versionId)) {
        this.startClock(versionId);
        if (said !== 'game') onProgress({ kind: 'blockedByGame', versionId });
        said = 'game';
      } else {
        if (said) onProgress({ kind: 'unblocked', versionId });
        return true;
      }
      await this.delay(250);
      if (this.speed === 0) await new Promise((r) => setTimeout(r, 1));
    }
  }

  private nextVersion(after: string): string | null {
    const candidates = this.w.versions
      .filter((v) => v.id !== after && !v.oldInstall && !v.mainId && !v.putOff && !isTestVersion(v.code) && !v.lookOnly && this.shownNow(v.id))
      .filter((v) => v.accounts.filter((a) => this.played(a)).length >= 2)
      .map((v) => this.summary(v))
      .sort((a, b) => (b.lastPlayed ?? '').localeCompare(a.lastPlayed ?? ''));
    return candidates[0]?.id ?? null;
  }

  // ---- commands

  async appInfo() {
    return {
      version: '0.1.0',
      platform: this.w.platform,
      webviewVersion: null,
      runFromZip: this.w.runFromZip,
      preferencesReadOnly: this.w.preferencesReadOnly,
      lookOnly: this.w.lookOnlyBuild,
    };
  }

  async recoverPending() {
    const r = this.w.recovery;
    const waiting = (r.waitingForGame ?? []).filter((id) => this.gameRunning(id));
    if (waiting.length) {
      waiting.forEach((id) => this.startClock(id));
      return { finished: [], rolledBack: [], waitingForGame: waiting, needsAttention: [], safeMode: [] };
    }
    return {
      finished: r.finished ?? [],
      rolledBack: r.rolledBack ?? [],
      waitingForGame: [],
      needsAttention: r.needsAttention ?? [],
      safeMode: r.safeMode ?? [],
      attention: r.attention,
    };
  }

  async scan(): Promise<ScanResult> {
    await this.delay(this.w.scanSeconds * 1000);
    if (this.w.notFound) return { versions: [], notFound: true };
    // Like the core: every version, old installs and hidden ones included, each marked.
    return { versions: this.w.versions.map((v) => this.summary(v)), notFound: false };
  }

  async versionDetail({ versionId }: { versionId: string }): Promise<VersionDetail> {
    await this.delay(60);
    const v = this.version(versionId);
    const summary = this.summary(v);
    const order = (a: MockAccount) => (a.loginGroup.kind === 'yours' ? 0 : a.loginGroup.kind === 'other' ? a.loginGroup.n : 99) * 100 + a.licenceIndex;
    const accounts = [...v.accounts].sort((a, b) => order(a) - order(b)).map((a) => this.view(v, a));
    return { version: summary, main: v.mainId, accounts, card: summary.card, drive: v.drive, showFoundLinkedNote: v.foundLinkedNote };
  }

  async listCharacters({ versionId, accountId }: { versionId: string; accountId: string }): Promise<Character[]> {
    await this.delay(90);
    return clone(sortCharacters(this.account(this.version(versionId), accountId).characters));
  }

  async proposeMain({ versionId }: { versionId: string }): Promise<MainProposal> {
    const v = this.version(versionId);
    if (v.twoMains) {
      const [a, b] = v.twoMains.map((id) => this.account(v, id));
      const newer = (x: MockAccount) => (this.lastPlayedOf(x).kind === 'at' ? (this.lastPlayedOf(x) as { when: string }).when : '');
      const pair: [string, string] = newer(a) >= newer(b) ? [a.id, b.id] : [b.id, a.id];
      return { accountId: pair[0], reason: 'alreadyLinked', twoMains: pair };
    }
    if (v.mainId) return { accountId: v.mainId, reason: 'alreadyLinked', linkedTo: v.mainId };
    if (v.linkedTo) return { accountId: v.linkedTo, reason: 'alreadyLinked', linkedTo: v.linkedTo };
    const score = (a: MockAccount) => {
      const lp = this.lastPlayedOf(a);
      return [this.view(v, a).characterCount, lp.kind === 'at' ? lp.when : ''] as const;
    };
    const best = [...v.accounts].filter((a) => a.loginGroup.kind === 'yours').sort((a, b) => {
      const [ca, ta] = score(a);
      const [cb, tb] = score(b);
      return cb - ca || tb.localeCompare(ta);
    })[0] ?? v.accounts[0];
    return { accountId: best.id, reason: 'mostPlayed' };
  }

  async setMain({ versionId, accountId }: { versionId: string; accountId: string; acceptWarning: boolean }) {
    const v = this.version(versionId);
    v.mainId = accountId;
    v.twoMains = null;
    const a = this.account(v, accountId);
    a.conditions = [];
    a.include = true;
    a.reason = null;
  }

  async putOffFirstRun({ versionId }: { versionId: string }) {
    this.version(versionId).putOff = true;
  }

  async buildPlan(req: BuildPlanRequest): Promise<Plan> {
    await this.delay(120);
    const v = this.version(req.versionId);
    // Like the core: a link for a main other than the recorded one meets a main-changed blocker,
    // which the app returns as `planChanged`. Changing the main is its own plan (`changeMain`).
    if (req.kind === 'link' && req.main && v.mainId && req.main !== v.mainId)
      throw { code: 'planChanged', detail: 'the main is not the recorded main' } satisfies UiError;
    const mainId = req.main ?? v.mainId;
    const others = v.accounts.filter((a) => a.id !== mainId && a.id !== req.newMain);
    const pick = (pred: (a: MockAccount) => boolean) => others.filter(pred);
    let targets: MockAccount[];
    switch (req.kind) {
      case 'link':
        targets = others;
        break;
      case 'repair':
        targets = pick((a) => a.conditions.includes('broken') || a.id === v.question?.accountId);
        break;
      case 'update':
        targets = pick((a) => a.include && a.conditions.includes('changed'));
        break;
      case 'changeMain':
        targets = v.accounts.filter((a) => a.id !== req.newMain && (a.include || a.id === v.mainId));
        break;
      case 'unlinkAll':
        targets = pick((a) => a.uses.length > 0);
        break;
      case 'unlink':
        // Like the core: the accounts to unlink, never none.
        if (req.include.length === 0) throw { code: 'unknown', detail: 'unlink needs at least one account' } satisfies UiError;
        targets = pick((a) => req.include.includes(a.id));
        break;
    }
    const things = enabledThings(req.link);
    const accounts: AccountPlan[] = targets.map((a) => {
      const include = req.kind === 'link' ? req.include.includes(a.id) : true;
      const notes: PlanNote[] = [...(a.planNotes ?? [])];
      if (a.loginGroup.kind !== 'yours') notes.push({ kind: 'differentLogin' });
      if (req.takeOver?.includes(a.id)) notes.push({ kind: 'takesOverOtherTool' });
      const alreadyLinked = a.uses.includes('addonSettings') && !a.conditions.includes('broken');
      // Like the core: a thing held back for this account is not copied, so it is not replaced either.
      const held = new Set(notes.flatMap((n) => (n.kind === 'heldBack' ? [n.thing] : [])));
      const loses =
        req.kind === 'link' || req.kind === 'repair'
          ? things.filter((x) => a.ownThings.includes(x) && !held.has(x) && !(alreadyLinked && a.uses.includes(x) && x === 'addonSettings'))
          : [];
      // Like the core (propose.rs): an account already linked to the main is offered whatever its login.
      const leftOutReason = !a.include ? (a.reason ?? 'turnedOff') : a.loginGroup.kind !== 'yours' && !alreadyLinked ? 'differentLogin' : null;
      // Game-option groups are merged, not replaced: counts of what changes (COPY-OPTIONS 6).
      const seed = a.id.length + a.id.charCodeAt(a.id.length - 1);
      const settingChanges = (['camera', 'nameplates', 'chatOptions', 'gameplayOptions'] as const)
        .filter(() => req.kind === 'link' || req.kind === 'repair')
        .map((g, i) => ({ group: g, changed: (seed + i * 3) % 9, added: (seed + i) % 3, removed: 0 }));
      return { accountId: a.id, include, alreadyLinked, loses, notes, leftOutReason, ...(settingChanges.length ? { settingChanges } : {}) };
    });
    const questions: PlanQuestion[] = [];
    for (const a of accounts) {
      for (const n of a.notes) {
        // Listed until the user agrees to replace it; never blocking: unlisted, it is left alone.
        if (n.kind === 'readOnly' && a.include && !req.replaceReadOnly?.some((r) => r.accountId === a.accountId && r.thing === n.thing))
          questions.push({ kind: 'replaceReadOnly', accountId: a.accountId, thing: n.thing });
      }
    }
    // A first copy where the main has far fewer than an account (no "before" to compare with):
    // one question per account that trips, naming it; unanswered, the thing is left out for those accounts only.
    const first = this.w.firstCopyFewer;
    if (first && (!first.versionId || first.versionId === v.id) && req.kind === 'link' && req.link[first.thing] && !req.copyResetMain?.includes(first.thing)) {
      for (const a of accounts) {
        const theirs = first.accounts[a.accountId];
        if (theirs === undefined || !a.include) continue;
        if (req.copyResetMain === undefined) questions.push({ kind: 'mainLooksReset', thing: first.thing, before: theirs, now: first.main, comparedWith: a.accountId });
        a.mainHasFarLess = [first.thing];
        a.notes.push({ kind: 'heldBack', thing: first.thing, reason: 'mainHasFarLess' });
        a.loses = a.loses.filter((x) => x !== first.thing);
      }
    }
    // The others already use another main's addon settings (linked by another tool) and a different main was picked.
    const shared = this.w.sharedMain;
    // Answered only by naming the account the links lead to, as the question showed it.
    if (shared && req.kind === 'link' && req.main && req.main !== shared && req.replaceShared !== shared) {
      questions.push({ kind: 'othersUseAnotherMain', accountId: shared, count: accounts.filter((a) => a.alreadyLinked).length });
    }
    // A main whose file looks reset asks before it is copied; `copyResetMain` present means answered.
    const reset = this.w.mainLooksReset;
    if (reset && req.link[reset.thing] && req.copyResetMain === undefined && ['link', 'update', 'repair'].includes(req.kind)) {
      questions.push({ kind: 'mainLooksReset', thing: reset.thing, before: reset.before, now: 0 });
    }
    if (req.kind === 'changeMain' && req.newMain) {
      const nm = this.account(v, req.newMain);
      if (nm.ownThings.includes('addonSettings') && !nm.uses.includes('addonSettings')) questions.push({ kind: 'whichSettingsWin', newMain: nm.id });
    }
    const blockers: Blocker[] = [];
    if (this.gameRunning(v.id)) blockers.push({ kind: 'gameRunning' });
    if (this.battleNetBusy(v.id)) blockers.push({ kind: 'battleNetUpdating' });
    if ((req.kind === 'unlinkAll' || req.kind === 'unlink') && this.w.unlinkSpace) {
      blockers.push({ kind: 'notEnoughSpace', drive: v.drive, neededBytes: this.w.unlinkSpace.need, freeBytes: this.w.unlinkSpace.free });
    }
    const plan: Plan = {
      planId: this.nextId('p'),
      versionId: v.id,
      kind: req.kind,
      accounts,
      linkCount: accounts.filter((a) => a.include).length,
      questions,
      blockers,
      newMain: req.newMain,
    };
    this.plans.set(plan.planId, { plan, req });
    this.latestPlan.set(plan.versionId, plan.planId);
    return clone(plan);
  }

  async blockers({ versionId }: { versionId: string }): Promise<Blocker[]> {
    const out: Blocker[] = [];
    if (this.gameRunning(versionId)) out.push({ kind: 'gameRunning' });
    if (this.battleNetBusy(versionId)) out.push({ kind: 'battleNetUpdating' });
    return out;
  }

  async cancelWaiting({ planId }: { planId: string }) {
    this.cancelled.add(planId);
  }

  async applyPlan({ planId }: { planId: string }, onProgress: OnProgress): Promise<ApplyResult> {
    const entry = this.plans.get(planId);
    // Like the core: an unknown or expired id is refused as changed (with a rebuilt plan when there is one).
    if (!entry) return { historyId: null, done: 0, failed: [], refused: { code: 'planChanged', detail: 'plan expired' }, notes: [], nextVersion: null };
    const { plan, req } = entry;
    // Never reached by the interface (it asks first): a blocking question unanswered is a typed refusal.
    // An old plan id (a newer plan was built since) is refused as changed, never applied.
    const latest = this.latestPlan.get(plan.versionId);
    if (latest && latest !== plan.planId) {
      const rebuilt = this.plans.get(latest)?.plan;
      return { historyId: null, done: 0, failed: [], refused: { code: 'planChanged', detail: 'a newer plan was built', ...(rebuilt ? { plan: clone(rebuilt) } : {}) }, notes: [], nextVersion: null };
    }
    if (plan.questions.some((q) => q.kind === 'othersUseAnotherMain'))
      throw { code: 'questionsUnanswered', unanswered: ['othersUseAnotherMain'] } satisfies UiError;
    const v = this.version(plan.versionId);
    const ids = plan.accounts.filter((a) => a.include).map((a) => a.accountId);
    if (this.w.refuseOnce) {
      const refused = this.w.refuseOnce;
      this.w.refuseOnce = null;
      await this.delay(500);
      return { historyId: null, done: 0, failed: [], refused, notes: [], nextVersion: null };
    }
    const refuseHere = this.w.refuseOnceFor?.[plan.versionId];
    if (refuseHere) {
      delete this.w.refuseOnceFor![plan.versionId];
      await this.delay(500);
      return { historyId: null, done: 0, failed: [], refused: refuseHere, notes: [], nextVersion: null };
    }
    // Like the core: `started`, then `waiting` for every account straight away.
    this.accountStarted = false;
    onProgress({ kind: 'started', totalAccounts: ids.length });
    for (const id of ids) onProgress({ kind: 'accountStep', accountId: id, step: 'waiting' });
    if (req.kind === 'link' && req.main && v.mainId !== req.main) await this.setMain({ versionId: v.id, accountId: req.main, acceptWarning: true });
    const before = this.snapshot(v);
    const doneIds: AccountId[] = [];
    const failed: ApplyResult['failed'] = [];

    for (const id of ids) {
      const clear = await this.waitUntilClear(v.id, planId, onProgress);
      if (!clear) {
        onProgress({ kind: 'finished', done: doneIds.length, failed: 0 });
        return { historyId: null, done: 0, failed: [], cancelled: true, notes: [], nextVersion: null };
      }
      this.accountStarted = true;
      onProgress({ kind: 'accountStep', accountId: id, step: 'backingUp' });
      await this.delay(650);
      onProgress({ kind: 'accountStep', accountId: id, step: 'linking' });
      await this.delay(700);
      if (this.w.mainFolderChangesAt === id) {
        // Like the core: the main's settings folder changed mid-run. This account is put
        // back, the rest are not started, and the result says so.
        this.w.mainFolderChangesAt = undefined;
        onProgress({ kind: 'accountStep', accountId: id, step: 'bringingBack' });
        await this.delay(400);
        const error: UiError = { code: 'unknown', detail: "the main's addon settings folder changed during the run" };
        failed.push({ accountId: id, error });
        onProgress({ kind: 'accountFailed', accountId: id, error: { code: error.code }, rolledBack: true });
        onProgress({ kind: 'finished', done: doneIds.length, failed: failed.length });
        return { historyId: null, done: doneIds.length, failed, notes: [], nextVersion: null, mainFolderChanged: true };
      }
      const fail = this.w.failOnce[id];
      if (fail) {
        delete this.w.failOnce[id];
        // Like the core: the account is put back, the event carries only the code, and
        // the program, drive and sizes arrive in the result's `failed`.
        onProgress({ kind: 'accountStep', accountId: id, step: 'bringingBack' });
        await this.delay(400);
        failed.push({ accountId: id, error: fail });
        onProgress({ kind: 'accountFailed', accountId: id, error: { code: fail.code }, rolledBack: true });
        if (plan.kind === 'link') {
          const a = this.account(v, id);
          a.include = true;
          a.reason = null;
          a.conditions = ['notLinked'];
        }
        continue;
      }
      onProgress({ kind: 'accountStep', accountId: id, step: 'checking' });
      await this.delay(500);
      this.applyTo(v, id, req);
      doneIds.push(id);
      onProgress({ kind: 'accountDone', accountId: id });
    }

    if (plan.kind === 'link') {
      for (const a of plan.accounts) {
        if (a.include) continue;
        const acc = this.account(v, a.accountId);
        if (acc.uses.length === 0) {
          acc.include = false;
          acc.conditions = [];
          acc.reason ??= a.leftOutReason ?? 'turnedOff';
        }
      }
      v.settingsReset = false;
      v.putOff = false;
      v.linkedTo = null;
    }
    if (plan.kind === 'update' && !v.accounts.some((a) => a.conditions.includes('changed'))) v.changedThings = [];
    if (plan.kind === 'changeMain' && req.newMain && failed.length === 0) {
      v.mainId = req.newMain;
      const nm = this.account(v, req.newMain);
      nm.include = true;
      nm.conditions = [];
      nm.reason = null;
      nm.uses = [];
      v.changedThings = ['keybinds', 'macros', 'hudLayout'];
      for (const a of v.accounts) if (a.id !== nm.id && a.include) a.conditions = ['changed'];
    }
    if (plan.kind === 'unlinkAll' && failed.length === 0) {
      v.mainId = null;
      for (const a of v.accounts) {
        a.include = true;
        a.conditions = ['notLinked'];
        a.reason = null;
      }
    }
    v.lastCheck = new Date().toISOString();

    let historyId: string | null = null;
    if (doneIds.length) {
      const things = plan.kind === 'update' ? before.changedThings : enabledThings(req.link);
      historyId = this.addHistory(v.id, plan.kind === 'unlinkAll' || plan.kind === 'unlink' ? 'unlinkAll' : plan.kind, plan.kind === 'changeMain' && req.newMain ? [req.newMain] : doneIds, things, before, req.newMain);
      // Like the core: a link over accounts another tool had already linked adopts them (an undo leaves them linked).
      const adopted =
        plan.kind === 'link'
          ? doneIds.filter(
              (id) =>
                before.accounts.find((a) => a.id === id)?.uses.includes('addonSettings') &&
                !this.historyList.some((h) => h.id !== historyId && h.versionId === v.id && h.accountIds.includes(id)),
            )
          : [];
      if (adopted.length) this.historyList[0].adopted = adopted;
    }
    const notes: FinishNote[] = [];
    if (plan.kind === 'link' && !this.finishNotesShown) {
      notes.push(...this.w.finishNotes);
      this.finishNotesShown = true;
    }
    onProgress({ kind: 'finished', done: doneIds.length, failed: failed.length });
    const attention = this.w.runAttention?.length ? this.w.runAttention : undefined;
    return { historyId, done: doneIds.length, failed, notes, nextVersion: plan.kind === 'link' ? this.nextVersion(v.id) : null, attention };
  }

  private applyTo(v: MockVersion, id: AccountId, req: BuildPlanRequest) {
    const a = this.account(v, id);
    switch (req.kind) {
      case 'link':
        a.include = true;
        a.conditions = [];
        a.reason = null;
        a.uses = enabledThings(req.link);
        a.broken = [];
        a.isNew = false;
        if (v.question?.accountId === id) v.question = null;
        break;
      case 'repair':
        a.conditions = a.conditions.filter((c) => c !== 'broken');
        a.reason = null;
        a.broken = [];
        if (a.uses.length === 0) a.uses = enabledThings(req.link);
        if (v.question?.accountId === id) v.question = null;
        break;
      case 'update':
        a.conditions = a.conditions.filter((c) => c !== 'changed');
        a.notes = a.notes.filter((n) => n !== 'copiesKeepChangingBack');
        break;
      case 'changeMain':
        break;
      case 'unlinkAll':
        a.uses = [];
        a.conditions = [];
        break;
      case 'unlink':
        // Its own copy now, and out of the next link until switched back on.
        a.uses = [];
        a.conditions = [];
        a.include = false;
        a.reason = 'turnedOff';
        a.unlinkedByChoice = true;
        a.ownThings = [...new Set([...a.ownThings, 'addonSettings' as const])];
        break;
    }
  }

  private addHistory(versionId: string, kind: HistoryKind, ids: AccountId[], things: LinkThing[], snapshot: Snapshot, newMain?: string, undid?: string) {
    const id = this.nextId('h');
    this.historyList.unshift({
      id,
      versionId,
      when: new Date().toISOString(),
      kind,
      accountIds: ids,
      things,
      newMain,
      undid,
      undoable: kind !== 'backup' && kind !== 'bringBack' && kind !== 'changeMain',
      backup: { kind: 'ok' },
      restorePointBytes: kind === 'update' ? 2 * 1024 ** 2 : 180 * 1024 ** 2,
      snapshot,
    });
    return id;
  }

  async history({ versionId }: { versionId?: string }): Promise<HistoryResult> {
    await this.delay(80);
    // Merged across versions by time, newest first, like the core.
    const entries = [...this.historyList]
      .sort((x, y) => (x.when < y.when ? 1 : x.when > y.when ? -1 : 0))
      .filter((h) => !versionId || h.versionId === versionId)
      .map((h) => {
        const { snapshot: _snap, mainThenSeed: _then, ...rest } = h;
        void _snap;
        void _then;
        // The look-only build sends no reason: nothing there can be brought back.
        const why = this.w.lookOnlyBuild ? undefined : this.notUndoable(h);
        const then = why === 'mainChangedSince' ? this.mainThen(h) : null;
        return clone({ ...rest, undoable: rest.undoable && !why, notUndoable: why, mainThen: then ?? undefined });
      });
    const byVersion = new Map<string, number>();
    for (const h of this.historyList) {
      if (versionId && h.versionId !== versionId) continue;
      if (h.backup.kind === 'missing') continue;
      byVersion.set(h.versionId, (byVersion.get(h.versionId) ?? 0) + h.restorePointBytes);
    }
    const storedByVersion = [...byVersion].map(([v, bytes]) => ({ versionId: v, bytes }));
    return {
      entries,
      olderBackups: this.w.olderBackups,
      storedBytes: this.w.storedBytes ?? storedByVersion.reduce((s, x) => s + x.bytes, 0),
      storedByVersion: storedByVersion.length ? storedByVersion : undefined,
    };
  }

  /** Like the core: bringing back something done before a later change of main is refused. */
  /** The main when this entry was made. */
  private mainThen(h: MockHistory): string | null {
    return h.mainThenSeed ?? h.snapshot?.mainId ?? null;
  }

  /** Like the core: refused while the main differs from the one this entry was made under; accepted once it is changed back. */
  private mainChangedSince(h: MockHistory): boolean {
    const later = this.historyList.some((x) => x.versionId === h.versionId && x.kind === 'changeMain' && x.when > h.when && !x.undoneBy);
    if (!later) return false;
    const v = this.w.versions.find((x) => x.id === h.versionId);
    const then = this.mainThen(h);
    return !!v && !!then && v.mainId !== then;
  }

  /** Why an entry cannot be brought back (`HistoryEntry.notUndoable`), as the core says it. */
  private notUndoable(h: MockHistory): HistoryEntry['notUndoable'] {
    if (h.kind === 'backup' || h.kind === 'bringBack' || h.kind === 'changeMain' || h.undoneBy) return 'nothingToBringBack';
    if (!this.w.versions.some((v) => v.id === h.versionId) || h.backup.kind === 'missing') return 'backupMissing';
    if (this.mainChangedSince(h)) return 'mainChangedSince';
    return undefined;
  }

  async previewUndo({ historyId, accounts }: { historyId: string; accounts?: AccountId[] }): Promise<UndoPreview> {
    const h = this.historyList.find((x) => x.id === historyId);
    if (!h) throw { code: 'unknown' } satisfies UiError;
    if (this.mainChangedSince(h)) throw { code: 'mainChangedSince', detail: 'Change the main back first' } satisfies UiError;
    const v = this.version(h.versionId);
    const newer = this.historyList.filter((x) => x.versionId === h.versionId && x.when > h.when && x.kind !== 'backup' && x.accountIds.some((id) => h.accountIds.includes(id)));
    const only = accounts?.length ? h.accountIds.filter((id) => accounts.includes(id)) : h.accountIds;
    // An account whose links changed since (damaged record, or a link that would lead into the game): asked first.
    const questions: UndoPreview['questions'] = (this.w.changedLinks ?? [])
      .filter((c) => only.includes(c.accountId))
      .map((c) => ({ kind: 'changedLinks' as const, accountId: c.accountId, reason: c.reason }));
    // A partly missing backup is a real question now, never answered silently: one per count.
    for (const c of this.partialCounts(h)) questions.push({ kind: 'backupPartial', have: c.have, total: c.total });
    const notBroughtBack = (this.w.notBroughtBack ?? []).filter((n) => only.includes(n.accountId));
    return {
      questions,
      ...(notBroughtBack.length ? { notBroughtBack: clone(notBroughtBack) } : {}),
      comesBack: only.filter((id) => !notBroughtBack.some((n) => n.accountId === id)),
      alsoUndoesNewer: newer.length > 0 && !accounts?.length,
      perAccountNow: only.map((id) => {
        const a = v.accounts.find((x) => x.id === id);
        const now = !a ? 'notLinked' : a.uses.length && !a.conditions.includes('broken') ? 'linkedToMain' : a.ownThings.length ? 'ownSettings' : 'notLinked';
        return { accountId: id, now };
      }),
    };
  }

  async undo(
    {
      historyId,
      accounts,
      acceptChangedLinks,
      acceptPartial,
    }: { historyId: string; acceptPartial?: PartialCounts | PartialCounts[]; accounts?: AccountId[]; acceptChangedLinks?: AccountId[] },
    onProgress: OnProgress,
  ): Promise<ApplyResult> {
    const h = this.historyList.find((x) => x.id === historyId);
    if (!h || !h.snapshot) throw { code: 'unknown' } satisfies UiError;
    // Like the core: a blocking question is answered only by an answer that names it (the counts
    // shown, the accounts said yes for); anything else is a typed refusal carrying the questions.
    const going = accounts?.length ? accounts : h.accountIds;
    const questions: PlanQuestion[] = [];
    const accepted = acceptPartial === undefined ? [] : Array.isArray(acceptPartial) ? acceptPartial : [acceptPartial];
    for (const c of this.partialCounts(h))
      if (!accepted.some((a) => a.have === c.have && a.total === c.total)) questions.push({ kind: 'backupPartial', have: c.have, total: c.total });
    for (const c of this.w.changedLinks ?? [])
      if (going.includes(c.accountId) && !acceptChangedLinks?.includes(c.accountId)) questions.push({ kind: 'changedLinks', accountId: c.accountId, reason: c.reason });
    // Dev and tests: a refusal the interface did not expect, to see the dialog re-open.
    if (this.w.undoRefuseOnce) {
      for (const c of this.w.changedLinks ?? [])
        if (this.w.undoRefuseOnce.includes('changedLinks') && going.includes(c.accountId) && !questions.some((q) => q.kind === 'changedLinks' && q.accountId === c.accountId))
          questions.push({ kind: 'changedLinks', accountId: c.accountId, reason: c.reason });
      this.w.undoRefuseOnce = undefined;
    }
    if (questions.length)
      throw { code: 'questionsUnanswered', unanswered: [...new Set(questions.map((q) => q.kind))], questions } satisfies UiError;
    if (this.mainChangedSince(h))
      return { historyId: null, done: 0, failed: [], refused: { code: 'mainChangedSince', detail: 'Change the main back first' }, notes: [], nextVersion: null };
    const v = this.version(h.versionId);
    const before = this.snapshot(v);
    // `accounts`: bring back only these from the entry (the contract addition); absent means all.
    const only = accounts?.length ? h.accountIds.filter((id) => accounts.includes(id)) : h.accountIds;
    onProgress({ kind: 'started', totalAccounts: only.length });
    for (const id of only) onProgress({ kind: 'accountStep', accountId: id, step: 'waiting' });
    for (const id of only) {
      await this.waitUntilClear(v.id, historyId, onProgress);
      // Like the core: an undo's steps are the ordinary ones; `bringingBack` only means
      // an account being put back after a failure.
      onProgress({ kind: 'accountStep', accountId: id, step: 'backingUp' });
      await this.delay(550);
      onProgress({ kind: 'accountStep', accountId: id, step: 'linking' });
      await this.delay(600);
      onProgress({ kind: 'accountStep', accountId: id, step: 'checking' });
      await this.delay(400);
      onProgress({ kind: 'accountDone', accountId: id });
    }
    const snap = clone(h.snapshot);
    if (only.length === h.accountIds.length) {
      v.mainId = snap.mainId;
      v.accounts = snap.accounts;
      v.changedThings = snap.changedThings;
      v.question = snap.question;
      v.settingsReset = snap.settingsReset;
    } else {
      // Only these accounts go back to what they had; the rest of the version is not touched.
      for (const id of only) {
        const was = snap.accounts.find((a) => a.id === id);
        const i = v.accounts.findIndex((a) => a.id === id);
        if (was && i >= 0) v.accounts[i] = was;
      }
    }
    const newId = this.addHistory(v.id, 'bringBack', only, h.things, before, undefined, h.id);
    if (only.length === h.accountIds.length) {
      h.undoneBy = newId;
      h.undoable = false;
    }
    const notes: FinishNote[] =
      h.kind === 'update' && h.things.includes('keybinds') && only.length ? [{ kind: 'keybindsBroughtBack', accountId: only[only.length - 1] }] : [];
    onProgress({ kind: 'finished', done: only.length, failed: 0 });
    return { historyId: newId, done: only.length, failed: [], notes, nextVersion: null };
  }

  private backupCancelled = false;

  /** The counts of a partly missing backup: one per account when they differ (`w.partialCounts`). */
  private partialCounts(h: { backup: BackupState }): PartialCounts[] {
    if (this.w.partialCounts) return this.w.partialCounts;
    return h.backup.kind === 'partial' ? [{ have: h.backup.have, total: h.backup.total }] : [];
  }
  /** The newest plan built per version: applying an older id is refused as changed. */
  private latestPlan = new Map<string, string>();

  async cancelBackup() {
    this.backupCancelled = true;
  }

  /** Like the core: picks a folder, copies with progress, can be cancelled between files (CONTRACT). */
  async backupEverything({ versionId }: { versionId: string }, onProgress: OnProgress): Promise<BackupResult> {
    const opts = this.w.backup ?? {};
    await this.delay(300);
    if (opts.refuse) throw clone(opts.refuse);
    if (opts.pickerCancelled) return { bytes: 0 };
    if (this.gameRunning(versionId)) throw { code: 'gameRunning' } satisfies UiError;
    this.backupCancelled = false;
    const filesTotal = 3310;
    const bytesTotal = Math.round(1.3 * 1024 ** 3);
    const steps = this.speed === 0 ? 1 : 12;
    let files = 0;
    let bytes = 0;
    for (let i = 1; i <= steps; i++) {
      await this.delay(opts.slow ? 700 : 180);
      if (this.backupCancelled || (opts.stopAt && i / steps >= opts.stopAt)) break;
      files = Math.round((filesTotal * i) / steps);
      bytes = Math.round((bytesTotal * i) / steps);
      onProgress({ kind: 'backupProgress', filesDone: files, filesTotal, bytesDone: bytes, bytesTotal });
    }
    const unfinished = files < filesTotal;
    const name = `WoW backup ${new Date().toISOString().slice(0, 10)}${unfinished ? ' (unfinished)' : ''}`;
    const path = this.path(['D:', 'WoW backups', name].join(String.fromCharCode(92)));
    this.historyList.unshift({
      id: this.nextId('h'),
      versionId,
      when: new Date().toISOString(),
      kind: 'backup',
      accountIds: [],
      things: [],
      undoable: false,
      backup: unfinished ? { kind: 'partial', have: files, total: filesTotal } : { kind: 'ok' },
      restorePointBytes: bytes,
      savedTo: path,
      snapshot: null,
    });
    return {
      path,
      bytes,
      files,
      ...(opts.notCopied ? { filesNotCopied: opts.notCopied } : {}),
      ...(unfinished ? { unfinished: true } : {}),
      ...(this.backupCancelled ? { cancelled: true } : {}),
    };
  }

  // ------------------------------------------------------------ the Backups page (CONTRACT "full backups")

  private backupSettings: BackupSettings = { beforeChange: true, scheduled: false, howOften: 'weekly', keep: 5, background: false };
  private folderView: BackupFolderView | null = null;
  private backupSets: BackupSet[] | null = null;
  private backupElsewhere: BackupSet[] | null = null;
  /** Tests: what the next "Change" in the folder picker does. */
  folderPick: 'accept' | 'cancel' | UiError = 'accept';

  private seedSet(seed: MockBackupSeed): BackupSet {
    const d = new Date();
    d.setDate(d.getDate() - seed.daysAgo);
    if (seed.hour !== undefined) d.setHours(seed.hour, 12 + (seed.daysAgo % 40), 0, 0);
    if (d.getTime() > Date.now()) d.setTime(Date.now() - 60_000);
    const when = d.toISOString();
    const reason = seed.reason ?? 'byHand';
    return {
      setId: this.nextId('set'),
      when,
      reason,
      versions: seed.versions.map((v) => ({
        backupId: this.nextId('b'),
        versionId: v.versionId,
        ...(v.label ? { label: v.label } : {}),
        when,
        bytes: v.bytes,
        files: v.files,
        state: v.state ?? { kind: 'ok' },
        reason,
        ...(v.first ? { first: true } : {}),
        ...(v.gameStarted ? { gameStarted: true } : {}),
      })),
    };
  }

  private backupsState() {
    const seed = this.w.backups ?? {};
    if (!this.folderView) {
      this.folderView = {
        // The default: "Linkstone backups" in the person's Documents folder.
        path: this.path(['C:', 'Users', 'Player', 'Documents', 'Linkstone backups'].join(String.fromCharCode(92))),
        state: 'ok',
        isDefault: true,
        willBeMade: true,
        freeBytes: 182 * 1024 ** 3,
        warnings: [],
        ...clone(seed.folder ?? {}),
      };
      if (this.folderView.willBeMade === false) delete this.folderView.willBeMade;
      // Free space is measured only on a folder that is there.
      if (this.folderView.state !== 'ok') delete this.folderView.freeBytes;
    }
    if (!this.backupSets) this.backupSets = (seed.sets ?? []).map((x) => this.seedSet(x));
    if (!this.backupElsewhere) this.backupElsewhere = (seed.elsewhere ?? []).map((x) => this.seedSet(x));
    return { folder: this.folderView, sets: this.backupSets, elsewhere: this.backupElsewhere };
  }

  async backupsOverview(): Promise<BackupsOverview> {
    await this.delay(120);
    const { folder, sets, elsewhere } = this.backupsState();
    const all = [...sets, ...elsewhere].sort((a, b) => b.when.localeCompare(a.when));
    return {
      settings: clone(this.backupSettings),
      folder: clone(folder),
      record: this.w.backups?.record ?? 'ok',
      ...(all[0] ? { lastSet: clone(all[0]) } : {}),
      sets: clone(sets),
      elsewhere: clone(elsewhere),
      background: { on: false, registered: false },
    };
  }

  /** Like the core: every version not hidden (or those named) into the backup folder, one after another, one set. */
  async backUpNow({ versionIds }: { versionIds?: string[] }, onProgress: OnProgress): Promise<BackUpNowResult> {
    await this.delay(250);
    const st = this.backupsState();
    const folder = st.folder;
    if (folder.state === 'missing') throw { code: 'destinationNotUsable', detail: 'missing' } satisfies UiError;
    if (folder.state === 'notChosen') throw { code: 'destinationNotUsable', detail: 'notChosen' } satisfies UiError;
    if (folder.state === 'notUsable') throw folder.refused === 'insideGame' ? ({ code: 'destinationInsideGame' } satisfies UiError) : ({ code: 'destinationNotUsable', detail: folder.refused } satisfies UiError);
    const seed = this.w.backups ?? {};
    const ids = versionIds ?? this.w.versions.filter((v) => this.shownNow(v.id)).map((v) => v.id);
    this.backupCancelled = false;
    const setId = this.nextId('set');
    const when = new Date().toISOString();
    const out: BackUpNowResult['versions'] = [];
    const made: BackupSet['versions'] = [];
    for (const versionId of ids) {
      if (this.backupCancelled) {
        out.push({ versionId, notStarted: true });
        continue;
      }
      if (this.gameRunning(versionId)) {
        out.push({ versionId, error: { code: 'gameRunning' } });
        continue;
      }
      if (seed.noSpaceFor === versionId) {
        out.push({ versionId, error: { code: 'notEnoughSpace', drive: localDrive(this.w.platform, 'C:'), neededBytes: 1.3 * 1024 ** 3, freeBytes: 400 * 1024 ** 2 } });
        continue;
      }
      if (seed.nothingFor === versionId) {
        out.push({ versionId, error: { code: 'nothingToBackUp', detail: 'noSettingsFolder' } });
        continue;
      }
      const big = versionId === 'wow';
      const filesTotal = big ? 3310 : 1180;
      const bytesTotal = Math.round((big ? 318 : 94) * 1024 ** 2);
      const steps = this.speed === 0 ? 2 : 10;
      let files = 0;
      let bytes = 0;
      let gameStarted = false;
      onProgress({ kind: 'backupProgress', versionId, filesDone: 0, filesTotal, bytesDone: 0, bytesTotal });
      for (let i = 1; i <= steps; i++) {
        await this.delay(this.w.backup?.slow ? 700 : 160);
        if (this.speed === 0) await new Promise((r) => setTimeout(r, 1));
        if (this.backupCancelled) break;
        if (seed.gameOpensDuring === versionId && i / steps >= 0.5) {
          gameStarted = true;
          break;
        }
        files = Math.round((filesTotal * i) / steps);
        bytes = Math.round((bytesTotal * i) / steps);
        onProgress({ kind: 'backupProgress', versionId, filesDone: files, filesTotal, bytesDone: bytes, bytesTotal });
      }
      const unfinished = files < filesTotal;
      const backupId = this.nextId('b');
      const v = this.w.versions.find((x) => x.id === versionId);
      const firstEver = !unfinished && ![...st.sets, ...st.elsewhere].some((s) => s.versions.some((x) => x.versionId === versionId && x.state.kind === 'ok'));
      made.push({
        backupId,
        versionId,
        ...(v ? { label: versionLabel(v.code, v.expansion) } : {}),
        when,
        bytes,
        files,
        state: unfinished ? { kind: 'unfinished', have: files, total: filesTotal } : { kind: 'ok' },
        reason: 'byHand',
        ...(firstEver ? { first: true } : {}),
        ...(gameStarted ? { gameStarted: true } : {}),
      });
      out.push({
        versionId,
        result: {
          path: [folder.path ?? '', `${versionId} ${when.slice(0, 10)}${unfinished ? ' (unfinished)' : ''}`].join(this.w.platform === 'windows' ? String.fromCharCode(92) : '/'),
          bytes,
          files,
          backupId,
          ...(this.w.backup?.notCopied && !unfinished ? { filesNotCopied: this.w.backup.notCopied } : {}),
          ...(unfinished ? { unfinished: true } : {}),
          ...(this.backupCancelled ? { cancelled: true } : {}),
          ...(gameStarted ? { gameStarted: true } : {}),
        },
      });
      this.historyList.unshift({
        id: backupId,
        versionId,
        when,
        kind: 'backup',
        accountIds: [],
        things: [],
        undoable: false,
        backup: unfinished ? { kind: 'partial', have: files, total: filesTotal } : { kind: 'ok' },
        restorePointBytes: bytes,
        savedTo: folder.path,
        reason: 'byHand',
        snapshot: null,
      });
    }
    if (made.length) {
      st.sets.unshift({ setId, when, reason: 'byHand', versions: made });
      delete folder.willBeMade;
      folder.bytesUsed = (folder.bytesUsed ?? 0) + made.reduce((sum, m) => sum + m.bytes, 0);
    }
    return { setId, versions: out };
  }

  async setBackupSettings(change: BackupSettingsChange): Promise<BackupsOverview> {
    this.backupSettings = { ...this.backupSettings, ...change };
    return this.backupsOverview();
  }

  /** Like the core: the picker opens; cancelled changes nothing; old backups stay where they are. */
  async changeBackupFolder(): Promise<BackupFolderChange> {
    await this.delay(400);
    const st = this.backupsState();
    const pick = this.folderPick;
    if (pick === 'cancel') return { changed: false, folder: clone(st.folder) };
    if (typeof pick === 'object') throw clone(pick);
    // The backups made in the folder before stay listed, under the earlier folder.
    this.backupElsewhere = [...st.sets, ...st.elsewhere].sort((a, b) => b.when.localeCompare(a.when));
    this.backupSets = [];
    this.folderView = { path: this.path(['D:', 'Backups', 'Linkstone'].join(String.fromCharCode(92))), state: 'ok', isDefault: false, freeBytes: 640 * 1024 ** 3, warnings: [] };
    this.backupSettings = { ...this.backupSettings, folder: this.folderView.path };
    return { changed: true, folder: clone(this.folderView) };
  }

  async revealBackupFolder() {
    const { folder } = this.backupsState();
    if (folder.state === 'missing' || folder.willBeMade) throw { code: 'destinationNotUsable', detail: 'missing' } satisfies UiError;
  }

  async getSettings() {
    return clone(this.settings);
  }

  async setSettings(next: Settings) {
    const wasOld = this.settings.includeOldAccounts;
    this.settings = clone(next);
    if (next.includeOldAccounts && !wasOld) {
      for (const v of this.w.versions) {
        for (const a of v.accounts) {
          if (a.reason === 'notPlayedForAYear') {
            a.include = true;
            a.reason = null;
            a.conditions = a.uses.length ? [] : ['notLinked'];
          }
        }
      }
    }
    return clone(this.settings);
  }

  async setAccountPrefs(req: { versionId: string; accountId: string; nickname?: string | null; include?: boolean }) {
    const v = this.version(req.versionId);
    const a = this.account(v, req.accountId);
    if (req.nickname !== undefined) a.nickname = req.nickname?.trim() ? req.nickname.trim() : null;
    if (req.include !== undefined) {
      a.include = req.include;
      a.isNew = false;
      if (req.include) {
        a.reason = null;
        a.conditions = a.uses.length ? a.conditions.filter((c) => c !== 'notLinked') : ['notLinked'];
      } else {
        a.reason = 'turnedOff';
        a.conditions = a.conditions.filter((c) => c === 'broken' ? false : c !== 'notLinked');
      }
      if (!req.include && v.question?.accountId === a.id) v.question = null;
    }
  }

  // ---- the held close (CONTRACT "Events")
  private closeHeldListeners = new Set<(p: { closesWhenDone: boolean }) => void>();
  onCloseHeld(listener: (p: { closesWhenDone: boolean }) => void): () => void {
    this.closeHeldListeners.add(listener);
    return () => this.closeHeldListeners.delete(listener);
  }
  private accountStarted = false;
  /**
   * Dev and tests: as if the user tried to close the window while a change runs. Like the core,
   * the close is held (and the notice shown) only once an account has started; while a run is
   * only waiting for the game to close, closing cancels the wait and the window closes at once.
   */
  fireCloseHeld() {
    if (!this.accountStarted) return;
    for (const l of this.closeHeldListeners) l({ closesWhenDone: true });
  }

  async dismissQuestion({ versionId }: { versionId: string }) {
    const v = this.version(versionId);
    const q = v.question;
    v.question = null;
    if (q?.question === 'playedWhileUnlinked' || q?.question === 'unpluggedDrive' || q?.question === 'linkBroke') return;
    if (q) {
      const a = this.account(v, q.accountId);
      a.include = false;
    }
  }

  async dismissFoundLinked({ versionId }: { versionId: string }) {
    this.version(versionId).foundLinkedNote = false;
  }

  /** Like the core: an unknown version and hiding the last one still shown are refused. */
  async setVersionHidden({ versionId, hidden }: { versionId: string; hidden: boolean }) {
    this.version(versionId);
    if (hidden && !this.w.versions.some((v) => v.id !== versionId && this.shownNow(v.id))) {
      throw { code: 'unknown', detail: 'lastVersionShown: the last version still shown cannot be hidden' } satisfies UiError;
    }
    if (hidden) this.hiddenVersions.add(versionId);
    else this.hiddenVersions.delete(versionId);
  }

  /**
   * Like the core: removing is refused for an unknown version, one that is not an old install now,
   * and the last version still shown. Putting back always works, also for an id no longer found.
   */
  async setVersionRemoved({ versionId, removed }: { versionId: string; removed: boolean }) {
    if (!removed) {
      this.removedVersions.delete(versionId);
      return;
    }
    const v = this.version(versionId);
    if (!v.oldInstall) throw { code: 'unknown', detail: 'notAnOldInstall: only an old install can be removed from the list' } satisfies UiError;
    if (!this.w.versions.some((x) => x.id !== versionId && this.shownNow(x.id))) {
      throw { code: 'unknown', detail: 'lastVersionShown: the last version still shown cannot be removed' } satisfies UiError;
    }
    this.removedVersions.add(versionId);
  }

  async pickFolder() {
    await this.delay(700);
    if (this.w.notFound) {
      this.w.notFound = false;
      this.w.versions = scenarios.firstRun().versions;
    }
    return { result: 'root' as const, path: sampleGameFolder[this.w.platform] };
  }

  async openRestorePoint() {}
  async revealVersionFolder() {}

  async revealAttention() {}
  async openSystemSettings() {}

  async copyReport() {
    const lines = ['Linkstone report', `Scenario: ${this.scenario}`];
    for (const v of this.w.versions) lines.push(`${v.code}: ${v.accounts.length} accounts, main ${v.mainId ? 'set' : 'none'}, card ${this.card(v).kind}`);
    return lines.join('\n');
  }

  async setUpdateNotice({ on }: { on: boolean }) {
    this.settings.tellMeAfterUpdate = on;
    this.settings.updateNoticeOffered = true;
  }
}
