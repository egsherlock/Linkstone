import type { ClassicExpansion, VersionCode, VersionSummary } from '../api/types';
import { expansionName, t, versionName } from '../text/en';

export type IconFamily = 'retail' | 'classic' | 'classicEra' | 'anniversary' | 'forever' | 'none';

/** FLOW 3.1 and 3.2: icon family, parent (for test versions) and rail order. */
const info: Record<VersionCode, { family: IconFamily; parent?: VersionCode; order: number }> = {
  wow: { family: 'retail', order: 0 },
  wowt: { family: 'retail', parent: 'wow', order: 1 },
  wowxptr: { family: 'retail', parent: 'wow', order: 2 },
  wow_beta: { family: 'retail', parent: 'wow', order: 3 },
  wowdev: { family: 'retail', parent: 'wow', order: 5 },
  wow_classic: { family: 'classic', order: 10 },
  wow_classic_ptr: { family: 'classic', parent: 'wow_classic', order: 11 },
  wow_classic_era: { family: 'classicEra', order: 20 },
  wow_classic_era_ptr: { family: 'classicEra', parent: 'wow_classic_era', order: 21 },
  wow_anniversary: { family: 'anniversary', order: 30 },
  wowf: { family: 'forever', order: 40 },
  wow_classic_beta: { family: 'forever', parent: 'wowf', order: 41 },
  wow_classic_titan: { family: 'none', order: 50 },
};

export function iconFamily(code: VersionCode): IconFamily {
  return info[code].family;
}

/**
 * The version's name everywhere ("Retail", "Retail test realm"). Classic and
 * its test realm take the expansion's name when the build gives it
 * (DIRECTION ruling 12): "Mists of Pandaria Classic".
 */
export function versionLabel(code: VersionCode, expansion?: ClassicExpansion | null): string {
  if (expansion && code === 'wow_classic') return expansionName[expansion];
  if (expansion && code === 'wow_classic_ptr') return `${expansionName[expansion]} test realm`;
  return versionName[code];
}

export const labelOf = (v: Pick<VersionSummary, 'code' | 'expansion'>) => versionLabel(v.code, v.expansion);

/**
 * The name where there is no "Old install" line under it (a page title, History, Backups, the
 * narrow rail's tooltip): an old install says so, so it is never mistaken for the version of the
 * same name.
 */
export const fullLabelOf = (v: Pick<VersionSummary, 'code' | 'expansion' | 'oldInstall'>) => (v.oldInstall ? t.oldInstallName(labelOf(v)) : labelOf(v));

/** The versions in the list: every one not hidden (DECISIONS 2026-12-09, late). */
export const shownVersions = (versions: VersionSummary[]) => versions.filter((v) => !v.hidden);

export interface RailItem {
  version: VersionSummary;
  /** A test version shown under its installed parent: indented, smaller icon. */
  child: boolean;
}

/**
 * Fixed rail order by family, parent first, then its test versions (FLOW 3.2); old installs after
 * all the others, in the same order among themselves (DECISIONS 2026-12-09, late). A test version
 * sits under its parent only when both are old installs or neither is.
 */
export function railItems(versions: VersionSummary[]): RailItem[] {
  const present = new Set(versions.map((v) => `${v.code}/${v.oldInstall}`));
  return [...versions]
    .sort((a, b) => Number(a.oldInstall) - Number(b.oldInstall) || info[a.code].order - info[b.code].order)
    .map((v) => {
      const parent = info[v.code].parent;
      return { version: v, child: !!parent && present.has(`${parent}/${v.oldInstall}`) };
    });
}

export const isTestVersion = (code: VersionCode) => !!info[code].parent;
