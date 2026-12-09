// In-memory backend for designing and testing the UI in a normal browser.
// Behaviour follows docs/DESIGN.md; timings are simulated and scaled by `speed`
// (0 in tests).
import type { Backend, BuildPlanRequest, OnProgress } from '../backend';
import type {
  AccountId,
  AccountPlan,
  AccountView,
  ApplyResult,
  Blocker,
  FinishNote,
  HistoryEntry,
  HistoryKind,
  HistoryResult,
  MainProposal,
  MainWarning,
  Plan,
  PlanNote,
  PlanQuestion,
  ScanResult,
  Settings,
  ShareThing,
  UiError,
  VersionCard,
  VersionDetail,
  VersionSummary,
} from '../types';
import { accountStatus } from '../../logic/status';
import { defaultShareSet, enabledThings } from '../../logic/loses';
import { scenarios, type MockAccount, type MockVersion, type ScenarioData, type ScenarioName } from './scenarios';

interface Snapshot {
  mainId: string | null;
  accounts: MockAccount[];
  changedThings: ShareThing[];
  question: MockVersion['question'];
  settingsReset: boolean;
}

interface MockHistory extends HistoryEntry {
  accountIds: AccountId[];
  snapshot: Snapshot | null;
}

const clone = <T>(x: T): T => structuredClone(x);

export class MockBackend implements Backend {
  private w: ScenarioData;
  private settings: Settings;
  private plans = new Map<string, { plan: Plan; req: BuildPlanRequest }>();
  private historyList: MockHistory[] = [];
  private gameClosesAt: Record<string, number> = {};
  private battleNetDoneAt: Record<string, number> = {};
  private seq = 0;
  private finishNotesShown = false;
  private readonly speed: number;

  readonly scenario: ScenarioName;

  constructor(scenario: ScenarioName, opts: { speed?: number } = {}) {
    this.scenario = scenario;
    this.w = scenarios[scenario]();
    this.speed = opts.speed ?? 1;
    this.settings = {
      share: { ...defaultShareSet },
      showHiddenVersions: false,
      includeOldAccounts: false,
      tellMeAfterUpdate: false,
      updateNoticeOffered: false,
      shareAddonsWithTestRealm: false,
    };
    for (const seed of this.w.history) {
      const v = this.w.versions.find((x) => x.id === seed.versionId);
      if (!v) continue;
      this.historyList.push({
        id: this.nextId('h'),
        versionId: seed.versionId,
        when: new Date(Date.now() - seed.daysAgo * 86_400_000).toISOString(),
        kind: seed.kind,
        count: seed.accountIds.length,
        things: seed.things ?? enabledThings(defaultShareSet),
        undoable: seed.kind !== 'backup',
        backup: seed.backup ?? { kind: 'ok' },
        restorePointBytes: seed.bytes,
        accountIds: seed.accountIds,
        snapshot: seed.kind === 'backup' ? null : this.guessSnapshot(v, seed.kind, seed.accountIds),
      });
    }
  }

  // ---- helpers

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
    return clone({
      mainId: v.mainId,
      accounts: v.accounts,
      changedThings: v.changedThings,
      question: v.question,
      settingsReset: v.settingsReset,
    });
  }

  /** A plausible "before" state for seeded history, so its Undo does something. */
  private guessSnapshot(v: MockVersion, kind: HistoryKind, ids: AccountId[]): Snapshot {
    const snap = this.snapshot(v);
    for (const a of snap.accounts) {
      if (!ids.includes(a.id)) continue;
      if (kind === 'share') {
        a.shared = [];
        a.conditions = [];
        a.include = false;
        a.reason = 'turnedOff';
      } else if (kind === 'repair') {
        a.conditions = ['broken'];
        a.reason = 'gameUpdateUndid';
      } else if (kind === 'update') {
        a.conditions = ['changed'];
      }
    }
    if (kind === 'update') snap.changedThings = ['keybinds'];
    return snap;
  }

  private view(v: MockVersion, a: MockAccount): AccountView {
    const { isNew: _isNew, planNotes: _planNotes, ...rest } = a;
    void _isNew;
    void _planNotes;
    return { ...clone(rest), isMain: a.id === v.mainId };
  }

  private card(v: MockVersion): VersionCard {
    if (v.neverPlayed) return { kind: 'neverPlayed' };
    if (v.lookOnly) return { kind: 'lookOnly', reason: v.lookOnly, accountIds: v.lookOnlyAccounts };
    if (v.accounts.length < 2) return { kind: 'onlyOneAccount' };
    if (v.settingsReset) return { kind: 'settingsReset' };
    if (!v.mainId) return { kind: 'notSetUp' };
    if (v.question) return { kind: 'accountQuestion', ...v.question };
    const others = v.accounts.filter((a) => a.id !== v.mainId && a.include);
    const brokenBy = (...reasons: string[]) =>
      others.filter((a) => a.conditions.includes('broken') && reasons.includes(a.reason ?? ''));
    const undid = brokenBy('gameUpdateUndid', 'sharingBroke', 'playedWhileOff');
    if (undid.length) return { kind: 'patchUndidSharing', count: undid.length, accountIds: undid.map((a) => a.id) };
    const small = brokenBy('sharesThroughAnother', 'staleCopy');
    if (small.length) return { kind: 'smallFix', count: small.length };
    const fresh = others.find((a) => a.isNew && a.conditions.includes('notShared'));
    if (fresh) return { kind: 'newLicence', accountId: fresh.id };
    const notShared = others.filter((a) => a.conditions.includes('notShared'));
    if (notShared.length) return { kind: 'notShared', count: notShared.length };
    const changed = others.filter((a) => a.conditions.includes('changed'));
    if (changed.length) return { kind: 'mainChanged', things: v.changedThings, count: changed.length };
    return { kind: 'upToDate', count: others.length + 1, checkedAt: v.lastCheck };
  }

  private summary(v: MockVersion): VersionSummary {
    return {
      id: v.id,
      code: v.code,
      oldInstall: v.oldInstall,
      card: this.card(v),
      statuses: v.accounts.map((a) => accountStatus({ ...a, isMain: a.id === v.mainId })),
    };
  }

  private gameRunning(versionId: string): boolean {
    const secs = this.w.gameRunningFor[versionId];
    if (secs === undefined) return false;
    const closes = this.gameClosesAt[versionId];
    return closes === undefined || Date.now() < closes;
  }

  private battleNetBusy(versionId: string): boolean {
    const secs = this.w.battleNetUpdatingFor[versionId];
    if (secs === undefined) return false;
    const done = this.battleNetDoneAt[versionId];
    return done === undefined || Date.now() < done;
  }

  /** The mock "closes" the game a few seconds after something starts waiting for it. */
  private startClock(versionId: string) {
    const g = this.w.gameRunningFor[versionId];
    if (g !== undefined && this.gameClosesAt[versionId] === undefined) {
      this.gameClosesAt[versionId] = Date.now() + g * 1000 * this.speed;
    }
    const b = this.w.battleNetUpdatingFor[versionId];
    if (b !== undefined && this.battleNetDoneAt[versionId] === undefined) {
      this.battleNetDoneAt[versionId] = Date.now() + b * 1000 * this.speed;
    }
  }

  /** Checked right before each account; waits and carries on by itself. */
  private async waitUntilClear(versionId: string, onProgress: OnProgress) {
    let said: 'game' | 'battleNet' | null = null;
    for (;;) {
      if (this.gameRunning(versionId)) {
        this.startClock(versionId);
        if (said !== 'game') onProgress({ kind: 'blockedByGame', versionId });
        said = 'game';
      } else if (this.battleNetBusy(versionId)) {
        this.startClock(versionId);
        if (said !== 'battleNet') onProgress({ kind: 'blockedByBattleNet', versionId });
        said = 'battleNet';
      } else {
        return;
      }
      await this.delay(250);
      if (this.speed === 0) await new Promise((r) => setTimeout(r, 1));
    }
  }

  // ---- commands

  async appInfo() {
    return {
      version: '0.1.0',
      platform: this.w.platform,
      webviewVersion: null,
      runFromZip: this.w.runFromZip,
      preferencesReadOnly: this.w.preferencesReadOnly,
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
    };
  }

  async scan(): Promise<ScanResult> {
    await this.delay(this.w.scanSeconds * 1000);
    if (this.w.notFound) return { versions: [], hiddenOldInstalls: 0, notFound: true };
    const visible = this.w.versions.filter((v) => !v.oldInstall || this.settings.showHiddenVersions);
    return {
      versions: visible.map((v) => this.summary(v)),
      hiddenOldInstalls: this.w.versions.length - visible.length,
      notFound: false,
    };
  }

  async versionDetail({ versionId }: { versionId: string }): Promise<VersionDetail> {
    await this.delay(60);
    const v = this.version(versionId);
    const summary = this.summary(v);
    return { version: summary, main: v.mainId, accounts: v.accounts.map((a) => this.view(v, a)), card: summary.card, drive: v.drive };
  }

  async proposeMain({ versionId }: { versionId: string }): Promise<MainProposal> {
    const v = this.version(versionId);
    const byPlay = [...v.accounts].sort(
      (a, b) => b.characterCount - a.characterCount || (b.lastPlayed ?? '').localeCompare(a.lastPlayed ?? ''),
    );
    const mostPlayed = byPlay[0];
    const othersShare = v.accounts.slice(1).some((a) => a.shared.includes('addonSettings'));
    if (othersShare) {
      const holder = v.accounts[0];
      return holder.id === mostPlayed.id
        ? { accountId: holder.id, reason: 'alreadyShared' }
        : { accountId: holder.id, reason: 'alreadyShared', warning: 'othersShareAnother', alternative: mostPlayed.id };
    }
    return { accountId: mostPlayed.id, reason: 'mostPlayed' };
  }

  async checkMain({ versionId, accountId }: { versionId: string; accountId: string }): Promise<MainWarning | null> {
    const v = this.version(versionId);
    const a = this.account(v, accountId);
    if (a.characterCount === 0) return 'noCharacters';
    const othersHaveMore = v.accounts.some((x) => x.id !== a.id && x.ownThings.includes('addonSettings'));
    if (!a.ownThings.includes('addonSettings') && othersHaveMore) return 'littleAddonData';
    return null;
  }

  async setMain({ versionId, accountId }: { versionId: string; accountId: string; acceptWarning: boolean }) {
    const v = this.version(versionId);
    v.mainId = accountId;
    const a = this.account(v, accountId);
    a.conditions = [];
    a.include = true;
    a.reason = null;
  }

  async buildPlan(req: BuildPlanRequest): Promise<Plan> {
    await this.delay(120);
    const v = this.version(req.versionId);
    const others = v.accounts.filter((a) => a.id !== (v.mainId ?? req.newMain) && a.id !== req.newMain);
    const share = req.share;
    const pick = (pred: (a: MockAccount) => boolean) => others.filter(pred);
    let targets: MockAccount[];
    switch (req.kind) {
      case 'share':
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
      case 'stopSharing':
        targets = pick((a) => a.shared.length > 0);
        break;
    }
    const accounts: AccountPlan[] = targets.map((a) => {
      const include = req.kind === 'share' ? req.include.includes(a.id) : true;
      const notes: PlanNote[] = [...(a.planNotes ?? [])];
      if (a.group.kind !== 'yours' && !notes.some((n) => n.kind === 'differentLogin')) notes.push({ kind: 'differentLogin' });
      const alreadyShares = a.shared.includes('addonSettings');
      const loses = alreadyShares
        ? []
        : enabledThings(share).filter((x) => a.ownThings.includes(x) && (req.kind === 'share' || req.kind === 'repair'));
      return { accountId: a.id, include, loses, notes };
    });
    const questions: PlanQuestion[] = [];
    for (const a of accounts) {
      for (const n of a.notes) {
        if (n.kind === 'readOnly' && a.include) questions.push({ kind: 'replaceReadOnly', accountId: a.accountId, thing: n.thing });
      }
    }
    if (req.kind === 'changeMain' && req.newMain) {
      const nm = this.account(v, req.newMain);
      if (nm.ownThings.includes('addonSettings') && !nm.shared.includes('addonSettings')) {
        questions.push({ kind: 'whichSettingsWin', newMain: nm.id });
      }
    }
    const blockers: Blocker[] = [];
    if (this.gameRunning(v.id)) blockers.push({ kind: 'gameRunning' });
    if (this.battleNetBusy(v.id)) blockers.push({ kind: 'battleNetUpdating' });
    if (req.kind === 'stopSharing' && this.w.stopSharingSpace) {
      blockers.push({
        kind: 'notEnoughSpace',
        drive: v.drive,
        neededBytes: this.w.stopSharingSpace.need,
        freeBytes: this.w.stopSharingSpace.free,
      });
    }
    const plan: Plan = { planId: this.nextId('p'), versionId: v.id, kind: req.kind, accounts, questions, blockers, newMain: req.newMain };
    this.plans.set(plan.planId, { plan, req });
    return clone(plan);
  }

  async blockers({ versionId }: { versionId: string }): Promise<Blocker[]> {
    const out: Blocker[] = [];
    if (this.gameRunning(versionId)) out.push({ kind: 'gameRunning' });
    if (this.battleNetBusy(versionId)) out.push({ kind: 'battleNetUpdating' });
    return out;
  }

  async applyPlan({ planId }: { planId: string }, onProgress: OnProgress): Promise<ApplyResult> {
    const entry = this.plans.get(planId);
    if (!entry) throw { code: 'unknown', detail: 'plan expired' } satisfies UiError;
    const { plan, req } = entry;
    const v = this.version(plan.versionId);
    if (this.w.refuseOnce) {
      const refused = this.w.refuseOnce;
      this.w.refuseOnce = null;
      await this.delay(500);
      return { historyId: null, done: 0, failed: [], refused, notes: [] };
    }
    const before = this.snapshot(v);
    const ids = plan.accounts.filter((a) => a.include).map((a) => a.accountId);
    const doneIds: AccountId[] = [];
    const failed: ApplyResult['failed'] = [];
    onProgress({ kind: 'started', totalAccounts: ids.length });

    for (const id of ids) {
      await this.waitUntilClear(v.id, onProgress);
      onProgress({ kind: 'accountStep', accountId: id, step: 'savingBackup' });
      await this.delay(650);
      onProgress({ kind: 'accountStep', accountId: id, step: plan.kind === 'stopSharing' ? 'puttingBack' : 'sharing' });
      await this.delay(700);
      const fail = this.w.failOnce[id];
      if (fail) {
        delete this.w.failOnce[id];
        failed.push({ accountId: id, error: fail });
        onProgress({ kind: 'accountFailed', accountId: id, error: fail, rolledBack: true });
        if (plan.kind === 'share') {
          const a = this.account(v, id);
          a.include = true;
          a.reason = null;
          a.conditions = ['notShared'];
        }
        continue;
      }
      onProgress({ kind: 'accountStep', accountId: id, step: 'checking' });
      await this.delay(500);
      this.applyTo(v, id, req);
      doneIds.push(id);
      onProgress({ kind: 'accountDone', accountId: id });
    }

    if (plan.kind === 'share') {
      // Accounts left out of a first share start as "Not included".
      for (const a of plan.accounts) {
        if (a.include) continue;
        const acc = this.account(v, a.accountId);
        if (acc.shared.length === 0) {
          acc.include = false;
          acc.conditions = [];
          acc.reason ??= 'turnedOff';
        }
      }
      v.settingsReset = false;
    }
    if (plan.kind === 'update' && !v.accounts.some((a) => a.conditions.includes('changed'))) v.changedThings = [];
    if (plan.kind === 'changeMain' && req.newMain && failed.length === 0) {
      v.mainId = req.newMain;
      const nm = this.account(v, req.newMain);
      nm.include = true;
      nm.conditions = [];
      nm.reason = null;
      nm.shared = [];
      v.changedThings = ['keybinds', 'macros', 'hudLayout'];
      for (const a of v.accounts) if (a.id !== nm.id && a.include) a.conditions = ['changed'];
    }
    if (plan.kind === 'stopSharing' && failed.length === 0) v.mainId = null;
    v.lastCheck = new Date().toISOString();

    let historyId: string | null = null;
    if (doneIds.length) {
      historyId = this.addHistory(v.id, plan.kind, doneIds, plan.kind === 'update' ? before.changedThings : enabledThings(req.share), before);
    }
    const notes: FinishNote[] = [];
    if (plan.kind === 'share' && !this.finishNotesShown) {
      notes.push(...this.w.finishNotes);
      this.finishNotesShown = true;
    }
    onProgress({ kind: 'finished', done: doneIds.length, failed: failed.length });
    return { historyId, done: doneIds.length, failed, notes };
  }

  private applyTo(v: MockVersion, id: AccountId, req: BuildPlanRequest) {
    const a = this.account(v, id);
    switch (req.kind) {
      case 'share':
        a.include = true;
        a.conditions = [];
        a.reason = null;
        a.shared = enabledThings(req.share);
        a.isNew = false;
        break;
      case 'repair':
        a.conditions = a.conditions.filter((c) => c !== 'broken');
        a.reason = null;
        if (a.shared.length === 0) a.shared = enabledThings(req.share);
        if (v.question?.accountId === id) v.question = null;
        break;
      case 'update':
        a.conditions = a.conditions.filter((c) => c !== 'changed');
        a.notes = a.notes.filter((n) => n !== 'copiesKeepChangingBack');
        break;
      case 'changeMain':
        break;
      case 'stopSharing':
        a.shared = [];
        a.conditions = [];
        break;
    }
  }

  private addHistory(versionId: string, kind: HistoryKind, ids: AccountId[], things: ShareThing[], snapshot: Snapshot) {
    const id = this.nextId('h');
    this.historyList.unshift({
      id,
      versionId,
      when: new Date().toISOString(),
      kind,
      count: ids.length,
      things,
      undoable: kind !== 'backup',
      backup: { kind: 'ok' },
      restorePointBytes: kind === 'update' ? 2 * 1024 ** 2 : 180 * 1024 ** 2,
      accountIds: ids,
      snapshot,
    });
    return id;
  }

  async history({ versionId }: { versionId?: string }): Promise<HistoryResult> {
    await this.delay(80);
    const entries = this.historyList
      .filter((h) => !versionId || h.versionId === versionId)
      .map(({ accountIds: _ids, snapshot: _snap, ...rest }) => {
        void _ids;
        void _snap;
        return clone(rest);
      });
    return { entries, olderBackups: this.w.olderBackups };
  }

  async previewUndo({ historyId }: { historyId: string }) {
    const h = this.historyList.find((x) => x.id === historyId);
    if (!h) throw { code: 'unknown' } satisfies UiError;
    const v = this.version(h.versionId);
    return {
      comesBack: [...h.accountIds],
      keptCopyOf: [...h.accountIds],
      perAccountNow: h.accountIds.map((id) => {
        const a = v.accounts.find((x) => x.id === id);
        const now: 'sharesMain' | 'ownSettings' | 'notShared' = !a
          ? 'notShared'
          : a.shared.length && !a.conditions.includes('broken')
            ? 'sharesMain'
            : a.ownThings.length
              ? 'ownSettings'
              : 'notShared';
        return { accountId: id, now };
      }),
    };
  }

  async undo(
    { historyId }: { historyId: string; accounts?: AccountId[]; acceptPartial: boolean },
    onProgress: OnProgress,
  ): Promise<ApplyResult> {
    const h = this.historyList.find((x) => x.id === historyId);
    if (!h || !h.snapshot) throw { code: 'unknown' } satisfies UiError;
    const v = this.version(h.versionId);
    const before = this.snapshot(v);
    onProgress({ kind: 'started', totalAccounts: h.accountIds.length });
    for (const id of h.accountIds) {
      await this.waitUntilClear(v.id, onProgress);
      onProgress({ kind: 'accountStep', accountId: id, step: 'savingBackup' });
      await this.delay(550);
      onProgress({ kind: 'accountStep', accountId: id, step: 'puttingBack' });
      await this.delay(600);
      onProgress({ kind: 'accountStep', accountId: id, step: 'checking' });
      await this.delay(400);
      onProgress({ kind: 'accountDone', accountId: id });
    }
    const snap = clone(h.snapshot);
    v.mainId = snap.mainId;
    v.accounts = snap.accounts;
    v.changedThings = snap.changedThings;
    v.question = snap.question;
    v.settingsReset = snap.settingsReset;
    const historyId2 = this.addHistory(v.id, 'bringBack', h.accountIds, h.things, before);
    const notes: FinishNote[] =
      h.kind === 'update' && h.things.includes('keybinds') && h.accountIds.length
        ? [{ kind: 'keybindsBroughtBack', accountId: h.accountIds[h.accountIds.length - 1] }]
        : [];
    onProgress({ kind: 'finished', done: h.accountIds.length, failed: 0 });
    return { historyId: historyId2, done: h.accountIds.length, failed: [], notes };
  }

  async backupEverything({ versionId }: { versionId: string }) {
    await this.delay(1600);
    const bytes = Math.round(1.3 * 1024 ** 3);
    const id = this.nextId('h');
    this.historyList.unshift({
      id,
      versionId,
      when: new Date().toISOString(),
      kind: 'backup',
      count: 0,
      things: [],
      undoable: false,
      backup: { kind: 'ok' },
      restorePointBytes: bytes,
      accountIds: [],
      snapshot: null,
    });
    return { path: 'chosen by the user', bytes };
  }

  async getSettings() {
    return clone(this.settings);
  }

  async setSettings(next: Settings) {
    const wasOld = this.settings.includeOldAccounts;
    this.settings = clone(next);
    if (next.includeOldAccounts !== wasOld) {
      for (const v of this.w.versions) {
        for (const a of v.accounts) {
          if (next.includeOldAccounts && a.reason === 'notPlayedForAYear') {
            a.include = true;
            a.reason = null;
            a.conditions = a.shared.length ? [] : ['notShared'];
          } else if (!next.includeOldAccounts && !a.include && a.shared.length === 0 && a.lastPlayed) {
            // nothing to undo: accounts only become included when the setting is on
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
        a.conditions = a.shared.length ? [] : ['notShared'];
      } else {
        a.reason = 'turnedOff';
        a.conditions = [];
      }
      if (!req.include && v.question?.accountId === a.id) v.question = null;
    }
  }

  async dismissQuestion({ versionId }: { versionId: string }) {
    this.version(versionId).question = null;
  }

  async pickFolder() {
    await this.delay(700);
    if (this.w.notFound) {
      this.w.notFound = false;
      this.w.versions = scenarios.firstRun().versions;
    }
    return { result: 'root' as const };
  }

  async openRestorePoint() {}

  async copyReport() {
    const lines = ['Linkstone report', `Scenario: ${this.scenario}`];
    for (const v of this.w.versions) {
      lines.push(`${v.code}: ${v.accounts.length} accounts, main ${v.mainId ?? 'none'}, card ${this.card(v).kind}`);
    }
    return lines.join('\n');
  }

  async setUpdateNotice({ on }: { on: boolean }) {
    this.settings.tellMeAfterUpdate = on;
    this.settings.updateNoticeOffered = true;
  }

}
