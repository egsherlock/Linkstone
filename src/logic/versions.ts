import type { ClassicExpansion, VersionCode, VersionSummary } from '../api/types';
import { expansionName, versionName } from '../text/en';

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

export interface RailItem {
  version: VersionSummary;
  /** A test version shown under its installed parent: indented, smaller icon. */
  child: boolean;
}

/** Fixed rail order by family, parent first, then its test versions (FLOW 3.2). */
export function railItems(versions: VersionSummary[]): RailItem[] {
  const present = new Set(versions.map((v) => v.code));
  return [...versions]
    .sort((a, b) => info[a.code].order - info[b.code].order || Number(a.oldInstall) - Number(b.oldInstall))
    .map((v) => {
      const parent = info[v.code].parent;
      return { version: v, child: !!parent && present.has(parent) };
    });
}

export const isTestVersion = (code: VersionCode) => !!info[code].parent;
