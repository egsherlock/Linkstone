// The main screens as each system says them (DECISIONS 2026-12-10, night, items 4 and 7):
// no "PC", "drive", "File Explorer" or "Windows" on a macOS or Linux screen, and each
// system's own words where it has them. The mock sends what that system's backend sends
// (an empty drive name, paths in that system's form).
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from './App';
import { MockBackend } from './api/mock/mockBackend';
import type { ScenarioName } from './api/mock/scenarios';
import { setTextPlatform, t } from './text/en';

afterEach(() => {
  cleanup();
  setTextPlatform('windows');
});

type System = 'macos' | 'linux';
const SYSTEMS: System[] = ['macos', 'linux'];
const WINDOWS_WORDS = /\b(PC|drive|drives|File Explorer|Windows|Program Files|administrator|WebView2)\b|\b[A-Z]:[\\/]?(?=\s|$|\\)/;
const BANNED = /\b(share|shared|sharing|shares|junction|symlink|savedvariables|wtf|master|slave|sync)\b/i;

/** Every word a person can see or hear: text nodes one by one, and names and tooltips. */
function screenWords(): string[] {
  const out: string[] = [];
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n = walker.nextNode(); n; n = walker.nextNode()) if (n.textContent?.trim()) out.push(n.textContent.trim());
  for (const el of document.body.querySelectorAll('[aria-label],[title],[aria-description]')) {
    for (const a of ['aria-label', 'title', 'aria-description']) {
      const v = el.getAttribute(a);
      if (v?.trim()) out.push(v.trim());
    }
  }
  return out;
}
/** No Windows word, no banned word, and on Linux no Mac word. */
function expectSystemWords(system: System) {
  const words = screenWords();
  expect(words.filter((w) => WINDOWS_WORDS.test(w))).toEqual([]);
  expect(words.filter((w) => BANNED.test(w))).toEqual([]);
  if (system === 'linux') expect(words.filter((w) => /\b(Mac|macOS|Finder|System Settings)\b/.test(w))).toEqual([]);
  expect(words.filter((w) => / {2}| [.,]$/.test(w))).toEqual([]);
}

async function start(name: ScenarioName, platform: System) {
  const backend = new MockBackend(name, { speed: 0, platform });
  render(<App backend={backend} now={() => new Date()} />);
  await waitFor(() => expect(screen.getAllByRole('heading').length).toBeGreaterThan(0), { timeout: 4000 });
  await new Promise((r) => setTimeout(r, 60));
  return backend;
}

describe.each(SYSTEMS)('on %s', (system) => {
  const machine = system === 'macos' ? 'Mac' : 'computer';

  it('says it as the backend of that system would send it', async () => {
    const b = new MockBackend('notEnoughSpace', { speed: 0, platform: system });
    expect((await b.appInfo()).platform).toBe(system);
    expect((await b.versionDetail({ versionId: 'wow' })).drive).toBe('');
    expect((await b.pickFolder()).path).toBe(system === 'macos' ? '/Applications/World of Warcraft' : '/home/player/Games/battlenet/drive_c/Program Files (x86)/World of Warcraft');
  });

  it('Home', async () => {
    await start('linked', system);
    await screen.findByText(/linked to WoW1/);
    expectSystemWords(system);
  });

  it('Home, with characters not played here', async () => {
    await start('realMachine', system);
    await screen.findByText('DRAKEWARDEN');
    expect(screen.getAllByText(`Not played on this ${machine}`).length).toBeGreaterThan(0);
    expectSystemWords(system);
  });

  it('the not-found screen', async () => {
    await start('noWow', system);
    await screen.findByRole('heading', { name: `Couldn't find World of Warcraft on this ${machine}` });
    screen.getByText(t.notFoundBody);
    if (system === 'linux') expect(t.notFoundBody).toMatch(/Wine folder/);
    expectSystemWords(system);
  });

  it('Settings, with the preview line', async () => {
    const user = userEvent.setup();
    await start('linked', system);
    await user.click(await screen.findByRole('button', { name: 'Settings' }));
    await screen.findByText('What Linkstone copies');
    screen.getByText(system === 'macos' ? 'Mac: preview, not tested with the game. Use Back up now before you link.' : 'Linux: preview, not yet tried on a real install. Use Back up now before you link.');
    expectSystemWords(system);
  });

  it("the link flow's three pages", async () => {
    const user = userEvent.setup();
    await start('firstRun', system);
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    expectSystemWords(system);
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByRole('heading', { name: 'Choose accounts to link' });
    expectSystemWords(system);
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByRole('heading', { name: 'Choose what to copy' });
    expectSystemWords(system);
  });

  it('an out-of-space refusal names no drive', async () => {
    const user = userEvent.setup();
    await start('notEnoughSpace', system);
    await user.click(await screen.findByRole('button', { name: 'Fix now' }));
    await screen.findByRole('heading', { name: 'Nothing was changed.' });
    screen.getByText(/^Linkstone needs 120 MB free and there is 40 MB\. Free up some space, then press Try again\.$/);
    expectSystemWords(system);
  });

  it('the privacy refusal offers System Settings on macOS and no button on Linux', async () => {
    const user = userEvent.setup();
    const backend = await start('ransomware', system);
    const open = vi.spyOn(backend, 'openSystemSettings');
    await user.click(await screen.findByRole('button', { name: 'Fix now' }));
    await screen.findByRole('heading', { name: 'Nothing was changed.' });
    expect(screen.queryByRole('button', { name: 'Open Windows Security' })).toBeNull();
    if (system === 'macos') {
      await user.click(screen.getByRole('button', { name: 'Open System Settings' }));
      expect(open).toHaveBeenCalledWith({ page: 'filesAndFolders' });
    } else {
      expect(screen.queryByRole('button', { name: /^Open / })).toBeNull();
      screen.getByText(t.ransomwareHow);
    }
    expectSystemWords(system);
  });

  it('a permission refusal on one account', async () => {
    const user = userEvent.setup();
    await start('accessDenied', system);
    await user.click(await screen.findByRole('button', { name: 'Fix now' }));
    await screen.findByText(new RegExp(`another user on this ${machine}`), undefined, { timeout: 10000 });
    expectSystemWords(system);
  });

  it('a folder it may not change', async () => {
    await start('programFiles', system);
    await screen.findByText(t.lookOnlyTitle('programFilesNoPermission', 'Retail', []));
    expectSystemWords(system);
  });

  it('running as another user', async () => {
    await start('otherWindowsUser', system);
    await screen.findByText('Linkstone is running as a different user');
    expectSystemWords(system);
  });

  it('a link to a disk that is not connected', async () => {
    await start('unpluggedDrive', system);
    await screen.findAllByText(/WoW3 is linked to addon settings on a disk that isn't connected/);
    expectSystemWords(system);
  });

  it('Backups, with a backup that has no room', async () => {
    const user = userEvent.setup();
    await start('backupsNoSpace', system);
    await user.click(await screen.findByRole('button', { name: t.backups }));
    await screen.findByRole('heading', { level: 1, name: t.backups });
    await screen.findByRole('heading', { name: t.yourBackupsHeading });
    expectSystemWords(system);
    await user.click(screen.getByRole('button', { name: t.backUpNow }));
    await screen.findAllByText(/Not backed up: it needs 1\.3 GB free and there is 400 MB\./, undefined, { timeout: 8000 });
    expectSystemWords(system);
  });

  it('Backups, with the folder warnings', async () => {
    const user = userEvent.setup();
    await start('backupsFolderWarnings', system);
    await user.click(await screen.findByRole('button', { name: t.backups }));
    const folder = (await screen.findByRole('heading', { name: t.backupFolderHeading })).closest('section') as HTMLElement;
    within(folder).getByText('This folder is on the same disk as the game. For more safety, choose a folder on another disk.');
    expectSystemWords(system);
  });

  it('Backups, with the folder missing', async () => {
    const user = userEvent.setup();
    await start('backupsFolderMissing', system);
    await user.click(await screen.findByRole('button', { name: t.backups }));
    await screen.findByText("This folder isn't there. If it's on a disk that isn't plugged in, plug it in, or choose another folder.");
    expectSystemWords(system);
  });
});
