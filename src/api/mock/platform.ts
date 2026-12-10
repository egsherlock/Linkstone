// Dev and tests: any scenario as Windows, macOS or Linux (`?platform=macos` beside `?scenario=`).
// The real backend sends an empty drive name on macOS and Linux (no drive letters), and paths
// in that system's form; the mock does the same, so every screen can be seen as each system.
import type { UiError } from '../types';
import type { MockVersion, ScenarioData } from './scenarios';

export type MockPlatform = ScenarioData['platform'];
export const mockPlatforms: MockPlatform[] = ['windows', 'macos', 'linux'];

export function isMockPlatform(p: string | null | undefined): p is MockPlatform {
  return p === 'windows' || p === 'macos' || p === 'linux';
}

/** `?platform=` in the URL, when it names a system. */
export function platformFromUrl(search = typeof window === 'undefined' ? '' : window.location.search): MockPlatform | undefined {
  const p = new URLSearchParams(search).get('platform');
  return isMockPlatform(p) ? p : undefined;
}

/** Where each system usually keeps the game (the sample the mock uses). */
export const sampleGameFolder: Record<MockPlatform, string> = {
  windows: 'C:\\Program Files (x86)\\World of Warcraft',
  macos: '/Applications/World of Warcraft',
  linux: '/home/player/Games/battlenet/drive_c/Program Files (x86)/World of Warcraft',
};

const home: Record<Exclude<MockPlatform, 'windows'>, string> = { macos: '/Users/player', linux: '/home/player' };
/** Where a second drive is mounted: `/Volumes/<name>` on macOS, `/media/<user>/<name>` on Linux. */
const volume = (p: Exclude<MockPlatform, 'windows'>, letter: string) =>
  `${p === 'macos' ? '/Volumes' : '/media/player'}/${{ D: 'Games', E: 'Backup', F: 'External' }[letter] ?? 'Disk'}`;

/**
 * A Windows sample path in this system's form: `C:\Users\Player\…` under the home folder,
 * another drive letter as a mounted volume, `C:\…` elsewhere from the root; unchanged on Windows.
 */
export function localPath(p: MockPlatform, winPath: string): string;
export function localPath(p: MockPlatform, winPath: string | undefined): string | undefined;
export function localPath(p: MockPlatform, winPath: string | undefined): string | undefined {
  if (p === 'windows' || winPath === undefined) return winPath;
  const m = /^([A-Za-z]):[\\/]?(.*)$/.exec(winPath);
  if (!m) return winPath.replace(/\\/g, '/');
  const letter = m[1].toUpperCase();
  const rest = m[2].split(/[\\/]+/).filter(Boolean);
  if (letter === 'C' && /^users$/i.test(rest[0] ?? '') && rest.length >= 2) return [home[p], ...rest.slice(2)].join('/');
  const root = letter === 'C' ? '' : volume(p, letter);
  return [root, ...rest].join('/') || '/';
}

/** The drive name the backend sends: the letter on Windows, empty elsewhere. */
export const localDrive = (p: MockPlatform, d: string | undefined) => (p === 'windows' ? d : d === undefined ? undefined : '');

const localError = (p: MockPlatform, e: UiError): UiError => (e.drive === undefined ? e : { ...e, drive: localDrive(p, e.drive) });

/** A scenario's data as the backend on that system would send it. */
export function forPlatform(w: ScenarioData, p: MockPlatform): ScenarioData {
  w.platform = p;
  if (p === 'windows') return w;
  w.versions = w.versions.map((v): MockVersion => ({
    ...v,
    drive: '',
    question: v.question ? { ...v.question, ...(v.question.drive !== undefined ? { drive: '' } : {}) } : null,
    // The engine's own step names the place in that system's words; the mock's only sample names a drive.
    recoveryStep: v.recoveryStep?.includes('drive ')
      ? "WoW1's addon settings are on a disk that isn't connected. Connect it, then press Check again, or pick another main."
      : v.recoveryStep,
    accounts: v.accounts.map((a) => ({
      ...a,
      planNotes: a.planNotes?.map((n) => (n.kind === 'linkTargetNotAFolder' ? { ...n, target: localPath(p, n.target) } : n)),
    })),
  }));
  if (w.refuseOnce) w.refuseOnce = localError(p, w.refuseOnce);
  if (w.refuseOnceFor) w.refuseOnceFor = Object.fromEntries(Object.entries(w.refuseOnceFor).map(([k, e]) => [k, localError(p, e)]));
  w.failOnce = Object.fromEntries(Object.entries(w.failOnce).map(([k, e]) => [k, localError(p, e)]));
  if (w.backup?.refuse) w.backup = { ...w.backup, refuse: localError(p, w.backup.refuse) };
  if (w.backups?.folder?.path) w.backups = { ...w.backups, folder: { ...w.backups.folder, path: localPath(p, w.backups.folder.path) } };
  return w;
}
