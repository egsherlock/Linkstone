import { afterEach, describe, expect, it } from 'vitest';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { COMMANDS } from '../bindings/commands';
import type { BuildPlanRequest } from './backend';
import { TauriBackend } from './tauri';

type Call = { cmd: string; args: Record<string, unknown> };

function record(): Call[] {
  const calls: Call[] = [];
  mockIPC((cmd, args) => {
    calls.push({ cmd, args: (args ?? {}) as Record<string, unknown> });
    return null;
  });
  return calls;
}

const link = { addonSettings: true, keybinds: true, macros: true, hudLayout: true, camera: false, nameplates: false, chatOptions: false, gameplayOptions: false };

describe('TauriBackend', () => {
  afterEach(() => clearMocks());

  it('calls every registered command, with the contract argument names', async () => {
    const calls = record();
    const b = new TauriBackend();
    const progress = () => undefined;
    const req: BuildPlanRequest = { versionId: 'v', kind: 'link', include: ['a'], link };
    await b.appInfo();
    await b.recoverPending();
    await b.scan({ force: true });
    await b.versionDetail({ versionId: 'v' });
    await b.listCharacters({ versionId: 'v', accountId: 'a' });
    await b.proposeMain({ versionId: 'v' });
    await b.setMain({ versionId: 'v', accountId: 'a', acceptWarning: false });
    await b.putOffFirstRun({ versionId: 'v' });
    await b.buildPlan(req);
    await b.blockers({ versionId: 'v' });
    await b.applyPlan({ planId: 'p' }, progress);
    await b.cancelWaiting({ planId: 'p' });
    await b.history({ versionId: 'v' });
    await b.previewUndo({ historyId: 'h' });
    await b.undo({ historyId: 'h', acceptPartial: { have: 3, total: 5 } }, progress);
    await b.backupEverything({ versionId: 'v' }, progress);
    await b.cancelBackup();
    await b.getSettings();
    await b.setSettings({ link, includeOldAccounts: false, tellMeAfterUpdate: false, updateNoticeOffered: false });
    await b.setAccountPrefs({ versionId: 'v', accountId: 'a', include: true });
    await b.pickFolder();
    await b.openRestorePoint({ historyId: 'h' });
    await b.revealVersionFolder({ versionId: 'v' });
    await b.revealAttention({ versionId: 'v', attentionId: 'a' });
    await b.openSystemSettings({ page: 'ransomwareProtection' });
    await b.copyReport();
    await b.setUpdateNotice({ on: true });
    await b.dismissQuestion({ versionId: 'v' });
    await b.dismissFoundLinked({ versionId: 'v' });
    await b.setVersionHidden({ versionId: 'v', hidden: true });
    await b.setVersionRemoved({ versionId: 'v', removed: true });
    await b.backupsOverview();
    await b.backUpNow({ versionIds: ['v'] }, progress);
    await b.setBackupSettings({ beforeChange: true, scheduled: false, howOften: 'weekly', keep: 5 });
    await b.changeBackupFolder();
    await b.revealBackupFolder();

    expect(calls.map((c) => c.cmd)).toEqual([...COMMANDS]);
    const args = Object.fromEntries(calls.map((c) => [c.cmd, c.args]));
    expect(args.scan).toEqual({ force: true });
    expect(args.list_characters).toEqual({ versionId: 'v', accountId: 'a' });
    expect(args.set_main).toEqual({ versionId: 'v', accountId: 'a', acceptWarning: false });
    expect(args.build_plan).toEqual({ req });
    expect(args.set_settings).toHaveProperty('settings.link', link);
    expect(args.set_account_prefs).toEqual({ versionId: 'v', accountId: 'a', include: true });
    expect(args.set_version_hidden).toEqual({ versionId: 'v', hidden: true });
    expect(args.set_version_removed).toEqual({ versionId: 'v', removed: true });
    expect(args.undo).toMatchObject({ historyId: 'h', acceptPartial: { have: 3, total: 5 } });
    for (const cmd of ['apply_plan', 'undo', 'backup_everything', 'back_up_now']) {
      expect(args[cmd]).toHaveProperty('onProgress');
    }
    expect(args.back_up_now).toMatchObject({ versionIds: ['v'] });
    expect(args.set_backup_settings).toEqual({ settings: { beforeChange: true, scheduled: false, howOften: 'weekly', keep: 5 } });
  });

  it('sends a cleared nickname as blank, and leaves an absent one out', async () => {
    const calls = record();
    const b = new TauriBackend();
    await b.setAccountPrefs({ versionId: 'v', accountId: 'a', nickname: null });
    await b.setAccountPrefs({ versionId: 'v', accountId: 'a', nickname: 'Raid alt' });
    await b.setAccountPrefs({ versionId: 'v', accountId: 'a', include: false });
    expect(calls.map((c) => c.args)).toEqual([
      { versionId: 'v', accountId: 'a', nickname: '' },
      { versionId: 'v', accountId: 'a', nickname: 'Raid alt' },
      { versionId: 'v', accountId: 'a', include: false },
    ]);
  });

  it('passes a rejected command on as its UiError', async () => {
    mockIPC(() => {
      throw { code: 'notAvailableYet', detail: 'build_plan is not available in this look-only build' };
    });
    const b = new TauriBackend();
    await expect(b.buildPlan({ versionId: 'v', kind: 'link', include: [], link })).rejects.toMatchObject({ code: 'notAvailableYet' });
  });
});
