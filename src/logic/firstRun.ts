import type { ScanResult, VersionSummary } from '../api/types';
import { isTestVersion } from './versions';

export const playable = (s: ScanResult) => s.versions.filter((v) => !v.oldInstall);

/**
 * First run (FLOW 6.2): when no version is linked yet, the version that is
 * not a test version, has two or more played accounts, and was played most
 * recently. Only test versions qualify: the newest of those.
 */
export function firstRunVersion(s: ScanResult): VersionSummary | null {
  const list = playable(s);
  if (list.some((v) => v.firstRunState === 'linked' || v.firstRunState === 'alreadyLinkedNothingToDecide')) return null;
  const qualifies = list.filter((v) => (v.firstRunState === 'needsPick' || v.firstRunState === 'twoMains') && v.playedAccountCount >= 2 && v.card.kind !== 'lookOnly');
  const newest = (vs: VersionSummary[]) => [...vs].sort((a, b) => (b.lastPlayed ?? '').localeCompare(a.lastPlayed ?? ''))[0] ?? null;
  return newest(qualifies.filter((v) => !isTestVersion(v.code))) ?? newest(qualifies);
}
