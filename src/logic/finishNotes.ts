import type { FinishNote } from '../api/types';
import { t, thingName } from '../text/en';

/** One finished-screen note ("1 thing was left alone") in plain words. */
export function noteText(note: FinishNote, nameOf: (id: string) => string): string {
  switch (note.kind) {
    case 'mainHasNoMacros':
      return t.mainHasNoMacros;
    case 'mainFileEmpty':
      return t.mainFileEmpty(thingName[note.thing]);
    case 'characterKeybinds':
      return t.characterKeybinds(note.count);
    case 'keybindsBroughtBack':
      return t.keybindsBroughtBack(nameOf(note.accountId));
    case 'linkNotRecreated':
      // An old link inside a settings folder had no destination: one quiet line.
      return t.linkNotRecreated(nameOf(note.accountId));
  }
}
