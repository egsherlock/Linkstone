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
 */
export function VersionIcon({ code, size = 28 }: { code: VersionCode; size?: number }) {
  const family = iconFamily(code);
  return (
    <span className="inline-flex shrink-0" style={{ width: size, height: size }} aria-hidden="true">
      {family !== 'none' && <img src={iconFor[family]} width={size} height={size} alt="" draggable={false} className="block select-none" />}
    </span>
  );
}
