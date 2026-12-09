// Every sentence a user can see, in one place. Wording comes from
// docs/DESIGN.md word for word; anything DESIGN.md does not give is marked
// "not in DESIGN.md" so it can be reviewed.
import type {
  AccountNow,
  HistoryKind,
  LookOnlyReason,
  ShareThing,
  StatusReason,
  VersionCode,
} from '../api/types';

/** Windows says "PC" and "drive"; macOS says "Mac" and "folder" (DESIGN "Words"). */
let platform: 'windows' | 'macos' = 'windows';
export function setTextPlatform(p: 'windows' | 'macos') {
  platform = p;
}
const pc = () => (platform === 'macos' ? 'Mac' : 'PC');
const drive = () => (platform === 'macos' ? 'folder' : 'drive');

/** "a", "a and b", "a, b and c" (no Oxford comma, as in DESIGN.md). */
export function joinList(items: string[]): string {
  if (items.length <= 1) return items.join('');
  return `${items.slice(0, -1).join(', ')} and ${items[items.length - 1]}`;
}

export function plural(n: number, one: string, many: string): string {
  return `${n} ${n === 1 ? one : many}`;
}

export const thingName: Record<ShareThing, string> = {
  addonSettings: 'addon settings',
  keybinds: 'keybinds',
  macros: 'macros',
  hudLayout: 'HUD layout',
  gameSettings: 'game settings',
  chatWindows: 'chat windows',
};

/** Toggle labels in "Change" and Settings. */
export const thingLabel: Record<ShareThing, string> = {
  addonSettings: 'Addon settings',
  keybinds: 'Keybinds',
  macros: 'Macros',
  hudLayout: 'HUD layout',
  gameSettings: 'Game settings',
  chatWindows: 'Chat windows',
};

/** Short hint under a toggle (from DESIGN.md "What gets shared"). */
export const thingHint: Partial<Record<ShareThing, string>> = {
  gameSettings: 'Camera, nameplates, chat options',
};

/** Names from DESIGN.md "Version icons and test-version markers". */
export const versionName: Record<VersionCode, string> = {
  wow: 'Retail',
  wowt: 'Retail test realm',
  wowxptr: 'Retail test realm 2',
  wow_beta: 'Retail beta',
  wow_alpha: 'Retail alpha',
  wow_classic: 'Classic',
  wow_classic_ptr: 'Classic test realm',
  wow_classic_era: 'Classic Era',
  wow_classic_era_ptr: 'Classic Era test realm',
  wow_anniversary: 'Burning Crusade Anniversary',
  wowf: 'Forever',
  wow_classic_beta: 'Forever test client',
  wow_classic_titan: 'Titan Reforged',
};

/** Second line under a version's name, where one helps. */
export const versionSubtitle: Partial<Record<VersionCode, string>> = {
  wow_classic: 'Currently Mists of Pandaria', // not in DESIGN.md (from its table)
  wow_classic_ptr: 'Currently Mists of Pandaria',
};

export const reasonText: Record<StatusReason, string> = {
  turnedOff: 'You turned it off',
  differentLogin: 'Different Battle.net login',
  notPlayedForAYear: 'Not played for over a year',
  setUpByAnotherTool: 'Set up by another tool',
  managedByAnotherProgram: 'Managed by another program',
  unsupportedFolderSetting: "Uses a folder setting Linkstone doesn't support",
  sharingBroke: 'Sharing broke',
  gameUpdateUndid: 'A game update undid sharing',
  playedWhileOff: 'Played while sharing was off',
  staleCopy: "A copy of your main's that no longer updates",
  sharesThroughAnother: 'Shares through another account',
};

export const t = {
  appName: 'Linkstone',

  // ---- First run
  findingWow: 'Finding WoW…', // not in DESIGN.md (the step's name)
  notFound: () => `Couldn't find World of Warcraft on this ${pc()}.`,
  findItMyself: 'Find it myself',
  lookAgain: 'Look again',
  notWowFolder: "That folder doesn't hold World of Warcraft. Pick the folder WoW is installed in.", // not in DESIGN.md
  isThisYourMain: 'Is this your main?',
  yesContinue: 'Yes, continue',
  pickAnother: 'Pick another',
  mainWarning:
    'This account has no characters and almost no addon settings. Most people pick the account they play most. Use it anyway?',
  useItAnyway: 'Use it anyway',
  alreadyShareMain: (main: string) => `Your accounts already share ${main}'s addon settings. Keep ${main} as your main?`,
  keepMain: (main: string) => `Keep ${main}`,
  useInstead: (other: string) => `Use ${other} instead`,
  whatWillHappen: "Here's what will happen.",
  sharedWithThese: (things: string) => `Shared with these accounts: ${things}.`,
  change: 'Change',
  backedUpFirst: 'Everything replaced is backed up first. Undo any time from History.',
  shareNow: 'Share now',
  back: 'Back',
  setUpLater: (name: string) => `${name}: set up later`,
  include: 'Include',
  losesNothing: 'Nothing to replace',
  loses: (things: string) => `Its ${things} will be replaced by your main's`,
  groupYours: 'Your Battle.net login',
  groupOther: 'Another Battle.net login',
  groupLegacy: 'Older WoW login',
  // Review row notes
  alreadyShared: "Already shares your main's addon settings.",
  differentLogin: "Looks like a different Battle.net login. Only include it if it's yours.",
  strayFile: (name: string) => `${name} has a stray file where its addon settings belong. It will be moved into the backup.`,
  changedMoreRecently: (name: string, thing: string) =>
    `${name}'s ${thing} were changed more recently than your main's. They'll be replaced and kept in the backup.`,
  readOnly: (name: string, thing: string) => `${name}'s ${thing} file is locked (read-only). Replace it anyway?`,
  replaceIt: 'Replace it',
  skip: 'Skip',
  willReplace: 'Will be replaced', // not in DESIGN.md (answer shown after "Replace it")
  willSkip: 'Will be left as it is', // not in DESIGN.md (answer shown after "Skip")
  answerFirst: 'Answer the question above first.', // not in DESIGN.md

  // ---- Working and finished
  stepLabel: {
    waiting: 'Waiting',
    savingBackup: 'Saving a backup',
    sharing: 'Sharing',
    puttingBack: 'Bringing back', // not in DESIGN.md (bring-back progress)
    checking: 'Checking',
    done: 'Shared',
    broughtBack: 'Brought back', // not in DESIGN.md
    failed: 'Not changed', // not in DESIGN.md (the reason follows in full)
  },
  progressCount: (done: number, total: number) => `${done} of ${total} ${total === 1 ? 'account' : 'accounts'}`,
  allSet: (n: number) => `All set. ${plural(n, 'account now shares', 'accounts now share')} your main's setup.`,
  partDone: (done: number, total: number) => `${done} of ${total} done.`,
  allBroughtBack: (n: number) => `${plural(n, 'account', 'accounts')} brought back.`, // not in DESIGN.md
  logInOnce: 'Log in once on each account to pick up keybinds and macros.',
  twoAtOnce: 'Playing on two at once? Change addon settings on your main and close it last.',
  mainHasNoMacros: "Your main has no saved macros yet, so other accounts' macros were left as they are.",
  mainFileEmpty: (thing: string) => `Your main's ${thing} file is empty, so it wasn't copied.`,
  characterKeybinds: (n: number) => `${plural(n, 'character uses', 'characters use')} their own keybinds, so those weren't changed.`,
  keybindsBroughtBack: (name: string) =>
    `${name}'s old keybinds are back. If you've logged in on ${name} since sharing, the game may bring the shared ones back from Blizzard's servers.`,
  updateOffer: () =>
    `Want a heads-up if a game update undoes sharing? Linkstone can check when you sign in to ${platform === 'macos' ? 'your Mac' : 'Windows'}.`,
  turnOn: 'Turn on',
  noThanks: 'No thanks',
  updateOfferOn: "Turned on. You can change this in Settings.", // not in DESIGN.md
  done: 'Done',
  undo: 'Undo',
  tryAgain: 'Try again',
  copyReport: 'Copy report',
  copied: 'Copied', // not in DESIGN.md

  // ---- Errors (DESIGN "Messages")
  fileInUseKnown: (name: string, program: string) =>
    `Couldn't change ${name}: ${program} has one of its files open. Close ${program} and try again.`,
  fileInUseUnknown:
    "Couldn't change this account: a file was in use. Close anything that has it open and try again. A folder window or a command window open inside WoW's folder can also cause this.",
  accessDenied: (name: string) =>
    `Windows won't let Linkstone change ${name}'s settings. They may belong to another Windows user on this PC.`,
  programFilesNoPermission:
    "Windows won't let Linkstone change files in this WoW folder. If you always run WoW as administrator, that's why.",
  ransomware:
    'Windows security blocked Linkstone from changing your WoW folder. Allow Linkstone under Ransomware protection, then try again.',
  notEnoughSpace: (d: string) => `Not enough free space on ${drive()} ${d} to do this safely. Free up some space and try again.`,
  notEnoughSpaceStop: (n: number, need: string, d: string, free: string) =>
    `Giving ${plural(n, 'account', 'accounts')} their own copy needs ${need}. ${platform === 'macos' ? 'Folder' : 'Drive'} ${d} has ${free} free.`,
  busy: 'Linkstone is still finishing something. Try again in a moment.', // not in DESIGN.md
  unknownError: (name: string) => `Couldn't change ${name}. It was put back as it was.`, // not in DESIGN.md

  // ---- Waiting (DESIGN "Messages")
  gameRunning: (version: string) =>
    `Close World of Warcraft (${version}) to continue. This carries on by itself once it's closed.`,
  battleNetUpdating: (version: string) => `Battle.net is updating ${version}. This carries on when it finishes.`,

  // ---- Home card
  allUpToDate: (n: number) => `All ${plural(n, 'account', 'accounts')} up to date`,
  checkedJustNow: 'Checked just now',
  checkedAgo: (ago: string) => `Checked ${ago}`, // not in DESIGN.md (later form of "Checked just now")
  patchUndid: (n: number) => `A game update undid sharing on ${plural(n, 'account', 'accounts')}`,
  smallFix: (n: number) => `Sharing needs a small fix on ${plural(n, 'account', 'accounts')}`,
  fixNow: 'Fix now',
  mainChanged: (things: string) => `Your main's ${things} changed`,
  updateN: (n: number) => `Update ${plural(n, 'account', 'accounts')}`,
  newLicence: "New licence found. Share your main's setup with it?",
  share: 'Share',
  notNow: 'Not now',
  notSetUp: 'Not set up yet',
  setUp: 'Set up',
  settingsReset: (version: string) =>
    `It looks like ${version}'s settings were reset. Your old ones are still in the game folder. Set up sharing again?`,
  neverPlayed: () => `Not played on this ${pc()} yet. Play it once, then come back.`,
  onlyOneAccount: (version: string) =>
    `Only one account found for ${version}. Nothing to share yet. Bought another licence? Log in on it once, then come back.`,
  // not in DESIGN.md: an account that failed, or one included again by hand
  notSharedYet: (n: number) => `${plural(n, "account isn't", "accounts aren't")} sharing your main's setup yet`,
  // What "Needs fixing" puts at stake (under the card sentence)
  stakeBroke: (name: string) => `Until it's fixed, addon changes made on ${name} aren't saved.`,
  stakeUndid: (names: string, many: boolean) =>
    many
      ? `Until it's fixed, ${names} use their own addon settings, not your main's. Changes made there won't reach your other accounts.`
      : `Until it's fixed, ${names} uses its own addon settings, not your main's. Changes made there won't reach your other accounts.`,
  // Account questions
  sharingBroke: (name: string) =>
    `Sharing broke on ${name}. The folder it used has moved or gone. Until it's fixed, addon changes made on ${name} aren't saved.`,
  playedWhileOff: (name: string) =>
    `${name} was played while sharing was off, so it saved its own addon settings. Fixing replaces them with your main's. ${name}'s are kept and can be brought back.`,
  unpluggedDrive: (name: string, d: string) =>
    `${name} shared addon settings from ${drive()} ${d}, which isn't connected. Share your main's instead?`,
  outsideFolder: (name: string) =>
    `${name} shares addon settings with a folder outside this game. Share your main's instead?`,
  shareYourMains: "Share your main's",
  leaveIt: 'Leave it',

  // Look only
  lookOnly: (reason: LookOnlyReason, version: string, names: string[]): string => {
    switch (reason) {
      case 'safeMode':
        return `Linkstone was interrupted last time and couldn't tidy up ${version} on its own. Nothing will change until this is sorted out.`; // not in DESIGN.md
      case 'otherWindowsUser':
        return 'Linkstone is running as a different Windows user. Close it and open it normally to make changes.';
      case 'movedByAnotherTool':
        return `${version}'s settings have been moved to another place by another tool. Linkstone can't work there yet.`;
      case 'restorePointsMoved':
        return `Linkstone's backup folder for ${version} has been moved. Put it back in the game folder to make changes.`;
      case 'otherWindow':
        return `Linkstone is already working on ${version} in another window.`;
      case 'historyDamaged':
        return "Linkstone's history file is damaged. Your settings are fine. Nothing will change until this is sorted out.";
      case 'newerHistory':
        return 'This history was written by a newer Linkstone. Update Linkstone to make changes.';
      case 'programFilesNoPermission':
        return t.programFilesNoPermission;
      case 'mainKeptOutside':
        return "Your main's addon settings are kept in a folder outside the game, set up by another tool. Linkstone can't share them safely. Pick another main, or undo that setup first.";
      case 'mainFolderMissing':
        return "Your main's addon settings folder is missing. Pick another main or bring back a backup.";
      case 'twoMains':
        return `Your accounts share addon settings from two accounts, ${names[0] ?? 'WoW1'} and ${names[1] ?? 'WoW3'}. Pick one main. The other's settings are kept and can be brought back.`;
      case 'unsupportedDrive':
        return t.unsupportedDrive();
      case 'cloudFolder':
        return t.cloudFolder();
    }
  },
  unsupportedDrive: () => `Can't share settings here: WoW is on a ${drive()} that doesn't allow it.`,
  // not in DESIGN.md
  cloudFolder: () => "Can't share settings here: WoW is in a folder that a cloud service keeps copies of.",

  // ---- App-level notices
  interruptedGameOpen: (version: string) =>
    `Linkstone was interrupted last time. Close World of Warcraft (${version}) so it can tidy up.`,
  interruptedPutBack: (name: string) => `Linkstone was interrupted last time. ${name} was put back as it was.`,
  interruptedFinished: (name: string) => `Linkstone was interrupted last time. ${name}'s sharing was finished.`,
  preferencesReadOnly: () => `Linkstone can't save its preferences on this ${pc()}. Everything else still works.`,
  runFromZip: 'Unzip Linkstone first, then open it from there.',
  macPreview: 'Mac: preview, not tested with the game',
  /** The system notification from the sign-in check (sent by the Rust side). */
  updateNotice: (version: string) => `A game update undid sharing on ${version}. Open Linkstone to fix it.`,
  dismiss: 'Dismiss', // not in DESIGN.md

  // ---- Statuses
  status: {
    main: 'Main',
    upToDate: 'Up to date',
    needsUpdate: 'Needs update',
    needsFixing: 'Needs fixing',
    notIncluded: 'Not included',
  },

  // ---- Home and Details
  accounts: 'Accounts', // not in DESIGN.md (list heading)
  history: 'History',
  settings: 'Settings',
  oldInstallsHidden: (n: number) => `${plural(n, 'old install', 'old installs')} hidden`,
  oldInstall: 'Old install', // not in DESIGN.md
  andMore: (n: number) => `and ${n} more`,
  noCharacters: 'No characters yet', // not in DESIGN.md
  neverPlayedAccount: 'Never played', // not in DESIGN.md
  played: (when: string) => `Played ${when}`, // not in DESIGN.md
  versions: 'Game versions', // not in DESIGN.md (screen-reader label)
  sharedWithThisAccount: 'Shared with this account', // not in DESIGN.md
  nothingSharedYet: 'Nothing shared yet', // not in DESIGN.md
  nickname: 'Nickname',
  nicknameHint: 'Shown instead of the character names', // not in DESIGN.md
  save: 'Save', // not in DESIGN.md
  close: 'Close', // not in DESIGN.md
  isMainNote: 'Your main. Other accounts share its setup.', // not in DESIGN.md
  folderLabel: 'Folder', // not in DESIGN.md
  licenceLabel: 'In game', // not in DESIGN.md
  ownAddonSettings:
    "This account has its own addon settings. Your main's will replace them. Theirs are kept and can be brought back.",
  copiesKeepChangingBack: (name: string) =>
    `${name}'s keybinds keep changing back. They may be saved on Blizzard's servers for that licence.`,
  staleCopyRow: "Its addon settings are a copy of your main's that no longer updates.",
  setUpByAnotherToolNote: "This account's whole folder is shared with another account by another tool. Linkstone leaves it alone.",
  managedByAnotherProgram: (name: string) =>
    `${name}'s addon settings folder is managed by another program. Linkstone leaves it alone.`,
  unsupportedFolderSetting: (name: string) => `${name}'s folder uses a setting Linkstone doesn't support.`,

  // ---- History
  historyEntry: (kind: HistoryKind, n: number, things: string): string => {
    switch (kind) {
      case 'share':
        return `Shared with ${plural(n, 'account', 'accounts')}`;
      case 'repair':
        return `Fixed sharing on ${plural(n, 'account', 'accounts')}`; // not in DESIGN.md
      case 'update':
        return `Updated ${things} on ${plural(n, 'account', 'accounts')}`; // not in DESIGN.md
      case 'changeMain':
        return 'Changed main'; // not in DESIGN.md
      case 'stopSharing':
        return `Stopped sharing on ${plural(n, 'account', 'accounts')}`; // not in DESIGN.md
      case 'backup':
        return 'Backed up everything'; // not in DESIGN.md
      case 'bringBack':
        return `Brought back ${plural(n, 'account', 'accounts')}`; // not in DESIGN.md
    }
  },
  // not in DESIGN.md: the undo confirmation, built from DESIGN's description
  undoComesBack: (names: string) => `Brings back what ${names} had before this change.`,
  undoNow: 'Now:',
  accountNow: (name: string, now: AccountNow) =>
    now === 'sharesMain'
      ? `${name} shares your main's setup`
      : now === 'ownSettings'
        ? `${name} uses its own settings`
        : `${name} isn't sharing`,
  undoKeepsCopy: 'A copy of how things are now is kept first, so this can be undone too.',
  bringBack: 'Bring back', // not in DESIGN.md (confirm button)
  cancel: 'Cancel',
  backupMissing: "This backup is missing. It may have been moved or deleted, so this change can't be undone from here.",
  backupPartial: (missing: number, total: number) =>
    `Part of this backup is missing (${missing} of ${total} files). Bring back what's there?`,
  bringBackWhatsThere: "Bring back what's there",
  olderBackups: (n: number) =>
    `Found ${plural(n, 'older backup', 'older backups')} of addon settings made by another tool. Linkstone leaves them where they are.`,
  olderBackupsHeading: 'Made by another tool', // not in DESIGN.md
  backupsInGameFolder: 'Backups are kept inside the game folder. Uninstalling the game removes them.',
  backUpEverything: 'Back up everything now',
  backingUp: 'Backing up…', // not in DESIGN.md
  storedSize: (size: string) => `Stored: ${size}`, // not in DESIGN.md
  nothingYet: 'No changes yet. Every change Linkstone makes will be listed here.', // not in DESIGN.md
  backedUp: (size: string) => `Backed up ${size}.`, // not in DESIGN.md

  // ---- Settings
  advanced: 'Advanced',
  settingLabel: {
    shareTestRealm: 'Share addons between Retail and its test realm',
    addFolder: 'Add a folder by hand',
    showHidden: 'Show hidden versions',
    changeMain: 'Change main',
    includeOld: 'Include old accounts',
    tellMe: 'Tell me after a game update',
    stopSharing: 'Stop sharing everything',
    copyReport: 'Copy report',
  },
  settingHint: {
    includeOld: 'Accounts not played for over a year', // not in DESIGN.md
    showHidden: 'Old installs that Battle.net no longer manages', // not in DESIGN.md
    copyReport: 'A plain summary to send to whoever is helping you', // not in DESIGN.md
    addFolder: "For a copy of WoW that wasn't found", // not in DESIGN.md
    tellMe: () => `Checks when you sign in to ${platform === 'macos' ? 'your Mac' : 'Windows'}`, // not in DESIGN.md
  },
  later: 'Later', // not in DESIGN.md (DESIGN lists it as "(later)")
  shareWhat: 'Also share', // not in DESIGN.md (settings group heading)
  forVersion: (version: string) => `For ${version}`, // not in DESIGN.md
  folderAdded: 'Folder added.', // not in DESIGN.md
  // not in DESIGN.md: warnings before "Change main" and "Stop sharing everything"
  changeMainWarning: (version: string) =>
    `Pick a new main for ${version}. Everything replaced is backed up first, and you can undo it from History.`,
  stopSharingWarning: (version: string) =>
    `Every other account on ${version} gets its own copy of what it shares now. Your main keeps its own.`,

  // ---- Change main (DESIGN "Change main")
  pickNewMain: 'Pick the new main', // not in DESIGN.md (heading of step 1)
  changeMainSimple: (name: string) =>
    `${name} will become your main. Everyone keeps the same addon settings. Keybinds and macros will come from ${name} from now on.`,
  changeMainWhich: (name: string) => `${name} has its own addon settings. Which should everyone use?`,
  winnerCurrent: 'The ones your accounts use now',
  winnerOwn: (name: string) => `${name}'s own`,
  otherSetKept: 'The other set is kept and can be brought back.',
  changeMainRefused: (name: string) => `${name}'s addon settings folder needs fixing before it can be your main.`,
  mainSettingsMissing: (name: string) => `Your main's addon settings are missing. Use ${name}'s own, or bring back a backup?`,
  changeMainButton: 'Change main',
  mainChangedDone: (name: string) => `${name} is now your main.`, // not in DESIGN.md
};
