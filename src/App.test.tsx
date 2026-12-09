import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from './App';
import { MockBackend } from './api/mock/mockBackend';
import { scenarioNames, type ScenarioName } from './api/mock/scenarios';

afterEach(cleanup);

const BANNED = /junction|symlink|SavedVariables|\bWTF\b|\bmaster\b|\bslave\b|\bsync\b|Battle\.net account/i;

async function start(name: ScenarioName) {
  const backend = new MockBackend(name, { speed: 0 });
  const view = render(<App backend={backend} now={() => new Date()} />);
  await waitFor(() => expect(document.body.textContent).not.toBe(''), { timeout: 3000 });
  await new Promise((r) => setTimeout(r, 30));
  return { backend, view };
}

describe('every scenario starts on a normal screen with plain words', () => {
  it.each(scenarioNames)('%s', async (name) => {
    await start(name);
    await waitFor(() => expect(screen.getAllByRole('heading').length).toBeGreaterThan(0));
    expect(document.body.textContent).not.toMatch(BANNED);
    // At most one main (gold) button on any view.
    expect(document.querySelectorAll('button.bg-gold').length).toBeLessThanOrEqual(1);
  });
});

describe('first run', () => {
  it('goes from "Is this your main?" to "All set." and every row ends shared', async () => {
    const user = userEvent.setup();
    await start('firstRun');
    await screen.findByRole('heading', { name: 'Is this your main?' });
    await user.click(screen.getByRole('button', { name: 'Yes, continue' }));
    await screen.findByRole('heading', { name: "Here's what will happen." });
    expect(screen.getByText('Shared with these accounts: addon settings, keybinds, macros and HUD layout.')).toBeTruthy();
    expect(screen.getAllByText("Its addon settings and macros will be replaced by your main's").length).toBe(1);
    expect(screen.getByText('Nothing to replace')).toBeTruthy();
    expect(screen.getByText('Forever: set up later')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Share now' }));
    await screen.findByText("All set. 3 accounts now share your main's setup.", undefined, { timeout: 3000 });
    expect(screen.getAllByText('Shared').length).toBe(3);
    expect(screen.getByText('Log in once on each account to pick up keybinds and macros.')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Done' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy();
  });

  it('warns before using an account with no characters as the main', async () => {
    const user = userEvent.setup();
    await start('firstRun');
    await user.click(await screen.findByRole('button', { name: 'Pick another' }));
    await user.click(screen.getByRole('radio', { name: /WoW4/ }));
    await user.click(screen.getByRole('button', { name: 'Yes, continue' }));
    await screen.findByText(/This account has no characters and almost no addon settings/);
    expect(screen.getByRole('button', { name: 'Use it anyway' })).toBeTruthy();
  });

  it('shows "3 of 4 done." with the reason and "Try again" when one account fails', async () => {
    const user = userEvent.setup();
    await start('oneFails');
    await user.click(await screen.findByRole('button', { name: 'Yes, continue' }));
    await user.click(await screen.findByRole('button', { name: 'Share now' }));
    await screen.findByText('3 of 4 done.', undefined, { timeout: 3000 });
    expect(screen.getByText(/a file was in use/)).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Try again' }));
    await screen.findByText("All set. 4 accounts now share your main's setup.", undefined, { timeout: 3000 });
  });
});

describe('home', () => {
  it('fixes a game update and comes back up to date', async () => {
    const user = userEvent.setup();
    await start('patchUndid');
    await screen.findAllByText('A game update undid sharing on 1 account');
    await user.click(screen.getByRole('button', { name: 'Fix now' }));
    await user.click(await screen.findByRole('button', { name: 'Done' }, { timeout: 3000 }));
    await screen.findAllByText('All 4 accounts up to date');
  });

  it('waits for the game to close, then carries on by itself', async () => {
    const user = userEvent.setup();
    await start('gameRunning');
    await user.click(await screen.findByRole('button', { name: 'Fix now' }));
    await screen.findByText(/All set\./, undefined, { timeout: 3000 });
  });
});
