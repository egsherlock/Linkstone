import type { VersionCode } from '../api/types';
import { versionInfo, type IconFamily, type VersionTag } from '../logic/versions';
import { tagClass } from './tagStyles';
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
 * A version's icon: Blizzard's file shown whole and unaltered, with the app's
 * own corner flag on top for test versions. Below 40 px the flag shows the
 * word's first letter; the chip beside the name always carries the full word.
 */
export function VersionIcon({ code, size = 32, ring = 'var(--color-canvas)' }: { code: VersionCode; size?: number; ring?: string }) {
  const v = versionInfo(code);
  const small = size < 40;
  return (
    <span className="relative inline-flex shrink-0" style={{ width: size, height: size }} aria-hidden="true">
      {v.family === 'none' ? (
        <PlaceholderIcon size={size} />
      ) : (
        <img src={iconFor[v.family]} width={size} height={size} alt="" draggable={false} className="block select-none" />
      )}
      {v.tag && (
        <span
          className={`absolute flex items-center justify-center rounded-[4px] font-display font-bold leading-none ${tagClass[v.tag].flag}`}
          style={{
            right: small ? -3 : -6,
            bottom: small ? -3 : -4,
            height: small ? 15 : 17,
            minWidth: small ? 15 : undefined,
            padding: small ? '0 2px' : '0 5px',
            fontSize: 12,
            letterSpacing: small ? 0 : '0.06em',
            boxShadow: `0 0 0 2px ${ring}`,
          }}
        >
          {small ? v.tag.charAt(0) : v.tag}
        </span>
      )}
    </span>
  );
}

function PlaceholderIcon({ size }: { size: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 48 48" fill="none">
      <circle cx="24" cy="24" r="17" stroke="var(--color-line-strong)" strokeWidth="2" strokeDasharray="4 3" />
      <path d="M24 15.5 32.5 24 24 32.5 15.5 24Z" stroke="var(--color-ink-3)" strokeWidth="2" strokeLinejoin="round" />
    </svg>
  );
}

/** The test-version word as a chip beside a version's name. */
export function TagChip({ tag }: { tag: VersionTag }) {
  return (
    <span
      className={`inline-flex h-[18px] shrink-0 items-center rounded-[4px] border px-1.5 font-display text-[12px] font-bold leading-none tracking-[0.06em] ${tagClass[tag].chip}`}
    >
      {tag}
    </span>
  );
}

/** Name with its chip, and the full tag for screen readers. */
export function VersionName({ code, className = '' }: { code: VersionCode; className?: string }) {
  const v = versionInfo(code);
  return (
    <span className={`inline-flex min-w-0 flex-wrap items-center gap-x-2 gap-y-0.5 ${className}`}>
      <span className="min-w-0">{v.name}</span>
      {v.tag && <TagChip tag={v.tag} />}
    </span>
  );
}
