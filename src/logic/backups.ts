// The Backups page's words, worked out from the core's answers (CONTRACT "full backups").
// Pure functions, so every state can be tested without a screen.
import type { BackupFolderView, BackupFolderWarning, BackupSet, BackupSetVersion, BackUpNowVersion, VersionSummary } from '../api/types';
import { t } from '../text/en';
import { errorText } from './errors';
import { calendarDays, dayAndTime, formatBytes, timeOfDay, timeWords } from './time';
import { fullLabelOf } from './versions';

/**
 * A folder as a person reads it: under the user folder, each folder from there ("Documents ›
 * Linkstone backups", the default; "OneDrive › Documents › Linkstone backups" where OneDrive
 * keeps Documents), otherwise the drive then each folder, joined with "›". The user folder's
 * own name is left out: it is the person's account name, and "C: › Users › …" says nothing
 * they need.
 */
export function readablePath(path: string): string {
  const parts = path.split(/[\\/]+/).filter(Boolean);
  // C:\Users\<name>\… and /Users/<name>/… (macOS) and /home/<name>/…
  const users = parts.findIndex((p, i) => (i <= 1 && /^(users|home)$/i.test(p)));
  if (users >= 0 && parts.length > users + 2) return parts.slice(users + 2).join(' › ');
  // A second disk by its name: /Volumes/<disk>/… (macOS), /media/<user>/<disk>/… and /run/media/<user>/<disk>/… (Linux).
  if (path.startsWith('/')) {
    const at = parts[0] === 'Volumes' ? 1 : parts[0] === 'media' ? 2 : parts[0] === 'run' && parts[1] === 'media' ? 3 : -1;
    if (at > 0 && parts.length > at) return parts.slice(at).join(' › ');
  }
  return parts.join(' › ') || path;
}

export type Tone = 'info' | 'warn';

/** The folder's state in one line, or nothing when it is fine. */
export function folderStateLine(folder: BackupFolderView): { tone: Tone; text: string } | null {
  switch (folder.state) {
    case 'ok':
      return folder.willBeMade ? { tone: 'info', text: t.folderWillBeMade } : null;
    case 'missing':
      return { tone: 'warn', text: t.folderMissing };
    case 'notUsable':
      return { tone: 'warn', text: t.folderRefused(folder.refused) };
    case 'notChosen':
      return null;
    default:
      return null;
  }
}

/** True when the folder is there to open ("Show in folder" is hidden otherwise). */
export const folderExists = (folder: BackupFolderView) => folder.state === 'ok' && !folder.willBeMade && !!folder.path;

/** True when the folder can take a backup now: there, or the default not made yet. */
export const folderUsable = (folder: BackupFolderView) => folder.state === 'ok';

export function warningText(w: BackupFolderWarning): string {
  switch (w.kind) {
    case 'cloudSynced':
      return t.folderCloud(w.service);
    case 'removable':
      return t.folderRemovable;
    case 'network':
      return t.folderNetwork;
    case 'sameDriveAsGame':
      return t.folderSameDrive;
  }
}

/** "today, 14:02", "yesterday, 09:10", "4 days ago", "3 weeks ago", "March". */
export function relativeWhen(iso: string, now: Date): string {
  const days = calendarDays(new Date(iso), now);
  if (days <= 0) return t.whenToday(timeOfDay(iso));
  if (days === 1) return t.whenYesterday(timeOfDay(iso));
  return timeWords(iso, now).toLowerCase();
}

/** True when `relativeWhen` already says the exact time. */
export const relativeIsExact = (iso: string, now: Date) => calendarDays(new Date(iso), now) <= 1;

/** A list row's title: "Today, 14:02", "Yesterday, 09:10", "8 Dec, 21:14". */
export function setTitle(iso: string, now: Date): string {
  const days = calendarDays(new Date(iso), now);
  if (days <= 0) return t.setToday(timeOfDay(iso));
  if (days === 1) return t.setYesterday(timeOfDay(iso));
  return dayAndTime(iso, now);
}

/** A version's name: as the rail names it now, else as it was named then, else "No longer installed". */
export function versionNamer(versions: VersionSummary[]) {
  return (versionId: string, label?: string): string => {
    const v = versions.find((x) => x.id === versionId);
    return v ? fullLabelOf(v) : (label ?? t.versionNoLongerHere);
  };
}

export const setBytes = (set: BackupSet) => set.versions.reduce((sum, v) => sum + v.bytes, 0);

/** The "First" mark: plain when every version in the set is its first, else which. */
export function firstMark(set: BackupSet, name: (v: BackupSetVersion) => string): string | null {
  const firsts = set.versions.filter((v) => v.first);
  if (firsts.length === 0) return null;
  if (firsts.length === set.versions.length) return t.firstMark;
  return firsts.map((v) => t.firstFor(name(v))).join(' · ');
}

/** One line per version whose backup is not fine; nothing for those that are. */
export function setStateLine(v: BackupSetVersion, name: string): string | null {
  switch (v.state.kind) {
    case 'ok':
      return null;
    case 'missing':
      return t.setMissing(name);
    case 'unfinished':
      return v.gameStarted ? t.setGameStarted(name, v.state.have, v.state.total) : t.setUnfinished(name, v.state.have, v.state.total);
    case 'damaged':
      return t.setDamaged(name);
  }
}

/** "Show in folder" is offered for a backup whose folder is there. */
export const canShow = (v: BackupSetVersion) => v.state.kind !== 'missing';

export interface Outcome {
  text: string;
  /** Files it could not copy, said on a second line. */
  notCopied?: string;
  /** Not everything went as asked: said with an icon, never by colour alone. */
  fine: boolean;
}

/** What happened to one version of a "Back up now". */
export function outcomeOf(v: BackUpNowVersion, version: string): Outcome {
  if (v.notStarted) return { text: t.outcomeNotStarted, fine: false };
  if (v.error && !v.result) {
    const e = v.error;
    if (e.code === 'gameRunning') return { text: t.outcomeGameRunning, fine: false };
    if (e.code === 'notEnoughSpace') return { text: t.outcomeNoSpace(e.drive ?? '', formatBytes(e.neededBytes ?? 0), formatBytes(e.freeBytes ?? 0)), fine: false };
    return { text: errorText(e, '', 'link', version), fine: false };
  }
  const r = v.result;
  if (!r) return { text: t.outcomeNotStarted, fine: false };
  const files = r.files ?? 0;
  const notCopied = r.filesNotCopied ? t.backupNotCopied(r.filesNotCopied) : undefined;
  if (r.gameStarted) return { text: t.outcomeGameStarted(files), notCopied, fine: false };
  if (r.cancelled) return { text: t.outcomeCancelled(files), notCopied, fine: false };
  if (r.unfinished) return { text: t.outcomeUnfinished(files), notCopied, fine: false };
  return { text: t.outcomeDone(formatBytes(r.bytes), files), notCopied, fine: !notCopied };
}
