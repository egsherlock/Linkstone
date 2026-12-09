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

/** The review screen's summary for the current toggles (FLOW 6.5). */
export function summaryLine(n: number, main: string, set: LinkSet, preview = false): string {
  if (n === 0) return t.reviewSummaryNone;
  return (preview ? t.reviewSummaryPreview : t.reviewSummary)(n, main, thingsText(enabledThings(set)));
}

/** What a row loses: only what it holds of its own AND what is linked. */
export function losesLine(loses: LinkThing[], set: LinkSet, settingChanges?: { group: LinkThing; changed: number; added: number; removed: number }[]): string {
  const lost = thingOrder.filter((x) => set[x] && loses.includes(x));
  // Merged game options: at most a count, never a settings browser (COPY-OPTIONS 6).
  const n = (settingChanges ?? []).filter((c) => set[c.group]).reduce((sum, c) => sum + c.changed + c.added + c.removed, 0);
  const base = lost.length === 0 ? (n > 0 ? '' : t.losesNothing) : t.loses(thingsText(lost));
  if (n === 0) return base;
  return base ? `${base.replace(/\.$/, '')} · ${t.settingChangesLine(n)}` : t.settingChangesLine(n);
}
