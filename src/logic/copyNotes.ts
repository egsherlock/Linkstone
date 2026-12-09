// "Choose what to copy" (POLISH 8.6): the facts and questions about each copied thing, moved off
// the account rows of the review. Each names the accounts it is about, and the version when more
// than one is in the run; when every account would get the same line, it is said once (DIRECTION 22).
import type { AccountId, AccountPlan, LinkSet, LinkThing, Plan, PlanNote, ReadOnlyFile } from '../api/types';
import { joinList, t, thingName } from '../text/en';
import { optionThings, sharedLosesLine, thingOrder, thingsArePlural } from './loses';
import { settingsRefusedText } from './settingsRefused';

/** One version in the run, as "Choose what to copy" sees it. */
export interface CopyRun {
  versionId: string;
  label: string;
  plan: Plan;
  /** The accounts switched on, in the order the accounts page showed them. */
  on: AccountId[];
  nameOf: (id: AccountId) => string;
  /** Read-only files the person said to replace. */
  replaceRO: ReadOnlyFile[];
}

/** A read-only file's answer: replace it after all, or leave it alone again. */
export interface ReadOnlyAnswer {
  versionId: string;
  accountId: AccountId;
  thing: LinkThing;
  replace: boolean;
}

export interface CopyNote {
  key: string;
  /** `warn`: worth stopping for (amber icon); `plain`: what will happen; `quiet`: what is left alone. */
  tone: 'warn' | 'plain' | 'quiet';
  text: string;
  answer?: ReadOnlyAnswer;
}

export interface CopyNotes {
  /** Under the line that says addon settings are always linked. */
  addon: CopyNote[];
  /** Under each copied thing's row. */
  things: Partial<Record<LinkThing, CopyNote[]>>;
  /** Under the game options' caption: about all four at once. */
  options: CopyNote[];
  /** What every account loses, when that is the same for all of them: said once, in the summary. */
  shared: string | null;
}

const lowerFirst = (s: string) => s.replace(/^./, (c) => c.toLowerCase());

const accountPlan = (r: CopyRun, id: AccountId): AccountPlan | undefined => r.plan.accounts.find((a) => a.accountId === id);
const notesOf = (r: CopyRun, id: AccountId): PlanNote[] => accountPlan(r, id)?.notes ?? [];
const heldBack = (r: CopyRun, id: AccountId, thing: LinkThing, reason: 'mainHasFarLess' | 'mainLooksReset') =>
  (reason === 'mainHasFarLess' && (accountPlan(r, id)?.mainHasFarLess ?? []).includes(thing)) ||
  notesOf(r, id).some((n) => n.kind === 'heldBack' && n.thing === thing && n.reason === reason);

export function copyNotes(runs: CopyRun[], link: LinkSet): CopyNotes {
  const multi = runs.length > 1;
  const where = (r: CopyRun) => (multi ? r.label : null);
  const total = runs.reduce((s, r) => s + r.on.length, 0);

  /**
   * A fact about one thing on some accounts: one line per version naming them ("every account"
   * when it is all of that version's two or more), or one line with no names or version when
   * it is every account in the run.
   */
  const perAccount = (
    key: string,
    has: (r: CopyRun, id: AccountId) => boolean,
    say: (who: { name: string | null; list: string; all: boolean }, where: string | null) => string,
    tone: CopyNote['tone'],
  ): CopyNote[] => {
    const hits = runs.map((r) => ({ r, ids: r.on.filter((id) => has(r, id)) })).filter((h) => h.ids.length > 0);
    const count = hits.reduce((s, h) => s + h.ids.length, 0);
    if (count === 0) return [];
    if (count === total && total >= 2) return [{ key, tone, text: say({ name: null, list: t.everyAccount, all: true }, null) }];
    return hits.map(({ r, ids }) => {
      const all = ids.length === r.on.length && ids.length >= 2;
      return {
        key: `${key}-${r.versionId}`,
        tone,
        text: say({ name: ids.length === 1 ? r.nameOf(ids[0]) : null, list: all ? t.everyAccount : joinList(ids.map(r.nameOf)), all }, where(r)),
      };
    });
  };

  const rows = runs.flatMap((r) => r.on.map((id) => ({ loses: accountPlan(r, id)?.loses ?? [], settingChanges: accountPlan(r, id)?.settingChanges })));
  const shared = sharedLosesLine(rows, link);

  const things: CopyNotes['things'] = {};
  let addon: CopyNote[] = [];
  for (const thing of thingOrder) {
    if (!link[thing]) continue;
    const name = thingName[thing];
    const many = thingsArePlural([thing]);
    const notes: CopyNote[] = [
      // Changed more recently than the main's: the one line here worth stopping for.
      ...perAccount(
        `newer-${thing}`,
        (r, id) => notesOf(r, id).some((n) => n.kind === 'changedMoreRecently' && n.thing === thing),
        (who, w) => (who.name ? t.copyNewerOne(who.name, name, many, w) : t.copyNewer(who.list, name, many, w)),
        'warn',
      ),
      // Held back because the main has far fewer (a first copy, not answered yet).
      ...perAccount(`fewer-${thing}`, (r, id) => heldBack(r, id, thing, 'mainHasFarLess'), (who, w) => t.copyHeldFewer(name, who.all ? null : who.name ?? who.list, w), 'quiet'),
    ];
    // Held back because the main's look reset: a fact about the main, said once per version.
    const reset = runs.filter((r) => r.on.some((id) => heldBack(r, id, thing, 'mainLooksReset')));
    if (reset.length > 0 && reset.length === runs.length) notes.push({ key: `reset-${thing}`, tone: 'quiet', text: t.copyHeldReset(name, null) });
    else for (const r of reset) notes.push({ key: `reset-${thing}-${r.versionId}`, tone: 'quiet', text: t.copyHeldReset(name, where(r)) });
    // Read-only files: never a blocking question. A line each, naming the account, with the other choice.
    for (const r of runs)
      for (const id of r.on) {
        const asked = r.plan.questions.some((q) => q.kind === 'replaceReadOnly' && q.accountId === id && q.thing === thing);
        const agreed = r.replaceRO.some((x) => x.accountId === id && x.thing === thing);
        if (agreed)
          notes.push({
            key: `ror-${thing}-${r.versionId}-${id}`,
            tone: 'plain',
            text: t.copyReadOnlyReplacing(r.nameOf(id), name, many, where(r)),
            answer: { versionId: r.versionId, accountId: id, thing, replace: false },
          });
        else if (asked)
          notes.push({
            key: `rol-${thing}-${r.versionId}-${id}`,
            tone: 'quiet',
            text: t.copyReadOnlyLeft(r.nameOf(id), name, many, where(r)),
            answer: { versionId: r.versionId, accountId: id, thing, replace: true },
          });
      }
    // What is replaced, when the summary could not say it once for every account.
    if (!shared) {
      notes.push(
        ...perAccount(`lost-${thing}`, (r, id) => (accountPlan(r, id)?.loses ?? []).includes(thing), (who, w) => t.copyReplacedOn(who.name ?? who.list, w), 'plain'),
      );
      const parts = runs.flatMap((r) =>
        r.on.flatMap((id) => {
          const n = (accountPlan(r, id)?.settingChanges ?? []).filter((c) => c.group === thing).reduce((s, c) => s + c.changed + c.added + c.removed, 0);
          return n > 0 ? [{ n, who: multi ? `${r.nameOf(id)} on ${r.label}` : r.nameOf(id) }] : [];
        }),
      );
      if (parts.length) notes.push({ key: `count-${thing}`, tone: 'plain', text: t.copySettingCounts(parts) });
    }
    if (thing === 'addonSettings') addon = notes;
    else if (notes.length) things[thing] = notes;
  }

  // A game options file that could not be used: about all four game options, so under their caption.
  const options: CopyNote[] = [];
  if (optionThings.some((x) => link[x])) {
    const seen = new Set<string>();
    for (const r of runs)
      for (const id of r.on)
        for (const n of notesOf(r, id)) {
          if (n.kind !== 'settingsFileRefused') continue;
          const line = settingsRefusedText(n, r.nameOf(id));
          const text = multi ? `On ${r.label}, ${lowerFirst(line)}` : line;
          if (seen.has(text)) continue;
          seen.add(text);
          options.push({ key: `sfr-${options.length}`, tone: 'quiet', text });
        }
  }

  return { addon, things, options, shared };
}
