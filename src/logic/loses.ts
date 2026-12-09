import type { ShareSet, ShareThing } from '../api/types';
import { joinList, t, thingName } from '../text/en';

export const thingOrder: ShareThing[] = [
  'addonSettings',
  'keybinds',
  'macros',
  'hudLayout',
  'gameSettings',
  'chatWindows',
];

export const defaultShareSet: ShareSet = {
  addonSettings: true,
  keybinds: true,
  macros: true,
  hudLayout: true,
  gameSettings: false,
  chatWindows: false,
};

export function enabledThings(share: ShareSet): ShareThing[] {
  return thingOrder.filter((thing) => share[thing]);
}

/** "addon settings, keybinds, macros and HUD layout" */
export function thingsText(things: ShareThing[]): string {
  return joinList(thingOrder.filter((x) => things.includes(x)).map((x) => thingName[x]));
}

/** "Shared with these accounts: …" for the chosen toggles. */
export function sharedLine(share: ShareSet): string {
  return t.sharedWithThese(thingsText(enabledThings(share)));
}

/**
 * What an account will lose: only what it holds of its own AND what is being
 * shared. "Its addon settings and macros will be replaced by your main's" or
 * "Nothing to replace".
 */
export function losesLine(ownThings: ShareThing[], share: ShareSet): string {
  const lost = thingOrder.filter((x) => share[x] && ownThings.includes(x));
  return lost.length === 0 ? t.losesNothing : t.loses(thingsText(lost));
}
