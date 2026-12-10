import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from './App';
import { MockBackend, type MockFailure } from './api/mock/mockBackend';
import { scenarioNames, type ScenarioName } from './api/mock/scenarios';
import { t } from './text/en';
import { readOnlyChoices } from './logic/readOnlyChoices';
import { COPY_SETTLE_MS } from './screens/CopyPage';

afterEach(cleanup);

// FLOW 2.1 banned words, plus "share" in every form: one verb, link.
const BANNED = /\b(share|shared|sharing|shares|junction|symlink|savedvariables|wtf|master|slave|sync)\b|battle\.net account/i;

const ACCOUNTS = 'Choose accounts to link';
const COPY = 'Choose what to copy';
/** The link flow's stages, in order. */
const stageItems = () => within(screen.getByRole('list', { name: 'Steps' })).getAllByRole('listitem');
/** A stage's name as on screen (its number or tick, and the words read out for a finished one, aside). */
const stageName = (li: Element) => li.querySelector('[data-stage-name]')?.textContent;
/** The link flow's stage marked as the current one. */
const stage = () => {
  const li = screen.getByRole('list', { name: 'Steps' }).querySelector('[aria-current="step"]');
  return li ? stageName(li) : undefined;
};
/** From "Choose accounts to link" on to "Choose what to copy". */
async function toCopy(user: ReturnType<typeof userEvent.setup>) {
  await screen.findByRole('heading', { name: ACCOUNTS });
  await user.click(screen.getByRole('button', { name: 'Continue' }));
  await screen.findByRole('heading', { name: COPY });
  // "Link now" works once the page has been on screen a moment (a press meant for the page before never runs it).
  await new Promise((r) => setTimeout(r, COPY_SETTLE_MS + 50));
}
/** The row of one thing on "Choose what to copy". */
const thingRow = (name: string) => screen.getByRole('switch', { name: new RegExp(`^${name}`) }).closest('li') as HTMLElement;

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
    // One decision per page: the stages in order, the current one marked.
    expect(stageItems().map(stageName)).toEqual(['Main', 'Accounts', 'What to copy']);
    expect(stage()).toBe('Main');
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    expect(stage()).toBe('Accounts');
    expect(screen.getByText('3 accounts will be linked to WoW1.')).toBeTruthy();
    expect(screen.getByText('Not linking (1)')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByRole('heading', { name: COPY });
    expect(stage()).toBe('What to copy');
    // How many, and no more: what is copied is the switches.
    expect(screen.getAllByText('3 accounts will be linked to WoW1.').length).toBeGreaterThan(0);
    screen.getByText('Kept for next time. Also in Settings.');
    // Back goes to the page before.
    await user.click(screen.getByRole('button', { name: 'Back' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    await toCopy(user);
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await screen.findByText("Linked. 3 accounts now use WoW1's setup.", undefined, { timeout: 10000 });
    expect(screen.getAllByText('Linked').length).toBe(3);
    expect(screen.getByText('Log in on each account once, then log out normally, so the game keeps the new keybinds and macros.')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Next: Forever' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy();
  });

  it('shows the stages as a progress bar in the footer, above the buttons, still while the pages change', async () => {
    const user = userEvent.setup();
    await start('firstRun');
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    const list = screen.getByRole('list', { name: 'Steps' });
    const states = () => stageItems().map((li) => li.getAttribute('data-stage'));
    // In the footer bar, before its buttons; not in the page that slides.
    const bar = list.closest('footer') as HTMLElement;
    expect(bar).toBeTruthy();
    expect(list.closest('[data-scroll-body]')).toBeNull();
    expect(list.compareDocumentPosition(within(bar).getByRole('button', { name: 'Continue' })) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    // Not a control: nothing in it can be pressed or focused.
    expect(list.querySelectorAll('button, a, input, [tabindex]').length).toBe(0);
    expect(states()).toEqual(['current', 'later', 'later']);
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    // The same list, not a new one: it stands still while the page changes.
    expect(screen.getByRole('list', { name: 'Steps' })).toBe(list);
    expect(states()).toEqual(['done', 'current', 'later']);
    const [main, accounts, copy] = stageItems();
    // A finished stage is read out as finished; its tick is only decoration.
    expect(main.textContent).toContain(`Main${t.stageDone}`);
    expect(main.getAttribute('aria-current')).toBeNull();
    expect(main.querySelector('svg')?.getAttribute('aria-hidden')).toBe('true');
    // The current stage is marked; its number (the stage's own) is seen, not read out.
    expect(accounts.getAttribute('aria-current')).toBe('step');
    expect(accounts.textContent).not.toContain(t.stageDone);
    expect(accounts.querySelector('[aria-hidden="true"]')?.textContent).toBe('2');
    expect(copy.getAttribute('aria-current')).toBeNull();
    expect(copy.querySelector('[aria-hidden="true"]')?.textContent).toBe('3');
    await toCopy(user);
    expect(states()).toEqual(['done', 'done', 'current']);
    // The working screen never had the stages.
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await screen.findByText("Linked. 3 accounts now use WoW1's setup.", undefined, { timeout: 10000 });
    expect(screen.queryByRole('list', { name: 'Steps' })).toBeNull();
  });

  it('shows no stages on Home', async () => {
    await start('linked');
    await screen.findAllByRole('heading', { name: 'Retail' });
    expect(screen.queryByRole('list', { name: 'Steps' })).toBeNull();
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
    await screen.findByRole('heading', { name: ACCOUNTS });
    await user.keyboard('{Escape}');
    await screen.findByRole('heading', { name: 'Which account is your main?' });
  });

  it('shows "3 of 4 linked." with the reason, then "Try again" finishes the fourth', async () => {
    const user = userEvent.setup();
    await start('oneFails');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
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
    await screen.findAllByText('4 accounts linked to WoW1');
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
    await toCopy(user);
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await screen.findByText('This copy of Linkstone can only look. It changes nothing.', undefined, { timeout: 4000 });
    expect(screen.getByRole('heading', { name: COPY })).toBeTruthy();
    // The pick is kept.
    expect(screen.getByText(/linked to WoW2\./)).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/Nothing was changed|stopped before finishing|went wrong/);
  });

  it('shows "not yet" from Home as a quiet banner', async () => {
    const user = userEvent.setup();
    await start('patchUnlinked', [{ command: 'applyPlan', code: 'notAvailableYet' }]);
    await user.click(await screen.findByRole('button', { name: 'Fix now' }));
    await screen.findByText('This copy of Linkstone can only look. It changes nothing.', undefined, { timeout: 4000 });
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
    await user.click(await screen.findByRole('switch', { name: /Include old accounts/ }));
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

const PREVIEW = 'This copy of Linkstone can only look. It changes nothing.';

describe('the look-only build (AppInfo.lookOnly)', () => {
  it('says so before the first choice, and shows the review from the scan with no Link button to press', async () => {
    const user = userEvent.setup();
    await start('firstRun', [], { lookOnly: true });
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    expect(screen.getByText(PREVIEW)).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    // Honest words: the preview can only say what would change.
    await screen.findByRole('heading', { name: ACCOUNTS });
    expect(screen.getByText('3 accounts would be linked to WoW1.')).toBeTruthy();
    await toCopy(user);
    expect(screen.getByText(/3 accounts would be linked to WoW1/)).toBeTruthy();
    expect(screen.getAllByText(PREVIEW).length).toBe(1);
    expect(screen.queryByRole('button', { name: 'Link now' })).toBeNull();
    expect(screen.queryByRole('heading', { name: /^Linking/ })).toBeNull();
    expect(screen.getByText(PREVIEW)).toBeTruthy();
  });

  it("offers no change button on the card, only the note that says why", async () => {
    const { backend } = await start('patchUnlinked', [], { lookOnly: true });
    const apply = vi.spyOn(backend, 'applyPlan');
    await screen.findByText(PREVIEW);
    // No pressable change in the look-only build: the button is absent and the note says why.
    expect(screen.queryByRole('button', { name: 'Fix now' })).toBeNull();
    expect(screen.queryByRole('heading', { name: /^Fixing/ })).toBeNull();
    expect(screen.getByText(PREVIEW)).toBeTruthy();
    expect(apply).not.toHaveBeenCalled();
  });

  it('offers no Undo in History, where nothing can be brought back', async () => {
    const user = userEvent.setup();
    await start('linked', [], { lookOnly: true });
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await screen.findAllByText(/Linked 4 accounts/);
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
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
    await toCopy(user);
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await screen.findByText(/Something in the WoW folder changed since this was checked/, undefined, { timeout: 4000 });
    expect(screen.getByRole('heading', { name: COPY })).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/Nothing was changed\.|stopped before finishing/);
    // Focus is on what changed, and a press already on its way does nothing: never re-sent on its own.
    expect(document.activeElement?.textContent).toMatch(/Something in the WoW folder changed/);
    const button = screen.getByRole('button', { name: 'Link now' });
    expect(button.getAttribute('aria-disabled')).toBe('true');
    await user.click(button);
    expect(screen.getByRole('heading', { name: COPY })).toBeTruthy();
    // Then a fresh, deliberate press runs the rebuilt plan.
    await waitFor(() => expect(screen.getByRole('button', { name: 'Link now' }).getAttribute('aria-disabled')).not.toBe('true'), { timeout: 3000 });
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await screen.findByText("Linked. 3 accounts now use WoW1's setup.", undefined, { timeout: 10000 });
  });

  it('opens the review when the one-press Update meets a changed plan, never retrying', async () => {
    const user = userEvent.setup();
    const { backend } = await start('planChangedUpdate');
    const apply = vi.spyOn(backend, 'applyPlan');
    await user.click(await screen.findByRole('button', { name: /^Update/ }));
    await screen.findByRole('heading', { name: COPY }, { timeout: 6000 });
    await screen.findByText(/Something in the WoW folder changed since this was checked/);
    expect(apply).toHaveBeenCalledTimes(1);
    // Every account here is already linked, so the review's button says Update.
    expect(screen.getByRole('button', { name: /^Update \d accounts$/ }).getAttribute('aria-disabled')).toBe('true');
  });

  it('refuses answers that name something else (the mock, like the core)', async () => {
    const backend = new MockBackend('undoThreeQuestions', { speed: 0 });
    const entry = (await backend.history({})).entries.find((e) => e.backup.kind === 'partial')!;
    // The wrong counts, and a yes for an account that was not asked about.
    await expect(
      backend.undo({ historyId: entry.id, acceptPartial: { have: 2, total: 5 }, acceptChangedLinks: ['314159265#2', '314159265#4'] }, () => {}),
    ).rejects.toMatchObject({ code: 'questionsUnanswered', questions: [{ kind: 'backupPartial', have: 3, total: 5 }] });
    const shared = new MockBackend('sharedByAnotherTool', { speed: 0 });
    const link = { addonSettings: true, keybinds: true, macros: true, hudLayout: true, camera: false, nameplates: false, chatOptions: false, gameplayOptions: false };
    const wrong = await shared.buildPlan({ versionId: 'wow', kind: 'link', include: ['314159265#3'], link, main: '314159265#2', replaceShared: '314159265#3' });
    expect(wrong.questions.map((q) => q.kind)).toContain('othersUseAnotherMain');
    const right = await shared.buildPlan({ versionId: 'wow', kind: 'link', include: ['314159265#3'], link, main: '314159265#2', replaceShared: '314159265#1' });
    expect(right.questions.map((q) => q.kind)).not.toContain('othersUseAnotherMain');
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

  it('leaves read-only files alone unless "Replace anyway" is pressed, never blocking Link now', async () => {
    readOnlyChoices.clear();
    const user = userEvent.setup();
    const { backend } = await start('reviewNotes');
    const build = vi.spyOn(backend, 'buildPlan');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    // Nothing about a copied thing on the accounts page.
    await screen.findByRole('heading', { name: ACCOUNTS });
    expect(screen.queryByText(/read-only/)).toBeNull();
    await toCopy(user);
    // Under the thing it is about, naming the account.
    const line = within(thingRow('Keybinds')).getByText("WoW5's keybinds are read-only and will be left alone.");
    // Not a question: Link now is available.
    expect(screen.getByRole('button', { name: 'Link now' }).getAttribute('aria-disabled')).not.toBe('true');
    await user.click(within(line).getByRole('button', { name: 'Replace anyway' }));
    // The plan is rebuilt with it listed, and the line says what will happen, with the way back.
    await within(thingRow('Keybinds')).findByText("WoW5's keybinds will be replaced, though they are read-only.");
    expect(build.mock.calls.at(-1)![0].replaceReadOnly).toEqual([{ accountId: '314159265#5', thing: 'keybinds' }]);
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await waitFor(() => expect(build.mock.calls.at(-1)![0].replaceReadOnly).toHaveLength(1));
  });

  it('sends no replaceReadOnly when nothing was agreed, so every read-only file is left alone', async () => {
    readOnlyChoices.clear();
    const user = userEvent.setup();
    const { backend } = await start('reviewNotes');
    const build = vi.spyOn(backend, 'buildPlan');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await waitFor(() => expect(build.mock.calls.some((c) => c[0].include.length > 0)).toBe(true));
    expect(build.mock.calls.at(-1)![0].replaceReadOnly).toBeUndefined();
  });

  it('keeps the choice for the session: the review opened again does not ask twice', async () => {
    readOnlyChoices.clear();
    readOnlyChoices.set('wow', [{ accountId: '314159265#5', thing: 'keybinds' }]);
    const user = userEvent.setup();
    await start('reviewNotes');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    await screen.findByText(/will be replaced, though/);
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
    await screen.findByText("To undo this, change the main back on the version's page.");
    const undo = (await screen.findAllByRole('button', { name: 'Undo' }))[0];
    await user.click(undo);
    await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Undo' }));
    await user.click(await screen.findByRole('button', { name: 'Done' }, { timeout: 10000 }));
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await screen.findByText(/Undid the change of/);
  });
});

describe('round three: what the final contract adds', () => {
  it("says an entry made under another main is undone once the main is changed back, with Change main", async () => {
    const user = userEvent.setup();
    await start('undoAcrossMain');
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await screen.findByText('This was made when WoW4 was your main. Change the main back to WoW4 to undo it.');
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
    await toCopy(user);
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await screen.findByText("A copy of WoW3's keybinds file was left behind", undefined, { timeout: 10000 });
    expect(document.body.textContent).not.toMatch(BANNED);
  });

  it("stops calmly when the main's folder changes mid-run, and offers Check again", async () => {
    const user = userEvent.setup();
    await start('mainFolderChanged');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await screen.findByRole('heading', { name: "Stopped: your main's settings changed" }, { timeout: 10000 });
    expect(screen.getByText(/WoW3 was put back as it was, and the other accounts weren't touched/)).toBeTruthy();
    expect(screen.getAllByText('Not started').length).toBeGreaterThan(0);
    expect(screen.queryByText('Nothing was changed.')).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Check again' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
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

/** "Unlink one account" in the version page's Unlink section, then that account (POLISH 8.1). */
async function openUnlink(user: ReturnType<typeof userEvent.setup>, name: string) {
  await user.click(await screen.findByRole('button', { name: /^Unlink one account/ }));
  const pick = await screen.findByRole('dialog');
  await user.click(within(pick).getByRole('radio', { name }));
  await user.click(within(pick).getByRole('button', { name: 'Continue' }));
}

describe('unlinking, with the version', () => {
  it('unlinks one account keeping a copy, says where to undo, and leaves it Not linked without asking to link it again', async () => {
    const user = userEvent.setup();
    await start('linked');
    await openUnlink(user, 'WoW2');
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByRole('heading', { name: 'Unlink WoW2?' })).toBeTruthy();
    expect(within(dialog).getByRole('radio', { name: /Keep a copy of what it uses now/ }).getAttribute('aria-checked')).toBe('true');
    expect(within(dialog).getByRole('radio', { name: /Put back what it had before linking/ })).toBeTruthy();
    expect(within(dialog).getByText("Your main isn't changed. This is backed up too, so you can undo it from History.")).toBeTruthy();
    await user.click(within(dialog).getByRole('button', { name: 'Unlink' }));
    await screen.findByText('Unlinked WoW2. It keeps its own copy now.', undefined, { timeout: 10000 });
    expect(screen.getByText('You can undo this from History.')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Done' }));
    await screen.findByText('3 accounts linked to WoW1');
    expect(screen.queryByRole('button', { name: /^Link 1 account/ })).toBeNull();
  });

  it('puts back what it had before linking, through the undo review', async () => {
    const user = userEvent.setup();
    await start('linked');
    await openUnlink(user, 'WoW3');
    let dialog = await screen.findByRole('dialog');
    await user.click(within(dialog).getByRole('radio', { name: /Put back what it had before linking/ }));
    await user.click(within(dialog).getByRole('button', { name: 'Unlink' }));
    dialog = await screen.findByRole('dialog');
    await within(dialog).findByText(/WoW3 goes back to what it had before/);
    await user.click(within(dialog).getByRole('button', { name: 'Unlink' }));
    await screen.findByText(/^WoW3 has what it had before /, undefined, { timeout: 10000 });
  });

  it('offers only a copy for an account another tool had linked, and says why', async () => {
    const user = userEvent.setup();
    await start('unlinkAdopted');
    await openUnlink(user, 'WoW3');
    const dialog = await screen.findByRole('dialog');
    await within(dialog).findByText('It was already linked when Linkstone first saw it, so there is no older copy to put back.');
    expect(within(dialog).queryByRole('radio')).toBeNull();
  });

  it('unlinks every account from the bottom of the version page, pointing to History for old settings', async () => {
    const user = userEvent.setup();
    await start('linked');
    await user.click(await screen.findByRole('button', { name: /^Unlink all accounts/ }));
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByText("To put one account's old settings back instead, use History.")).toBeTruthy();
    await user.click(within(dialog).getByRole('button', { name: 'Unlink all' }));
    await screen.findByText('Unlinked 4 accounts. Each keeps its own copy now.', undefined, { timeout: 15000 });
  });

  it(`offers "Unlink WoW2" in a linked account's Details, and the row stays Linked until it runs`, async () => {
    const user = userEvent.setup();
    await start('linked');
    await user.click(await screen.findByRole('button', { name: /^WoW2/ }));
    await user.click(await screen.findByRole('button', { name: 'Unlink WoW2' }));
    await screen.findByRole('heading', { name: 'Unlink WoW2?' });
    expect(screen.getAllByText('Linked').length).toBeGreaterThan(0);
  });

  it('keeps an unlink to one account in its space check', async () => {
    const user = userEvent.setup();
    await start('unlinkNoSpace');
    await openUnlink(user, 'WoW2');
    const dialog = await screen.findByRole('dialog');
    await within(dialog).findByText(/Keeping a copy needs 480 MB free on drive C:/);
    expect(within(dialog).getByRole('button', { name: 'Unlink' }).hasAttribute('disabled')).toBe(true);
  });
});

describe('one combined History', () => {
  it('lists every version, grouped by day, with each line carrying its version and its own names', async () => {
    const user = userEvent.setup();
    await start('historyThree');
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await screen.findByRole('radio', { name: 'All' });
    for (const v of ['Retail', 'Forever', 'Classic Era']) expect(screen.getByRole('radio', { name: v })).toBeTruthy();
    // The mock dates its newest entries three hours back, which is yesterday until 3 in the morning.
    expect(screen.getByRole('heading', { name: new Date().getHours() < 3 ? 'Yesterday' : 'Today' })).toBeTruthy();
    expect(screen.getByText(/Healer and WoW3/)).toBeTruthy();
    expect(screen.getByText("This version isn't installed any more, so its backups went with its game folder.")).toBeTruthy();
    // Never a folder number, even for a version that is gone.
    expect(document.body.textContent).not.toMatch(/314159265/);
    expect(screen.getByText(/Retail .* · Forever .* · Classic Era/)).toBeTruthy();
    await user.click(screen.getByRole('radio', { name: 'Forever' }));
    expect(screen.queryByText(/Updated keybinds/)).toBeNull();
    expect(screen.getByText(/Healer and WoW3/)).toBeTruthy();
  });

  it('opens from a version page with that version chosen', async () => {
    const user = userEvent.setup();
    await start('historyThree');
    await user.click(await screen.findByRole('button', { name: 'History for Retail' }));
    const chip = await screen.findByRole('radio', { name: 'Retail' });
    expect(chip.getAttribute('aria-checked')).toBe('true');
    expect(screen.queryByText(/Healer/)).toBeNull();
  });

  it('shows no filter row when only one version has entries', async () => {
    const user = userEvent.setup();
    await start('undoAcrossMain');
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await screen.findByRole('heading', { name: 'History' });
    expect(screen.queryByRole('radio', { name: 'All' })).toBeNull();
  });
});

describe('the independent review: fixes', () => {
  it('sends "Link it" through the review screen', async () => {
    const user = userEvent.setup();
    await start('newAccount');
    await user.click(await screen.findByRole('button', { name: 'Link it' }));
    // Its version has a main: the flow opens at the accounts.
    await screen.findByRole('heading', { name: ACCOUNTS });
    expect(stage()).toBe('Accounts');
    // Leaving a screen opened from Home is "Back", on the pick and the review alike.
    expect(screen.getByRole('button', { name: 'Back' })).toBeTruthy();
  });

  it('says what one press of Update will do, and that it is backed up', async () => {
    await start('mainChanged');
    await screen.findByText(/^Copies your main's .* to \d accounts\. Backed up first\.$/);
  });

  it('offers "See what will change" on the found-linked note', async () => {
    const user = userEvent.setup();
    await start('foundLinked');
    await screen.findByText("Linkstone found these accounts already linked. It can also bring their keybinds, macros and HUD layout into line with your main's.");
    await user.click(await screen.findByRole('button', { name: 'See what will change' }));
    await screen.findByRole('heading', { name: COPY });
    await user.click(screen.getByRole('button', { name: 'Back' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    // And from the accounts, Back leaves for Home.
    await user.click(screen.getByRole('button', { name: 'Back' }));
    await screen.findByRole('button', { name: 'See what will change' });
  });

  it('says "Couldn\'t copy" when the report is empty', async () => {
    const user = userEvent.setup();
    const { backend } = await start('linked');
    vi.spyOn(backend, 'copyReport').mockResolvedValue('');
    await user.click(await screen.findByRole('button', { name: 'Settings' }));
    await user.click(await screen.findByRole('button', { name: 'Copy report' }));
    await screen.findByText("Couldn't copy");
  });

  it('never offers the update notice, and keeps the copy switches out of the version card', async () => {
    const user = userEvent.setup();
    await start('linked');
    await user.click(await screen.findByRole('button', { name: 'Settings' }));
    await screen.findByText('What Linkstone copies');
    // COPY-OPTIONS 6: the three files on, the four game options off, one per row.
    for (const name of ['Keybinds', 'Macros', 'HUD layout']) expect(screen.getByRole('switch', { name: new RegExp(`^${name}`) }).getAttribute('aria-checked')).toBe('true');
    for (const name of ['Camera', 'Nameplates', 'Chat options', 'Gameplay options']) expect(screen.getByRole('switch', { name: new RegExp(`^${name}`) }).getAttribute('aria-checked')).toBe('false');
    expect(screen.queryByText('Chat windows')).toBeNull();
    expect(screen.queryByText(/Tell me if a game update breaks a link/)).toBeNull();
    expect(screen.queryByText('Unlink all accounts')).toBeNull();
  });
});

describe('copy switches and a main that looks reset (COPY-OPTIONS 6)', () => {
  it('asks before the one-press Update copies macros that look reset, safe choice first, and sends the answer', async () => {
    const user = userEvent.setup();
    await start('mainLooksReset');
    await user.click(await screen.findByRole('button', { name: /^Update/ }));
    const dialog = await screen.findByRole('dialog');
    within(dialog).getByText("Your main's macros look reset (53 before, none now). Copy them to your other accounts anyway?");
    const buttons = within(dialog).getAllByRole('button');
    expect(buttons.map((b) => b.textContent)).toEqual(['Copy anyway', 'Skip macros this time']);
    // The safe answer is the main button, and the default.
    expect(buttons[1].className).toContain('bg-accent');
    expect(buttons[1].hasAttribute('autofocus') || document.activeElement === buttons[1]).toBe(true);
    await user.click(within(dialog).getByRole('button', { name: 'Skip macros this time' }));
    await screen.findByRole('heading', { name: /^Updat/ });
  });

  it('shows at most a count of changed game options in the review row', async () => {
    const user = userEvent.setup();
    await start('firstRun');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    await user.click(screen.getByRole('switch', { name: /^Camera/ }));
    // Under Camera's row, a count for each account, never a settings browser.
    await within(thingRow('Camera')).findByText(/^\d+ settings? changes? on WoW\d/);
  });
});

describe('"Choose what to copy": its own page, one set of choices with Settings', () => {
  async function copyPage(name: ScenarioName = 'firstRun') {
    const user = userEvent.setup();
    const r = await start(name);
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    return { user, ...r };
  }
  const checked = (name: string) => screen.getByRole('switch', { name: new RegExp(`^${name}`) }).getAttribute('aria-checked');
  const FILES = ['Keybinds', 'Macros', 'HUD layout'];
  const OPTIONS = ['Camera', 'Nameplates', 'Chat options', 'Gameplay options'];

  it("shows Settings' rows, says addon settings are always linked, and has no switch for them", async () => {
    await copyPage();
    screen.getByText('Addon settings are always linked. These are copied from your main as well.');
    for (const name of FILES) expect(checked(name)).toBe('true');
    for (const name of OPTIONS) expect(checked(name)).toBe('false');
    expect(screen.queryByRole('switch', { name: /^Addon settings/ })).toBeNull();
    screen.getByText('Game options');
  });

  it('"Select all" turns every switch on and becomes "Clear all", which never touches addon settings', async () => {
    const { user, backend } = await copyPage();
    // For the whole page, and says what it acts on.
    await user.click(screen.getByRole('button', { name: 'Select all 7' }));
    await waitFor(() => expect(checked('Gameplay options')).toBe('true'));
    for (const name of [...FILES, ...OPTIONS]) expect(checked(name)).toBe('true');
    await user.click(screen.getByRole('button', { name: 'Clear all 7' }));
    await waitFor(() => expect(checked('Keybinds')).toBe('false'));
    for (const name of [...FILES, ...OPTIONS]) expect(checked(name)).toBe('false');
    expect((await backend.getSettings()).link).toMatchObject({ addonSettings: true, keybinds: false, camera: false });
    screen.getByRole('button', { name: 'Select all 7' });
  });

  it('writes the saved setting, so Settings shows exactly what was chosen, and the plan request follows', async () => {
    const { user, backend } = await copyPage();
    const build = vi.spyOn(backend, 'buildPlan');
    await user.click(screen.getByRole('switch', { name: /^Macros/ }));
    await user.click(screen.getByRole('switch', { name: /^Camera/ }));
    await waitFor(() => expect(checked('Camera')).toBe('true'));
    expect((await backend.getSettings()).link).toMatchObject({ macros: false, camera: true, keybinds: true });
    // The plan is built again for what is switched on now, before Link now can run it.
    await waitFor(() => expect(build.mock.calls.at(-1)![0].link).toMatchObject({ macros: false, camera: true }));
    await waitFor(() => expect(screen.getByRole('button', { name: 'Link now' }).getAttribute('aria-disabled')).not.toBe('true'));
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await waitFor(() => expect(build.mock.calls.some((c) => c[0].include.length > 0 && c[0].include.length < 4)).toBe(true));
    expect(build.mock.calls.at(-1)![0].link).toMatchObject({ macros: false, camera: true, keybinds: true });
    cleanup();
    // Settings is the same set of choices.
    const again = userEvent.setup();
    const backend2 = new MockBackend('firstRun', { speed: 0 });
    await backend2.setSettings({ ...(await backend2.getSettings()), link: (await backend.getSettings()).link });
    render(<App backend={backend2} now={() => new Date()} />);
    await again.click(await screen.findByRole('button', { name: 'Do this later' }));
    await again.click(await screen.findByRole('button', { name: 'Settings' }));
    await screen.findByText('What Linkstone copies');
    expect(checked('Macros')).toBe('false');
    expect(checked('Camera')).toBe('true');
  });

  it('says so in plain words when the choice cannot be saved, as Settings does', async () => {
    const user = userEvent.setup();
    await start('firstRun', [{ command: 'setSettings', code: 'unknown' }]);
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    await user.click(screen.getByRole('switch', { name: /^Camera/ }));
    await screen.findByText("Linkstone couldn't save that. Try again, or copy the report.");
    expect(checked('Camera')).toBe('false');
  });

  it('never lets Link now run against a plan the page has not shown yet', async () => {
    const { user, backend } = await copyPage();
    const real = backend.buildPlan.bind(backend);
    const apply = vi.spyOn(backend, 'applyPlan');
    let release: () => void = () => undefined;
    const held = new Promise<void>((r) => (release = r));
    vi.spyOn(backend, 'buildPlan').mockImplementation(async (req) => {
      await held;
      return real(req);
    });
    await user.click(screen.getByRole('switch', { name: /^Camera/ }));
    await waitFor(() => expect(checked('Camera')).toBe('true'));
    // The plan for the new switches is still being built: the button is there, and does nothing.
    const button = screen.getByRole('button', { name: 'Link now' });
    expect(button.getAttribute('aria-disabled')).toBe('true');
    await user.click(button);
    expect(apply).not.toHaveBeenCalled();
    expect(screen.getByRole('heading', { name: COPY })).toBeTruthy();
    release();
    await waitFor(() => expect(screen.getByRole('button', { name: 'Link now' }).getAttribute('aria-disabled')).not.toBe('true'));
  });

  it('keeps the accounts switched off on the accounts page off when the switches change', async () => {
    const user = userEvent.setup();
    const { backend } = await start('firstRun');
    const build = vi.spyOn(backend, 'buildPlan');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    await user.click(screen.getByRole('switch', { name: 'Link WoW3' }));
    await toCopy(user);
    screen.getByText(/^2 accounts will be linked to WoW1/);
    await user.click(screen.getByRole('switch', { name: /^Camera/ }));
    await waitFor(() => expect(build.mock.calls.at(-1)![0].link.camera).toBe(true));
    await waitFor(() => expect(screen.getByRole('button', { name: 'Link now' }).getAttribute('aria-disabled')).not.toBe('true'));
    screen.getByText(/^2 accounts will be linked to WoW1/);
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await waitFor(() => expect(build.mock.calls.at(-1)![0].include).toEqual(['314159265#2', '314159265#4']));
  });
});

describe('last batch: order, first copy, unlinked by choice', () => {
  it('lists the combined History newest first across versions', async () => {
    const backend = new MockBackend('linked', { speed: 0 });
    const r = await backend.history({});
    const times = r.entries.map((e) => e.when);
    expect([...times].sort().reverse()).toEqual(times);
    expect(new Set(r.entries.map((e) => e.versionId)).size).toBeGreaterThan(1);
  });

  it('names the same thing on the card and in the reset question', async () => {
    const user = userEvent.setup();
    await start('mainLooksReset');
    await screen.findByText("Your main's macros changed");
    await user.click(screen.getByRole('button', { name: /^Update/ }));
    await within(await screen.findByRole('dialog')).findByText(/Your main's macros look reset/);
  });

  it('asks plainly on a first copy when the main has far fewer, without "reset" or "before"', async () => {
    const user = userEvent.setup();
    await start('firstCopyFewer');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    // Unanswered, it is said quietly under keybinds, naming the account.
    within(thingRow('Keybinds')).getByText('Keybinds not copied to WoW3: your main has far fewer.');
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    const dialog = await screen.findByRole('dialog');
    const text = within(dialog).getByText(/^Your main has 2 keybinds; WoW3 has 200\. Copy your main's keybinds to it anyway\?$/);
    expect(text.textContent).not.toMatch(/reset|before/);
    expect(within(dialog).getAllByRole('button').map((b) => b.textContent)).toEqual(['Copy anyway', 'Skip keybinds this time']);
    await user.click(within(dialog).getByRole('button', { name: 'Skip keybinds this time' }));
    await screen.findByText(/^Linked\./, undefined, { timeout: 10000 });
  });

  it('says a main with none has no saved settings for a settings group', () => {
    expect(t.firstCopy('camera', 0, 'WoW3', 14)).toBe("Your main has no saved camera settings; WoW3 has 14. Copy your main's camera to it anyway?");
    expect(t.firstCopy('nameplates', 1, 'WoW3', 18)).toBe("Your main has 1 nameplate setting; WoW3 has 18. Copy your main's nameplates to it anyway?");
  });

  it('never nudges to link an account the user unlinked, whatever its preferences say', async () => {
    await start('unlinkedByChoice');
    await screen.findByText(/linked to WoW1/);
    expect(screen.queryByText(/New, not linked yet/)).toBeNull();
    expect(screen.queryByRole('button', { name: /^Link (it|1 account)/ })).toBeNull();
  });

  it('says quietly in the finished notes when an old link inside a settings folder was not put back', async () => {
    const user = userEvent.setup();
    await start('linkNotRecreated');
    await user.click(await screen.findByRole('button', { name: /^Link/ }));
    await toCopy(user);
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await user.click(await screen.findByRole('button', { name: /left alone|left as/i }, { timeout: 10000 }));
    await screen.findByText("An old link in WoW3's settings folder led nowhere, so it wasn't put back.");
  });

  it("takes the footer note to the unanswered question and its first answer", async () => {
    const user = userEvent.setup();
    await start('sharedByAnotherTool');
    await user.click(await screen.findByRole('radio', { name: 'WoW2' }));
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await user.click(await screen.findByRole('button', { name: 'Choose which account is the main first.' }));
    expect(document.activeElement?.textContent).toBe('Keep WoW1 as the main');
  });
});

describe('an undo with several questions asks them one after another', () => {
  const buttons = (d: HTMLElement) => within(d).getAllByRole('button').map((b) => b.textContent);
  async function openUndo(name: ScenarioName) {
    const user = userEvent.setup();
    const { backend } = await start(name);
    const undo = vi.spyOn(backend, 'undo');
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await user.click((await screen.findAllByRole('button', { name: 'Undo' }))[0]);
    return { user, undo, dialog: await screen.findByRole('dialog') };
  }

  it('two questions: each account in turn, Back to the first, answers carried, then runs', async () => {
    const { user, undo, dialog } = await openUndo('undoTwoQuestions');
    await within(dialog).findByText('Question 1 of 2');
    within(dialog).getByText(/WoW2's settings folder is missing or damaged/);
    expect(buttons(dialog)).toEqual(['Cancel', 'Undo anyway', 'Leave WoW2 as it is']);
    await user.click(within(dialog).getByRole('button', { name: 'Undo anyway' }));
    await within(dialog).findByText('Question 2 of 2');
    within(dialog).getByText(/would now lead into the game folder/);
    expect(buttons(dialog)).toEqual(['Back', 'Undo anyway', 'Leave WoW4 as it is']);
    await user.click(within(dialog).getByRole('button', { name: 'Back' }));
    await within(dialog).findByText('Question 1 of 2');
    await user.click(within(dialog).getByRole('button', { name: 'Undo anyway' }));
    // The safe answer for WoW4: it is left out, WoW2's "Undo anyway" is carried.
    await user.click(await within(dialog).findByRole('button', { name: 'Leave WoW4 as it is' }));
    await waitFor(() => expect(undo).toHaveBeenCalled());
    // Answers name what they answer: the account said yes for.
    expect(undo.mock.calls[0][0]).toMatchObject({ accounts: ['314159265#2', '314159265#3', '314159265#5'], acceptChangedLinks: ['314159265#2'] });
    expect(undo.mock.calls[0][0].acceptPartial).toBeUndefined();
  });

  it('three questions: the partly missing backup first, then each account', async () => {
    const { user, undo, dialog } = await openUndo('undoThreeQuestions');
    await within(dialog).findByText('Question 1 of 3');
    within(dialog).getByText("3 of 5 files are still in the backup. Bring back what's there?");
    await user.click(within(dialog).getByRole('button', { name: "Bring back what's there" }));
    await within(dialog).findByText('Question 2 of 3');
    await user.click(within(dialog).getByRole('button', { name: 'Leave WoW2 as it is' }));
    await within(dialog).findByText('Question 3 of 3');
    await user.click(within(dialog).getByRole('button', { name: 'Leave WoW4 as it is' }));
    await waitFor(() => expect(undo).toHaveBeenCalled());
    // The counts the question showed.
    expect(undo.mock.calls[0][0]).toMatchObject({ accounts: ['314159265#3', '314159265#5'], acceptPartial: [{ have: 3, total: 5 }] });
    expect(undo.mock.calls[0][0].acceptChangedLinks).toBeUndefined();
  });

  it('asks one partial-backup question per count and sends every count said yes to', async () => {
    const { user, undo, dialog } = await openUndo('undoTwoPartials');
    await within(dialog).findByText("3 of 5 files are still in the backup. Bring back what's there?");
    await user.click(within(dialog).getByRole('button', { name: "Bring back what's there" }));
    await within(dialog).findByText("7 of 9 files are still in the backup. Bring back what's there?");
    await user.click(within(dialog).getByRole('button', { name: "Bring back what's there" }));
    await waitFor(() => expect(undo).toHaveBeenCalled());
    expect(undo.mock.calls[0][0].acceptPartial).toEqual([{ have: 3, total: 5 }, { have: 7, total: 9 }]);
  });

  it('refuses an old or expired plan id as changed, carrying the rebuilt plan (the mock, like the core)', async () => {
    const backend = new MockBackend('linked', { speed: 0 });
    const link = { addonSettings: true, keybinds: true, macros: true, hudLayout: true, camera: false, nameplates: false, chatOptions: false, gameplayOptions: false };
    const first = await backend.buildPlan({ versionId: 'wow', kind: 'link', include: ['314159265#6'], link });
    const second = await backend.buildPlan({ versionId: 'wow', kind: 'link', include: ['314159265#6'], link });
    const old = await backend.applyPlan({ planId: first.planId }, () => {});
    expect(old.refused).toMatchObject({ code: 'planChanged', plan: { planId: second.planId } });
    const gone = await backend.applyPlan({ planId: 'p-expired' }, () => {});
    expect(gone.refused?.code).toBe('planChanged');
  });

  it("stops at once on the safe answer to a partly missing backup", async () => {
    const { user, undo, dialog } = await openUndo('undoThreeQuestions');
    await user.click(await within(dialog).findByRole('button', { name: "Don't bring it back" }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(undo).not.toHaveBeenCalled();
  });

  it('re-opens the dialog at the first unanswered question when the backend refuses', async () => {
    const { user, undo, dialog } = await openUndo('undoRefused');
    await user.click(await within(dialog).findByRole('button', { name: 'Undo anyway' }));
    await waitFor(() => expect(undo).toHaveBeenCalledTimes(1));
    // Never a failure: History again, with the question open.
    const again = await screen.findByRole('dialog', {}, { timeout: 5000 });
    await within(again).findByText(/WoW2's settings folder is missing or damaged/);
    expect(screen.queryByText(/Linkstone stopped/)).toBeNull();
  });
});

describe('a game settings file kept read-only on purpose', () => {
  it('leaves its game options alone, says so quietly on the row and in the finished notes, and asks nothing', async () => {
    const user = userEvent.setup();
    await start('lockedGameSettings');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    // Said under the game options once one of them is copied, naming the account.
    expect(screen.queryByText(/game settings file is read-only/)).toBeNull();
    await user.click(screen.getByRole('switch', { name: /^Camera/ }));
    await screen.findByText("Game options left alone: WoW3's game settings file is read-only.");
    await waitFor(() => expect(screen.getByRole('button', { name: 'Link now' }).getAttribute('aria-disabled')).not.toBe('true'));
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await user.click(await screen.findByRole('button', { name: /left alone/ }, { timeout: 10000 }));
    await screen.findByText("Game options left alone: WoW3's game settings file is read-only.");
  });
});

describe('blocking questions are asked, never failed', () => {
  it('asks about a partly missing backup with the counts, not bringing it back by default', async () => {
    const user = userEvent.setup();
    await start('backupMissing');
    await user.click(await screen.findByRole('button', { name: 'History' }));
    const line = (await screen.findByText(/^Fixed 1 link/)).closest('li')!;
    await user.click(within(line as HTMLElement).getByRole('button', { name: 'Undo' }));
    const dialog = await screen.findByRole('dialog');
    await within(dialog).findByText("481 of 493 files are still in the backup. Bring back what's there?");
    expect(within(dialog).getAllByRole('button').map((b) => b.textContent)).toEqual(['Cancel', "Bring back what's there", "Don't bring it back"]);
  });

  it('says quietly on the review what a guard held back, and the other new row notes', async () => {
    const user = userEvent.setup();
    await start('moreRowNotes');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    // About the accounts themselves: on their rows.
    await screen.findByText("An old link in WoW2's settings folder leads to D:/Addons/Shared.lua, which isn't a folder, so it's left as it is.");
    screen.getByText("WoW3 uses the same settings folder as another account, so it's left out.");
    expect(screen.queryByText(/not copied/)).toBeNull();
    // About the main's macros: under macros.
    await toCopy(user);
    within(thingRow('Macros')).getByText("Macros not copied: your main's macros look as if they were reset.");
    // Held back on WoW4, so never listed as replaced on it.
    expect(within(thingRow('Macros')).queryByText(/Replaced on (every account|.*WoW4)/)).toBeNull();
  });

  it('asks on the review when the others already use another main, with the safe choice first', async () => {
    const user = userEvent.setup();
    await start('sharedByAnotherTool');
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    await user.click(screen.getByRole('radio', { name: 'WoW2' }));
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByText("Your accounts already use WoW1's addon settings");
    screen.getByText("Making WoW2 the main replaces what they all use; WoW1's are kept as a backup.");
    // The flow does not go on until it is answered, and the footer says what is needed.
    expect(screen.getByRole('button', { name: 'Continue' }).getAttribute('aria-disabled')).toBe('true');
    screen.getByRole('button', { name: 'Choose which account is the main first.' });
    await user.click(screen.getByRole('button', { name: 'Keep WoW1 as the main' }));
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    expect(screen.getByRole('radio', { name: 'WoW1' }).getAttribute('aria-checked')).toBe('true');
  });

  it('runs once "Make WoW2 the main" is chosen', async () => {
    const user = userEvent.setup();
    await start('sharedByAnotherTool');
    await user.click(await screen.findByRole('radio', { name: 'WoW2' }));
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await user.click(await screen.findByRole('button', { name: 'Make WoW2 the main' }));
    await screen.findByText(/WoW2 will be the main\. WoW1's addon settings are kept as a backup\./);
    await toCopy(user);
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await screen.findByText(/^Linked\./, undefined, { timeout: 10000 });
  });

  it('asks in the undo dialog when links changed, leaving the account as it is by default', async () => {
    const user = userEvent.setup();
    await start('changedLinksUndo');
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await user.click((await screen.findAllByRole('button', { name: 'Undo' }))[0]);
    const dialog = await screen.findByRole('dialog');
    await within(dialog).findByText(/The list of links that were inside WoW2's settings folder is missing or damaged/);
    const buttons = within(dialog).getAllByRole('button').map((b) => b.textContent);
    expect(buttons).toEqual(['Cancel', 'Undo anyway', 'Leave WoW2 as it is']);
  });

  it('turns a refusal for an unanswered question back into the question', async () => {
    const backend = new MockBackend('sharedByAnotherTool', { speed: 0 });
    const plan = await backend.buildPlan({ versionId: 'wow', kind: 'link', include: ['314159265#3'], link: { addonSettings: true, keybinds: true, macros: true, hudLayout: true, camera: false, nameplates: false, chatOptions: false, gameplayOptions: false }, main: '314159265#2' });
    expect(plan.questions.map((q) => q.kind)).toContain('othersUseAnotherMain');
    await expect(backend.applyPlan({ planId: plan.planId }, () => {})).rejects.toMatchObject({ code: 'questionsUnanswered' });
  });

  it('shows a working folder left in place as a quiet line, not the amber card', async () => {
    const user = userEvent.setup();
    await start('tempItemLeft');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await screen.findByText(/One of Linkstone's working folders wasn't empty, so it was left in place/, undefined, { timeout: 10000 });
    expect(screen.queryByText('Nothing was lost.')).toBeNull();
  });

  it('says in one line why an account will not come back in an undo', async () => {
    const user = userEvent.setup();
    await start('backupNotes');
    await user.click(await screen.findByRole('button', { name: 'History' }));
    const undos = await screen.findAllByRole('button', { name: 'Undo' });
    await user.click(undos[undos.length - 1]);
    await within(await screen.findByRole('dialog')).findByText('WoW3 was left as it is: its backup is damaged.');
  });

  it('asks before putting back what an account had when its links changed', async () => {
    const user = userEvent.setup();
    await start('changedLinksPutBack');
    await openUnlink(user, 'WoW2');
    await user.click(await screen.findByRole('radio', { name: /^Put back what it had before linking/ }));
    await user.click(screen.getByRole('button', { name: 'Unlink' }));
    const dialog = (await screen.findAllByRole('dialog')).at(-1)!;
    await within(dialog).findByText(/would now lead into the game folder/);
    expect(within(dialog).getAllByRole('button').map((b) => b.textContent)).toEqual(['Cancel', 'Undo anyway', 'Leave WoW2 as it is']);
  });
});

describe('accounts found already linked (the owner, 2026-12-09)', () => {
  /** The account names in a list, in the order shown. */
  const order = (list: HTMLElement) => within(list).getAllByRole('listitem').map((li) => /^(WoW\d( \(other login\))?|EMBERWICK)/.exec(li.textContent ?? '')?.[0]);

  async function review() {
    const user = userEvent.setup();
    const r = await start('foundLinkedMixed');
    // "See what will change" lands on the page that shows it; Back is the accounts.
    await user.click(await screen.findByRole('button', { name: 'See what will change' }));
    await screen.findByRole('heading', { name: COPY });
    expect(stage()).toBe('What to copy');
    await user.click(screen.getByRole('button', { name: 'Back' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    return { user, ...r };
  }

  it('groups Home by login: this one (older login marked on its row), then another login, and marks Linked with the glyph', async () => {
    await start('foundLinkedMixed');
    const linked = await screen.findByRole('region', { name: 'Linked accounts' });
    expect(within(linked).queryByText(/This Battle.net login/)).toBeNull();
    expect(within(linked).getByRole('heading', { name: 'Another Battle.net login' })).toBeTruthy();
    expect(within(linked).queryByRole('heading', { name: 'Older WoW login' })).toBeNull();
    expect(within(linked).getByText(/^Older WoW login · /)).toBeTruthy();
    const lists = within(linked).getAllByRole('list');
    expect(order(lists[0])).toEqual(['WoW2', 'WoW3', 'WoW5', 'WoW8', 'EMBERWICK']);
    expect(order(lists[1])).toEqual(['WoW1 (other login)']);
    // Every Linked row carries the same small glyph.
    expect(within(linked).getAllByText('Linked').every((el) => el.querySelector('svg'))).toBe(true);
  });

  it('says they are already linked, says once what every row loses, and offers Update', async () => {
    const { user } = await review();
    expect(screen.getByText('6 accounts are already linked to WoW1.')).toBeTruthy();
    // The accounts page says nothing about what is copied or replaced.
    expect(screen.queryByText(/kept in a backup|changed more recently|keybinds|macros/)).toBeNull();
    // The quiet tag replaces the old sentence on every row.
    expect(screen.queryByText('Already linked to your main.')).toBeNull();
    expect(screen.getAllByText('Linked').length).toBe(6);
    // Another login: headed once, not warned on its row. The older login says so beside its name and,
    // being linked already, carries no warning: it is never called "a different Battle.net login".
    expect(screen.getByRole('heading', { name: 'Another Battle.net login' })).toBeTruthy();
    expect(screen.getByText("Only link it if it's yours.")).toBeTruthy();
    expect(screen.queryByText(t.differentLoginRow)).toBeNull();
    expect(screen.getByText(/^Older WoW login · /)).toBeTruthy();
    await toCopy(user);
    expect(screen.getByText('6 accounts already linked to WoW1 will be brought up to date.')).toBeTruthy();
    // What is replaced, under the thing it is about, once for every account.
    within(thingRow('Macros')).getByText('Replaced on every account, and kept in a backup.');
    expect(within(thingRow('Keybinds')).queryByText(/Replaced/)).toBeNull();
    // Under macros, naming the account.
    within(thingRow('Macros')).getByText("WoW2's macros were changed more recently than your main's.");
    expect(screen.getByRole('button', { name: 'Update 6 accounts' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Link now' })).toBeNull();
  });

  it('says how many will be linked and how many already are when one is switched off and back', async () => {
    const { user } = await review();
    // An already linked account's switch is "Update": it decides what is copied, never whether it stays linked.
    await user.click(screen.getByRole('switch', { name: 'Update WoW3' }));
    expect(screen.getByText('5 accounts are already linked to WoW1.')).toBeTruthy();
    expect(screen.getByText('Left as it is. It stays linked.')).toBeTruthy();
    await toCopy(user);
    expect(screen.getByText('5 accounts already linked to WoW1 will be brought up to date.')).toBeTruthy();
  });

  it('runs as an update, in the order the review showed, and an undo says what is true after it', async () => {
    const { user, backend } = await review();
    const apply = vi.spyOn(backend, 'applyPlan');
    const build = vi.spyOn(backend, 'buildPlan');
    await toCopy(user);
    await user.click(screen.getByRole('button', { name: 'Update 6 accounts' }));
    const list = await screen.findByRole('list', { name: 'Updating 6 accounts' });
    expect(order(list)).toEqual(['WoW2', 'WoW3', 'WoW5', 'WoW8', 'EMBERWICK', 'WoW1 (other login)']);
    // The request is a link, as before.
    expect(build.mock.calls.at(-1)![0].kind).toBe('link');
    await screen.findByText("Updated. 6 accounts now have your main's latest setup.", undefined, { timeout: 10000 });
    expect(apply).toHaveBeenCalledTimes(1);
    expect(screen.getAllByText('Updated').length).toBe(6);
    // Undo from the finished screen: the dialog says they stay linked, and so does the result.
    await user.click(screen.getByRole('button', { name: 'Undo' }));
    const dialog = await screen.findByRole('dialog');
    await within(dialog).findByText('All 6 accounts were already linked before this change, so they stay linked.');
    await user.click(within(dialog).getByRole('button', { name: 'Undo' }));
    await screen.findByText('Undone. 6 accounts are as they were before.', undefined, { timeout: 10000 });
    await screen.findByText('All 6 accounts are linked to your main, as they were before that change.');
  });
});

describe('what an undo says is true', () => {
  it('says the accounts use their own settings again after undoing a first link', async () => {
    const user = userEvent.setup();
    await start('firstRun');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    await user.click(await screen.findByRole('button', { name: 'Link now' }));
    await user.click(await screen.findByRole('button', { name: 'Undo' }, { timeout: 10000 }));
    const dialog = await screen.findByRole('dialog');
    await within(dialog).findByText(/go back to what they had before/);
    expect(within(dialog).queryByText(/stay linked/)).toBeNull();
    await user.click(within(dialog).getByRole('button', { name: 'Undo' }));
    await screen.findByText('Undone. 3 accounts are as they were before.', undefined, { timeout: 10000 });
    await screen.findByText('WoW2, WoW3 and WoW4 use their own settings again.');
  });

  it('words the after-undo lines for one account, some, and all', () => {
    expect(t.undoneTitle(1)).toBe('Undone. 1 account is as it was before.');
    expect(t.ownSettingsAgain('WoW3', false)).toBe('WoW3 uses its own settings again.');
    expect(t.stillLinkedAfterUndo('WoW3', false)).toBe('WoW3 is linked to your main, as it was before that change.');
    expect(t.undoNames(['WoW2', 'WoW3', 'WoW4', 'WoW5'], 8)).toBe('4 accounts');
    expect(t.undoNames(['WoW2', 'WoW3', 'WoW4', 'WoW5'], 4)).toBe('All 4 accounts');
    expect(t.undoNames(['WoW2', 'WoW3'], 8)).toBe('WoW2 and WoW3');
  });
});

describe('the pick screen opened from Home', () => {
  it('offers Back beside Continue, and Escape goes back, instead of "Do this later"', async () => {
    const user = userEvent.setup();
    const { backend } = await start('settingsReset');
    const putOff = vi.spyOn(backend, 'putOffFirstRun');
    await user.click(await screen.findByRole('button', { name: 'Link again' }));
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    expect(screen.queryByRole('button', { name: 'Do this later' })).toBeNull();
    const buttons = within(screen.getAllByRole('contentinfo').at(-1)!).getAllByRole('button').map((b) => b.textContent);
    expect(buttons).toEqual(['Back', 'Continue']);
    (document.activeElement as HTMLElement | null)?.blur();
    await user.keyboard('{Escape}');
    await screen.findByRole('button', { name: 'Link again' });
    expect(putOff).not.toHaveBeenCalled();
  });

  it('keeps "Do this later" on the true first open', async () => {
    await start('firstRun');
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    expect(screen.getByRole('button', { name: 'Do this later' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Back' })).toBeNull();
  });
});

describe('Back up everything now', () => {
  async function openHistory(name: ScenarioName, lookOnly = false) {
    const user = userEvent.setup();
    await start(name, [], { lookOnly });
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await screen.findByRole('heading', { name: 'History' });
    return user;
  }

  it('backs up from History, says where it went and how many files, and lists it with Show', async () => {
    const user = await openHistory('linked');
    await user.click(screen.getByRole('button', { name: 'Back up everything now' }));
    await screen.findByText(/^Backed up 3,310 files \(.*\) to D:.WoW backups/, {}, { timeout: 5000 });
    await waitFor(() => expect(screen.getAllByText(/WoW backup /).length).toBeGreaterThan(1));
  });

  it('works in the look-only build too', async () => {
    const user = await openHistory('linked', true);
    await user.click(screen.getByRole('button', { name: 'Back up everything now' }));
    await screen.findByText(/^Backed up 3,310 files/, {}, { timeout: 5000 });
  });

  it('says how many files could not be copied', async () => {
    const user = await openHistory('backupNotCopied');
    await user.click(screen.getByRole('button', { name: 'Back up everything now' }));
    await screen.findByText(/4 files couldn't be copied/, {}, { timeout: 5000 });
  });

  it('says a backup that stopped part way is kept and listed as unfinished', async () => {
    const user = await openHistory('backupStopped');
    await user.click(screen.getByRole('button', { name: 'Back up everything now' }));
    await screen.findByText(/^Stopped before the end\./, {}, { timeout: 5000 });
    await screen.findByText(/^Unfinished: .* of 3,310 files were copied\./);
  });

  it('says nothing when the folder picker is cancelled', async () => {
    const user = await openHistory('backupPickerCancelled');
    await user.click(screen.getByRole('button', { name: 'Back up everything now' }));
    await waitFor(() => expect(screen.queryByText(/^Counting files/)).toBeNull());
    expect(screen.getByRole('button', { name: 'Back up everything now' })).toBeTruthy();
    expect(screen.queryByText(/^Backed up \d/)).toBeNull();
  });

  it('answers each refusal in plain words', async () => {
    let user = await openHistory('backupInsideGame');
    await user.click(screen.getByRole('button', { name: 'Back up everything now' }));
    await screen.findByText(/won't save a backup inside a World of Warcraft folder/);
    cleanup();
    user = await openHistory('backupNothing');
    await user.click(screen.getByRole('button', { name: 'Back up everything now' }));
    await screen.findByText(/has no settings yet, so there's nothing to back up/);
  });

  it('offers it once, quietly, beside Link now', async () => {
    const user = userEvent.setup();
    await start('firstRun');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    await user.click(await screen.findByRole('button', { name: 'Back up everything first' }));
    await screen.findByText(/^Backed up 3,310 files/, {}, { timeout: 5000 });
    expect(screen.queryByRole('button', { name: 'Back up everything first' })).toBeNull();
  });
});

describe('reconciled with the generated contract', () => {
  it('says plainly that no accounts are linked after Unlink all, and offers every account on the review', async () => {
    const user = userEvent.setup();
    await start('allUnlinked');
    await screen.findByText('No accounts are linked to WoW1');
    await user.click(screen.getByRole('button', { name: 'Link accounts' }));
    await screen.findByText(/4 accounts will be linked to WoW1/);
  });

  it('says why there is no older copy when the backup from before linking is gone', async () => {
    const user = userEvent.setup();
    await start('backupMissing');
    await openUnlink(user, 'WoW2');
    const dialog = await screen.findByRole('dialog');
    await within(dialog).findByText('Its backup from before linking is gone, so there is no older copy to put back.');
    expect(within(dialog).queryByRole('radio')).toBeNull();
  });

  it('says the app will close by itself when a close is held during a change', async () => {
    const user = userEvent.setup();
    const backend = new MockBackend('patchUnlinked', { speed: 1 });
    render(<App backend={backend} now={() => new Date()} />);
    await user.click(await screen.findByRole('button', { name: 'Fix now' }, { timeout: 4000 }));
    await screen.findByRole('heading', { name: /^Fixing/ }, { timeout: 4000 });
    act(() => backend.fireCloseHeld());
    await screen.findByText('Linkstone is finishing a change. It will close when it is done.');
  });
});

describe('the link flow for every version (the owner\'s decision 3)', () => {
  const ALL = 'Link all versions';

  async function open(name: ScenarioName, lookOnly = false) {
    const user = userEvent.setup();
    const r = await start(name, [], { lookOnly });
    await user.click(await screen.findByRole('button', { name: ALL }));
    await screen.findByRole('list', { name: 'Steps' });
    return { user, ...r };
  }
  /** The version a main page is about (its eyebrow). */
  const pickFor = async (version: string) => {
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    expect(stage()).toBe('Main');
    expect(screen.getByText(version, { selector: 'span' })).toBeTruthy();
  };

  it('is offered on Home only when two or more versions have something to link', async () => {
    await start('linkAllTwo');
    expect(await screen.findByRole('button', { name: ALL })).toBeTruthy();
    cleanup();
    // Only Retail has accounts not linked; Forever is all linked.
    await start('someNotLinked');
    await screen.findAllByRole('heading', { name: 'Retail' });
    expect(screen.queryByRole('button', { name: ALL })).toBeNull();
    cleanup();
    await start('linked');
    await screen.findAllByRole('heading', { name: 'Retail' });
    expect(screen.queryByRole('button', { name: ALL })).toBeNull();
  });

  it('asks for a main only for a version without one, then the accounts, then what to copy', async () => {
    const { user } = await open('linkAllTwo');
    // Retail has a saved main and skips its main page; Forever has none.
    await pickFor('Forever');
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    expect(stage()).toBe('Accounts');
    // Back goes to the page before, and from the first page to where the flow was opened.
    await user.click(screen.getByRole('button', { name: 'Back' }));
    await pickFor('Forever');
    await user.click(screen.getByRole('button', { name: 'Back' }));
    await screen.findByRole('button', { name: ALL });
    cleanup();
    // Every version has a main: the flow opens at the accounts.
    await open('linkAllFails');
    await screen.findByRole('heading', { name: ACCOUNTS });
    expect(stage()).toBe('Accounts');
    expect(screen.queryByRole('heading', { name: 'Which account is your main?' })).toBeNull();
  });

  it('shows each version with its main and switch, nothing about what is copied, and the same rule for another login', async () => {
    const { user } = await open('linkAllTwo');
    await pickFor('Forever');
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByText("7 accounts on 2 versions will use WoW1's setup.");
    expect(screen.queryByText(/kept in a backup|changed more recently|copies/)).toBeNull();
    const retail = screen.getByRole('region', { name: 'Retail' });
    within(retail).getByText('Main: WoW1');
    // Already linked, on, and about to be brought up to date: said so.
    within(retail).getByText('6 accounts are already linked. They stay linked and are brought up to date.');
    expect(within(retail).getByRole('switch', { name: 'Update Retail' }).getAttribute('aria-checked')).toBe('true');
    // An account on another login that is already linked starts on, as in one version's flow.
    await user.click(within(retail).getByRole('button', { name: 'Show the 6 accounts' }));
    expect(within(retail).getByRole('switch', { name: 'Update WoW1 (other login)' }).getAttribute('aria-checked')).toBe('true');
    const forever = screen.getByRole('region', { name: 'Forever' });
    within(forever).getByText('Main: WoW1');
    within(forever).getByText('1 account will be linked.');
    // Leaving a version out says so, and the summary follows.
    await user.click(within(forever).getByRole('switch', { name: 'Link Forever' }));
    within(forever).getByText('Forever is left out this time.');
    screen.getByText('6 accounts on Retail are already linked to WoW1.');
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByRole('heading', { name: COPY });
    screen.getByText('6 accounts on Retail already linked to WoW1 will be brought up to date.');
    expect(screen.getByRole('button', { name: 'Update 6 accounts' })).toBeTruthy();
    // Nothing but addon settings: nothing to copy to accounts already linked.
    await user.click(screen.getByRole('button', { name: 'Select all 7' }));
    await user.click(await screen.findByRole('button', { name: 'Clear all 7' }));
    await screen.findByText('Turn on something to copy.');
    expect(screen.getByRole('button', { name: 'Link now' }).getAttribute('aria-disabled')).toBe('true');
    await user.click(screen.getByRole('button', { name: 'Back' }));
    within(await screen.findByRole('region', { name: 'Retail' })).getByText('6 accounts are already linked. They stay linked.');
  });

  it('counts the same accounts in the look-only build as in the real one', async () => {
    const { user } = await open('linkAllTwo', true);
    await pickFor('Forever');
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByText("7 accounts on 2 versions would use WoW1's setup.");
  });

  it('puts what is true of a copied thing under it, naming the account and the version', async () => {
    const { user } = await open('linkAllTwo');
    await pickFor('Forever');
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await toCopy(user);
    within(thingRow('Keybinds')).getByText("On Forever, WoW2's keybinds were changed more recently than your main's.");
    within(thingRow('Macros')).getByText("On Retail, WoW2's macros were changed more recently than your main's.");
    within(thingRow('Macros')).getByText("On Forever, WoW2's macros were changed more recently than your main's.");
    expect(within(thingRow('HUD layout')).queryByText(/changed more recently/)).toBeNull();
  });

  it('keeps a version that needs an answer off, says what it is, and opens its own flow, which links that version only', async () => {
    readOnlyChoices.clear();
    const { user, backend } = await open('linkAllLook');
    // Two mains on the Anniversary realm: its main page, which can be skipped.
    await pickFor('Burning Crusade Anniversary');
    await user.click(screen.getByRole('button', { name: 'Skip Burning Crusade Anniversary' }));
    await screen.findByText("3 accounts on Retail will use WoW1's setup.");
    // A read-only file never takes a version out.
    const retail = screen.getByRole('region', { name: 'Retail' });
    expect(within(retail).getByRole('switch', { name: 'Link Retail' }).getAttribute('aria-checked')).toBe('true');
    // The question, said plainly; the switch is off and says why.
    const era = screen.getByRole('region', { name: 'Classic Era' });
    within(era).getByText('Classic Era needs your answer first: your main has far fewer keybinds than WoW2.');
    const sw = within(era).getByRole('switch');
    expect(sw.getAttribute('aria-checked')).toBe('false');
    expect(sw.hasAttribute('disabled')).toBe(true);
    expect(document.getElementById(sw.getAttribute('aria-describedby')!)?.textContent).toMatch(/needs your answer first/);
    within(screen.getByRole('region', { name: 'Forever' })).getByText('World of Warcraft (Forever) is open. Close it first to include Forever.');
    const anniversary = screen.getByRole('region', { name: 'Burning Crusade Anniversary' });
    within(anniversary).getByText('Pick a main for Burning Crusade Anniversary first.');
    expect(within(anniversary).queryByText(/^Main:/)).toBeNull();
    // Retail's read-only file is under keybinds, and its answer reaches Retail's request.
    await toCopy(user);
    // Retail is the only version in this run, so the line needs no version name.
    const line = within(thingRow('Keybinds')).getByText("WoW5's keybinds are read-only and will be left alone.");
    const build = vi.spyOn(backend, 'buildPlan');
    await user.click(within(line).getByRole('button', { name: 'Replace anyway' }));
    await waitFor(() => expect(build.mock.calls.some((c) => c[0].versionId === 'wow' && c[0].replaceReadOnly?.length === 1)).toBe(true));
    await user.click(screen.getByRole('button', { name: 'Back' }));
    // Its own flow, which says it links that version only.
    await user.click(within(await screen.findByRole('region', { name: 'Classic Era' })).getByRole('button', { name: 'Review Classic Era' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    screen.getByText('This links Classic Era only. The other versions wait in Link all versions.');
    await toCopy(user);
    screen.getByRole('button', { name: 'Link Classic Era now' });
    await user.click(screen.getByRole('button', { name: 'Back' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    await user.click(screen.getByRole('button', { name: 'Back' }));
    await screen.findByRole('region', { name: 'Retail' });
    // A main picked from here comes back with the pick.
    await user.click(within(screen.getByRole('region', { name: 'Burning Crusade Anniversary' })).getByRole('button', { name: 'Pick a main' }));
    await pickFor('Burning Crusade Anniversary');
    await user.click(screen.getByRole('radio', { name: /WoW2/ }));
    await user.click(screen.getByRole('button', { name: /^(Continue|Use WoW2 anyway)$/ }));
    const back = await screen.findByRole('region', { name: 'Burning Crusade Anniversary' });
    await within(back).findByText('Main: WoW2');
  });

  it('offers the way back to the other versions after linking one from its own flow', async () => {
    const { user } = await open('linkAllLook');
    await user.click(await screen.findByRole('button', { name: 'Skip Burning Crusade Anniversary' }));
    await user.click(within(await screen.findByRole('region', { name: 'Classic Era' })).getByRole('button', { name: 'Review Classic Era' }));
    await toCopy(user);
    await user.click(screen.getByRole('button', { name: 'Link Classic Era now' }));
    // The first-copy question, then the run.
    await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Skip keybinds this time' }));
    await user.click(await screen.findByRole('button', { name: 'Link the other versions' }, { timeout: 10000 }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    screen.getByRole('region', { name: 'Retail' });
    expect(screen.queryByRole('region', { name: 'Classic Era' })).toBeNull();
  });

  it('changes a recorded main through Change main and comes back, never a link for another main', async () => {
    const { user, backend } = await open('linkAllTwo');
    await pickFor('Forever');
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    const retail = await screen.findByRole('region', { name: 'Retail' });
    await user.click(within(retail).getByRole('button', { name: 'Change main, Retail' }));
    await screen.findByRole('heading', { name: 'Pick a new main' });
    // Leaving it comes back here.
    await user.click(screen.getByRole('button', { name: 'Cancel' }));
    await screen.findByRole('region', { name: 'Retail' });
    // The mock refuses a link for a main other than the recorded one, as the core does.
    await expect(
      backend.buildPlan({ versionId: 'wow', kind: 'link', include: [], link: (await backend.getSettings()).link, main: '314159265#2' }),
    ).rejects.toMatchObject({ code: 'planChanged' });
  });

  it('runs the versions in the order shown, each its own run, and finishes with each one and its Undo', async () => {
    const { user, backend } = await open('linkAllTwo');
    await pickFor('Forever');
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await toCopy(user);
    screen.getByText('7 accounts on 2 versions: 1 will be linked to WoW1, and 6 already linked will be brought up to date.');
    const build = vi.spyOn(backend, 'buildPlan');
    const apply = vi.spyOn(backend, 'applyPlan');
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await screen.findByText('Retail · 1 of 2');
    await screen.findByRole('heading', { name: 'Updating 6 accounts' });
    await screen.findByText('Forever · 2 of 2', undefined, { timeout: 15000 });
    await screen.findByText("Linked. 7 accounts now use WoW1's setup.", undefined, { timeout: 15000 });
    expect(build.mock.calls.map((c) => c[0].versionId)).toEqual(['wow', 'wowf']);
    expect(build.mock.calls[0][0].include).toHaveLength(6);
    expect(build.mock.calls[1][0]).toMatchObject({ main: '314159265#1', include: ['314159265#2'] });
    expect(apply).toHaveBeenCalledTimes(2);
    screen.getByText('6 accounts updated');
    screen.getByText('1 account linked to WoW1');
    expect(screen.getAllByRole('button', { name: 'Undo' })).toHaveLength(2);
    expect(document.body.textContent).not.toMatch(BANNED);
    // Each version's own Undo.
    await user.click(screen.getAllByRole('button', { name: 'Undo' })[1]);
    const dialog = await screen.findByRole('dialog');
    await within(dialog).findByText(/WoW2 goes back to what it had before/);
  }, 40000);

  it('stops at a version that is refused, starts none after it, says so, and Try again carries on', async () => {
    const { user, backend } = await open('linkAllFails');
    await screen.findByText("6 accounts on 3 versions will use WoW1's setup.");
    await toCopy(user);
    const apply = vi.spyOn(backend, 'applyPlan');
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await screen.findByRole('heading', { name: '1 of 3 versions done.' }, { timeout: 15000 });
    expect(apply).toHaveBeenCalledTimes(2);
    screen.getByText('Linkstone stopped at Classic Era, so the version after it was not started.');
    screen.getByText('3 accounts linked to WoW1');
    screen.getByText(/^Nothing was changed\. World of Warcraft \(Classic Era\) is open/);
    screen.getByText('Not started');
    // Only the version that changed something has an Undo.
    expect(screen.getAllByRole('button', { name: 'Undo' })).toHaveLength(1);
    await user.click(screen.getByRole('button', { name: 'Try again' }));
    await screen.findByText("Linked. 6 accounts now use WoW1's setup.", undefined, { timeout: 20000 });
    expect(apply).toHaveBeenCalledTimes(4);
    expect(screen.getAllByRole('button', { name: 'Undo' })).toHaveLength(3);
  }, 40000);

  it('shows the look-only build a preview with no button to press', async () => {
    const { user } = await open('linkAllTwo', true);
    await pickFor('Forever');
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByText(/would use WoW1's setup\./);
    await toCopy(user);
    expect(screen.queryByRole('button', { name: /^(Link now|Update \d+ accounts)$/ })).toBeNull();
    // Next to switches that are saved, the preview says the choice is still kept.
    screen.getByText('A preview: nothing here changes your game. What you choose is still kept.');
  });
});

describe('Settings: the same page whichever version was last open', () => {
  it('has no version card and no Change main; the main is changed on the version page', async () => {
    const user = userEvent.setup();
    await start('linked');
    await user.click(await screen.findByRole('button', { name: 'Settings' }));
    await screen.findByText('What Linkstone copies');
    expect(screen.queryByRole('button', { name: 'Change main' })).toBeNull();
    expect(screen.queryByText(/^Main: /)).toBeNull();
    expect(screen.queryByRole('heading', { name: 'Retail' })).toBeNull();
  });
});

// The version list with Hide, and the Hidden drawer (DECISIONS 2026-12-09, late).
describe('old installs and hidden versions, in the version list', () => {
  const rail = () => screen.getByRole('navigation', { name: 'Game versions' });
  const line = () => within(rail()).queryByRole('button', { name: /^Hidden \d+$/ });
  /** An old install's row in the list, by its tooltip ("Retail (old install)"). */
  const oldRow = (name: string) => within(rail()).queryAllByRole('button').find((b) => b.title.startsWith(`${name} (old install)`)) ?? null;
  /** A scenario with some versions hidden before the app starts. */
  async function startHiding(name: ScenarioName, hide: string[], fail: MockFailure[] = []) {
    const backend = new MockBackend(name, { speed: 0, fail });
    for (const versionId of hide) await backend.setVersionHidden({ versionId, hidden: true });
    render(<App backend={backend} now={() => new Date()} />);
    await waitFor(() => expect(screen.getAllByRole('heading').length).toBeGreaterThan(0), { timeout: 4000 });
    await new Promise((r) => setTimeout(r, 60));
    return { backend };
  }

  it('shows an old install after the others, greyed, with "Old install" under its name and its icon without colour', async () => {
    await start('oldInstall');
    const rows = within(rail()).getAllByRole('button').filter((b) => b.closest('li') && !b.getAttribute('aria-label'));
    expect(rows.map((b) => b.title)).toEqual(['Retail', 'Forever', expect.stringMatching(/^Retail \(old install\)/)]);
    const old = rows[2];
    expect(within(old).getByText('Old install').className).toMatch(/text-ink-3/);
    expect(within(old).getByText('Retail').className).toMatch(/text-ink-3/);
    expect(old.querySelector('[data-muted]')).not.toBeNull();
    expect(rows[0].querySelector('[data-muted]')).toBeNull();
    // No "(old install)" in the list's own words: the second line says it.
    expect(within(rail()).queryByText(/\(old install\)/)).toBeNull();
    // Its page names it in full, and works.
    await userEvent.setup().click(old);
    await screen.findByRole('heading', { name: 'Retail (old install)' });
  });

  it('gives the versions and the pages each their own selection background, so it never travels between them', async () => {
    const user = userEvent.setup();
    await start('oldInstall');
    const pill = (button: HTMLElement) => button.querySelector<HTMLElement>(':scope > [data-rail-selection]');
    const retail = () => within(rail()).getByRole('button', { name: /^Retail$/ });
    const settings = () => within(rail()).getByRole('button', { name: 'Settings' });
    expect(pill(retail())?.dataset).toMatchObject({ railSelection: 'versions', shown: 'true' });
    expect(pill(settings())).toBeNull();
    await user.click(settings());
    await screen.findByText('What Linkstone copies');
    // The version's background stays on Retail and fades out; Settings has the pages' own.
    expect(pill(retail())?.dataset).toMatchObject({ railSelection: 'versions', shown: 'false' });
    expect(pill(settings())?.dataset).toMatchObject({ railSelection: 'pages', shown: 'true' });
    // Between two pages, the pages' background moves; the versions' does not.
    await user.click(within(rail()).getByRole('button', { name: 'History' }));
    expect(pill(settings())).toBeNull();
    expect(pill(within(rail()).getByRole('button', { name: 'History' }))?.dataset).toMatchObject({ railSelection: 'pages', shown: 'true' });
    expect(pill(retail())?.dataset.shown).toBe('false');
    // Back to Retail: its own background shows again; the pages' fades out on History.
    await user.click(retail());
    expect(pill(retail())?.dataset).toMatchObject({ railSelection: 'versions', shown: 'true' });
    expect(pill(within(rail()).getByRole('button', { name: 'History' }))?.dataset.shown).toBe('false');
    expect(within(rail()).getAllByRole('button').filter((b) => pill(b)?.dataset.shown === 'true')).toEqual([retail()]);
  });

  it('offers Hide on every row but an old install\'s, which offers Remove, by pointer and by keyboard, but never on the last version shown', async () => {
    const user = userEvent.setup();
    await start('oldInstall');
    for (const name of ['Retail', 'Forever']) within(rail()).getByRole('button', { name: `Hide ${name}` });
    // One action a row (DECISIONS 2026-12-10): the old install's is Remove, with what it means as its tooltip.
    expect(within(rail()).queryByRole('button', { name: 'Hide Retail (old install)' })).toBeNull();
    const remove = within(rail()).getByRole('button', { name: 'Remove Retail (old install) from the list' });
    expect(remove.textContent).toBe(t.removeVersion);
    expect(remove.title).toBe(t.removeTip());
    // The tooltip is pointer-only: the same sentence is the button's description (R7-7).
    expect(document.getElementById(remove.getAttribute('aria-describedby')!)?.textContent).toBe(t.removeTip());
    expect(remove.parentElement!.className).toMatch(/on-row/);
    expect(remove.parentElement!.className).toMatch(/max-\[700px\]:hidden/);
    // Keyboard: Tab from a row reaches its Hide.
    within(rail()).getByRole('button', { name: /^Forever/ }).focus();
    await user.tab();
    expect(document.activeElement?.getAttribute('aria-label')).toBe('Hide Forever');
    cleanup();
    await start('oneShown');
    expect(within(rail()).queryByRole('button', { name: /^Hide / })).toBeNull();
    expect(line()?.textContent).toBe('Hidden 1');
  });

  it('hides a version: it leaves the list, the line counts it, focus goes to the line, and nothing asks first', async () => {
    const user = userEvent.setup();
    const { backend } = await start('oldInstall');
    const hide = vi.spyOn(backend, 'setVersionHidden');
    expect(line()).toBeNull();
    await user.click(within(rail()).getByRole('button', { name: 'Hide Forever' }));
    await waitFor(() => expect(line()?.textContent).toBe('Hidden 1'));
    expect(hide).toHaveBeenCalledWith({ versionId: 'wowf', hidden: true });
    expect(within(rail()).queryByRole('button', { name: /^Forever/ })).toBeNull();
    expect(screen.queryByRole('dialog')).toBeNull();
    await waitFor(() => expect(document.activeElement).toBe(line()));
  });

  it('moves to the first version shown when the one open is hidden', async () => {
    const user = userEvent.setup();
    await start('linked');
    await screen.findByRole('heading', { name: 'Retail' });
    await user.click(within(rail()).getByRole('button', { name: 'Hide Retail' }));
    await screen.findByRole('heading', { name: 'Forever' });
    await waitFor(() => expect(within(rail()).queryByRole('button', { name: /^Retail/ })).toBeNull());
    // Forever is now the last one shown: no Hide on it.
    expect(within(rail()).queryByRole('button', { name: 'Hide Forever' })).toBeNull();
  });

  it('counts what is hidden on one line, and the drawer opens, lists and closes by the line, Escape and a press outside', async () => {
    const user = userEvent.setup();
    await start('severalHidden');
    const l = line()!;
    expect(l.textContent).toBe('Hidden 3');
    expect(l.getAttribute('aria-expanded')).toBe('false');
    await user.click(l);
    expect(l.getAttribute('aria-expanded')).toBe('true');
    const drawer = document.getElementById(l.getAttribute('aria-controls')!)!;
    expect(within(drawer).getAllByRole('button').map((b) => b.getAttribute('aria-label'))).toEqual([
      'Show Mists of Pandaria Classic',
      'Show Classic Era',
      'Show Retail (old install)',
    ]);
    expect(within(drawer).getAllByText('Old install')).toHaveLength(1);
    expect(drawer.querySelectorAll('[data-muted]')).toHaveLength(3);
    // Opened by a pointer: focus stays where it was.
    expect(document.activeElement).toBe(l);
    // The line again.
    await user.click(l);
    await waitFor(() => expect(document.getElementById(l.getAttribute('aria-controls')!)).toBeNull());
    // Escape.
    await user.click(l);
    await user.keyboard('{Escape}');
    await waitFor(() => expect(l.getAttribute('aria-expanded')).toBe('false'));
    // Outside.
    await user.click(l);
    await user.click(screen.getByRole('heading', { name: 'Retail' }));
    await waitFor(() => expect(l.getAttribute('aria-expanded')).toBe('false'));
  });

  it('takes focus to the first "Show" when opened by keyboard, back to the line on Escape, and to the row after Show', async () => {
    const user = userEvent.setup();
    await start('severalHidden');
    line()!.focus();
    await user.keyboard('{Enter}');
    await waitFor(() => expect(document.activeElement?.getAttribute('aria-label')).toBe('Show Mists of Pandaria Classic'));
    await user.keyboard('{Escape}');
    await waitFor(() => expect(document.activeElement).toBe(line()));
    await user.keyboard('{Enter}');
    await waitFor(() => expect(document.activeElement?.getAttribute('aria-label')).toBe('Show Mists of Pandaria Classic'));
    await user.keyboard('{Enter}');
    await waitFor(() => expect(document.activeElement?.getAttribute('title')).toBe('Mists of Pandaria Classic'));
    expect(line()?.textContent).toBe('Hidden 2');
  });

  it('brings a version back with Show, and closes the drawer and the line with the last one', async () => {
    const user = userEvent.setup();
    const { backend } = await start('oneHidden');
    expect(within(rail()).queryByRole('button', { name: /^Classic Era/ })).toBeNull();
    await user.click(line()!);
    await user.click(screen.getByRole('button', { name: 'Show Classic Era' }));
    await waitFor(() => expect(line()).toBeNull());
    within(rail()).getByRole('button', { name: /^Classic Era/ });
    expect((await backend.scan()).versions.every((v) => !v.hidden)).toBe(true);
  });

  it('says by the row when hiding is refused or not saved', async () => {
    const user = userEvent.setup();
    const { backend } = await start('oldInstall');
    const spy = vi.spyOn(backend, 'setVersionHidden').mockRejectedValueOnce({ code: 'unknown', detail: 'lastVersionShown: the last version still shown cannot be hidden' });
    await user.click(within(rail()).getByRole('button', { name: 'Hide Forever' }));
    const row = within(rail()).getByRole('button', { name: /^Forever/ }).closest('li')!;
    await within(row).findByText("The last version shown can't be hidden.");
    spy.mockRejectedValueOnce({ code: 'accessDenied' });
    await user.click(within(rail()).getByRole('button', { name: 'Hide Forever' }));
    await within(row).findByText(t.notSaved);
    expect(within(rail()).getByRole('button', { name: /^Forever/ })).toBeTruthy();
  });

  it('under reduced motion, the drawer goes at once and a hidden row leaves without a wait', async () => {
    const { setReducedMotion } = await import('./test/setup');
    setReducedMotion(true);
    try {
      const user = userEvent.setup();
      await start('oneHidden');
      const l = line()!;
      await user.click(l);
      await user.keyboard('{Escape}');
      await new Promise((r) => setTimeout(r, 20));
      expect(document.getElementById(l.getAttribute('aria-controls')!)).toBeNull();
      await user.click(within(rail()).getByRole('button', { name: 'Hide Forever' }));
      await waitFor(() => expect(line()?.textContent).toBe('Hidden 2'), { timeout: 200 });
    } finally {
      setReducedMotion(false);
    }
  });

  it('in the narrow rail, keeps Hide out and shows the line as an icon with the count', async () => {
    await start('oneHidden');
    // jsdom has no media queries: the narrow rail is these classes (max-[700px]).
    const hide = within(rail()).getByRole('button', { name: 'Hide Retail' });
    expect(hide.parentElement!.className).toMatch(/max-\[700px\]:hidden/);
    const l = line()!;
    expect(l.querySelector('svg.hidden')?.getAttribute('class')).toMatch(/max-\[700px\]:block/);
    expect(within(l).getByText('Hidden').className).toMatch(/max-\[700px\]:sr-only/);
    expect(l.title).toBe('1 version hidden');
  });

  it('leaves a hidden version out of "Link all versions"', async () => {
    await startHiding('linkAllFails', []);
    screen.getByRole('button', { name: 'Link all versions' });
    cleanup();
    await startHiding('linkAllFails', ['wow_classic_era', 'wowf']);
    expect(screen.queryByRole('button', { name: 'Link all versions' })).toBeNull();
    cleanup();
    await startHiding('linkAllFails', ['wowf']);
    await userEvent.setup().click(screen.getByRole('button', { name: 'Link all versions' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    expect(screen.queryByRole('region', { name: 'Forever' })).toBeNull();
    screen.getByRole('region', { name: 'Retail' });
  });

  it('leaves a hidden version out of first run and of the "Next" on the finished screen', async () => {
    await startHiding('firstRun', ['wow']);
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    expect(screen.getByText('Forever')).toBeTruthy();
    cleanup();
    const user = userEvent.setup();
    await startHiding('firstRun', ['wowf']);
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await screen.findByText("Linked. 3 accounts now use WoW1's setup.", undefined, { timeout: 10000 });
    expect(screen.queryByRole('button', { name: /^Next:/ })).toBeNull();
    screen.getByRole('button', { name: 'Done' });
  });

  it('leaves a removed version out of the "Next" on the finished screen', async () => {
    const backend = new MockBackend('firstRun', { speed: 0 });
    // The core offers Forever next; the scan says it was removed since: "Next:" is not offered (R7-8).
    const scan = backend.scan.bind(backend);
    vi.spyOn(backend, 'scan').mockImplementation(async () => {
      const s = await scan();
      return { ...s, versions: s.versions.map((v) => (v.id === 'wowf' ? { ...v, oldInstall: true, removed: true } : v)) };
    });
    render(<App backend={backend} now={() => new Date()} />);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: 'Continue' }, { timeout: 4000 }));
    await toCopy(user);
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await screen.findByText("Linked. 3 accounts now use WoW1's setup.", undefined, { timeout: 10000 });
    expect(screen.queryByRole('button', { name: /^Next:/ })).toBeNull();
    screen.getByRole('button', { name: 'Done' });
  });

  it('keeps History for a hidden version, and its page opens from there', async () => {
    const user = userEvent.setup();
    await startHiding('historyThree', ['wow']);
    await user.click(await screen.findByRole('button', { name: 'History' }));
    await screen.findByRole('heading', { name: 'History' });
    expect(screen.getAllByText(/^Retail · /).length).toBeGreaterThan(0);
  });

  it('removes an old install: it leaves the list, is not in the drawer or its count, and focus goes to the row beside it', async () => {
    const user = userEvent.setup();
    const { backend } = await start('severalHidden');
    const remove = vi.spyOn(backend, 'setVersionRemoved');
    expect(line()?.textContent).toBe('Hidden 3');
    await user.click(within(rail()).getByRole('button', { name: 'Remove Forever (old install) from the list' }));
    await waitFor(() => expect(oldRow('Forever')).toBeNull());
    expect(remove).toHaveBeenCalledWith({ versionId: 'wowf-old', removed: true });
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(line()?.textContent).toBe('Hidden 3');
    await waitFor(() => expect(document.activeElement?.getAttribute('title')).toBe('Forever'));
    // A hidden old install that is then removed leaves the drawer and its count too.
    await backend.setVersionRemoved({ versionId: 'wow-old', removed: true });
    cleanup();
    render(<App backend={backend} now={() => new Date()} />);
    await waitFor(() => expect(line()?.textContent).toBe('Hidden 2'), { timeout: 4000 });
    await user.click(line()!);
    const drawer = document.getElementById(line()!.getAttribute('aria-controls')!)!;
    expect(within(drawer).queryByRole('button', { name: 'Show Retail (old install)' })).toBeNull();
  });

  it('moves to the first version shown when the one open is removed, and the rail goes when one version is left', async () => {
    const user = userEvent.setup();
    await start('oldInstall');
    await user.click(oldRow('Retail')!);
    await screen.findByRole('heading', { name: 'Retail (old install)' });
    await user.click(within(rail()).getByRole('button', { name: 'Remove Retail (old install) from the list' }));
    await screen.findByRole('heading', { name: 'Retail' });
    await waitFor(() => expect(oldRow('Retail')).toBeNull());
    cleanup();
    // Retail and a removed old install only: no rail; Settings is in the top bar.
    const backend = new MockBackend('onlyOldInstallShown', { speed: 0 });
    await backend.setVersionHidden({ versionId: 'wow', hidden: false });
    await backend.setVersionRemoved({ versionId: 'wow-old', removed: true });
    render(<App backend={backend} now={() => new Date()} />);
    await screen.findByRole('heading', { name: 'Retail' }, { timeout: 4000 });
    expect(screen.queryByRole('navigation', { name: 'Game versions' })).toBeNull();
    screen.getByRole('button', { name: 'Settings' });
  });

  it('says by the row when removing is refused or not saved', async () => {
    const user = userEvent.setup();
    const { backend } = await start('oldInstall');
    const spy = vi.spyOn(backend, 'setVersionRemoved').mockRejectedValueOnce({ code: 'unknown', detail: 'notAnOldInstall: only an old install can be removed' });
    const button = () => within(rail()).getByRole('button', { name: 'Remove Retail (old install) from the list' });
    const row = button().closest('li')!;
    await user.click(button());
    await within(row).findByText('Only an old install can be removed from the list.');
    spy.mockRejectedValueOnce({ code: 'unknown', detail: 'lastVersionShown: the last version still shown cannot be removed' });
    await user.click(button());
    await within(row).findByText("The last version shown can't be removed.");
    spy.mockRejectedValueOnce({ code: 'accessDenied' });
    await user.click(button());
    await within(row).findByText(t.notSaved);
    expect(button()).toBeTruthy();
  });

  it('offers neither Hide nor Remove when an old install is the last version shown, and the core refuses it too', async () => {
    const { backend } = await start('onlyOldInstallShown');
    expect(within(rail()).queryByRole('button', { name: /^(Hide|Remove) / })).toBeNull();
    expect(line()?.textContent).toBe('Hidden 1');
    await expect(backend.setVersionRemoved({ versionId: 'wow-old', removed: true })).rejects.toMatchObject({ code: 'unknown', detail: expect.stringMatching(/^lastVersionShown/) });
    await expect(backend.setVersionRemoved({ versionId: 'wow', removed: true })).rejects.toMatchObject({ code: 'unknown', detail: expect.stringMatching(/^notAnOldInstall/) });
    await backend.setVersionRemoved({ versionId: 'gone', removed: false });
  });

  it('lists removed old installs in Settings, puts one back, and the section goes with the last', async () => {
    const user = userEvent.setup();
    const { backend } = await start('oneRemoved');
    expect(oldRow('Retail')).toBeNull();
    expect(line()).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    const section = await screen.findByRole('region', { name: t.removedHeading });
    within(section).getByText(t.removedHint());
    within(section).getByText('Old install');
    expect(section.querySelectorAll('[data-muted]')).toHaveLength(1);
    const put = vi.spyOn(backend, 'setVersionRemoved');
    await user.click(within(section).getByRole('button', { name: 'Put back Retail (old install)' }));
    expect(put).toHaveBeenCalledWith({ versionId: 'wow-old', removed: false });
    await waitFor(() => expect(screen.queryByRole('region', { name: t.removedHeading })).toBeNull());
    await waitFor(() => expect(oldRow('Retail')).not.toBeNull());
  });

  it('shows a removed old install in the list again while it needs the person, and not in Settings', async () => {
    const user = userEvent.setup();
    const { backend } = await start('removedNeedsYou');
    // Its link broke: the core sends it neither removed nor hidden until that is settled (R7-1).
    const row = oldRow('Retail');
    expect(row).not.toBeNull();
    expect(row!.title).toMatch(/^Retail \(old install\): .*link broke/);
    expect((await backend.scan()).versions.find((v) => v.id === 'wow-old')).toMatchObject({ removed: false, hidden: false });
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await screen.findByText('What Linkstone copies');
    expect(screen.queryByRole('region', { name: t.removedHeading })).toBeNull();
  });

  it('sends a version both hidden and removed as neither when nothing else would be shown', async () => {
    // The core's order (R7-6): hidden marks go first; only if still nothing is shown, removed ones.
    const backend = new MockBackend('onlyOldInstallShown', { speed: 0 });
    await backend.setVersionHidden({ versionId: 'wow-old', hidden: true }).catch(() => undefined);
    const marks = async () => Object.fromEntries((await backend.scan()).versions.map((v) => [v.id, { hidden: v.hidden, removed: v.removed }]));
    // Retail hidden, the old install the last one shown: hiding it is refused, so it is shown.
    expect(await marks()).toEqual({ wow: { hidden: true, removed: false }, 'wow-old': { hidden: false, removed: false } });
    // Show Retail, remove and hide the old install, then hide Retail again through the stored set.
    await backend.setVersionHidden({ versionId: 'wow', hidden: false });
    await backend.setVersionRemoved({ versionId: 'wow-old', removed: true });
    await backend.setVersionHidden({ versionId: 'wow-old', hidden: true });
    expect(await marks()).toEqual({ wow: { hidden: false, removed: false }, 'wow-old': { hidden: true, removed: true } });
    (backend as unknown as { hiddenVersions: Set<string> }).hiddenVersions.add('wow');
    // Nothing would be shown: hidden is cleared for every version; Retail is shown, the old install stays removed.
    expect(await marks()).toEqual({ wow: { hidden: false, removed: false }, 'wow-old': { hidden: false, removed: true } });
    // Every version an old install, hidden and removed: then removed is cleared too, so both are shown.
    const inner = backend as unknown as { w: { versions: { id: string; oldInstall: boolean }[] }; removedVersions: Set<string> };
    inner.w.versions.find((v) => v.id === 'wow')!.oldInstall = true;
    inner.removedVersions.add('wow');
    expect(await marks()).toEqual({ wow: { hidden: false, removed: false }, 'wow-old': { hidden: false, removed: false } });
  });

  it('puts focus on the next "Put back", then on the section above when the last goes', async () => {
    const user = userEvent.setup();
    const backend = new MockBackend('severalHidden', { speed: 0 });
    for (const versionId of ['wow-old', 'wowf-old']) await backend.setVersionRemoved({ versionId, removed: true });
    render(<App backend={backend} now={() => new Date()} />);
    await user.click(await screen.findByRole('button', { name: 'Settings' }, { timeout: 4000 }));
    const section = await screen.findByRole('region', { name: t.removedHeading });
    const buttons = within(section).getAllByRole('button', { name: /^Put back / });
    expect(buttons).toHaveLength(2);
    const second = buttons[1].getAttribute('aria-label');
    await user.click(buttons[0]);
    await waitFor(() => expect(document.activeElement?.getAttribute('aria-label')).toBe(second));
    await user.click(document.activeElement as HTMLElement);
    await waitFor(() => expect(screen.queryByRole('region', { name: t.removedHeading })).toBeNull());
    await waitFor(() => expect(document.activeElement?.id).toBe('settings-app'));
  });

  it('puts focus on the top bar when a remove leaves one version and the rail goes', async () => {
    const user = userEvent.setup();
    // Retail and an old install, both shown: removing the old install leaves one version, so no rail (R7-7).
    const backend = new MockBackend('onlyOldInstallShown', { speed: 0 });
    await backend.setVersionHidden({ versionId: 'wow', hidden: false });
    render(<App backend={backend} now={() => new Date()} />);
    await waitFor(() => expect(oldRow('Retail')).not.toBeNull(), { timeout: 4000 });
    await user.click(within(rail()).getByRole('button', { name: 'Remove Retail (old install) from the list' }));
    await waitFor(() => expect(screen.queryByRole('navigation', { name: 'Game versions' })).toBeNull());
    await waitFor(() => expect(document.activeElement?.getAttribute('aria-label')).toBe('Retail'));
  });

  it('has no removed section in Settings when nothing is removed', async () => {
    await start('oldInstall');
    await userEvent.setup().click(screen.getByRole('button', { name: 'Settings' }));
    await screen.findByText('What Linkstone copies');
    expect(screen.queryByRole('region', { name: t.removedHeading })).toBeNull();
  });

  it('has no "Show hidden versions" in Settings', async () => {
    await start('severalHidden');
    await userEvent.setup().click(screen.getByRole('button', { name: 'Settings' }));
    await screen.findByText('What Linkstone copies');
    expect(screen.queryByText(/hidden versions/i)).toBeNull();
    expect(screen.queryByText(/old installs/i)).toBeNull();
  });
});

describe('an account refused because something about it changed after the review', () => {
  async function runFirst(user: ReturnType<typeof userEvent.setup>) {
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await screen.findByText('2 of 3 linked.', undefined, { timeout: 10000 });
  }

  it('says so plainly, not as a failure to try again, and offers the review again', async () => {
    const user = userEvent.setup();
    await start('accountChanged');
    await runFirst(user);
    await screen.findByText('Something about WoW3 changed after you reviewed it, so nothing was changed on it.');
    expect(screen.queryByText(/Couldn't link WoW3/)).toBeNull();
    // Try again would meet the same thing: only Done, and the review on the row.
    expect(screen.queryByRole('button', { name: 'Try again' })).toBeNull();
    screen.getByRole('button', { name: 'Done' });
    const review = screen.getByRole('button', { name: 'Review WoW3 again' });
    expect(review.textContent).toBe('Review again');
    expect(document.body.textContent).not.toMatch(BANNED);
  });

  it('opens the review for that version again, with that account on', async () => {
    const user = userEvent.setup();
    await start('accountChanged');
    await runFirst(user);
    await user.click(await screen.findByRole('button', { name: 'Review WoW3 again' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    expect(screen.getByRole('switch', { name: 'Link WoW3' }).getAttribute('aria-checked')).toBe('true');
    expect(screen.queryByRole('switch', { name: 'Link WoW2' })).toBeNull();
  });
});

describe('the independent review of the step flow: fixes', () => {
  it('sends a different pick for a version with a recorded main to Change main, never a link for another main', async () => {
    const user = userEvent.setup();
    const { backend } = await start('settingsReset');
    const build = vi.spyOn(backend, 'buildPlan');
    await user.click(await screen.findByRole('button', { name: 'Link again' }));
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    await user.click(screen.getByRole('radio', { name: /WoW2/ }));
    await user.click(screen.getByRole('button', { name: /^(Continue|Use WoW2 anyway)$/ }));
    await screen.findByRole('heading', { name: 'Make WoW2 your main?' });
    expect(build.mock.calls.some((c) => c[0].kind === 'link' && c[0].main === '314159265#2')).toBe(false);
    // Leaving it comes back to the flow.
    await user.click(screen.getByRole('button', { name: /^(Back|Cancel)$/ }));
    await screen.findByRole('heading', { name: /Which account is your main\?|Make WoW2 your main\?|Pick a new main/ });
  });

  it('reads a card again from what is recorded when its plan meets "planChanged", and says so', async () => {
    await start('linkAllFails', [{ command: 'buildPlan', code: 'planChanged', once: true }]);
    await userEvent.setup().click(await screen.findByRole('button', { name: 'Link all versions' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    await screen.findByText(/^Something on (Retail|Classic Era|Forever) changed, so this is how it stands now\.$/);
    expect(screen.queryByText(/couldn't read/i)).toBeNull();
    await screen.findByText("6 accounts on 3 versions will use WoW1's setup.");
  });

  it('keeps a failed card its main and "Change"', async () => {
    await start('linkAllFails', [{ command: 'buildPlan', code: 'unknown' }]);
    await userEvent.setup().click(await screen.findByRole('button', { name: 'Link all versions' }));
    const retail = await screen.findByRole('region', { name: 'Retail' });
    await within(retail).findByText(/couldn't read/i);
    within(retail).getByText('Main: WoW1');
    within(retail).getByRole('button', { name: 'Change main, Retail' });
  });

  it('ignores a held Enter, and "Link now" cannot be pressed the moment its page appears', async () => {
    const user = userEvent.setup();
    const { backend } = await start('firstRun');
    const apply = vi.spyOn(backend, 'applyPlan');
    await screen.findByRole('heading', { name: 'Which account is your main?' });
    (document.activeElement as HTMLElement | null)?.blur();
    // A repeated keydown from a held key does nothing.
    fireEvent.keyDown(window, { key: 'Enter', repeat: true });
    await new Promise((r) => setTimeout(r, 100));
    expect(screen.getByRole('heading', { name: 'Which account is your main?' })).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await screen.findByRole('heading', { name: COPY });
    const button = screen.getByRole('button', { name: 'Link now' });
    expect(button.getAttribute('aria-disabled')).toBe('true');
    await user.click(button);
    expect(apply).not.toHaveBeenCalled();
    await waitFor(() => expect(screen.getByRole('button', { name: 'Link now' }).getAttribute('aria-disabled')).not.toBe('true'));
  });

  it('keeps both of two switches pressed quickly', async () => {
    const user = userEvent.setup();
    const { backend } = await start('firstRun');
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    fireEvent.click(screen.getByRole('switch', { name: /^Camera/ }));
    fireEvent.click(screen.getByRole('switch', { name: /^Nameplates/ }));
    await waitFor(async () => expect((await backend.getSettings()).link).toMatchObject({ camera: true, nameplates: true }));
  });

  it('after a run comes back, Back from the accounts goes to the main page when the flow was opened there', async () => {
    const user = userEvent.setup();
    await start('settingsReset', [{ command: 'applyPlan', code: 'planChanged', once: true }]);
    await user.click(await screen.findByRole('button', { name: 'Link again' }));
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await toCopy(user);
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await screen.findByText(/Something in the WoW folder changed since this was checked/, undefined, { timeout: 4000 });
    await user.click(screen.getByRole('button', { name: 'Back' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    await user.click(screen.getByRole('button', { name: 'Back' }));
    await screen.findByRole('heading', { name: 'Which account is your main?' });
  });

  it('shows an account switched on from "Not linking" in the main list when a run comes back', async () => {
    const user = userEvent.setup();
    await start('firstRun', [{ command: 'applyPlan', code: 'notAvailableYet' }]);
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    await user.click(screen.getByRole('switch', { name: 'Link WoW6' }));
    await toCopy(user);
    await user.click(screen.getByRole('button', { name: 'Link now' }));
    await screen.findByText(PREVIEW, undefined, { timeout: 4000 });
    await user.click(screen.getByRole('button', { name: 'Back' }));
    await screen.findByRole('heading', { name: ACCOUNTS });
    expect(screen.getByRole('switch', { name: 'Link WoW6' }).getAttribute('aria-checked')).toBe('true');
    expect(screen.queryByRole('button', { name: /^Not linking/ })).toBeNull();
  });

  it('reads the notes under a copy switch as its description', async () => {
    const user = userEvent.setup();
    await start('foundLinkedMixed');
    await user.click(await screen.findByRole('button', { name: 'See what will change' }));
    await screen.findByRole('heading', { name: COPY });
    const ids = screen.getByRole('switch', { name: /^Macros/ }).getAttribute('aria-describedby')!.split(' ');
    expect(ids.map((id) => document.getElementById(id)?.textContent).join(' ')).toMatch(/changed more recently than your main's/);
  });

});
