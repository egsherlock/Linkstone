import { describe, expect, it } from 'vitest';
import type { BackupFolderView, BackupSet } from '../api/types';
import { t } from '../text/en';
import { firstMark, folderExists, folderStateLine, outcomeOf, readablePath, relativeWhen, setStateLine, setTitle, warningText } from './backups';

const folder = (over: Partial<BackupFolderView>): BackupFolderView => ({ path: 'C:\\Users\\Player\\Documents\\Linkstone backups', state: 'ok', isDefault: true, warnings: [], ...over });

describe('readablePath', () => {
  it('leaves out the user folder and joins the rest', () => {
    expect(readablePath('C:\\Users\\Player\\Linkstone backups')).toBe('Linkstone backups');
    expect(readablePath('/Users/player/Linkstone backups')).toBe('Linkstone backups');
    expect(readablePath('D:\\Backups\\WoW #2')).toBe('D: › Backups › WoW #2');
    expect(readablePath('\\\\nas\\share\\wow')).toBe('nas › share › wow');
  });

  it('reads the default in Documents on every system, OneDrive and a moved Documents included', () => {
    expect(readablePath('C:\\Users\\Player\\Documents\\Linkstone backups')).toBe('Documents › Linkstone backups');
    expect(readablePath('C:\\Users\\Player\\OneDrive\\Documents\\Linkstone backups')).toBe('OneDrive › Documents › Linkstone backups');
    expect(readablePath('C:\\Users\\Player\\OneDrive - Contoso\\Documents\\Linkstone backups')).toBe('OneDrive - Contoso › Documents › Linkstone backups');
    expect(readablePath('/Users/player/Documents/Linkstone backups')).toBe('Documents › Linkstone backups');
    expect(readablePath('/home/player/Documents/Linkstone backups')).toBe('Documents › Linkstone backups');
    expect(readablePath('D:\\Documents\\Linkstone backups')).toBe('D: › Documents › Linkstone backups');
  });

  it('names a second disk on macOS and Linux by its own name, never the user', () => {
    expect(readablePath('/Volumes/Backup/WoW backups')).toBe('Backup › WoW backups');
    expect(readablePath('/media/player/Backup/WoW backups')).toBe('Backup › WoW backups');
    expect(readablePath('/run/media/player/Backup/WoW backups')).toBe('Backup › WoW backups');
    expect(readablePath('/srv/backups')).toBe('srv › backups');
  });
});

describe('the out-of-space outcome', () => {
  it.each(['windows', 'macos', 'linux'] as const)('never puts C: on a screen when no drive is named (%s)', async (system) => {
    const { setTextPlatform } = await import('../text/en');
    setTextPlatform(system);
    try {
      expect(outcomeOf({ versionId: 'wow', error: { code: 'notEnoughSpace', neededBytes: 2 * 1024 ** 3, freeBytes: 1024 ** 3 } }, 'Retail').text).toBe(
        'Not backed up: it needs 2.0 GB free and there is 1.0 GB.',
      );
    } finally {
      setTextPlatform('windows');
    }
  });
});

describe('the folder', () => {
  it('says each state in one line, or nothing when it is fine', () => {
    expect(folderStateLine(folder({}))).toBeNull();
    expect(folderStateLine(folder({ willBeMade: true }))).toEqual({ tone: 'info', text: t.folderWillBeMade });
    expect(folderStateLine(folder({ state: 'missing' }))?.text).toBe(t.folderMissing);
    for (const r of ['insideGame', 'insideAppData', 'isLink', 'notAPlainFolder', 'readOnly', 'unreadable'])
      expect(folderStateLine(folder({ state: 'notUsable', refused: r }))).toEqual({ tone: 'warn', text: t.folderRefused(r) });
    expect(new Set(['insideGame', 'insideAppData', 'isLink', 'notAPlainFolder', 'readOnly', 'unreadable'].map((r) => t.folderRefused(r))).size).toBe(6);
  });
  it('is opened only when it is there', () => {
    expect(folderExists(folder({}))).toBe(true);
    expect(folderExists(folder({ willBeMade: true }))).toBe(false);
    expect(folderExists(folder({ state: 'missing' }))).toBe(false);
  });
  it('gives each warning its own line, naming the cloud service when known', () => {
    expect(warningText({ kind: 'cloudSynced', service: 'iCloud Drive' })).toContain('iCloud Drive');
    expect(warningText({ kind: 'cloudSynced' })).toBe(t.folderCloud());
    expect(warningText({ kind: 'removable' })).toBe(t.folderRemovable);
    expect(warningText({ kind: 'network' })).toBe(t.folderNetwork);
    expect(warningText({ kind: 'sameDriveAsGame' })).toBe(t.folderSameDrive);
  });
});

describe('times', () => {
  const now = new Date(2026, 11, 9, 20, 0);
  it('says relative and exact', () => {
    expect(relativeWhen(new Date(2026, 11, 9, 14, 2).toISOString(), now)).toBe('today, 14:02');
    expect(relativeWhen(new Date(2026, 11, 8, 9, 5).toISOString(), now)).toBe('yesterday, 09:05');
    expect(relativeWhen(new Date(2026, 11, 5, 9, 5).toISOString(), now)).toBe('4 days ago');
    expect(setTitle(new Date(2026, 11, 9, 14, 2).toISOString(), now)).toBe('Today, 14:02');
    expect(setTitle(new Date(2026, 11, 2, 20, 41).toISOString(), now)).toBe('2 Dec, 20:41');
  });
});

describe('a set', () => {
  const set: BackupSet = {
    setId: 's',
    when: '2026-12-09T10:00:00Z',
    reason: 'byHand',
    versions: [
      { backupId: 'a', versionId: 'wow', when: '', bytes: 1, files: 1, state: { kind: 'ok' }, reason: 'byHand', first: true },
      { backupId: 'b', versionId: 'wowf', when: '', bytes: 1, files: 1, state: { kind: 'ok' }, reason: 'byHand' },
    ],
  };
  const name = (v: { versionId: string }) => (v.versionId === 'wow' ? 'Retail' : 'Forever');
  it('marks the first plainly, or for which version', () => {
    expect(firstMark(set, name)).toBe('First for Retail');
    expect(firstMark({ ...set, versions: set.versions.map((v) => ({ ...v, first: true })) }, name)).toBe(t.firstMark);
    expect(firstMark({ ...set, versions: set.versions.map((v) => ({ ...v, first: undefined })) }, name)).toBeNull();
  });
  it('says each state that is not fine', () => {
    const v = set.versions[0];
    expect(setStateLine(v, 'Retail')).toBeNull();
    expect(setStateLine({ ...v, state: { kind: 'missing' } }, 'Retail')).toBe(t.setMissing('Retail'));
    expect(setStateLine({ ...v, state: { kind: 'damaged' } }, 'Retail')).toBe(t.setDamaged('Retail'));
    expect(setStateLine({ ...v, state: { kind: 'unfinished', have: 3, total: 9 } }, 'Retail')).toBe('Retail: unfinished, 3 of 9 files.');
  });
  it('words every reason, including the two nothing makes yet', () => {
    expect([t.backupReason('byHand'), t.backupReason('beforeChange'), t.backupReason('scheduled')]).toEqual(['Made by you', 'Before a change', 'On a schedule']);
  });
});

describe('what happened to each version', () => {
  it('says each outcome in plain words', () => {
    expect(outcomeOf({ versionId: 'wow', result: { bytes: 318 * 1024 ** 2, files: 3310 } }, 'Retail')).toEqual({ text: 'Backed up: 318 MB, 3,310 files.', notCopied: undefined, fine: true });
    const notCopied = outcomeOf({ versionId: 'wow', result: { bytes: 1024 ** 2, files: 10, filesNotCopied: 2 } }, 'Retail');
    expect(notCopied.notCopied).toBe(t.backupNotCopied(2));
    expect(notCopied.fine).toBe(false);
    expect(outcomeOf({ versionId: 'wow', result: { bytes: 1, files: 4, unfinished: true, gameStarted: true } }, 'Retail').text).toBe(t.outcomeGameStarted(4));
    expect(outcomeOf({ versionId: 'wow', result: { bytes: 1, files: 4, unfinished: true, cancelled: true } }, 'Retail').text).toBe(t.outcomeCancelled(4));
    expect(outcomeOf({ versionId: 'wow', result: { bytes: 1, files: 4, unfinished: true } }, 'Retail').text).toBe(t.outcomeUnfinished(4));
    expect(outcomeOf({ versionId: 'wow', notStarted: true }, 'Retail').text).toBe(t.outcomeNotStarted);
    expect(outcomeOf({ versionId: 'wow', error: { code: 'gameRunning' } }, 'Retail').text).toBe(t.outcomeGameRunning);
    expect(outcomeOf({ versionId: 'wow', error: { code: 'nothingToBackUp', detail: 'noSettingsFolder' } }, 'Retail').text).toBe(t.nothingToBackUp('Retail', 'noSettingsFolder'));
    expect(outcomeOf({ versionId: 'wow', error: { code: 'notEnoughSpace', drive: 'D:', neededBytes: 2 * 1024 ** 3, freeBytes: 1024 ** 3 } }, 'Retail').text).toBe(
      'Not backed up: it needs 2.0 GB free on drive D: and there is 1.0 GB.',
    );
  });
});
