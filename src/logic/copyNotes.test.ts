import { describe, expect, it } from 'vitest';
import type { AccountPlan, PlanNote } from '../api/types';
import { copyNotes, type CopyRun } from './copyNotes';
import { defaultLinkSet } from './loses';

const account = (id: string, notes: PlanNote[] = [], loses: AccountPlan['loses'] = ['macros']): AccountPlan => ({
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

  it('says what is replaced once, in the summary, when it is the same for every account; otherwise under each thing', () => {
    const same = copyNotes([run('Retail', [account('WoW2'), account('WoW3')])], defaultLinkSet);
    expect(same.shared).toBe('On each account, only macros are replaced, and kept in a backup.');
    expect(same.things.macros).toBeUndefined();
    const differ = copyNotes([run('Retail', [account('WoW2'), account('WoW3', [], ['macros', 'keybinds'])])], defaultLinkSet);
    expect(differ.shared).toBeNull();
    expect(texts(differ.things.keybinds)).toEqual(['Replaced on WoW3, and kept in a backup.']);
    expect(texts(differ.things.macros)).toEqual(['Replaced on every account, and kept in a backup.']);
  });

  it('says nothing under a thing that is switched off', () => {
    expect(copyNotes([run('Retail', [account('WoW2', [newer])])], { ...defaultLinkSet, macros: false }).things.macros).toBeUndefined();
  });
});
