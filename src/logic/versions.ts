import type { VersionCode } from '../api/types';
import { versionName, versionSubtitle } from '../text/en';

export type VersionTag = 'PTR' | 'BETA' | 'ALPHA' | 'TEST';
export type IconFamily = 'retail' | 'classic' | 'classicEra' | 'anniversary' | 'forever' | 'none';

const info: Record<VersionCode, { family: IconFamily; tag?: VersionTag }> = {
  wow: { family: 'retail' },
  wowt: { family: 'retail', tag: 'PTR' },
  wowxptr: { family: 'retail', tag: 'PTR' },
  wow_beta: { family: 'retail', tag: 'BETA' },
  wow_alpha: { family: 'retail', tag: 'ALPHA' },
  wow_classic: { family: 'classic' },
  wow_classic_ptr: { family: 'classic', tag: 'PTR' },
  wow_classic_era: { family: 'classicEra' },
  wow_classic_era_ptr: { family: 'classicEra', tag: 'PTR' },
  wow_anniversary: { family: 'anniversary' },
  wowf: { family: 'forever' },
  wow_classic_beta: { family: 'forever', tag: 'TEST' },
  wow_classic_titan: { family: 'none' },
};

export function versionInfo(code: VersionCode) {
  return { ...info[code], name: versionName[code], subtitle: versionSubtitle[code] };
}

/** The version's name as used inside sentences ("Retail", "Retail test realm"). */
export function versionLabel(code: VersionCode): string {
  return versionName[code];
}
