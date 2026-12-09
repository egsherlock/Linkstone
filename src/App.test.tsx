import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from './App';
import { MockBackend, type MockFailure } from './api/mock/mockBackend';
import { scenarioNames, type ScenarioName } from './api/mock/scenarios';

afterEach(cleanup);

// FLOW 2.1 banned words, plus "share" in every form: one verb, link.
const BANNED = /\b(share|shared|sharing|shares|junction|symlink|savedvariables|wtf|master|slave|sync)\b|battle\.net account/i;

async function start(name: ScenarioName, fail: MockFailure[] = []) {
  const backend = new MockBackend(name, { speed: 0, fail });
  const view = render(<App backend={backend} now={() => new Date()} />);
  await waitFor(() => expect(screen.getAllByRole('heading').length).toBeGreaterThan(0), { timeout: 4000 });
  await new Promise((r) => setTimeout(r, 60));
  return { backend, view };
}

describe('every scenario starts on a screen with plain words and at most one main button', () => {
  it.each(scenarioNames)('%s', async (name) => {
    await start(name);
    expect(document.body.textContent).not.toMatch(BANNED);
    expect(document.querySelectorAll('button.bg-accent').length).toBeLessThanOrEqual(1);
  });
});

describe('first run', () => {
  it('goes from "Which account is your main?" to "Linked." and every row ends linked', async () => {
    const user = userEvent.setup();
    await start('firstRun');
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    expect(screen.getByRole('radio', { name: /WoW1/ }).getAttribute('aria-checked')).toBe('true');
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByRole('heading', { name: "Here's what will change" });
    expect(screen.getByText(/3 accounts will be linked to WoW1\. They'll use its addon settings, keybinds, macros and HUD layout\./)).toBeTruthy();
    expect(screen.getByText('Not linking (1)')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await screen.findByText("Linked. 3 accounts now use WoW1's setup.", undefined, { timeout: 10000 });
    expect(screen.getAllByText('Linked').length).toBe(3);
    expect(screen.getByText('Log in once on each account to pick up keybinds and macros.')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Next: Forever' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy();
  });

  it('relabels the main button when the pick has no characters', async () => {
    const user = userEvent.setup();
    await start('firstRun');
    await user.click(await screen.findByRole('radio', { name: /WoW4/ }));
    await screen.findByText(/WoW4 has no characters and almost no addon settings/);
    expect(screen.getByRole('button', { name: 'Use WoW4 anyway' })).toBeTruthy();
  });

  it('presses the main button on Enter and goes back on Escape', async () => {
    const user = userEvent.setup();
    await start('firstRun');
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    (document.activeElement as HTMLElement | null)?.blur();
    await user.keyboard('{Enter}');
    await screen.findByRole('heading', { name: "Here's what will change" });
    await user.keyboard('{Escape}');
    await screen.findByRole('heading', { name: 'Which account is your main?' });
  });

  it('shows "3 of 4 linked." with the reason, then "Try again" finishes the fourth', async () => {
    const user = userEvent.setup();
    await start('oneFails');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await screen.findByText('3 of 4 linked.', undefined, { timeout: 10000 });
    expect(screen.getByText(/something has one of its files open/)).toBeTruthy();
    expect(screen.getByText('Put back as it was.')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Try again' }));
    await screen.findByText("Linked. 4 accounts now use WoW1's setup.", undefined, { timeout: 10000 });
  });
});

describe('home', () => {
  it('fixes a game update and comes back with every account linked', async () => {
    const user = userEvent.setup();
    await start('patchUnlinked');
    await screen.findAllByText('A game update unlinked 1 account');
    await user.click(screen.getByRole('button', { name: 'Fix now' }));
    await user.click(await screen.findByRole('button', { name: 'Done' }, { timeout: 10000 }));
    await screen.findAllByText('All 5 accounts linked');
  });

  it('waits for the game to close, with Cancel and "Nothing has changed yet.", then carries on', async () => {
    const user = userEvent.setup();
    // A slower clock, so the game stays open long enough to see the wait.
    render(<App backend={new MockBackend('gameRunning', { speed: 0.3 })} now={() => new Date()} />);
    await user.click(await screen.findByRole('button', { name: 'Fix now' }));
    await screen.findByText(/Close World of Warcraft \(Retail\) to continue/);
    expect(screen.getByText('Nothing has changed yet.')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Cancel' })).toBeTruthy();
    await screen.findByText(/^Fixed\./, undefined, { timeout: 10000 });
  });

  it('leads a refusal with "Nothing was changed."', async () => {
    const user = userEvent.setup();
    await start('ransomware');
    await user.click(await screen.findByRole('button', { name: 'Fix now' }));
    await screen.findByRole('heading', { name: 'Nothing was changed.' });
    expect(screen.getByRole('button', { name: 'Open Windows Security' })).toBeTruthy();
  });

  it('shows every look-only row as "Not checked"', async () => {
    await start('mainFolderMissing');
    await screen.findByText(/addon settings folder is missing/);
    expect(screen.queryAllByText('Linked').length).toBe(0);
    expect(screen.getAllByText('Not checked').length).toBeGreaterThan(3);
    expect(screen.getByRole('button', { name: 'Pick another main' })).toBeTruthy();
  });
});

describe('a rejected command', () => {
  it('says plainly when the folders cannot be read, and "Try again" carries on', async () => {
    const user = userEvent.setup();
    await start('firstRun', [{ command: 'scan', code: 'unknown', once: true }]);
    await screen.findByText("Linkstone couldn't read your World of Warcraft folders");
    expect(screen.getByRole('button', { name: 'Copy report' })).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Try again' }));
    await screen.findByRole('heading', { name: 'Which account is your main?' }, { timeout: 4000 });
  });

  it('treats the look-only build\'s "not yet" as a quiet note on the review, never an error', async () => {
    const user = userEvent.setup();
    await start('firstRun', [{ command: 'applyPlan', code: 'notAvailableYet' }]);
    await user.click(await screen.findByRole('radio', { name: /WoW2/ }));
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await screen.findByText('This preview can only look. Linking arrives in the next build.', undefined, { timeout: 4000 });
    expect(screen.getByRole('heading', { name: "Here's what will change" })).toBeTruthy();
    // The pick is kept.
    expect(screen.getByText(/linked to WoW2\./)).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/Nothing was changed|stopped before finishing|went wrong/);
  });

  it('shows "not yet" from Home as a quiet banner', async () => {
    const user = userEvent.setup();
    await start('patchUnlinked', [{ command: 'applyPlan', code: 'notAvailableYet' }]);
    await user.click(await screen.findByRole('button', { name: 'Fix now' }));
    await screen.findByText('This preview can only look. Linking arrives in the next build.', undefined, { timeout: 4000 });
    expect(screen.getAllByText('A game update unlinked 1 account').length).toBeGreaterThan(0);
  });

  it('promises nothing for a code it does not know, and points to History', async () => {
    const user = userEvent.setup();
    await start('patchUnlinked', [{ command: 'applyPlan', code: 'unknown' }]);
    await user.click(await screen.findByRole('button', { name: 'Fix now' }));
    await screen.findByRole('heading', { name: 'Linkstone stopped before finishing' }, { timeout: 4000 });
    expect(screen.queryByText('Nothing was changed.')).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Open History' }));
    await screen.findByRole('heading', { name: 'History' });
  });

  it('leads a known refusal with "Nothing was changed."', async () => {
    const user = userEvent.setup();
    await start('patchUnlinked', [{ command: 'applyPlan', code: 'gameRunning' }]);
    await user.click(await screen.findByRole('button', { name: 'Fix now' }));
    await screen.findByRole('heading', { name: 'Nothing was changed.' }, { timeout: 4000 });
    expect(screen.getByText(/World of Warcraft \(Retail\) is open/)).toBeTruthy();
  });

  it('says so in place when a version or History cannot be read', async () => {
    const user = userEvent.setup();
    await start('linked', [
      { command: 'versionDetail', code: 'unknown' },
      { command: 'history', code: 'unknown' },
    ]);
    await screen.findByText("Linkstone couldn't read this version");
    await user.click(screen.getByRole('button', { name: 'History' }));
    await screen.findByText("Linkstone couldn't read History");
  });

  it('says so when a preference cannot be saved', async () => {
    const user = userEvent.setup();
    await start('linked', [{ command: 'setSettings', code: 'unknown' }]);
    await user.click(await screen.findByRole('button', { name: 'Settings' }));
    await user.click(await screen.findByRole('switch', { name: /Show hidden versions/ }));
    await screen.findByText("Linkstone couldn't save that. Try again, or copy the report.");
  });
});

describe('a machine shaped like the real one', () => {
  it('keeps accounts with nothing to show to one quiet line each', async () => {
    await start('realMachine');
    await screen.findByText('DRAKEWARDEN');
    expect(screen.getAllByText('Not played on this PC').length).toBe(5);
    expect(screen.getByText(/19 characters, none on this PC/)).toBeTruthy();
    expect(screen.queryByText(/No characters yet · Not played/)).toBeNull();
  });
});
