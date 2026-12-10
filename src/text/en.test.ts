// The term rules (FLOW 2.1): one verb, link. No "share" in any form, and no
// folder words, on any screen, on any system. And each system's own words
// (DECISIONS 2026-12-10, night, item 7).
import { afterEach, describe, expect, it } from 'vitest';
import { allStrings, pc, reasonText, setTextPlatform, systemSettingsPage, t, type TextPlatform } from './en';

const BANNED = /\b(share|shares|shared|sharing|junction|junctions|symlink|symlinks|savedvariables|wtf|master|slave|sync)\b/i;
/** Windows-only words, never on a macOS or Linux screen. */
const WINDOWS_WORDS = /\b(PC|drive|drives|File Explorer|Windows|Program Files|administrator|WebView2|zip|C:)/;
const MAC_WORDS = /\b(Mac|macOS|Finder|System Settings|Applications)\b/;
const SYSTEMS: TextPlatform[] = ['windows', 'macos', 'linux'];

afterEach(() => setTextPlatform('windows'));

const stringsFor = (p: TextPlatform) => {
  setTextPlatform(p);
  try {
    return allStrings();
  } finally {
    setTextPlatform('windows');
  }
};

describe.each(SYSTEMS)('words on %s', (system) => {
  const strings = stringsFor(system);
  it('collects the whole text table', () => {
    expect(strings.length).toBeGreaterThan(250);
  });
  it.each(['share', 'sharing', 'junction', 'symlink', 'SavedVariables', 'WTF'])('never says "%s"', (word) => {
    const re = new RegExp(`\\b${word}`, 'i');
    expect(strings.filter((s) => re.test(s))).toEqual([]);
  });
  it('uses none of the banned words at all', () => {
    expect(strings.filter((s) => BANNED.test(s))).toEqual([]);
  });
  it('leaves no gap where a drive name was left out', () => {
    expect(strings.filter((s) => / {2}| [.,;:]|\bon (drive|folder|disk)\b [.,a]/.test(s))).toEqual([]);
  });
  it('names the main action "Link now"', () => {
    expect(t.linkNow).toBe('Link now');
  });
});

describe('each system says its own words', () => {
  it.each(['macos', 'linux'] as const)('%s has no Windows words anywhere', (system) => {
    expect(stringsFor(system).filter((s) => WINDOWS_WORDS.test(s))).toEqual([]);
  });
  it('Linux has no Mac words anywhere', () => {
    expect(stringsFor('linux').filter((s) => MAC_WORDS.test(s))).toEqual([]);
  });
  it('macOS has no Linux words anywhere', () => {
    expect(stringsFor('macos').filter((s) => /\b(Linux|Wine|Lutris|sudo|file manager|computer)\b/.test(s))).toEqual([]);
  });
  it('Windows has no other system in it', () => {
    expect(stringsFor('windows').filter((s) => /\b(Linux|Wine|Lutris|sudo|macOS|Finder|System Settings)\b/.test(s))).toEqual([]);
  });

  it('names the machine: PC, Mac, computer', () => {
    expect(SYSTEMS.map((p) => (setTextPlatform(p), pc()))).toEqual(['PC', 'Mac', 'computer']);
    expect(SYSTEMS.map((p) => (setTextPlatform(p), t.notFoundTitle()))).toEqual([
      "Couldn't find World of Warcraft on this PC",
      "Couldn't find World of Warcraft on this Mac",
      "Couldn't find World of Warcraft on this computer",
    ]);
  });
  it('names the file manager: File Explorer, Finder, file manager', () => {
    expect(SYSTEMS.map((p) => (setTextPlatform(p), t.showInFileManager()))).toEqual(['Show in File Explorer', 'Show in Finder', 'Show in file manager']);
    setTextPlatform('linux');
    expect(t.fileInUseUnknown('WoW2')).toContain('any file manager windows in the WoW folder');
  });
  it('names the sign-in: Windows, your Mac, your computer', () => {
    expect(SYSTEMS.map((p) => (setTextPlatform(p), t.tellMeHint()))).toEqual([
      'Checks when you sign in to Windows',
      'Checks when you sign in to your Mac',
      'Checks when you sign in to your computer',
    ]);
  });

  it('keeps every Windows sentence word for word', () => {
    setTextPlatform('windows');
    expect(t.notFoundBody).toBe('If WoW is installed somewhere unusual, show Linkstone the folder you installed it in.');
    expect(t.accessDenied('WoW2')).toBe(
      "Windows won't let Linkstone change WoW2's settings. They may belong to another Windows user on this PC. Sign in as the person who installed WoW, or copy the report.",
    );
    expect(t.programFilesNoPermission).toMatch(/^Windows won't let Linkstone change files in this WoW folder, usually because WoW is set to run as administrator\./);
    expect(t.notEnoughSpace('C:', '120 MB', '40 MB')).toBe('Linkstone needs 120 MB free on drive C: and there is 40 MB. Free up some space, then press Try again.');
    expect(t.notEnoughSpaceUnlink(4, '480 MB', 'C:', '210 MB')).toBe('Unlinking 4 accounts needs 480 MB, so each keeps its own copy. Drive C: has 210 MB free.');
    expect(t.notEnoughSpaceUnlinkOne('C:', '480 MB', '210 MB')).toBe('Keeping a copy needs 480 MB free on drive C:, and there is 210 MB. Free up some space first.');
    expect(t.outcomeNoSpace('D:', '2.0 GB', '1.0 GB')).toBe('Not backed up: it needs 2.0 GB free on drive D: and there is 1.0 GB.');
    expect(t.unpluggedDrive('WoW2', 'E:')).toBe("WoW2 is linked to addon settings on drive E:, which isn't connected. Link it to your main instead?");
    expect(t.storage('1.2 GB', 'C:')).toBe('Backups use 1.2 GB on drive C:');
    expect(reasonText.driveNotConnected).toBe("Its drive isn't connected");
    expect(t.folderSameDrive).toBe('This folder is on the same drive as the game. For more safety, choose another drive.');
    expect(t.lookOnlyHow('otherWindowsUser', 'Retail', [])).toBe('This usually means it was opened with Run as administrator.');
    expect(t.openWindowsSecurity).toBe('Open Windows Security');
    expect(t.previewNote).toBeNull();
  });

  it.each(['macos', 'linux'] as const)('reads well with the empty drive name %s gets', (system) => {
    setTextPlatform(system);
    expect(t.notEnoughSpace('', '120 MB', '40 MB')).toBe('Linkstone needs 120 MB free and there is 40 MB. Free up some space, then press Try again.');
    expect(t.notEnoughSpaceUnlink(4, '480 MB', '', '210 MB')).toBe('Unlinking 4 accounts needs 480 MB, so each keeps its own copy. There is 210 MB free.');
    expect(t.notEnoughSpaceUnlinkOne('', '480 MB', '210 MB')).toBe('Keeping a copy needs 480 MB free, and there is 210 MB. Free up some space first.');
    expect(t.outcomeNoSpace('', '2.0 GB', '1.0 GB')).toBe('Not backed up: it needs 2.0 GB free and there is 1.0 GB.');
    expect(t.unpluggedDrive('WoW2', '')).toBe("WoW2 is linked to addon settings on a disk that isn't connected. Link it to your main instead?");
    expect(t.storage('1.2 GB', '')).toBe('Backups use 1.2 GB');
    expect(reasonText.driveNotConnected).toBe("Its disk isn't connected");
  });
  it('reads well on Windows too when no drive is named', () => {
    expect(t.notEnoughSpace('', '120 MB', '40 MB')).toBe('Linkstone needs 120 MB free and there is 40 MB. Free up some space, then press Try again.');
  });

  it('offers the system settings page on Windows and macOS only', () => {
    expect(SYSTEMS.map((p) => (setTextPlatform(p), systemSettingsPage()))).toEqual(['ransomwareProtection', 'filesAndFolders', null]);
    expect(SYSTEMS.map((p) => (setTextPlatform(p), t.openWindowsSecurity))).toEqual(['Open Windows Security', 'Open System Settings', null]);
  });

  it('tells a Linux player where the game is', () => {
    setTextPlatform('linux');
    expect(t.notFoundBody).toMatch(/Wine folder/);
    expect(t.notFoundBody).toMatch(/Lutris/);
    expect(t.notFoundBody).toMatch(/Ctrl\+H/);
    expect(t.notFoundBody).toMatch(/World of Warcraft folder inside it/);
    // Short: two sentences at most.
    expect(t.notFoundBody.split(/\.\s/).length).toBeLessThanOrEqual(2);
  });

  it('says the preview plainly on macOS and Linux, with Back up now', () => {
    setTextPlatform('macos');
    expect(t.previewNote).toBe('Mac: preview, not tested with the game. Use Back up now before you link.');
    setTextPlatform('linux');
    expect(t.previewNote).toBe('Linux: preview, not yet tried on a real install. Use Back up now before you link.');
  });

  it('never tells a Linux player to run as administrator', () => {
    setTextPlatform('linux');
    expect(t.lookOnlyHow('otherWindowsUser', 'Retail', [])).toBe('This usually means it was started with sudo.');
    expect(t.lookOnlyTitle('otherWindowsUser', 'Retail', [])).toBe('Linkstone is running as a different user');
    expect(t.lookOnlyBody('programFilesNoPermission', 'Retail', [], {})).toBe('Usually this is because the folder belongs to another user on this computer.');
  });
});
