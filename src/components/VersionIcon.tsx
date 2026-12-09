import type { VersionCode } from '../api/types';
import { iconFamily, type IconFamily } from '../logic/versions';
import retail from '../assets/version-icons/retail.svg';
import classicMop from '../assets/version-icons/classic-mists-of-pandaria.svg';
import classicEra from '../assets/version-icons/classic-era.svg';
import anniversary from '../assets/version-icons/burning-crusade-anniversary.svg';
import forever from '../assets/version-icons/forever.svg';

const iconFor: Record<Exclude<IconFamily, 'none'>, string> = {
  retail,
  classic: classicMop,
  classicEra,
  anniversary,
  forever,
};

/**
 * A version's icon: Blizzard's file, shown whole and unaltered. Nothing is
 * drawn on or beside it; the name next to it does the work (DIRECTION, the
 * owner's words). Titan Reforged keeps an empty slot of the same size so its
 * name lines up (FLOW 3.3).
 *
 * `muted`: shown without colour (an old install in the list, any version in the Hidden drawer:
 * DECISIONS 2026-12-09, late). Only how it is painted changes; the file is untouched and nothing
 * is drawn on or around it.
 */
export function VersionIcon({ code, size = 28, muted = false }: { code: VersionCode; size?: number; muted?: boolean }) {
  const family = iconFamily(code);
  return (
    <span className={`inline-flex shrink-0 ${muted ? 'icon-muted' : ''}`} style={{ width: size, height: size }} aria-hidden="true" data-muted={muted || undefined}>
      {family !== 'none' && <img src={iconFor[family]} width={size} height={size} alt="" draggable={false} className="block select-none" />}
    </span>
  );
}
