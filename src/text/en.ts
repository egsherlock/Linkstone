// Every sentence a user can see, in one place.
//
// Sources, in the order that wins: docs/ux/DIRECTION.md, the owner's words in
// it, docs/ux/FLOW.md (section 2.3 term table, section 6 screens), then
// docs/ux/CLARITY.md (section 3 text table), then the messages of
// docs/DESIGN.md that FLOW keeps word for word. Strings no spec gives are
// marked "new wording, owner has not reviewed".
//
// One verb: link. Never "share", never the folder words (a test enforces it).
import type {
  AccountNow,
  ClassicExpansion,
  AccountStatus,
  LinkThing,
  LookOnlyReason,
  Playstyle,
  StatusReason,
  VersionCode,
} from '../api/types';

/**
 * Words by system (DECISIONS 2026-12-10, night, item 7): Windows says "PC", "drive" and "File
 * Explorer"; macOS "Mac", "folder" and "Finder"; Linux "computer", "folder" and "file manager".
 * Where a drive is meant as a thing you plug in (removable, network, not connected), macOS and
 * Linux say "disk". The Windows words are the approved ones; every macOS and Linux variant is
 * new wording the owner has not reviewed.
 */
export type TextPlatform = 'windows' | 'macos' | 'linux';
let platform: TextPlatform = 'windows';
export function setTextPlatform(p: TextPlatform) {
  platform = p;
}
/** The system the words are for now. */
export const textPlatform = (): TextPlatform => platform;
/** One value per system: Windows, macOS, Linux. */
const bySystem = <T>(windows: T, macos: T, linux: T): T => (platform === 'macos' ? macos : platform === 'linux' ? linux : windows);
export const pc = () => bySystem('PC', 'Mac', 'computer');
const driveWord = () => bySystem('drive', 'folder', 'folder');
/** A drive as a thing that is plugged in or not. */
const diskWord = () => bySystem('drive', 'disk', 'disk');
const signIn = () => bySystem('Windows', 'your Mac', 'your computer');
const fileManager = () => bySystem('File Explorer', 'Finder', 'file manager');
/**
 * " on drive C:" where the backend names a drive; nothing where it sends an empty name (always on
 * macOS and Linux, which have no drive letters).
 */
/** True when the backend named a drive. */
const named = (d: string) => String(d ?? '').trim() !== '';
const onDrive = (d: string) => (named(d) ? ` on ${driveWord()} ${d}` : '');
/** The system settings page a refusal offers, or none (Linux has none). */
export const systemSettingsPage = (): 'ransomwareProtection' | 'filesAndFolders' | null =>
  bySystem<'ransomwareProtection' | 'filesAndFolders' | null>('ransomwareProtection', 'filesAndFolders', null);

/** "a", "a and b", "a, b and c" (no Oxford comma). */
export function joinList(items: string[]): string {
  if (items.length <= 1) return items.join('');
  return `${items.slice(0, -1).join(', ')} and ${items[items.length - 1]}`;
}

/** "macros" to "Macros"; "HUD layout" stays as it is. */
const capFirst = (s: string) => s.replace(/^./, (c) => c.toUpperCase());

/** "1 account", "3 accounts". */
export function plural(n: number, one: string, many: string): string {
  return `${n} ${n === 1 ? one : many}`;
}
const accounts = (n: number) => plural(n, 'account', 'accounts');
/** "7 accounts on 2 versions", "3 accounts on Retail". */
const onVersions = (n: number, where: number | string) => `${accounts(n)} on ${typeof where === 'string' ? where : plural(where, 'version', 'versions')}`;
/** "Both" for two, "All 5" for more. */
const allOf = (n: number) => (n === 2 ? 'Both' : `All ${n}`);

export const thingName: Record<LinkThing, string> = {
  addonSettings: 'addon settings',
  keybinds: 'keybinds',
  macros: 'macros',
  hudLayout: 'HUD layout',
  camera: 'camera', // COPY-OPTIONS 6; new wording, owner has not reviewed
  nameplates: 'nameplates', // COPY-OPTIONS 6; new wording, owner has not reviewed
  chatOptions: 'chat options', // COPY-OPTIONS 6; new wording, owner has not reviewed
  gameplayOptions: 'gameplay options', // COPY-OPTIONS 6; new wording, owner has not reviewed
};

/** Switch labels on the review screen and in Settings (COPY-OPTIONS 6). */
export const thingLabel: Record<LinkThing, string> = {
  addonSettings: 'Addon settings',
  keybinds: 'Keybinds',
  macros: 'Macros',
  hudLayout: 'HUD layout',
  camera: 'Camera', // new wording, owner has not reviewed
  nameplates: 'Nameplates', // new wording, owner has not reviewed
  chatOptions: 'Chat options', // new wording, owner has not reviewed
  gameplayOptions: 'Gameplay options', // new wording, owner has not reviewed
};

/** Each switch's hint, then its warning where COPY-OPTIONS 6 gives one. All new wording, owner has not reviewed. */
export const thingHint: Partial<Record<LinkThing, string>> = {
  keybinds: "Your main's keybinds. Characters set to use their own keybinds keep them.",
  macros: 'General macros, not character macros',
  hudLayout: "Your main's Edit Mode layouts. Characters keep the layout they chose.",
  camera: 'Zoom distance, camera follow, turn speed',
  nameplates: 'Which nameplates show, size, stacking, names',
  chatOptions: "Chat style, timestamps, class colours, whisper tabs. Chat windows and tabs are set per character and aren't copied.",
  gameplayOptions: 'Combat, targeting, interface and accessibility choices',
};

/** How a count of each thing is said: [one, many, a settings group?]. New wording, owner has not reviewed. */
const countUnit: Record<LinkThing, [string, string, boolean?]> = {
  addonSettings: ['addon setting', 'addon settings'],
  keybinds: ['keybind', 'keybinds'],
  macros: ['macro', 'macros'],
  hudLayout: ['HUD layout', 'HUD layouts'],
  camera: ['camera setting', 'camera settings', true],
  nameplates: ['nameplate setting', 'nameplate settings', true],
  chatOptions: ['chat setting', 'chat settings', true],
  gameplayOptions: ['gameplay setting', 'gameplay settings', true],
};

/** FLOW 3.1. Classic takes its expansion's name when known (DIRECTION ruling 12). */
export const versionName: Record<VersionCode, string> = {
  wow: 'Retail',
  wowt: 'Retail test realm',
  wowxptr: 'Retail test realm 2',
  wow_beta: 'Retail beta',
  wowdev: 'Retail alpha',
  wow_classic: 'Classic',
  wow_classic_ptr: 'Classic test realm',
  wow_classic_era: 'Classic Era',
  wow_classic_era_ptr: 'Classic Era test realm',
  wow_anniversary: 'Burning Crusade Anniversary',
  wowf: 'Forever',
  wow_classic_beta: 'Forever test client',
  wow_classic_titan: 'Titan Reforged',
};
/** DIRECTION ruling 12: Classic named by its current expansion when the build says. */
export const expansionName: Record<ClassicExpansion, string> = {
  classic: 'Classic',
  burningCrusade: 'Burning Crusade Classic',
  wrath: 'Wrath of the Lich King Classic',
  cataclysm: 'Cataclysm Classic',
  mistsOfPandaria: 'Mists of Pandaria Classic',
  warlordsOfDraenor: 'Warlords of Draenor Classic',
  legion: 'Legion Classic',
};

export const playstyleName: Record<Playstyle, string> = {
  pve: 'PvE',
  pvp: 'PvP',
  rp: 'RP',
  rppvp: 'RP-PvP',
  hardcore: 'Hardcore',
};

export const statusText: Record<AccountStatus, string> = {
  main: 'Main',
  linked: 'Linked',
  needsUpdate: 'Needs update',
  needsFixing: 'Needs fixing',
  notLinked: 'Not linked',
  newNotLinked: 'New, not linked yet',
  notChecked: 'Not checked',
};

export const reasonText: Record<StatusReason, string> = {
  turnedOff: 'You chose not to link it',
  differentLogin: 'Different Battle.net login',
  notPlayedForAYear: 'Not played for over a year',
  setUpByAnotherTool: 'Set up by another tool',
  managedByAnotherProgram: 'Managed by another program',
  unsupportedFolderSetting: "Uses a folder setting Linkstone doesn't support",
  outsideFolder: 'Uses a folder outside the game', // CLARITY fix 1
  linkBroke: 'The link broke',
  gameUpdateUnlinked: 'A game update unlinked it',
  playedWhileUnlinked: 'Played while unlinked',
  oldCopy: "Has an old copy of your main's addon settings",
  linkedThroughAnother: 'Linked through another account',
  get driveNotConnected() {
    return `Its ${diskWord()} isn't connected`; // new wording, owner has not reviewed ("disk" on macOS and Linux)
  },
};

export const t = {
  appName: 'Linkstone',
  versions: 'Game versions', // screen-reader label for the rail
  cancel: 'Cancel',
  back: 'Back',
  close: 'Close',
  done: 'Done',
  gotIt: 'Got it',
  undo: 'Undo',
  tryAgain: 'Try again',
  copyReport: 'Copy report',
  copied: 'Copied',
  couldntCopy: "Couldn't copy", // MOTION.md
  reportCopied: 'Report copied', // MOTION.md, screen readers
  checkAgain: 'Check again', // CLARITY feature 4
  checking: 'Checking…', // MOTION.md section 5

  // ---------------------------------------------------------------- first open
  lookingForWow: 'Looking for World of Warcraft…',
  notFoundTitle: () => `Couldn't find World of Warcraft on this ${pc()}`,
  get notFoundBody() {
    // Linux: the game sits inside its Wine folder, often hidden. New wording, owner has not reviewed.
    return bySystem(
      'If WoW is installed somewhere unusual, show Linkstone the folder you installed it in.',
      'If WoW is installed somewhere unusual, show Linkstone the folder you installed it in.',
      'WoW is inside its Wine folder (with Lutris, usually in Games in your home folder). Show Linkstone that Wine folder or the World of Warcraft folder inside it; Ctrl+H shows hidden folders.',
    );
  },
  notWowFolder: "That folder doesn't hold World of Warcraft. Pick the folder WoW is installed in.",
  findItMyself: 'Find it myself',
  lookAgain: 'Look again',
  onlyOneTitle: "Only one account here, so there's nothing to link yet",
  onlyOneBody: 'Bought another licence? Log in on it once, then come back.',

  // Pick your main (DIRECTION ruling 1)
  whichMain: 'Which account is your main?',
  whichMainIntro:
    'The one you play most. Linkstone makes your other accounts use its addon settings, keybinds, macros and HUD layout.',
  safetyLine: 'Nothing changes until you press Link now. Everything replaced is backed up first.',
  isItSafe: 'Is it safe?', // CLARITY feature 12
  continue: 'Continue',
  useAnyway: (name: string) => `Use ${name} anyway`,
  doThisLater: 'Do this later',
  moreOldAccounts: (n: number) =>
    n === 1 ? '1 more account not played for over a year' : `${n} more accounts not played for over a year`,
  noteAlreadyLinked: (main: string) => `Your accounts are already linked to ${main}.`,
  noteAlreadyLinkedPickOther: (main: string, picked: string) =>
    `Your accounts are already linked to ${main}. Picking ${picked} makes it the main instead. ${main}'s addon settings are kept and can be brought back.`,
  noteNoCharacters: (name: string) =>
    `${name} has no characters and almost no addon settings. Most people pick the account they play most.`,
  noteFewerSettings: (name: string, other: string) =>
    `${name} has far fewer addon settings than ${other}. Most people pick the account they play most.`,
  noteTwoMains: (a: string, b: string) =>
    `Your accounts are linked to two different mains, ${a} and ${b}. Pick one. The other's addon settings are kept and can be brought back.`,
  noteOtherLogin: (name: string) => `${name} looks like it's on a different Battle.net login. Only pick it if it's yours.`,

  // Battle.net login groups (FLOW 6.4). This login's group has no title where it comes first;
  // an older WoW login is marked on its row, not given a group of its own.
  groupYours: 'This Battle.net login',
  groupOther: 'Another Battle.net login',
  groupLegacy: 'Older WoW login',
  differentLoginGroup: (n: number) => (n === 1 ? "Only link it if it's yours." : "Only link these if they're yours."), // new wording, owner has not reviewed

  // Is it safe? (CLARITY feature 12; four lines, new wording, owner has not reviewed)
  safeTitle: 'Is it safe?',
  safeLines: () => [
    'Linkstone only changes settings: addon settings, keybinds, macros and HUD layout. Never the game itself or your characters.',
    'It never changes anything while World of Warcraft is running.',
    'Everything it replaces is backed up first.',
    // Not every change: a change of main is undone by changing it back (IMPROVEMENTS 1.7).
    'Changes can be undone from History. A change of main is undone by changing it back.', // new wording, owner has not reviewed
  ],

  // Review (FLOW 6.5)
  reviewSummary: (n: number, main: string, things: string) =>
    `${n === 1 ? '1 account will' : `${n} accounts will`} be linked to ${main}. ${n === 1 ? "It'll" : "They'll"} use its ${things}.`,
  reviewSummaryPreview: (n: number, main: string, things: string) =>
    `${n === 1 ? '1 account would' : `${n} accounts would`} be linked to ${main}. ${n === 1 ? 'It would' : 'They would'} use its ${things}.`, // new wording, owner has not reviewed
  reviewSummaryNone: 'No accounts will be linked yet.', // new wording, owner has not reviewed
  // Every account switched on is already linked: what the run still copies (`things` null: nothing more).
  reviewSummaryLinked: (n: number, main: string, things: string | null) =>
    `${n === 1 ? '1 account is' : `${n} accounts are`} already linked to ${main}. ${
      things ? `This copies its ${things} to ${n === 1 ? 'it' : 'them'}.` : 'Nothing more will be copied.'
    }`, // new wording, owner has not reviewed
  reviewSummaryLinkedPreview: (n: number, main: string, things: string | null) =>
    `${n === 1 ? '1 account is' : `${n} accounts are`} already linked to ${main}. ${
      things ? `This would copy its ${things} to ${n === 1 ? 'it' : 'them'}.` : 'Nothing more would be copied.'
    }`, // new wording, owner has not reviewed
  // Some switched-on accounts are already linked, some are not.
  reviewSummarySome: (toLink: number, already: number, main: string, things: string) =>
    `${toLink === 1 ? '1 account will' : `${toLink} accounts will`} be linked to ${main} (${already} already ${already === 1 ? 'is' : 'are'}). ${allOf(toLink + already)} will use its ${things}.`, // new wording, owner has not reviewed
  reviewSummarySomePreview: (toLink: number, already: number, main: string, things: string) =>
    `${toLink === 1 ? '1 account would' : `${toLink} accounts would`} be linked to ${main} (${already} already ${already === 1 ? 'is' : 'are'}). ${allOf(toLink + already)} would use its ${things}.`, // new wording, owner has not reviewed
  change: 'Change',
  linkToggle: 'Link',
  updateToggle: 'Update', // over the switches when every account listed is already linked; new wording, owner has not reviewed
  leftAsItIs: 'Left as it is. It stays linked.', // an already linked account switched off on the review; new wording, owner has not reviewed
  nothingToCopy: 'Turn on something to copy.', // new wording, owner has not reviewed
  // Every row of the list would lose the same: said once above it (`many`: "are", else "is").
  // `only`: other things are copied too, and nothing of theirs is replaced.
  eachLoses: (things: string, many: boolean, only: boolean) =>
    `On each account, ${only ? 'only ' : ''}${things} ${many ? 'are' : 'is'} replaced, and kept in a backup.`, // new wording, owner has not reviewed
  notLinking: (n: number) => `Not linking (${n})`,
  differentLoginRow: "Looks like a different Battle.net login. Only link it if it's yours.",
  unexpectedFile: (name: string) =>
    `${name} has an unexpected file where its addon settings go. It will be moved into the backup.`, // CLARITY
  takesOverOtherTool:
    "Another tool linked this account. Linkstone backs up that setup, removes the other tool's link and links it to your main.", // new wording, owner has not reviewed
  readOnly: (name: string, thing: string) => `${name}'s ${thing} file is locked (read-only). Replace it anyway?`,
  replaceIt: 'Replace it',
  skip: 'Skip',
  willReplace: 'Will be replaced',
  willSkip: 'Will be left as it is',
  gameOpenLine: (version: string) => `World of Warcraft (${version}) is open. Close it before linking. Linkstone waits for you.`,
  battleNetLine: (version: string) => `Battle.net is updating ${version}. Linkstone waits for it to finish.`, // new wording, owner has not reviewed
  footerBackedUp: 'Everything replaced is backed up first. You can undo it from History.',
  answerFirst: (name: string) => `Answer the question on ${name} first.`,
  turnOnOne: 'Turn on at least one account to link.',
  nothingToLink: 'Turn on at least one thing to link.', // new wording, owner has not reviewed
  cantLinkHere: "Can't link here. See above.",
  linkNow: 'Link now',

  // One review for every version (the owner's decision 3). All new wording, owner has not reviewed.
  linkAllVersions: 'Link all versions', // the entry under the version list in the rail
  // `main` is the main's name when every version has the same one; otherwise each version's own main.
  allSummary: (n: number, where: number | string, main: string | null, preview = false) =>
    `${onVersions(n, where)} ${preview ? 'would' : 'will'} use ${main ? `${main}'s` : "their main's"} setup.`,
  // Every account switched on is already linked: what the run still copies (`things` null: nothing more).
  allSummaryLinked: (n: number, where: number | string, main: string | null, things: string | null, preview = false) =>
    `${onVersions(n, where)} ${n === 1 ? 'is' : 'are'} already linked to ${main ?? 'their main'}. ${
      things
        ? `This ${preview ? 'would copy' : 'copies'} ${main ? 'its' : "the main's"} ${things} to ${n === 1 ? 'it' : 'them'}.`
        : `Nothing more ${preview ? 'would' : 'will'} be copied.`
    }`,
  allCardToLink: (n: number, preview = false) => `${n === 1 ? '1 account' : `${n} accounts`} ${preview ? 'would' : 'will'} be linked.`,
  showAccounts: (n: number) => (n === 1 ? 'Show the account' : `Show the ${n} accounts`),
  versionLeftOut: (version: string) => `${version} is left out this time.`,
  allPickFirst: (version: string) => `Pick a main for ${version} first.`,
  pickAMain: 'Pick a main',
  allNeedsAnswer: (version: string) => `Something on ${version} needs your answer first.`,
  reviewVersion: (version: string) => `Review ${version}`,
  allGameOpen: (version: string) => `World of Warcraft (${version}) is open. Close it first to include ${version}.`,
  /** The eyebrow while one of several versions runs: "Retail · 1 of 2". */
  versionOfMany: (version: string, at: number, of: number) => `${version} · ${at} of ${of}`,
  theirMain: 'their main',
  allPartTitle: (done: number, total: number) => `${done} of ${total} versions done.`,
  allStoppedAt: (version: string, notStarted: number) =>
    `Linkstone stopped at ${version}${
      notStarted === 0 ? '.' : `, so ${notStarted === 1 ? 'the version after it was' : `the ${notStarted} versions after it were`} not started.`
    }`,
  allUndoEach: 'Each version is its own change in History, with its own Undo.',
  allUpdatedN: (n: number) => `${accounts(n)} updated`,
  allPlanChanged: 'Something in the WoW folder changed since the review, so nothing was done here.',
  allNowNeedsAnswer: 'Something here now needs your answer first, so nothing was done.',
  allCancelled: 'Cancelled while it waited for the game. Nothing was changed here.',

  // ---- The link flow, one decision per page (the owner's picture, 2026-12-09).
  // All new wording, owner has not reviewed.
  stagesLabel: 'Steps',
  stageMain: 'Main',
  stageAccounts: 'Accounts',
  stageCopy: 'What to copy',
  /** Read out after a finished stage's name; never on screen. */
  stageDone: ', done', // new wording, owner has not reviewed
  accountsTitle: 'Choose accounts to link',
  // The accounts page says nothing about what is copied: how many, and to which main.
  accountsSummary: (n: number, already: number, main: string, preview = false): string =>
    n === 0
      ? 'No accounts will be linked yet.'
      : already >= n
        ? `${n === 1 ? '1 account is' : `${n} accounts are`} already linked to ${main}.`
        : `${(n - already) === 1 ? '1 account' : `${n - already} accounts`} ${preview ? 'would' : 'will'} be linked to ${main}${
            already > 0 ? ` (${already} already ${already === 1 ? 'is' : 'are'})` : ''
          }.`,
  allAccountsLinked: (n: number, where: number | string, main: string | null) =>
    `${onVersions(n, where)} ${n === 1 ? 'is' : 'are'} already linked to ${main ?? 'their main'}.`,
  skipVersion: (version: string) => `Skip ${version}`,
  copyTitle: 'Choose what to copy',
  copyIntro: 'Addon settings are always linked. These are copied from your main as well.',
  selectAll: 'Select all',
  clearAll: 'Clear all',
  everyAccount: 'every account',
  // Under a thing on "Choose what to copy", naming the accounts (`who`: "WoW2 and WoW3", or
  // "every account"), and the version (`where`) when more than one is in the run.
  copyNewerOne: (name: string, thing: string, many: boolean, where: string | null) =>
    `${where ? `On ${where}, ` : ''}${name}'s ${thing} ${many ? 'were' : 'was'} changed more recently than your main's.`,
  copyNewer: (who: string, thing: string, many: boolean, where: string | null) =>
    `${where ? `On ${where}, ${thing}` : capFirst(thing)} on ${who} ${many ? 'were' : 'was'} changed more recently than your main's.`,
  copyHeldFewer: (thing: string, who: string | null, where: string | null) =>
    `${where ? `On ${where}, ${thing}` : capFirst(thing)} not copied${who ? ` to ${who}` : ''}: your main has far fewer.`,
  copyHeldReset: (thing: string, many: boolean, where: string | null) =>
    `${where ? `On ${where}, ${thing}` : capFirst(thing)} not copied: your main's ${thing} ${many ? 'look as if they were' : 'looks as if it was'} reset.`,
  copyReadOnlyLeft: (name: string, thing: string, many: boolean, where: string | null) =>
    `${where ? `On ${where}, ` : ''}${name}'s ${thing} ${many ? 'are' : 'is'} read-only and will be left alone.`,
  copyReadOnlyReplacing: (name: string, thing: string, many: boolean, where: string | null) =>
    `${where ? `On ${where}, ` : ''}${name}'s ${thing} will be replaced, though ${many ? 'they are' : 'it is'} read-only.`,
  copyReplacedOn: (who: string, where: string | null) => `Replaced on ${who}${where ? ` on ${where}` : ''}, and kept in a backup.`,
  copyAddonReplacedOn: (who: string, where: string | null) => `Addon settings are replaced on ${who}${where ? ` on ${where}` : ''}, and kept in a backup.`,
  // What a switch here does: it is saved, the same choice as in Settings.
  copyKept: 'Kept for next time. Also in Settings.',
  // The accessible names of "Select all" and "Clear all": what they act on.
  selectAllN: (n: number) => `Select all ${n}`,
  clearAllN: (n: number) => `Clear all ${n}`,
  // The look-only build's footer on "Choose what to copy": the switches there are still saved.
  previewFooterKept: 'A preview: nothing here changes your game. What you choose is still kept.',
  // "Choose what to copy" says how many accounts are linked or brought up to date, and no more.
  copySummary: (toLink: number, already: number, where: number | string | null, main: string | null, preview = false): string => {
    const on = (n: number) => (where === null ? accounts(n) : onVersions(n, where));
    const will = preview ? 'would' : 'will';
    const to = main ?? 'their main';
    if (toLink + already === 0) return 'No accounts will be linked yet.';
    if (toLink === 0) return `${on(already)} already linked to ${to} ${will} be brought up to date.`;
    if (already === 0) return `${on(toLink)} ${will} be linked to ${to}.`;
    return `${on(toLink + already)}: ${toLink} ${will} be linked to ${to}, and ${already} already linked ${will} be brought up to date.`;
  },
  // Opened from "Link all versions" ("Review Retail"): this flow links that version only.
  thisVersionOnly: (version: string) => `This links ${version} only. The other versions wait in Link all versions.`,
  linkVersionNow: (version: string) => `Link ${version} now`,
  updateOn: (n: number, version: string) => `Update ${accounts(n)} on ${version}`,
  linkOtherVersions: 'Link the other versions',
  // A card whose plan had to be read again (the WoW folder changed, or the main is not the one recorded).
  cardReread: (version: string) => `Something on ${version} changed, so this is how it stands now.`,
  // A version that left the run on "Choose what to copy".
  allPlanFailed: (version: string) => `Linkstone couldn't read what would change on ${version}, so it is left out. Go back to try again.`,
  // What the question is, for a version its own flow must ask about.
  allAsksMain: (version: string, name: string) => `${version} needs your answer first: your accounts already use ${name}'s addon settings.`,
  allAsksCopy: (version: string, thing: string, than: string | null) =>
    `${version} needs your answer first: your main has far fewer ${thing} than ${than ?? 'before'}.`,
  // A Link-all card's accounts already linked, true to what the copy switches will do (`updated`: how many are brought up to date).
  allCardAlreadyLinked: (n: number, updated: number) =>
    `${n === 1 ? '1 account is' : `${n} accounts are`} already linked. ${
      updated === 0 ? (n === 1 ? 'It stays linked.' : 'They stay linked.') : updated === n ? (n === 1 ? 'It stays linked and is brought up to date.' : 'They stay linked and are brought up to date.') : `They stay linked, and ${updated} ${updated === 1 ? 'is' : 'are'} brought up to date.`
    }`,
  // An old install named where it has no "Old install" line under its name (its page title, History, Backups, the narrow rail's tooltip).
  oldInstallName: (version: string) => `${version} (old install)`,
  // Merged game options: a count per account, never a settings browser (COPY-OPTIONS 6).
  copySettingCounts: (parts: { n: number; who: string }[]) =>
    `${joinList(parts.map((p, i) => (i === 0 ? `${p.n} ${p.n === 1 ? 'setting changes' : 'settings change'} on ${p.who}` : `${p.n} on ${p.who}`)))}.`,
  // The version list (DECISIONS 2026-12-09, late: versions can be hidden, and an old install is shown).
  oldInstall: 'Old install', // the quiet second line under an old install's name; the owner's picture
  hide: 'Hide', // the owner's picture
  hideVersion: (version: string) => `Hide ${version}`, // its name for screen readers; new wording, owner has not reviewed
  showVersion: (version: string) => `Show ${version}`, // its name for screen readers; new wording, owner has not reviewed
  hiddenLine: 'Hidden', // the line at the bottom of the versions, with the count; the owner's picture
  hiddenTip: (n: number) => `${plural(n, 'version', 'versions')} hidden`, // the narrow rail's tooltip; new wording, owner has not reviewed
  lastVersionShown: "The last version shown can't be hidden.", // new wording, owner has not reviewed
  // An old install removed from the list (DECISIONS 2026-12-10): only in Settings, to put back.
  // The owner approved the words "Remove from list"; the row button is shortened to "Remove" for
  // width, with the full meaning in its name for screen readers and its tooltip. Awaiting his word.
  removeVersion: 'Remove', // the button on an old install's row, in place of Hide; new wording, owner has not reviewed
  removeVersionName: (version: string) => `Remove ${version} from the list`, // its name for screen readers; new wording, owner has not reviewed
  removeTip: () => `Stops showing it here and leaves it out of linking and backups. Nothing on your ${pc()} is deleted. Put it back in Settings.`, // the button's tooltip and description; new wording, owner has not reviewed
  lastVersionShownRemove: "The last version shown can't be removed.", // new wording, owner has not reviewed
  notAnOldInstall: 'Only an old install can be removed from the list.', // new wording, owner has not reviewed
  removedHeading: 'Removed from the list', // the Settings section; new wording, owner has not reviewed
  removedHint: () => `These old installs aren't shown in the list. Nothing on your ${pc()} was deleted.`, // new wording, owner has not reviewed
  putBackVersionButton: 'Put back', // new wording, owner has not reviewed
  putBackVersion: (version: string) => `Put back ${version}`, // its name for screen readers; new wording, owner has not reviewed

  // ---------------------------------------------------------------- linking
  linkingTitle: (n: number) => `Linking ${accounts(n)}`,
  updatingTitle: (n: number) => `Updating ${accounts(n)}`, // new wording, owner has not reviewed
  fixingTitle: (n: number) => `Fixing ${accounts(n)}`, // new wording, owner has not reviewed
  changingMainTitle: 'Changing main', // new wording, owner has not reviewed
  unlinkingTitle: (n: number) => `Unlinking ${accounts(n)}`, // new wording, owner has not reviewed
  bringingBackTitle: (n: number) => `Bringing back ${accounts(n)}`, // new wording, owner has not reviewed
  progressOf: (done: number, total: number) => `${done} of ${total}`,
  step: {
    waiting: 'Waiting',
    backingUp: 'Backing up',
    linking: 'Linking',
    updating: 'Updating',
    fixing: 'Fixing',
    bringingBack: 'Bringing back',
    puttingBack: 'Putting back', // an account put back after a failure; new wording, owner has not reviewed
    unlinking: 'Unlinking', // new wording, owner has not reviewed
    checking: 'Checking',
    linked: 'Linked',
    updated: 'Updated',
    fixed: 'Fixed',
    broughtBack: 'Brought back',
    unlinked: 'Unlinked', // new wording, owner has not reviewed
    notChanged: 'Not changed',
  },
  largeBackup: 'Large backup, still working', // MOTION.md 3, proposal
  waitGame: (version: string) => `Close World of Warcraft (${version}) to continue. This carries on by itself once it's closed.`,
  waitBattleNet: (version: string) => `Battle.net is updating ${version}. This carries on when it finishes.`,
  waitResumed: 'World of Warcraft closed. Carrying on.', // MOTION.md 3, proposal
  nothingChangedYet: 'Nothing has changed yet.',
  keepGameClosed: 'Keep World of Warcraft closed until this finishes.', // POLISH 5.3 suggestion; new wording, owner has not reviewed
  closingMidRun: (name: string) => `Linkstone is finishing ${name}. It will close when that's done.`,

  // ---------------------------------------------------------------- linked
  linkedTitle: (n: number, main: string) =>
    `Linked. ${n === 1 ? '1 account now uses' : `${n} accounts now use`} ${main}'s setup.`,
  partLinked: (done: number, total: number) => `${done} of ${total} linked.`,
  updatedTitle: (n: number) => `Updated. ${n === 1 ? '1 account now has' : `${n} accounts now have`} your main's latest setup.`, // new wording, owner has not reviewed
  fixedTitle: (n: number) => `Fixed. ${n === 1 ? '1 account is' : `${n} accounts are`} linked again.`, // new wording, owner has not reviewed
  partFixed: (done: number, total: number) => `${done} of ${total} fixed.`, // new wording, owner has not reviewed
  partUpdated: (done: number, total: number) => `${done} of ${total} updated.`, // new wording, owner has not reviewed
  mainChangedDone: (name: string) => `${name} is now your main.`,
  unlinkedTitle: (n: number) => `Unlinked ${accounts(n)}. Each keeps its own copy now.`, // new wording, owner has not reviewed
  undoneTitle: (n: number) => `Undone. ${n === 1 ? '1 account is as it was' : `${n} accounts are as they were`} before.`, // new wording, owner has not reviewed
  // What is true after an undo (DIRECTION ruling 15). `names` from `undoNames`; `many`: more than one account.
  ownSettingsAgain: (names: string, many: boolean) => `${names} ${many ? 'use their' : 'uses its'} own settings again.`, // new wording, owner has not reviewed
  stillLinkedAfterUndo: (names: string, many: boolean) =>
    `${names} ${many ? 'are' : 'is'} linked to your main, as ${many ? 'they were' : 'it was'} before that change.`, // new wording, owner has not reviewed
  /** Three names or fewer by name; otherwise "All 8 accounts" (every account in the undo) or "5 accounts". */
  undoNames: (names: string[], total: number) =>
    names.length <= 3 ? joinList(names) : names.length === total ? `All ${accounts(names.length)}` : accounts(names.length), // new wording, owner has not reviewed
  tipLogIn: 'Log in on each account once, then log out normally, so the game keeps the new keybinds and macros.', // new wording, owner has not reviewed
  tipInStep:
    'Addon settings stay in step by themselves. When you change keybinds, macros or HUD layout on your main, Linkstone offers to update the others.',
  tipTwoAtOnce:
    'Playing two at once? The one you close last saves addon settings for all of them. Change settings on your main and close it last.', // new wording, owner has not reviewed
  leftAlone: (n: number) => (n === 1 ? '1 thing was left alone' : `${n} things were left alone`), // CLARITY fix 15
  mainHasNoMacros: "Your main has no saved macros yet, so other accounts' macros were left as they are.",
  mainFileEmpty: (thing: string) => `Your main's ${thing} file is empty, so it wasn't copied.`,
  characterKeybinds: (n: number) => `${plural(n, 'character uses', 'characters use')} their own keybinds, so those weren't changed.`,
  keybindsBroughtBack: (name: string) =>
    `${name}'s old keybinds are back. If you've logged in on ${name} since it was linked, the game may bring your main's back from Blizzard's servers.`,
  offerTitle: 'Tell me if a game update breaks a link',
  offerBody: () => `Linkstone can check when you sign in to ${signIn()}.`,
  turnOn: 'Turn on',
  offerOn: 'Turned on. You can change this in Settings.',
  next: (version: string) => `Next: ${version}`,
  putBack: 'Put back as it was.',
  // One account refused because one of its files was locked after the review (`planChanged` on a failed account).
  accountPlanChanged: (name: string) => `Something about ${name} changed after you reviewed it, so nothing was changed on it.`, // new wording, owner has not reviewed
  reviewAgain: 'Review again', // new wording, owner has not reviewed
  reviewAgainFor: (name: string) => `Review ${name} again`, // its name for screen readers; new wording, owner has not reviewed

  // ---------------------------------------------------------------- errors
  nothingWasChanged: 'Nothing was changed.', // DIRECTION ruling 10
  // The core names every program it finds holding files, joined with ", ".
  fileInUseKnown: (name: string, program: string, verb = 'link') => {
    const list = program.split(/,\s*/).filter(Boolean);
    const who = joinList(list);
    return `Couldn't ${verb} ${name}: ${who} ${list.length > 1 ? 'have' : 'has'} some of its files open. Close ${who}, then press Try again.`;
  },
  // No program named: a file is held, or the folder itself is (new wording, owner has not reviewed).
  fileInUseUnknown: (name: string, verb = 'link') =>
    `Couldn't ${verb} ${name}: something is using its files or its folder. Close your addon manager and any ${fileManager()} windows in the WoW folder, then press Try again.`,
  // macOS and Linux: new wording, owner has not reviewed.
  accessDenied: (name: string) =>
    bySystem(
      `Windows won't let Linkstone change ${name}'s settings. They may belong to another Windows user on this PC. Sign in as the person who installed WoW, or copy the report.`,
      `macOS won't let Linkstone change ${name}'s settings. They may belong to another user on this Mac. Sign in as the person who installed WoW, or copy the report.`,
      `Linkstone isn't allowed to change ${name}'s settings. They may belong to another user on this computer. Sign in as the person who installed WoW, or copy the report.`,
    ),
  // macOS (MAC.md 4, the EACCES case) and Linux (the folder belongs to another user): new wording, owner has not reviewed.
  get programFilesNoPermission() {
    return bySystem(
      "Windows won't let Linkstone change files in this WoW folder, usually because WoW is set to run as administrator. Copy the report and send it to whoever helps you.",
      "macOS won't let Linkstone change files in this WoW folder. Blizzard's steps for resetting game folder permissions usually fix it. Copy the report and send it to whoever helps you.",
      "Linkstone isn't allowed to change files in this WoW folder, usually because it belongs to another user on this computer. Copy the report and send it to whoever helps you.",
    );
  },
  // macOS counterparts: coordinator's wording, owner has not reviewed. Linux has no such
  // protection; should a refusal like it come, it is said plainly with no button (new wording,
  // owner has not reviewed).
  get ransomware() {
    return bySystem(
      'Windows security blocked Linkstone from changing your WoW folder.',
      'macOS privacy protection blocked Linkstone from changing your WoW folder.',
      'Something on this computer blocked Linkstone from changing your WoW folder.',
    );
  },
  get ransomwareHow() {
    return bySystem(
      'Open Windows Security > Virus & threat protection > Ransomware protection > Allow an app, add Linkstone, then press Try again.',
      'Open System Settings > Privacy & Security > Files and Folders, allow Linkstone, then press Try again.',
      'Check that your user owns the WoW folder and can change it, then press Try again.',
    );
  },
  /** The button that opens the system's page for it; none on Linux. */
  get openWindowsSecurity(): string | null {
    // CLARITY fix 8; the macOS label is new wording, owner has not reviewed.
    return bySystem<string | null>('Open Windows Security', 'Open System Settings', null);
  },
  // An empty drive name (macOS, Linux) leaves the place out. New wording where it is empty, owner has not reviewed.
  notEnoughSpace: (d: string, need: string, free: string) =>
    `Linkstone needs ${need} free${onDrive(d)} and there is ${free}. Free up some space, then press Try again.`, // CLARITY fix 8
  notEnoughSpaceUnlink: (n: number, need: string, d: string, free: string) =>
    `Unlinking ${accounts(n)} needs ${need}, so each keeps its own copy. ${named(d) ? `${capFirst(driveWord())} ${d} has ${free} free.` : `There is ${free} free.`}`,
  busy: 'Linkstone is already making a change in another step. Try again once it has finished.', // new wording, owner has not reviewed
  refusedUnknown: "Linkstone couldn't start this. Try again, or copy the report for whoever helps you.", // new wording, owner has not reviewed
  planChangedReview:
    "Something in the WoW folder changed since this was checked, so nothing was done yet. This is what will change now.", // new wording, owner has not reviewed
  planChangedHome: 'Something in the WoW folder changed, so nothing was done. Here is how things stand now.', // new wording, owner has not reviewed
  unknownError: (name: string, verb = 'link') => `Couldn't ${verb} ${name}. It was put back as it was. Press Try again, or copy the report.`,

  // A command that was rejected (new wording, owner has not reviewed).
  readFailed: (what: string) => `Linkstone couldn't read ${what}`,
  // A read never changes anything, so it does not say so (POLISH 5.6.6).
  readFailedBody: 'Try again, or copy the report for whoever helps you.', // new wording, owner has not reviewed
  readWhat: {
    scan: 'your World of Warcraft folders',
    version: 'this version',
    plan: 'what would change',
    characters: 'the characters',
    history: 'History',
    undo: 'what this undo would bring back',
  },
  // True in every build, including an old look-only copy after a build with changes ships (IMPROVEMENTS 1.15).
  previewOnly: 'This copy of Linkstone can only look. It changes nothing.', // new wording, owner has not reviewed
  previewFooter: 'A preview: nothing here changes your game.', // new wording, owner has not reviewed
  stoppedTitle: 'Linkstone stopped before finishing',
  stoppedBody: 'Some changes may have been made. History shows what changed and can undo it. Copy the report for whoever helps you.',
  openHistory: 'Open History',
  gameRunningRefused: (version: string) => `World of Warcraft (${version}) is open. Close it, then press Try again.`,
  otherWindowRefused: 'Linkstone is already working in another window. Finish there, then press Try again.',
  notSaved: "Linkstone couldn't save that. Try again, or copy the report.",

  // ---- round 3 (new wording, owner has not reviewed)
  notBuiltYet: "This isn't in Linkstone yet. Nothing was changed.",
  mainChangedSince: 'This was made under another main. Change the main back to undo it.',
  mainChangedSinceThen: (main: string) => `This was made when ${main} was your main. Change the main back to ${main} to undo it.`, // new wording, owner has not reviewed
  // A run stopped because the main's settings folder changed under it.
  mainFolderChangedTitle: "Stopped: your main's settings changed",
  mainFolderChangedBody: (main: string, puttingBack: string | null) =>
    `${main}'s addon settings folder changed while Linkstone was working, so it stopped. ${
      puttingBack ? `${puttingBack} was put back as it was, and the` : 'The'
    } other accounts weren't touched. Check again to see where things stand.`,
  // The same on the finished screen for all versions, where there is no Check again button.
  allMainFolderChanged: (main: string, puttingBack: string | null) =>
    `${main}'s addon settings folder changed while Linkstone was working, so it stopped. ${
      puttingBack ? `${puttingBack} was put back as it was, and the` : 'The'
    } other accounts weren't touched.`, // new wording, owner has not reviewed
  notStarted: 'Not started',
  yourMain: 'Your main',
  putBackStep: 'Put back',
  // Attention: something recovery or a run found that matched nothing. One headline per kind.
  attentionTitle: (kind: string, name: string, file?: string): string => {
    const whose = name ? `${name}'s` : 'Some';
    switch (kind) {
      case 'settingsInTwoPlaces':
        return `${whose} settings are in two places`;
      case 'copiedFile':
        // The game's file names are never shown; the file is named by what it holds.
        return file ? `A copy of ${name ? `${name}'s ` : 'a '}${file} file was left behind` : 'A copied file was left behind';
      case 'unexpectedTempItem':
        return 'Linkstone found something left from an unfinished change';
      case 'oldLinkGone':
        return name ? `${name}'s old link has gone` : 'An old link has gone';
      case 'changed':
        return name ? `${name}'s settings changed while Linkstone was working` : 'Something changed while Linkstone was working';
      default:
        return 'Linkstone found something it did not expect';
    }
  },
  nothingLost: 'Nothing was lost.',
  attentionIntro: 'Linkstone only looks at this version until this is sorted out.',
  // Plan notes on the review.
  usedByOthers: (n: number, name: string) =>
    `${n === 1 ? '1 other account uses' : `${n} other accounts use`} ${name}'s settings now, as if it were a main. ${n === 1 ? 'It' : 'They'} will use your main's instead.`,
  // On Linux the same note means something else: the game, through Wine, reads names without
  // regard to capital letters, so two names that differ only in capitals are one name to it.
  // The Linux line is new wording the owner has not reviewed.
  get caseSensitiveFolder() {
    return bySystem(
      "Left out: its folder treats capital letters as different, which Linkstone can't link safely.",
      "Left out: its folder treats capital letters as different, which Linkstone can't link safely.",
      "Left out: two names in its folder differ only in capital letters, which Linkstone can't link safely.",
    );
  },
  resetByGameUpdate: "A game update emptied this account's settings. Linking it again.",
  linksInsideKept: (n: number) => (n === 1 ? 'A link inside its settings folder is kept as it is.' : `${n} links inside its settings folder are kept as they are.`),
  // History.
  adoptedLine: (names: string, many: boolean) =>
    `${names} ${many ? 'were' : 'was'} already linked by another tool. Unlinking gives ${many ? 'each' : 'it'} its own copy back.`,
  movedBackLine: (when: string) => `Moved back into place by the undo of ${when}.`,
  storageHowNoBackup: 'They stay until you delete them. Uninstalling WoW deletes them too.',

  // ---------------------------------------------------------------- home
  history: 'History',
  settings: 'Settings',
  sectionMain: 'Main',
  sectionLinked: 'Linked accounts',
  sectionNotLinked: (n: number) => `Not linked (${n})`,
  sectionAccounts: 'Accounts', // not-set-up versions have no main yet; new wording, owner has not reviewed
  // Nothing about checking on every start: it should just be true, never a promise on screen.
  foundLinked: (main: string) => `Linkstone found your accounts already linked to ${main}.`, // new wording, owner has not reviewed
  railNeeds: (version: string, sentence: string) => `${version}: ${sentence}`,

  // Card sentences (FLOW 2.3)
  allLinked: (n: number) => `All ${accounts(n)} linked`,
  // Only the linked others, never the main (IMPROVEMENTS 1.4).
  linkedTo: (n: number, main?: string) =>
    n === 0 ? (main ? `No other accounts linked to ${main}` : 'No accounts linked') : `${accounts(n)} linked${main ? ` to ${main}` : ''}`, // new wording, owner has not reviewed
  noneLinkedTo: (main?: string) => (main ? `No accounts are linked to ${main}` : 'No accounts are linked'), // new wording, owner has not reviewed
  updateDoes: (things: string, n: number) => `Copies your main's ${things} to ${accounts(n)}. Backed up first.`, // new wording, owner has not reviewed
  fixDoes: (n: number) => `Links ${n === 1 ? 'it' : `the ${n} accounts`} to your main again. Backed up first.`, // new wording, owner has not reviewed
  reviewLinked: 'See what will change', // new wording, owner has not reviewed
  // `things`: what else the copy switches bring (null when only addon settings are on).
  foundLinkedShort: (things: string | null) =>
    `Linkstone found these accounts already linked.${things ? ` It can also bring their ${things} into line with your main's.` : ''}`, // POLISH 5.5.3; new wording, owner has not reviewed
  unlinkOne: 'Unlink one account', // new wording, owner has not reviewed
  unlinkOneHint: 'Choose an account, then keep a copy or put back what it had.', // new wording, owner has not reviewed
  changeShort: 'Change', // beside the "Main" label (POLISH 8.3)
  gameOptions: 'Game options', // COPY-OPTIONS 6; new wording, owner has not reviewed
  gameOptionsHint: 'Copied settings take effect the next time you log in on that account; log out normally so the game keeps them.', // COPY-OPTIONS 6 wording; owner has not reviewed
  gameSettingsFile: 'game settings', // a copied Config.wtf named by what it holds
  settingsFileRefused: "Its game options file couldn't be read as settings, so its game options are left as they are.", // new wording, owner has not reviewed
  /**
   * One sentence per `settingsFileRefused` reason (`tooLarge`, `notAPlainFile`, `composedCheckFailed`,
   * `readOnly`); `whose` is "this account's" on the review row, "WoW3's" in the finished notes.
   * New wording, owner has not reviewed.
   */
  settingsRefusedFor: (reason: 'readOnly' | 'tooLarge' | 'notAPlainFile' | 'composedCheckFailed', whose: string) =>
    ({
      readOnly: `Game options left alone: ${whose} game settings file is read-only.`,
      tooLarge: `Game options left alone: ${whose} game settings file is too large to be a settings file.`,
      notAPlainFile: `Game options left alone: ${whose} game settings file isn't an ordinary file.`,
      composedCheckFailed: `Game options left alone: the merged settings failed their check, so ${whose} file is exactly as it was.`,
    })[reason],
  settingsRefusedMainFor: (reason: 'readOnly' | 'tooLarge' | 'notAPlainFile' | 'composedCheckFailed') =>
    ({
      readOnly: "Your main's game settings file is read-only; that's fine, it is only read.",
      tooLarge: "Game options aren't copied: your main's game settings file is too large to be a settings file.",
      notAPlainFile: "Game options aren't copied: your main's game settings file isn't an ordinary file.",
      composedCheckFailed: "Game options aren't copied: the merged settings failed their check.",
    })[reason],
  thisAccounts: "this account's",
  settingsFileRefusedMain: "Your main's game options file couldn't be read as settings, so game options aren't copied.", // new wording, owner has not reviewed
  mainLooksResetTitle: (thing: string) => `Copy ${thing} anyway?`, // new wording, owner has not reviewed
  mainLooksReset: (thing: string, before: number, now: number) =>
    `Your main's ${thing} look reset (${before} before, ${now === 0 ? 'none' : now} now). Copy them to your other accounts anyway?`, // coordinator's wording; owner has not reviewed
  // The first-copy question (no "before"): new wording, owner has not reviewed.
  firstCopyTitle: (thing: string) => `Copy your main's ${thing}?`,
  firstCopy: (thing: LinkThing, mainCount: number, name: string, theirs: number) => {
    const unit = countUnit[thing];
    const n = (k: number) => `${k.toLocaleString('en-GB')} ${k === 1 ? unit[0] : unit[1]}`;
    const main = mainCount === 0 ? (unit[2] ? `no saved ${unit[1]}` : `no ${unit[1]}`) : n(mainCount);
    return `Your main has ${main}; ${name} has ${theirs.toLocaleString('en-GB')}. Copy your main's ${thingName[thing]} to it anyway?`;
  },
  linkNotRecreated: (account: string) => `An old link in ${account}'s settings folder led nowhere, so it wasn't put back.`, // new wording, owner has not reviewed
  // All new wording, owner has not reviewed.
  backupHoldsLinks: (name: string) => `${name} was left as it is: its backup holds links to other folders, which Linkstone doesn't put back on its own.`,
  // backupPartial as a question: coordinator's wording, owner has not reviewed.
  backupPartialQ: (have: number, total: number) => `${have.toLocaleString('en-GB')} of ${total.toLocaleString('en-GB')} files are still in the backup. Bring back what's there?`,
  questionOf: (at: number, of: number) => `Question ${at} of ${of}`, // new wording, owner has not reviewed
  bringBackWhatsThere: "Bring back what's there",
  dontBringBack: "Don't bring it back",
  linkTargetNotAFolder: (name: string, target: string) => `An old link in ${name}'s settings folder leads to ${target}, which isn't a folder, so it's left as it is.`, // new wording, owner has not reviewed
  sameFolderAsAnother: (name: string) => `${name} uses the same settings folder as another account, so it's left out.`, // new wording, owner has not reviewed
  // Read-only files, never a blocking question (the fourth review): new wording, owner has not reviewed.
  replaceAnyway: 'Replace anyway',
  leaveAlone: 'Leave it alone',
  mainNotUsable: "Your main's settings can't be used right now. Check its page, or pick another main.",
  newMainNeedsFixing: (name: string) => `${name || 'That account'} needs fixing before it can be the main.`,
  notUndoable: "This can't be undone from here.",
  versionLookOnly: (version: string) => `Linkstone can only look at ${version} right now. Its page says why.`,
  notBroughtBack: (name: string) => `${name} won't come back: its backup can't be used.`,
  backupDamaged: (name: string) => `${name} was left as it is: its backup is damaged.`,
  changedLinksDamaged: (name: string) =>
    `The list of links that were inside ${name}'s settings folder is missing or damaged. Linkstone would use its own record instead, which may not match what ${name} had.`,
  changedLinksIntoGame: (name: string) => `An old link in ${name}'s settings folder would now lead into the game folder if it came back.`,
  leaveAsItIs: (name: string) => `Leave ${name} as it is`,
  undoAnyway: 'Undo anyway',
  othersUseAnotherMainTitle: (shared: string) => `Your accounts already use ${shared}'s addon settings`,
  othersUseAnotherMain: (shared: string, picked: string) =>
    `Making ${picked} the main replaces what they all use; ${shared}'s are kept as a backup.`,
  keepAsMain: (name: string) => `Keep ${name} as the main`,
  makeMain: (name: string) => `Make ${name} the main`,
  madeMainAnswer: (picked: string, shared: string) => `${picked} will be the main. ${shared}'s addon settings are kept as a backup.`,
  sharedFirst: 'Choose which account is the main first.',
  tempItemLeft: (path: string) => `One of Linkstone's working folders wasn't empty, so it was left in place: ${path}.`,
  skipThisTime: (thing: string) => `Skip ${thing} this time`, // coordinator's wording; owner has not reviewed
  copyAnyway: 'Copy anyway', // coordinator's wording; owner has not reviewed
  historyFor: (version: string) => `History for ${version}`, // new wording, owner has not reviewed
  unlinkAction: 'Unlink', // new wording, owner has not reviewed
  unlinkHeading: 'Unlink', // new wording, owner has not reviewed
  unlinkTitle: (name: string) => `Unlink ${name}?`, // new wording, owner has not reviewed
  unlinkBody: (name: string, main: string) => `${name} stops following ${main}.`, // new wording, owner has not reviewed
  keepCopy: 'Keep a copy of what it uses now', // new wording, owner has not reviewed
  keepCopyHint: (name: string, main: string) => `${name} gets its own folder holding a copy of ${main}'s addon settings as they are today.`, // new wording, owner has not reviewed
  putBackBefore: 'Put back what it had before linking', // new wording, owner has not reviewed
  putBackBeforeHint: (date: string) => `Its own addon settings and copied files from ${date}, as they were before Linkstone linked it.`, // new wording, owner has not reviewed
  noOlderAdopted: 'It was already linked when Linkstone first saw it, so there is no older copy to put back.', // new wording, owner has not reviewed
  noOlderGone: 'Its backup from before linking is gone, so there is no older copy to put back.', // new wording, owner has not reviewed
  notEnoughSpaceUnlinkOne: (d: string, need: string, free: string) =>
    `Keeping a copy needs ${need} free${onDrive(d)}, and there is ${free}. Free up some space first.`, // new wording, owner has not reviewed
  unlinkSafety: "Your main isn't changed. This is backed up too, so you can undo it from History.", // new wording, owner has not reviewed
  unlinkAllPageBody: (version: string) => `Every account linked to your main on ${version} gets its own copy of what it uses now.`, // new wording, owner has not reviewed
  unlinkAllHistoryHint: "To put one account's old settings back instead, use History.", // new wording, owner has not reviewed
  unlinkingOneTitle: (name: string) => `Unlinking ${name}`, // new wording, owner has not reviewed
  unlinkedOne: (name: string) => `Unlinked ${name}. It keeps its own copy now.`, // new wording, owner has not reviewed
  putBackDone: (name: string, date: string) => `${name} has what it had before ${date}.`, // new wording, owner has not reviewed
  undoWhere: 'You can undo this from History.',
  closingHeld: 'Linkstone is finishing a change. It will close when it is done.', // the app agent's sentence (close_guard.rs) // new wording, owner has not reviewed
  filterAll: 'All',
  versionNoLongerHere: 'No longer installed', // new wording, owner has not reviewed
  today: 'Today',
  yesterday: 'Yesterday', // new wording, owner has not reviewed
  versionGone: "This version isn't installed any more, so its backups went with its game folder.", // new wording, owner has not reviewed
  storageTotal: (size: string) => `Backups use ${size}`, // new wording, owner has not reviewed
  storageSplit: (parts: string) => `${parts}.`, // new wording, owner has not reviewed
  checkedJustNow: 'Checked just now',
  checkedAgo: (ago: string) => `Checked ${ago}`, // new wording, owner has not reviewed
  patchUnlinked: (n: number) => `A game update unlinked ${accounts(n)}`,
  smallFix: (n: number) => (n === 1 ? '1 link needs a small fix' : `${n} links need a small fix`),
  smallFixStake: (names: string) => `${names} still ${names.includes(' and ') ? 'work' : 'works'}, but won't follow your main until it's fixed.`, // new wording, owner has not reviewed
  fixNow: 'Fix now',
  mainChanged: (things: string) => `Your main's ${things} changed`,
  updateN: (n: number) => `Update ${accounts(n)}`,
  newAccount: (name: string) => `New account found: ${name}. Link it to your main?`,
  linkIt: 'Link it',
  notNow: 'Not now',
  notLinkedYet: 'Not linked yet',
  linkAccounts: 'Link accounts',
  linkN: (n: number) => `Link ${accounts(n)}`,
  someNotLinked: (n: number) => (n === 1 ? "1 account isn't linked yet" : `${n} accounts aren't linked yet`),
  settingsReset: (version: string) =>
    `It looks like ${version}'s settings were reset. Your old ones are still in the game folder. Link your accounts again?`,
  linkAgain: 'Link again',
  neverPlayed: () => `Not played on this ${pc()} yet. Play it once, then come back.`,
  onlyOneHome: (version: string) =>
    `Only one account found for ${version}, so there's nothing to link yet. Bought another licence? Log in on it once, then come back.`,
  stakeBroke: (name: string) => `Until it's fixed, addon changes made on ${name} aren't saved.`,
  stakeUnlinked: (names: string, many: boolean) =>
    many
      ? `Until it's fixed, ${names} use their own addon settings, not your main's. Changes made there won't reach your other accounts.`
      : `Until it's fixed, ${names} uses its own addon settings, not your main's. Changes made there won't reach your other accounts.`,
  linkBrokeCard: (name: string) => `${name}'s link broke. The folder it used has moved or gone.`,
  playedWhileUnlinkedCard: (name: string) => `${name} was played while it was unlinked, so it saved its own addon settings.`,
  playedWhileUnlinkedStake: (name: string) =>
    `Fixing replaces them with your main's. ${name}'s are kept and can be brought back.`,
  // No drive name (macOS, Linux): "on a disk that isn't connected"; new wording, owner has not reviewed.
  unpluggedDrive: (name: string, d: string) =>
    named(d) && platform === 'windows'
      ? `${name} is linked to addon settings on ${driveWord()} ${d}, which isn't connected. Link it to your main instead?`
      : `${name} is linked to addon settings on a ${diskWord()} that isn't connected. Link it to your main instead?`,
  outsideFolder: (name: string) => `${name} is linked to a folder outside this game. Link it to your main instead?`,
  linkToMain: 'Link to your main',
  manageThis: 'Let Linkstone manage this', // DIRECTION ruling 11
  leaveIt: 'Leave it',

  // Look-only cards (DESIGN messages kept where FLOW keeps them; CLARITY fix 2 adds the way out)
  lookOnly: (reason: LookOnlyReason, version: string, names: string[], extra: { cloud?: string; newer?: string }): string => {
    const [a = 'WoW1', b = 'WoW3'] = names;
    switch (reason) {
      case 'safeMode':
        return `Linkstone was interrupted last time and couldn't tidy up ${version} on its own. Your game works as normal.`;
      case 'otherWindowsUser':
        return bySystem(
          'Linkstone is running as a different Windows user. Close it and open it normally to make changes.',
          'Linkstone is running as a different user. Close it and open it normally to make changes.', // new wording, owner has not reviewed
          'Linkstone is running as a different user. Close it and open it normally to make changes.', // new wording, owner has not reviewed
        );
      case 'movedByAnotherTool':
        return `${version}'s settings have been moved to another place by another tool. Linkstone only works with them inside the game folder.`;
      case 'restorePointsMoved':
        return `Linkstone's backup folder for ${version} has been moved. Put it back in the game folder to make changes.`;
      case 'otherWindow':
        return `Linkstone is already working on ${version} in another window.`;
      case 'historyDamaged':
        return "Linkstone's record of past changes is damaged. Your settings and game are fine.";
      case 'newerHistory':
        return extra.newer
          ? `A newer Linkstone (${extra.newer}) was used here. Update Linkstone to make changes.`
          : 'A newer Linkstone was used here. Update Linkstone to make changes.';
      case 'programFilesNoPermission':
        return bySystem(
          "Windows won't let Linkstone change files in this WoW folder, usually because WoW is set to run as administrator.",
          "macOS won't let Linkstone change files in this WoW folder.", // new wording, owner has not reviewed
          "Linkstone isn't allowed to change files in this WoW folder, usually because it belongs to another user on this computer.", // new wording, owner has not reviewed
        );
      case 'mainKeptOutside':
        return `${a}'s addon settings are kept in a folder outside the game, set up by another tool. Linkstone can't link to them safely. Pick another main, or undo that setup first.`;
      case 'mainFolderMissing':
        return `${a}'s addon settings folder is missing. Pick another main or bring back a backup.`;
      case 'twoMains':
        return `Your accounts are linked to two different mains, ${a} and ${b}. Pick one. The other's addon settings are kept and can be brought back.`;
      case 'unsupportedDrive':
        return `Can't link accounts here: WoW is on a ${diskWord()} that doesn't allow it.`; // "disk" on macOS and Linux: new wording, owner has not reviewed
      case 'cloudFolder':
        return extra.cloud
          ? `Can't link accounts here: WoW is inside your ${extra.cloud} folder, which keeps copies of everything in it.`
          : "Can't link accounts here: WoW is in a folder that a cloud service keeps copies of.";
      case 'waitingToTidy':
        return "Waiting to finish last time's change."; // CLARITY fix 1
    }
  },
  // A look-only card in two parts (new wording, owner has not reviewed): a short plain
  // headline, then the detail in normal weight. Together they say what lookOnly() says.
  lookOnlyTitle: (reason: LookOnlyReason, version: string, names: string[]): string => {
    const [a = 'WoW1'] = names;
    switch (reason) {
      case 'safeMode':
        return 'Linkstone was interrupted last time';
      case 'otherWindowsUser':
        return bySystem('Linkstone is running as a different Windows user', 'Linkstone is running as a different user', 'Linkstone is running as a different user'); // macOS and Linux: new wording, owner has not reviewed
      case 'movedByAnotherTool':
        return `${version}'s settings were moved by another tool`;
      case 'restorePointsMoved':
        return "Linkstone's backup folder has moved";
      case 'otherWindow':
        return 'Linkstone is open in another window';
      case 'historyDamaged':
        return "Linkstone's record of past changes is damaged";
      case 'newerHistory':
        return 'A newer Linkstone was used here';
      case 'programFilesNoPermission':
        return bySystem("Windows won't let Linkstone change this folder", "macOS won't let Linkstone change this folder", "Linkstone isn't allowed to change this folder"); // macOS and Linux: new wording, owner has not reviewed
      case 'mainKeptOutside':
        return `Can't link to ${a}'s addon settings`;
      case 'mainFolderMissing':
        return `${a}'s addon settings folder is missing`;
      case 'twoMains':
        return 'Your accounts are linked to two different mains';
      case 'unsupportedDrive':
      case 'cloudFolder':
        return "Can't link accounts here";
      case 'waitingToTidy':
        return "Waiting to finish last time's change";
    }
  },
  lookOnlyBody: (reason: LookOnlyReason, version: string, names: string[], extra: { cloud?: string; newer?: string }): string | null => {
    const [a = 'WoW1', b = 'WoW3'] = names;
    switch (reason) {
      case 'safeMode':
        return `It couldn't tidy up ${version} on its own. Your game works as normal.`;
      case 'otherWindowsUser':
        return 'Close it and open it normally to make changes.';
      case 'movedByAnotherTool':
        return 'Linkstone only works with them inside the game folder.';
      case 'restorePointsMoved':
        return `Put the ${version} backup folder back in the game folder to make changes.`;
      case 'otherWindow':
        return `It's already working on ${version} there.`;
      case 'historyDamaged':
        return 'Your settings and game are fine.';
      case 'newerHistory':
        return extra.newer ? `Update Linkstone to ${extra.newer} or later to make changes.` : 'Update Linkstone to make changes.';
      case 'programFilesNoPermission':
        return bySystem(
          'Usually this is because WoW is set to run as administrator.',
          "Blizzard's steps for resetting game folder permissions usually fix it.", // new wording, owner has not reviewed
          'Usually this is because the folder belongs to another user on this computer.', // new wording, owner has not reviewed
        );
      case 'mainKeptOutside':
        return `They're kept in a folder outside the game, set up by another tool. Pick another main, or undo that setup first.`;
      case 'mainFolderMissing':
        return 'Pick another main or bring back a backup.';
      case 'twoMains':
        return `${a} and ${b} are both set up as a main. Pick one. The other's addon settings are kept and can be brought back.`;
      case 'unsupportedDrive':
        return `WoW is on a ${diskWord()} that doesn't allow it.`; // "disk" on macOS and Linux: new wording, owner has not reviewed
      case 'cloudFolder':
        return extra.cloud ? `WoW is inside your ${extra.cloud} folder, which keeps copies of everything in it.` : 'WoW is in a folder that a cloud service keeps copies of.';
      case 'waitingToTidy':
        return null;
    }
  },
  // The how-to under a look-only card (CLARITY fix 2), where the way out is outside Linkstone.
  lookOnlyHow: (reason: LookOnlyReason, version: string, names: string[]): string | null => {
    const [a = 'WoW1'] = names;
    switch (reason) {
      case 'safeMode':
      case 'historyDamaged':
      case 'programFilesNoPermission':
        return 'Copy the report and send it to whoever helps you.';
      case 'otherWindowsUser':
        // CLARITY; macOS (nothing to add) and Linux: new wording, owner has not reviewed.
        return bySystem<string | null>('This usually means it was opened with Run as administrator.', null, 'This usually means it was started with sudo.');
      case 'movedByAnotherTool':
        return `Move ${version}'s settings back with the tool that moved them, then press Check again.`; // new wording, owner has not reviewed
      case 'restorePointsMoved':
        return `It belongs in a folder called Linkstone, inside ${version}'s game folder.`; // new wording, owner has not reviewed
      case 'otherWindow':
        return 'Use that window, or close it and press Check again.';
      case 'newerHistory':
        return null;
      case 'mainKeptOutside':
        return `To undo that setup, remove the link your other tool made for ${a}, then press Check again.`; // CLARITY fix 2
      case 'mainFolderMissing':
      case 'twoMains':
        return null;
      case 'unsupportedDrive':
        return `Move WoW to another ${diskWord()} with Battle.net's Settings > Game install, then press Check again.`; // "disk" on macOS and Linux: new wording, owner has not reviewed
      case 'cloudFolder':
        return "Move WoW out of that folder with Battle.net's Settings > Game install, then press Check again.";
      case 'waitingToTidy':
        return `Close World of Warcraft (${version}) so it can tidy up. Nothing else changes until then.`; // new wording, owner has not reviewed
    }
  },
  chooseMain: 'Choose one main', // new wording, owner has not reviewed
  pickAnotherMain: 'Pick another main',
  undoFromHistory: 'Undo from History',
  showGameFolder: (version: string) => `Show the ${version} folder`,

  // ---------------------------------------------------------------- notices
  interrupted: 'Linkstone was interrupted last time.',
  interruptedPutBack: (name: string) => `${name} was put back as it was.`,
  interruptedFinished: (name: string) => `${name}'s link was finished.`,
  interruptedGameOpen: (version: string) =>
    `Linkstone was interrupted last time. Close World of Warcraft (${version}) so it can tidy up.`,
  preferencesReadOnly: () => `Linkstone can't save its preferences on this ${pc()}. Everything else still works.`,
  // macOS: coordinator's wording, owner has not reviewed. Linux: new wording, owner has not reviewed.
  get runFromZip() {
    return bySystem(
      'Unzip Linkstone first, then open it from there.',
      'Move Linkstone to your Applications folder, then open it again.',
      'Extract Linkstone first, then open it from there.',
    );
  },
  get runFromZipHow() {
    return bySystem(
      'In File Explorer, right-click the zip, choose Extract All, then open Linkstone from the new folder.',
      'In Finder, drag Linkstone into Applications, quit this copy, then open Linkstone from Applications.',
      'In your file manager, extract the archive, quit this copy, then open Linkstone from the new folder.',
    );
  },
  /**
   * Settings, on the preview systems (DECISIONS 2026-12-10, night, item 4); none on Windows.
   * The Mac label as DESIGN.md had it, then the advice; the second sentence and the Linux line
   * are new wording, owner has not reviewed.
   */
  get previewNote(): string | null {
    return bySystem<string | null>(
      null,
      'Mac: preview, not tested with the game. Use Back up now before you link.',
      'Linux: preview, not yet tried on a real install. Use Back up now before you link.',
    );
  },
  /** The system notification from the sign-in check (sent by the Rust side). */
  updateNotice: (version: string) => `A game update unlinked your ${version} accounts. Open Linkstone to fix it.`,

  // ---------------------------------------------------------------- accounts
  andMore: (n: number) => `and ${n} more`,
  noCharactersYet: 'No characters yet',
  classSource: "Class is read from the game's Adventure Guide setting.", // CHARACTERS.md 8.6 wording; owner has not reviewed
  charactersCount: (n: number) => plural(n, 'character', 'characters'), // new wording, owner has not reviewed
  // The game's list counts them, but none has a folder on this PC, so no names can be shown.
  charactersNotHere: (n: number) => `${plural(n, 'character', 'characters')}, none on this ${pc()}`, // new wording, owner has not reviewed
  notPlayedHere: () => `Not played on this ${pc()}`, // docs/CHARACTERS.md
  timeUnknown: 'Unknown', // docs/CHARACTERS.md
  played: (when: string) => `Played ${when}`,
  otherLoginSuffix: 'other login', // CLARITY fix 5: "WoW1 (other login)"
  oldLoginSuffix: 'old login', // new wording, owner has not reviewed

  // Details panel (FLOW 7.3)
  usesFromMain: 'What this account uses from your main',
  isMainNote: 'Your main. Linked accounts use its setup.',
  notLinkedYetDetails: 'Not linked yet',
  brokenThing: 'broken', // CLARITY fix 12
  charactersHeading: (n: number) => `Characters (${n})`,
  charactersOnPcHeading: (n: number) => `Characters on this ${pc()} (${n})`,
  searchPlaceholder: (playstyles: boolean) => (playstyles ? 'Search names or playstyles' : 'Search names or realms'),
  found: (n: number) => `${n} found`,
  noMatch: 'No characters match',
  groupRecent: 'Played in the last month',
  groupEarlier: 'Earlier',
  groupOld: 'Over a year ago',
  groupUnknown: 'Play time unknown', // new wording, owner has not reviewed
  groupNotHere: () => `Not played on this ${pc()}`,
  groupLeftover: () => `Older characters on this ${pc()}`, // docs/CHARACTERS.md 4
  leftoverExplain: "Characters you've deleted, renamed or moved can still have a folder here.", // docs/CHARACTERS.md 4
  noCharactersDetails: (name: string) => `No characters yet. Log in on ${name} once and its characters will show here.`,
  timesReset:
    'Some play times on this account were reset all at once, so they show as Unknown.', // new wording, owner has not reviewed
  nickname: 'Nickname',
  nicknameHint: (licence: string) => `Shown instead of ${licence}`,
  save: 'Save',
  saved: 'Saved', // MOTION.md 4
  aboutAccount: 'About this account',
  inGame: 'In game',
  folder: 'Folder',
  battleNetLogin: 'Battle.net login',
  loginThis: 'this one',
  loginAnother: 'another one',
  loginOlder: 'an older WoW login',
  linkThisAccount: 'Link this account',
  unlinkName: (name: string) => `Unlink ${name}`, // new wording, owner has not reviewed
  linkName: (name: string) => `Link ${name}`, // new wording, owner has not reviewed
  notCopied: (labels: string[]) => `Not copied: ${labels.join(', ')}`, // new wording, owner has not reviewed
  // For an account that is not linked: the switch is only a wish for the next link (IMPROVEMENTS 1.1).
  linkOnHint: 'On: Linkstone will offer to link it.', // new wording, owner has not reviewed
  linkOffHint: 'Off: Linkstone leaves it alone.', // new wording, owner has not reviewed
  linkedHint: "Linked to your main. Switching this off unlinks it.", // new wording, owner has not reviewed
  lockedHint: 'Another tool looks after this account, so this switch is off.', // new wording, owner has not reviewed
  ownAddonSettings:
    "This account has its own addon settings. Your main's will replace them. Theirs are kept and can be brought back.",
  copiesKeepChangingBack: (name: string) =>
    `${name}'s keybinds keep changing back. They may be saved on Blizzard's servers for that licence.`,
  copiesKeepChangingBackHow: (name: string) => `Log in on ${name}, set them once, then log out normally.`, // CLARITY fix 2, unverified remedy
  setUpByAnotherToolNote: 'Another tool has joined this account\'s whole folder to another account. Linkstone leaves it alone.',
  managedByAnotherProgram: (name: string) =>
    `${name}'s addon settings folder is managed by another program. Linkstone leaves it alone.`,
  unsupportedFolderSetting: (name: string) => `${name}'s folder uses a setting Linkstone doesn't support.`,
  oldCopyNote: "Its addon settings are an old copy of your main's that no longer updates.",

  // ---------------------------------------------------------------- history
  historyLine: (kind: string, n: number, things: string, newMain: string): string => {
    switch (kind) {
      case 'link':
        return `Linked ${accounts(n)}`;
      case 'repair':
        return n === 1 ? 'Fixed 1 link' : `Fixed ${n} links`;
      case 'update':
        return `Updated ${things} on ${accounts(n)}`;
      case 'changeMain':
        return `Changed main to ${newMain}`;
      case 'unlinkAll':
        // One account by name: "Unlinked WoW3" (a per-account unlink writes this kind too).
        return n === 1 && newMain ? `Unlinked ${newMain}` : `Unlinked ${accounts(n)}`;
      case 'backup':
        return 'Backed up everything';
      default:
        return `Brought back ${accounts(n)}`;
    }
  },
  undidLine: (when: string) => `Undid the change of ${when}`, // new wording, owner has not reviewed
  changeMainNoUndo: "To undo this, change the main back on the version's page.", // Settings has no Change main any more; new wording, owner has not reviewed
  undone: 'Undone', // new wording, owner has not reviewed (MOTION "Brought back, 9 Dec" reads as a second event)
  showInFileManager: () => bySystem('Show in File Explorer', 'Show in Finder', 'Show in file manager'), // Linux: new wording, owner has not reviewed
  undoTitle: 'Undo this change?', // CLARITY fix 11
  undoComesBack: (names: string, when: string) => `${names} go back to what they had before ${when}.`, // CLARITY
  undoComesBackOne: (name: string, when: string) => `${name} goes back to what it had before ${when}.`, // CLARITY
  rightNow: 'Right now:', // CLARITY
  accountNow: (name: string, now: AccountNow) =>
    now === 'linkedToMain' ? `${name} is linked to your main` : now === 'ownSettings' ? `${name} uses its own settings` : `${name} isn't linked`,
  alsoUndoesNewer: 'Newer changes to these accounts will also be undone.', // CLARITY fix 11
  undoStaysLinked: (names: string, many: boolean) =>
    `${names} ${many ? 'were' : 'was'} already linked before this change, so ${many ? 'they stay' : 'it stays'} linked.`, // new wording, owner has not reviewed
  undoKeepsCopy: 'Your current setup is backed up first, so you can undo this too.', // CLARITY
  backupMissing: "This backup is missing. It may have been moved or deleted, so this change can't be undone from here.",
  backupPartial: (missing: number, total: number) =>
    `Part of this backup is missing (${missing} of ${total} files). Undo with what's left?`, // CLARITY
  undoWhatsLeft: "Undo with what's left",
  olderBackupsHeading: 'Made by another tool',
  olderBackups: (n: number) =>
    `Found ${plural(n, 'older backup', 'older backups')} of addon settings made by another tool. Linkstone leaves them where they are.`,
  show: 'Show',
  storage: (size: string, d: string) => `Backups use ${size}${onDrive(d)}`, // CLARITY
  storageHow: 'They stay until you delete them. Uninstalling WoW deletes them too, so keep a copy elsewhere if you want one.', // CLARITY, adjusted: the button now sits under it; new wording, owner has not reviewed
  backUpEverything: 'Back up everything now',
  backingUp: 'Backing up…',
  // Back up everything now: all new wording, owner has not reviewed.
  backUpFirst: 'Back up everything first',
  backupFolderGone: "This backup's folder isn't there any more. It may have been moved or deleted.",
  backupUnfinishedLine: (have: number, total: number) => `Unfinished: ${have.toLocaleString('en-GB')} of ${total.toLocaleString('en-GB')} files were copied.`,
  backupCounting: 'Counting files…',
  backupProgress: (filesDone: number, filesTotal: number, bytesDone: string, bytesTotal: string) =>
    `${filesDone.toLocaleString('en-GB')} of ${filesTotal.toLocaleString('en-GB')} files · ${bytesDone} of ${bytesTotal}`,
  backupDone: (files: number, size: string, where: string) => `Backed up ${files.toLocaleString('en-GB')} ${files === 1 ? 'file' : 'files'} (${size}) to ${where}.`,
  backupNotCopied: (n: number) => `${n.toLocaleString('en-GB')} ${n === 1 ? "file couldn't" : "files couldn't"} be copied: ${n === 1 ? 'it' : 'they'} changed or couldn't be read while copying.`,
  backupUnfinished: (files: number, where: string) =>
    `Stopped before the end. ${files.toLocaleString('en-GB')} ${files === 1 ? 'file was' : 'files were'} copied to ${where}, kept and listed in History as unfinished.`,
  backupInsideGame: "Linkstone won't save a backup inside a World of Warcraft folder. Choose a folder somewhere else.",
  backupDestination: (detail?: string) =>
    detail === 'missing'
      ? "That folder isn't there any more. Choose another."
      : detail === 'readOnly'
        ? "That folder can't be written to. Choose another."
        : detail === 'unreadable'
          ? "Linkstone couldn't open that folder. Choose another."
          : "Linkstone can't save into that folder. Choose an ordinary folder.",
  nothingToBackUp: (version: string, detail?: string) =>
    detail === 'sourceIsLink'
      ? `${version}'s settings folder is a link to somewhere else, so there's nothing here to back up.`
      : detail === 'noSettingsFolder'
        ? `${version} has no settings yet, so there's nothing to back up.`
        : `${version}'s settings folder isn't there, so there's nothing to back up.`,
  backupWhich: (version: string) => `Copies ${version}'s settings and backups to a folder you choose.`,
  nothingYet: 'No changes yet. Every change Linkstone makes will be listed here.',

  // ---------------------------------------------------------------- settings (FLOW 7.5)
  alsoUse: "Also use your main's",
  copiesHeading: 'What Linkstone copies', // new wording, owner has not reviewed
  copiesHint: 'For every game version, alongside addon settings. Used the next time you link or update.', // new wording, owner has not reviewed
  groupHelp: 'Help', // new wording, owner has not reviewed
  mainIs: (name: string) => `Main: ${name}`, // new wording, owner has not reviewed
  changeMain: 'Change main',
  changeMainHint: (main: string) => `Now: ${main}`, // CLARITY fix 17
  testRealmAddons: "Use Retail's addons on its test realm",
  later: 'Later',
  groupLinkstone: 'Linkstone',
  tellMe: 'Tell me if a game update breaks a link',
  tellMeHint: () => `Checks when you sign in to ${signIn()}`,
  includeOld: 'Include old accounts',
  includeOldHint: 'Offer accounts not played for over a year for linking', // new wording, owner has not reviewed
  addFolder: 'Add a folder by hand',
  addFolderHint: "For a copy of WoW that wasn't found",
  addFolderButton: 'Add folder', // CLARITY
  folderAdded: 'Folder added.',
  copyReportHint: 'A summary for whoever helps you. No passwords.', // CLARITY
  safeHint: 'What Linkstone changes, and how to undo it', // new wording, owner has not reviewed
  dangerHeading: 'Unlink', // new wording, owner has not reviewed
  unlinkAll: 'Unlink all accounts',
  unlinkAllHint: (version: string) =>
    `Every account on ${version} keeps a copy of what it uses now and stops following your main.`, // new wording, owner has not reviewed
  unlinkAllTitle: (version: string) => `Unlink all accounts on ${version}?`,
  unlinkAllBody:
    "Every account linked to your main keeps a copy of what it uses now, and stops following your main. Your main isn't changed.",
  unlinkAllButton: 'Unlink all',

  // ---------------------------------------------------------------- change main
  changeMainTitle: 'Pick a new main', // new wording, owner has not reviewed
  changeMainNow: (main: string) => `Now: ${main}`, // CLARITY fix 17
  changeMainSimple: (name: string) =>
    `${name} will become your main. Every account keeps the addon settings it uses now. From now on, keybinds, macros and HUD layout come from ${name}. Nothing is copied until you update the other accounts.`, // new wording, owner has not reviewed
  changeMainWhich: (name: string) => `${name} has its own addon settings. Which should everyone use?`,
  winnerCurrent: (main: string) => `The ones your accounts use now (from ${main})`, // CLARITY
  winnerOwn: (name: string) => `${name}'s own`,
  winnerCurrentHint: (name: string) => `Nothing changes for the linked accounts. ${name}'s own set is kept and can be brought back.`, // new wording, owner has not reviewed
  winnerOwnHint: 'Every account switches to it. The set they use now is kept and can be brought back.', // new wording, owner has not reviewed
  otherSetKept: 'The other set is kept and can be brought back.',
  changeMainRefused: (name: string) => `${name}'s addon settings folder needs fixing before it can be your main.`,
  fixFirst: (name: string) => `Fix ${name} first`, // CLARITY
  mainSettingsMissing: (main: string, name: string) =>
    `${main}'s addon settings are missing. Use ${name}'s own, or bring back a backup from History?`, // CLARITY
  useOwnSettings: (name: string) => `Use ${name}'s settings`, // CLARITY
  confirmTitle: (name: string) => `Make ${name} your main?`, // new wording, owner has not reviewed
  pickFirst: 'Pick an account first.', // new wording, owner has not reviewed

  // ---------------------------------------------------------------- the Backups page
  // All new wording, owner has not reviewed (the page itself is his picture). "Full backup"
  // is a copy of all the game settings; plain "backup" stays the small copies Undo keeps.
  backups: 'Backups',
  backupsIntro: 'A full backup is a copy of all your game settings, for every version, in a folder you can open.',
  backUpNow: 'Back up now',
  lastFullBackup: (when: string) => `Last full backup: ${when}`,
  noFullBackups: 'No full backups yet',
  noFullBackupsHint: 'Back up now to keep a copy of all your game settings.',
  whenToday: (time: string) => `today, ${time}`,
  whenYesterday: (time: string) => `yesterday, ${time}`,
  setToday: (time: string) => `Today, ${time}`,
  setYesterday: (time: string) => `Yesterday, ${time}`,
  backingUpVersion: (version: string) => `Backing up ${version}…`,
  backingUpStarting: 'Getting ready…',
  cancelBackupLabel: 'Cancel the full backup',
  outcomeDone: (size: string, files: number) => `Backed up: ${size}, ${files.toLocaleString('en-GB')} ${files === 1 ? 'file' : 'files'}.`,
  outcomeGameStarted: (files: number) =>
    `Stopped because the game was opened. ${files.toLocaleString('en-GB')} ${files === 1 ? 'file was' : 'files were'} copied and kept as unfinished.`,
  outcomeCancelled: (files: number) => `Cancelled. ${files.toLocaleString('en-GB')} ${files === 1 ? 'file was' : 'files were'} copied and kept as unfinished.`,
  outcomeUnfinished: (files: number) =>
    `Stopped before the end. ${files.toLocaleString('en-GB')} ${files === 1 ? 'file was' : 'files were'} copied and kept as unfinished.`,
  outcomeNotStarted: 'Not started.',
  outcomeGameRunning: 'Not backed up: the game is open. Close it, then back up again.',
  outcomeNoSpace: (d: string, need: string, free: string) => `Not backed up: it needs ${need} free${onDrive(d)} and there is ${free}.`,
  runFolderRefused: "Nothing was backed up: the backup folder can't be used.",
  seeBackupFolder: 'See the backup folder',
  backupFolderHeading: 'Backup folder',
  folderNotChosen: 'No folder chosen yet',
  folderWillBeMade: 'It will be made when you first back up.',
  // "disk" on macOS and Linux: new wording, owner has not reviewed.
  get folderMissing() {
    return `This folder isn't there. If it's on a ${diskWord()} that isn't plugged in, plug it in, or choose another folder.`;
  },
  folderRefused: (reason?: string) => {
    switch (reason) {
      case 'insideGame':
        return "It's inside a World of Warcraft folder, so Linkstone won't use it. Choose a folder somewhere else.";
      case 'insideAppData':
        return "It's inside Linkstone's own folder, so Linkstone won't use it. Choose a folder somewhere else.";
      case 'isLink':
        return "It's a shortcut to another folder, so Linkstone won't use it. Choose an ordinary folder.";
      case 'readOnly':
        return "It can't be written to. Choose another folder.";
      case 'unreadable':
        return "Linkstone couldn't open it. Choose another folder.";
      default:
        return "Linkstone can't save into it. Choose an ordinary folder.";
    }
  },
  folderUsed: (size: string) => `Full backups here use ${size}`,
  folderFree: (size: string) => `${size} free`,
  folderChanged: 'Backups already made stay where they are.',
  changeFolderLabel: 'Change the backup folder',
  showFolderLabel: 'Show in folder: the backup folder',
  folderCloud: (service?: string) =>
    service
      ? `This folder is kept in ${service}, so every full backup is uploaded there too.`
      : 'This folder is kept in a cloud folder, so every full backup is uploaded too.',
  // "disk" and "on the network" on macOS and Linux: new wording, owner has not reviewed.
  get folderRemovable() {
    return `This folder is on a removable ${diskWord()}. Full backups can only be made while it's plugged in.`;
  },
  get folderNetwork() {
    return bySystem(
      'This folder is on a network drive. Full backups need it to be reachable, and may be slow.',
      'This folder is on the network. Full backups need it to be reachable, and may be slow.',
      'This folder is on the network. Full backups need it to be reachable, and may be slow.',
    );
  },
  get folderSameDrive() {
    return bySystem(
      'This folder is on the same drive as the game. For more safety, choose another drive.',
      'This folder is on the same disk as the game. For more safety, choose a folder on another disk.',
      'This folder is on the same disk as the game. For more safety, choose a folder on another disk.',
    );
  },
  yourBackupsHeading: 'Your full backups',
  backupsEmpty: 'Full backups you make will be listed here.',
  backupReason: (reason: string) => (reason === 'beforeChange' ? 'Before a change' : reason === 'scheduled' ? 'On a schedule' : 'Made by you'),
  firstMark: 'First',
  firstFor: (version: string) => `First for ${version}`,
  setMissing: (version: string) => `${version}: its folder isn't there any more.`,
  setUnfinished: (version: string, have: number, total: number) =>
    `${version}: unfinished, ${have.toLocaleString('en-GB')} of ${total.toLocaleString('en-GB')} files.`,
  setGameStarted: (version: string, have: number, total: number) =>
    `${version}: unfinished, stopped when the game was opened (${have.toLocaleString('en-GB')} of ${total.toLocaleString('en-GB')} files).`,
  setDamaged: (version: string) => `${version}: damaged. Its list of files is missing or has changed.`,
  showInFolder: 'Show in folder',
  showBackupLabel: (version: string, when: string) => `Show in folder: ${version}'s full backup from ${when}`,
  elsewhereHeading: 'In an earlier folder',
  elsewhereHint: 'Made in another folder. Linkstone leaves them where they are.',
  recordLost: 'Linkstone no longer has its list of earlier full backups, so some may be missing here. The backups themselves are untouched.',
};

/** Every user-facing string, flattened, for the word tests. */
export function allStrings(): string[] {
  const out: string[] = [];
  const sample = ['WoW2', 'WoW3'];
  const visit = (v: unknown) => {
    if (typeof v === 'string') out.push(v);
    else if (Array.isArray(v)) v.forEach(visit);
    else if (typeof v === 'function') {
      for (const args of [[2, 'WoW2', 'WoW3', 'Retail'], ['WoW2', 'keybinds', 'Retail'], [1, 2], ['link', 2, 'keybinds', 'WoW3']]) {
        try {
          visit((v as (...a: unknown[]) => unknown)(...args));
        } catch {
          // a signature that does not fit these arguments
        }
      }
    } else if (v && typeof v === 'object') Object.values(v).forEach(visit);
  };
  visit(t);
  visit(statusText);
  visit(reasonText);
  visit(thingName);
  visit(thingLabel);
  visit(thingHint);
  visit(versionName);
  visit(playstyleName);
  visit(expansionName);
  const reasons: LookOnlyReason[] = [
    'safeMode', 'otherWindowsUser', 'movedByAnotherTool', 'restorePointsMoved', 'otherWindow', 'historyDamaged',
    'newerHistory', 'programFilesNoPermission', 'mainKeptOutside', 'mainFolderMissing', 'twoMains', 'unsupportedDrive',
    'cloudFolder', 'waitingToTidy',
  ];
  for (const r of reasons) {
    out.push(t.lookOnly(r, 'Retail', sample, { cloud: 'OneDrive', newer: '0.3.0' }));
    out.push(t.lookOnlyTitle(r, 'Retail', sample));
    const body = t.lookOnlyBody(r, 'Retail', sample, { cloud: 'OneDrive', newer: '0.3.0' });
    if (body) out.push(body);
    const how = t.lookOnlyHow(r, 'Retail', sample);
    if (how) out.push(how);
  }
  return out;
}
