import { describe, expect, it } from 'vitest';
import { MockBackend } from './mockBackend';
import { localDrive, localPath, platformFromUrl } from './platform';

describe('the mock as each system', () => {
  it('reads ?platform= beside ?scenario=', () => {
    expect(platformFromUrl('?scenario=linked&platform=linux')).toBe('linux');
    expect(platformFromUrl('?scenario=linked&platform=amiga')).toBeUndefined();
    expect(platformFromUrl('?scenario=linked')).toBeUndefined();
  });

  it("writes sample paths in each system's form", () => {
    expect(localPath('windows', 'C:\\Users\\Player\\Documents\\Linkstone backups')).toBe('C:\\Users\\Player\\Documents\\Linkstone backups');
    expect(localPath('macos', 'C:\\Users\\Player\\Documents\\Linkstone backups')).toBe('/Users/player/Documents/Linkstone backups');
    expect(localPath('linux', 'C:\\Users\\Player\\Documents\\Linkstone backups')).toBe('/home/player/Documents/Linkstone backups');
    expect(localPath('macos', 'E:\\WoW backups')).toBe('/Volumes/Backup/WoW backups');
    expect(localPath('linux', 'E:\\WoW backups')).toBe('/media/player/Backup/WoW backups');
  });

  it('sends an empty drive name on macOS and Linux, as the real backend does', async () => {
    expect([localDrive('windows', 'C:'), localDrive('macos', 'C:'), localDrive('linux', 'C:')]).toEqual(['C:', '', '']);
    for (const platform of ['macos', 'linux'] as const) {
      const b = new MockBackend('unpluggedDrive', { speed: 0, platform });
      const d = await b.versionDetail({ versionId: 'wow' });
      expect(d.drive).toBe('');
      expect(d.card.kind === 'accountQuestion' && d.card.drive).toBe('');
    }
    const w = await new MockBackend('unpluggedDrive', { speed: 0 }).versionDetail({ versionId: 'wow' });
    expect(w.drive).toBe('C:');
  });

  it("keeps a scenario's own system unless the URL or the test names another", async () => {
    expect((await new MockBackend('macPreview', { speed: 0 }).appInfo()).platform).toBe('macos');
    expect((await new MockBackend('macPreview', { speed: 0, platform: 'linux' }).appInfo()).platform).toBe('linux');
    expect((await new MockBackend('linked', { speed: 0 }).appInfo()).platform).toBe('windows');
  });
});
