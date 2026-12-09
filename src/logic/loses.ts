import type { LinkSet, LinkThing } from '../api/types';
import { joinList, t, thingName } from '../text/en';

export const thingOrder: LinkThing[] = ['addonSettings', 'keybinds', 'macros', 'hudLayout', 'gameSettings', 'chatWindows'];

export const defaultLinkSet: LinkSet = {
  addonSettings: true,
  keybinds: true,
  macros: true,
  hudLayout: true,
  gameSettings: false,
  chatWindows: false,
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
export function losesLine(loses: LinkThing[], set: LinkSet): string {
  const lost = thingOrder.filter((x) => set[x] && loses.includes(x));
  return lost.length === 0 ? t.losesNothing : t.loses(thingsText(lost));
}
