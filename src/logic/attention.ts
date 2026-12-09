import { thingName } from '../text/en';

/** A copied game file named by what it holds ("keybinds"), never by its file name. */
export function fileWhat(file: string): string | undefined {
  const f = file.toLowerCase();
  if (f.includes('binding')) return thingName.keybinds;
  if (f.includes('macro')) return thingName.macros;
  if (f.includes('edit') || f.includes('layout')) return thingName.hudLayout;
  if (f.includes('chat')) return thingName.chatWindows;
  if (f.includes('config')) return thingName.gameSettings;
  return undefined;
}
