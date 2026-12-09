import type { LinkSet, LinkThing } from '../api/types';
import { joinList, t, thingName } from '../text/en';

export const thingOrder: LinkThing[] = ['addonSettings', 'keybinds', 'macros', 'hudLayout', 'camera', 'nameplates', 'chatOptions', 'gameplayOptions'];
/** Whole files, always useful: on by default (COPY-OPTIONS 6). */
export const fileThings: LinkThing[] = ['keybinds', 'macros', 'hudLayout'];
/** Merged groups of game options: off by default, take effect at the next login. */
export const optionThings: LinkThing[] = ['camera', 'nameplates', 'chatOptions', 'gameplayOptions'];

export const defaultLinkSet: LinkSet = {
  addonSettings: true,
  keybinds: true,
  macros: true,
  hudLayout: true,
  camera: false,
  nameplates: false,
  chatOptions: false,
  gameplayOptions: false,
};

export function enabledThings(set: LinkSet): LinkThing[] {
  return thingOrder.filter((thing) => set[thing]);
}

/** "addon settings, keybinds, macros and HUD layout" */
export function thingsText(things: LinkThing[]): string {
  return joinList(thingOrder.filter((x) => things.includes(x)).map((x) => thingName[x]));
}

/** What is copied beyond addon settings: what "already linked" accounts still get. */
export const beyondAddons = (set: LinkSet): LinkThing[] => enabledThings(set).filter((x) => x !== 'addonSettings');

/** "macros are", "HUD layout is": a list of several, or one plural name, takes "are". */
export const thingsArePlural = (things: LinkThing[]) => things.length > 1 || (things.length === 1 && things[0] !== 'hudLayout' && things[0] !== 'camera');

/**
 * The review screen's summary for the current toggles (FLOW 6.5). `already`: how many of the
 * `n` switched-on accounts the plan says are already linked, so the line never reads as if
 * they were linked again.
 */
export function summaryLine(n: number, main: string, set: LinkSet, preview = false, already = 0): string {
  if (n === 0) return t.reviewSummaryNone;
  if (already >= n) {
    const rest = beyondAddons(set);
    return (preview ? t.reviewSummaryLinkedPreview : t.reviewSummaryLinked)(n, main, rest.length ? thingsText(rest) : null);
  }
  if (already > 0) return (preview ? t.reviewSummarySomePreview : t.reviewSummarySome)(n - already, already, main, thingsText(enabledThings(set)));
  return (preview ? t.reviewSummaryPreview : t.reviewSummary)(n, main, thingsText(enabledThings(set)));
}

type SettingChanges = { group: LinkThing; changed: number; added: number; removed: number }[];

/** What a row loses, as things and a count of merged settings: only what it holds of its own AND what is linked. */
function lostOf(loses: LinkThing[], set: LinkSet, settingChanges?: SettingChanges) {
  const lost = thingOrder.filter((x) => set[x] && loses.includes(x));
  // Merged game options: at most a count, never a settings browser (COPY-OPTIONS 6).
  const n = (settingChanges ?? []).filter((c) => set[c.group]).reduce((sum, c) => sum + c.changed + c.added + c.removed, 0);
  return { lost, n };
}

/** What a row loses: only what it holds of its own AND what is linked. */
export function losesLine(loses: LinkThing[], set: LinkSet, settingChanges?: SettingChanges): string {
  const { lost, n } = lostOf(loses, set, settingChanges);
  const base = lost.length === 0 ? (n > 0 ? '' : t.losesNothing) : t.loses(thingsText(lost));
  if (n === 0) return base;
  return base ? `${base.replace(/\.$/, '')} · ${t.settingChangesLine(n)}` : t.settingChangesLine(n);
}

/**
 * "On each account, only macros are replaced, and kept in a backup.": when a
 * list of two or more rows would each say the same thing is replaced, it is said once above
 * the list. Worked out from every row of the list as if switched on, so a switch never
 * changes the other rows' shape. Null when the rows differ, nothing is replaced, or merged
 * settings change (their counts are per row).
 */
export function sharedLosesLine(rows: { loses: LinkThing[]; settingChanges?: SettingChanges }[], set: LinkSet): string | null {
  if (rows.length < 2) return null;
  const each = rows.map((r) => lostOf(r.loses, set, r.settingChanges));
  const first = each[0].lost;
  if (first.length === 0 || each.some((e) => e.n > 0 || e.lost.join() !== first.join())) return null;
  return t.eachLoses(thingsText(first), thingsArePlural(first), first.length < enabledThings(set).length);
}
