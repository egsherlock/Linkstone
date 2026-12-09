import { describe, expect, it } from 'vitest';
import type { AccountPlan, PlanNote } from '../api/types';
import { copyNotes, type CopyRun } from './copyNotes';
import { defaultLinkSet } from './loses';

const account = (id: string, notes: PlanNote[] = [], loses: AccountPlan['loses'] = []): AccountPlan => ({
  accountId: id,
  include: true,
  alreadyLinked: false,
  loses,
  notes,
  leftOutReason: null,
});
const run = (label: string, accounts: AccountPlan[]): CopyRun => ({
  versionId: label,
  label,
  plan: { planId: 'p', versionId: label, kind: 'link', accounts, linkCount: accounts.length, questions: [], blockers: [] },
  on: accounts.map((a) => a.accountId),
  nameOf: (id) => id,
  replaceRO: [],
});
const newer: PlanNote = { kind: 'changedMoreRecently', thing: 'macros' };
const texts = (notes: { text: string }[] | undefined) => (notes ?? []).map((n) => n.text);

describe('what is true of a copied thing, on "Choose what to copy"', () => {
  it('names the account, and says it once when every account would get the same line', () => {
    expect(texts(copyNotes([run('Retail', [account('WoW2', [newer]), account('WoW3')])], defaultLinkSet).things.macros)).toEqual([
      "WoW2's macros were changed more recently than your main's.",
    ]);
    expect(texts(copyNotes([run('Retail', [account('WoW2', [newer]), account('WoW3', [newer])])], defaultLinkSet).things.macros)).toEqual([
      "Macros on every account were changed more recently than your main's.",
    ]);
  });

  it('names the version when more than one is in the run, unless it is true of every account', () => {
    const two = copyNotes([run('Retail', [account('WoW2', [newer]), account('WoW3')]), run('Forever', [account('WoW2')])], defaultLinkSet);
    expect(texts(two.things.macros)).toEqual(["On Retail, WoW2's macros were changed more recently than your main's."]);
    const all = copyNotes([run('Retail', [account('WoW2', [newer])]), run('Forever', [account('WoW2', [newer])])], defaultLinkSet);
    expect(texts(all.things.macros)).toEqual(["Macros on every account were changed more recently than your main's."]);
  });

  it('says what is replaced under each thing, once for every account, and names addon settings', () => {
    const same = copyNotes([run('Retail', [account('WoW2', [], ['macros']), account('WoW3', [], ['macros'])])], defaultLinkSet);
    expect(texts(same.things.macros)).toEqual(['Replaced on every account, and kept in a backup.']);
    expect(same.things.keybinds).toBeUndefined();
    const differ = copyNotes([run('Retail', [account('WoW2', [], ['addonSettings', 'macros']), account('WoW3', [], ['addonSettings', 'macros', 'keybinds']), account('WoW4', [], [])])], defaultLinkSet);
    expect(texts(differ.things.keybinds)).toEqual(['Replaced on WoW3, and kept in a backup.']);
    expect(texts(differ.addon)).toEqual(['Addon settings are replaced on WoW2 and WoW3, and kept in a backup.']);
  });

  it('never lists a thing held back for an account as replaced on it', () => {
    const reset: PlanNote = { kind: 'heldBack', thing: 'macros', reason: 'mainLooksReset' };
    const notes = copyNotes([run('Retail', [account('WoW2', [reset], ['macros']), account('WoW3', [], ['macros'])])], defaultLinkSet);
    expect(texts(notes.things.macros)).toEqual(["Macros not copied: your main's macros look as if they were reset.", 'Replaced on WoW3, and kept in a backup.']);
  });

  it('says nothing under a thing that is switched off', () => {
    expect(copyNotes([run('Retail', [account('WoW2', [newer])])], { ...defaultLinkSet, macros: false }).things.macros).toBeUndefined();
  });
});
