import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from './App';
import { MockBackend, type MockFailure } from './api/mock/mockBackend';
import { scenarioNames, type ScenarioName } from './api/mock/scenarios';

afterEach(cleanup);

// FLOW 2.1 banned words, plus "share" in every form: one verb, link.
const BANNED = /\b(share|shared|sharing|shares|junction|symlink|savedvariables|wtf|master|slave|sync)\b|battle\.net account/i;

async function start(name: ScenarioName, fail: MockFailure[] = [], opts: { lookOnly?: boolean } = {}) {
  const backend = new MockBackend(name, { speed: 0, fail, ...opts });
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
    await screen.findByText(/something is using its files or its folder/, undefined, { timeout: 10000 });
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

  it(`treats the look-only build's "not yet" as a quiet note on the review, never an error`, async () => {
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

const PREVIEW = 'This preview can only look. Linking arrives in the next build.';

describe('the look-only build (AppInfo.lookOnly)', () => {
  it('says so before the first choice, shows the review from the scan, and "Link now" answers with the note in place', async () => {
    const user = userEvent.setup();
    await start('firstRun', [], { lookOnly: true });
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    expect(screen.getByText(PREVIEW)).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    // An honest title: the preview can only say what would change.
    await screen.findByRole('heading', { name: "Here's what would change" });
    expect(screen.getByText(/3 accounts would be linked to WoW1/)).toBeTruthy();
    expect(screen.getAllByText(PREVIEW).length).toBe(1);
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    expect(screen.getByRole('heading', { name: "Here's what would change" })).toBeTruthy();
    expect(screen.queryByRole('heading', { name: /^Linking/ })).toBeNull();
    expect(screen.getByText(PREVIEW)).toBeTruthy();
  });

  it("answers a card's button with the note, never opening the run", async () => {
    const user = userEvent.setup();
    const { backend } = await start('patchUnlinked', [], { lookOnly: true });
    const apply = vi.spyOn(backend, 'applyPlan');
    await screen.findByText(PREVIEW);
    await user.click(screen.getByRole('button', { name: 'Fix now' }));
    expect(screen.queryByRole('heading', { name: /^Fixing/ })).toBeNull();
    expect(screen.getByText(PREVIEW)).toBeTruthy();
    expect(apply).not.toHaveBeenCalled();
  });

  it('answers Undo in History with the note, with no dialog', async () => {
    const user = userEvent.setup();
    await start('linked', [], { lookOnly: true });
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await user.click((await screen.findAllByRole('button', { name: 'Undo' }))[0]);
    await screen.findByText(PREVIEW);
    expect(screen.queryByText('Undo this change?')).toBeNull();
  });

  it('runs the real-machine scenario as the look-only build', async () => {
    const { backend } = await start('realMachine');
    expect((await backend.appInfo()).lookOnly).toBe(true);
  });
});

describe('what the core answers', () => {
  it('goes back to the review with a calm line when the plan went stale', async () => {
    const user = userEvent.setup();
    await start('planChanged');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await screen.findByText(/Something in the WoW folder changed since this was checked/, undefined, { timeout: 4000 });
    expect(screen.getByRole('heading', { name: "Here's what will change" })).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/Nothing was changed\.|stopped before finishing/);
    // The rebuilt plan runs.
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await screen.findByText("Linked. 3 accounts now use WoW1's setup.", undefined, { timeout: 10000 });
  });

  it('says another change is under way for "busy", as a refusal', async () => {
    const user = userEvent.setup();
    await start('busyRefused');
    await user.click(await screen.findByRole('button', { name: 'Fix now' }));
    await screen.findByRole('heading', { name: 'Nothing was changed.' }, { timeout: 4000 });
    expect(screen.getByText(/already making a change/)).toBeTruthy();
  });

  it('keeps "Nothing was changed." for an unknown code the core refused before starting', async () => {
    const user = userEvent.setup();
    await start('refusedUnknown');
    await user.click(await screen.findByRole('button', { name: 'Fix now' }));
    await screen.findByRole('heading', { name: 'Nothing was changed.' }, { timeout: 4000 });
    expect(screen.getByText(/couldn't start this/)).toBeTruthy();
    expect(screen.queryByText('Linkstone stopped before finishing')).toBeNull();
  });

  it('names the programs holding files, and says plainly when nothing is named', async () => {
    const user = userEvent.setup();
    await start('heldFolder');
    await user.click(await screen.findByRole('button', { name: 'Update 2 accounts' }));
    await screen.findByText(/CurseForge and WowUp have some of its files open\. Close CurseForge and WowUp/, undefined, { timeout: 10000 });
    await screen.findByText(/something is using its files or its folder/, undefined, { timeout: 10000 });
  });

  it('sends no read-only answers until one is given, then always the list', async () => {
    const user = userEvent.setup();
    const { backend } = await start('reviewNotes');
    const build = vi.spyOn(backend, 'buildPlan');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await user.click(await screen.findByRole('button', { name: 'Replace it' }));
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await waitFor(() => expect(build).toHaveBeenCalled());
    expect(build.mock.calls.at(-1)![0].skipReadOnly).toEqual([]);
  });

  it('leaves skipReadOnly out when there was nothing to answer', async () => {
    const user = userEvent.setup();
    const { backend } = await start('firstRun');
    const build = vi.spyOn(backend, 'buildPlan');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await waitFor(() => expect(build.mock.calls.some((c) => c[0].include.length > 0 && 'skipReadOnly' in c[0])).toBe(true));
    expect(build.mock.calls.at(-1)![0].skipReadOnly).toBeUndefined();
  });

  it("shows the engine's own recovery step on a look-only card", async () => {
    await start('mainFolderStep');
    await screen.findByText(/Connect drive D:, then press Check again, or pick another main/);
  });
});

describe('History', () => {
  it('says how to undo a change of main instead of offering Undo, and says what a bring-back undid', async () => {
    const user = userEvent.setup();
    await start('linked');
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await screen.findByText('To undo this, change the main back in Settings.');
    const undo = (await screen.findAllByRole('button', { name: 'Undo' }))[0];
    await user.click(undo);
    await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Undo' }));
    await user.click(await screen.findByRole('button', { name: 'Done' }, { timeout: 10000 }));
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await screen.findByText(/Undid the change of/);
  });
});

describe('round three: what the final contract adds', () => {
  it('hides "Back up everything now" while the core has not built it', async () => {
    const user = userEvent.setup();
    await start('linked');
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await screen.findByRole('heading', { name: 'History' });
    expect(screen.queryByRole('button', { name: 'Back up everything now' })).toBeNull();
    expect(screen.queryByText(/use Back up everything now/)).toBeNull();
  });

  it('says an undo from before a change of main waits for the main to change back, and offers Change main', async () => {
    const user = userEvent.setup();
    await start('undoAcrossMain');
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await user.click((await screen.findAllByRole('button', { name: 'Undo' }))[0]);
    await screen.findByText(/can be undone only after you change the main back/);
    expect(screen.queryByRole('dialog')).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Change main' }));
    await screen.findByRole('heading', { name: 'Pick a new main' });
  });

  it('says which accounts another tool had linked, what a later undo moved back, and the stored size', async () => {
    const user = userEvent.setup();
    await start('undoAcrossMain');
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await screen.findByText('WoW3 was already linked by another tool. Unlinking gives it its own copy back.');
    expect(screen.getByText(/Moved back into place by the undo of/)).toBeTruthy();
    expect(screen.queryByText(/This backup is missing/)).toBeNull();
    expect(screen.getByText(/Backups use 1.9 GB/)).toBeTruthy();
  });

  it("shows the engine's recovery step on a look-only card", async () => {
    await start('safeMode');
    await screen.findByText(/Keep the copy you want in WoW3's folder, then press Check again/);
  });

  it('shows what start-up recovery found, calmly, with the help as the next step', async () => {
    await start('recoveryAttention');
    await screen.findByText("WoW2's settings are in two places");
    expect(screen.getByText('Nothing was lost.')).toBeTruthy();
    expect(screen.getByText(/Linkstone left both where they are/)).toBeTruthy();
    expect(document.body.textContent).not.toMatch(BANNED);
  });

  it('shows what a run found on the finished screen', async () => {
    const user = userEvent.setup();
    await start('runAttention');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await screen.findByText("A copy of WoW3's keybinds file was left behind", undefined, { timeout: 10000 });
    expect(document.body.textContent).not.toMatch(BANNED);
  });

  it("stops calmly when the main's folder changes mid-run, and offers Check again", async () => {
    const user = userEvent.setup();
    await start('mainFolderChanged');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await screen.findByRole('heading', { name: "Stopped: your main's settings changed" }, { timeout: 10000 });
    expect(screen.getByText(/WoW3 was put back as it was, and the other accounts weren't touched/)).toBeTruthy();
    expect(screen.getAllByText('Not started').length).toBeGreaterThan(0);
    expect(screen.queryByText('Nothing was changed.')).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Check again' }));
    await screen.findByRole('heading', { name: "Here's what will change" });
  });

  it('puts each plan note on one short line, amber only for a second main, and never a raw name', async () => {
    const user = userEvent.setup();
    await start('reviewMoreNotes');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await screen.findByText("2 other accounts use WoW2's settings now, as if it were a main. They will use your main's instead.");
    expect(screen.getByText("A game update emptied this account's settings. Linking it again.")).toBeTruthy();
    expect(screen.getByText('2 links inside its settings folder are kept as they are.')).toBeTruthy();
    expect(screen.getByText(/Left out: its folder treats capital letters as different/)).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/somethingNewer/);
  });
});
