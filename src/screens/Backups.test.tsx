// The Backups page against the mock's scenarios (`&screen=backups` in the dev server).
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from '../App';
import { MockBackend } from '../api/mock/mockBackend';
import type { ScenarioName } from '../api/mock/scenarios';
import { t } from '../text/en';

afterEach(cleanup);

const BANNED = /\b(share|shared|sharing|shares|junction|symlink|savedvariables|wtf|master|slave|sync)\b/i;
const BACKUP_SCENARIOS: ScenarioName[] = [
  'backupsNone', 'backupsSeveral', 'backupsFolderMissing', 'backupsFolderWarnings', 'backupsFolderNotUsable', 'backupsRecordDamaged',
  'backupsGameRunning', 'backupsGameOpened', 'backupsElsewhere', 'backupsBusy',
];

async function start(name: ScenarioName, opts: { speed?: number; lookOnly?: boolean } = {}) {
  const backend = new MockBackend(name, { speed: opts.speed ?? 0, lookOnly: opts.lookOnly });
  render(<App backend={backend} now={() => new Date()} />);
  await waitFor(() => expect(screen.getAllByRole('heading').length).toBeGreaterThan(0), { timeout: 4000 });
  return backend;
}

/** From wherever the app opened, through the rail's Backups entry, until the page has loaded. */
async function openBackups(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole('button', { name: t.backups }));
  await screen.findByRole('heading', { level: 1, name: t.backups });
  await screen.findByRole('heading', { name: t.yourBackupsHeading });
}

const nowCard = () => document.getElementById('backups-now')?.closest('section') as HTMLElement;
const folderSection = () => screen.getByRole('heading', { name: t.backupFolderHeading }).closest('section') as HTMLElement;

describe('the rail', () => {
  it('lists Backups, History and Settings in that order and opens Backups from any version and from History and Settings', async () => {
    const user = userEvent.setup();
    await start('backupsSeveral');
    const rail = await screen.findByRole('button', { name: t.backups });
    const order = [...(rail.parentElement?.querySelectorAll('button') ?? [])].map((b) => b.textContent);
    expect(order).toEqual([t.backups, t.history, t.settings]);

    await openBackups(user);
    expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1, name: t.backups }));
    expect(screen.getByRole('button', { name: t.backups }).getAttribute('aria-current')).toBe('page');

    // From another version's page: the same page.
    await user.click(screen.getByRole('button', { name: /^Forever/ }));
    await screen.findByRole('heading', { level: 1, name: /Forever/ });
    await openBackups(user);
    expect(screen.getByText('Last full backup: today', { exact: false })).toBeTruthy();

    await user.click(screen.getByRole('button', { name: t.history }));
    await screen.findByRole('heading', { level: 1, name: t.history });
    await openBackups(user);

    await user.click(screen.getByRole('button', { name: t.settings }));
    await screen.findByRole('heading', { level: 1, name: t.settings });
    await openBackups(user);
  });

  it('is in the top bar when there is only one version', async () => {
    const user = userEvent.setup();
    await start('unlinkNoSpace');
    await openBackups(user);
  });
});

describe('every Backups scenario', () => {
  it.each(BACKUP_SCENARIOS)('%s: plain words, one main button, no automatic-backup switch', async (name) => {
    const user = userEvent.setup();
    await start(name);
    await openBackups(user);
    expect(document.body.textContent).not.toMatch(BANNED);
    expect(document.querySelectorAll('button.bg-accent').length).toBe(1);
    expect(screen.queryAllByRole('switch')).toEqual([]);
    expect(screen.queryByText(/Automatic backups|What is kept|Before linking|On a schedule|How often|in the background/)).toBeNull();
  });
});

describe('Back up now', () => {
  it('says there are no backups yet and that the default folder will be made', async () => {
    const user = userEvent.setup();
    await start('backupsNone');
    await openBackups(user);
    expect(within(nowCard()).getByText(t.noFullBackups)).toBeTruthy();
    expect(within(nowCard()).getByText(t.noFullBackupsHint)).toBeTruthy();
    expect(within(folderSection()).getByText(t.folderWillBeMade)).toBeTruthy();
    expect(within(folderSection()).queryByRole('button', { name: t.showFolderLabel })).toBeNull();
    expect(screen.getByText(t.backupsEmpty)).toBeTruthy();
  });

  it('shows progress by version, then what happened to each, and lists the new set', async () => {
    const user = userEvent.setup();
    const backend = await start('backupsNone', { speed: 0.25 });
    const spy = vi.spyOn(backend, 'backUpNow');
    await openBackups(user);
    await user.click(screen.getByRole('button', { name: t.backUpNow }));
    expect(spy).toHaveBeenCalledWith({}, expect.any(Function));
    await screen.findByRole('heading', { name: t.backingUpVersion('Retail') }, { timeout: 4000 });
    expect(screen.getByText(/of 3,310 files/)).toBeTruthy();
    expect(screen.getByRole('button', { name: t.cancelBackupLabel })).toBeTruthy();
    await screen.findByRole('heading', { name: t.backingUpVersion('Forever') }, { timeout: 4000 });
    await screen.findByText(/· Backed up: 318 MB, 3,310 files\./, undefined, { timeout: 4000 });
    expect(screen.getByText(/· Backed up: 94 MB, 1,180 files\./)).toBeTruthy();
    expect(await within(nowCard()).findByText(/^Last full backup: today/)).toBeTruthy();
    expect(within(nowCard()).getByText('Retail and Forever · 412 MB')).toBeTruthy();
    // The folder is made now, and the set is listed, as the first.
    await waitFor(() => expect(within(folderSection()).queryByText(t.folderWillBeMade)).toBeNull());
    const list = screen.getByRole('heading', { name: t.yourBackupsHeading }).closest('section') as HTMLElement;
    expect(within(list).getByText(t.firstMark)).toBeTruthy();
    expect(within(list).getByText('Made by you · Retail and Forever · 412 MB')).toBeTruthy();
  });

  it('cancels between files: the version under way is kept unfinished, the next is not started', async () => {
    const user = userEvent.setup();
    await start('backupsNone', { speed: 0.4 });
    await openBackups(user);
    await user.click(screen.getByRole('button', { name: t.backUpNow }));
    await screen.findByRole('heading', { name: t.backingUpVersion('Retail') }, { timeout: 4000 });
    await user.click(screen.getByRole('button', { name: t.cancelBackupLabel }));
    await screen.findByText(/· Cancelled\. .* copied and kept as unfinished\./, undefined, { timeout: 4000 });
    expect(screen.getByText(`· ${t.outcomeNotStarted}`)).toBeTruthy();
    expect(await screen.findByText(/Retail: unfinished, /)).toBeTruthy();
  });

  it("says a version's game is open and still backs up the others", async () => {
    const user = userEvent.setup();
    await start('backupsGameRunning');
    await openBackups(user);
    await user.click(screen.getByRole('button', { name: t.backUpNow }));
    await screen.findByText(`· ${t.outcomeGameRunning}`, undefined, { timeout: 4000 });
    expect(screen.getByText(/· Backed up: 318 MB/)).toBeTruthy();
  });

  it('says a backup stopped because the game was opened', async () => {
    const user = userEvent.setup();
    await start('backupsGameOpened');
    await openBackups(user);
    await user.click(screen.getByRole('button', { name: t.backUpNow }));
    await screen.findByText(/· Stopped because the game was opened\./, undefined, { timeout: 4000 });
    expect(screen.getByText(/· Backed up: 94 MB/)).toBeTruthy();
    expect(screen.getByText(/Retail: unfinished, stopped when the game was opened/)).toBeTruthy();
  });

  it('says a whole-call refusal by the button', async () => {
    const user = userEvent.setup();
    await start('backupsBusy');
    await openBackups(user);
    await user.click(screen.getByRole('button', { name: t.backUpNow }));
    expect(await within(nowCard()).findByText(t.busy)).toBeTruthy();
  });

  it('points a folder refusal at the folder row', async () => {
    const user = userEvent.setup();
    await start('backupsFolderMissing');
    await openBackups(user);
    await user.click(screen.getByRole('button', { name: t.backUpNow }));
    expect(await within(nowCard()).findByText(t.runFolderRefused)).toBeTruthy();
    await user.click(screen.getByRole('button', { name: t.seeBackupFolder }));
    expect(document.activeElement).toBe(screen.getByRole('heading', { name: t.backupFolderHeading }));
  });

  it('works the same in the look-only build', async () => {
    const user = userEvent.setup();
    await start('backupsNone', { lookOnly: true });
    await openBackups(user);
    await user.click(screen.getByRole('button', { name: t.backUpNow }));
    await screen.findByText(/· Backed up: 318 MB/, undefined, { timeout: 4000 });
  });
});

describe('the backup folder', () => {
  it('shows a path a person can read, its sizes, and opens it', async () => {
    const user = userEvent.setup();
    const backend = await start('backupsSeveral');
    const reveal = vi.spyOn(backend, 'revealBackupFolder');
    await openBackups(user);
    expect(within(folderSection()).getByText('Documents › Linkstone backups')).toBeTruthy();
    expect(within(folderSection()).getByText('Full backups here use 2.1 GB · 182.0 GB free')).toBeTruthy();
    await user.click(within(folderSection()).getByRole('button', { name: t.showFolderLabel }));
    expect(reveal).toHaveBeenCalledTimes(1);
  });

  it('says a folder is missing and hides "Show in folder"', async () => {
    const user = userEvent.setup();
    await start('backupsFolderMissing');
    await openBackups(user);
    expect(within(folderSection()).getByText('E: › WoW backups')).toBeTruthy();
    expect(within(folderSection()).getByText(t.folderMissing)).toBeTruthy();
    expect(within(folderSection()).getByText(t.folderRemovable)).toBeTruthy();
    expect(within(folderSection()).queryByRole('button', { name: t.showFolderLabel })).toBeNull();
  });

  it('says why a folder cannot be used', async () => {
    const user = userEvent.setup();
    await start('backupsFolderNotUsable');
    await openBackups(user);
    expect(within(folderSection()).getByText(t.folderRefused('insideGame'))).toBeTruthy();
  });

  it('gives each warning one calm line', async () => {
    const user = userEvent.setup();
    await start('backupsFolderWarnings');
    await openBackups(user);
    expect(within(folderSection()).getByText('OneDrive › Documents › Linkstone backups')).toBeTruthy();
    expect(within(folderSection()).getByText('This folder is kept in OneDrive, so every full backup is uploaded there too.')).toBeTruthy();
    expect(within(folderSection()).getByText(t.folderSameDrive)).toBeTruthy();
  });

  it('changes nothing when the picker is cancelled', async () => {
    const user = userEvent.setup();
    const backend = await start('backupsSeveral');
    backend.folderPick = 'cancel';
    await openBackups(user);
    await user.click(screen.getByRole('button', { name: t.changeFolderLabel }));
    await waitFor(() => expect((screen.getByRole('button', { name: t.changeFolderLabel }) as HTMLButtonElement).disabled).toBe(false));
    expect(within(folderSection()).getByText('Documents › Linkstone backups')).toBeTruthy();
    expect(screen.queryByText(t.folderChanged)).toBeNull();
    expect(screen.queryByRole('heading', { name: t.elsewhereHeading })).toBeNull();
  });

  it('after a change, shows the new folder and keeps earlier backups listed where they are', async () => {
    const user = userEvent.setup();
    await start('backupsSeveral');
    await openBackups(user);
    await user.click(screen.getByRole('button', { name: t.changeFolderLabel }));
    expect(await within(folderSection()).findByText('D: › Backups › Linkstone')).toBeTruthy();
    expect(within(folderSection()).getByText(t.folderChanged)).toBeTruthy();
    expect(await screen.findByRole('heading', { name: t.elsewhereHeading })).toBeTruthy();
    expect(screen.getByText(t.backupsEmpty)).toBeTruthy();
  });

  it('says a refused folder in the words the backup flow already uses', async () => {
    const user = userEvent.setup();
    const backend = await start('backupsSeveral');
    backend.folderPick = { code: 'destinationInsideGame' };
    await openBackups(user);
    await user.click(screen.getByRole('button', { name: t.changeFolderLabel }));
    expect(await within(folderSection()).findByText(t.backupInsideGame)).toBeTruthy();
  });
});

describe('the list', () => {
  it('shows each set newest first, its first mark, an unfinished one, and opens each backup', async () => {
    const user = userEvent.setup();
    const backend = await start('backupsSeveral');
    const open = vi.spyOn(backend, 'openRestorePoint');
    await openBackups(user);
    const list = screen.getByRole('heading', { name: t.yourBackupsHeading }).closest('section') as HTMLElement;
    const rows = within(list).getAllByRole('listitem');
    expect(rows).toHaveLength(4);
    expect(rows[0].textContent).toMatch(/^Today, /);
    expect(within(rows[3]).getByText(t.firstMark)).toBeTruthy();
    expect(within(rows[1]).getByText('Retail: unfinished, 1,204 of 3,290 files.')).toBeTruthy();
    // A two-version set: one "Show in folder" per version, each named.
    const shows = within(rows[0]).getAllByRole('button', { name: /^Show in folder: / });
    expect(shows.map((b) => b.textContent)).toEqual(['Retail', 'Forever']);
    await user.click(shows[1]);
    const overview = await backend.backupsOverview();
    expect(open).toHaveBeenCalledWith({ historyId: overview.sets[0].versions[1].backupId });
    // A one-version set: one button.
    await user.click(within(rows[1]).getByRole('button', { name: /^Show in folder: Retail's full backup from / }));
    expect(open).toHaveBeenLastCalledWith({ historyId: overview.sets[1].versions[0].backupId });
  });

  it('has no "Show in folder" for a backup whose folder is gone', async () => {
    const user = userEvent.setup();
    await start('backupsFolderMissing');
    await openBackups(user);
    const list = screen.getByRole('heading', { name: t.yourBackupsHeading }).closest('section') as HTMLElement;
    expect(within(list).getByText(t.setMissing('Retail'))).toBeTruthy();
    expect(within(list).queryByRole('button', { name: /^Show in folder/ })).toBeNull();
  });

  it('says when the record is lost, and marks a damaged backup', async () => {
    const user = userEvent.setup();
    await start('backupsRecordDamaged');
    await openBackups(user);
    expect(screen.getByText(t.recordLost)).toBeTruthy();
    expect(screen.getByText(t.setDamaged('Retail'))).toBeTruthy();
  });

  it('groups backups in an earlier folder under their own heading, with old version names', async () => {
    const user = userEvent.setup();
    await start('backupsElsewhere');
    await openBackups(user);
    const earlier = screen.getByRole('heading', { name: t.elsewhereHeading }).closest('section') as HTMLElement;
    expect(within(earlier).getAllByRole('listitem')).toHaveLength(2);
    expect(within(earlier).getByText(/Cataclysm Classic/)).toBeTruthy();
    expect(within(earlier).getByText(t.elsewhereHint)).toBeTruthy();
  });
});
