// Development only: every version icon at every size, for checking the flags.
import type { VersionCode } from '../api/types';
import { VersionIcon, VersionName } from '../components/VersionIcon';

const codes: VersionCode[] = [
  'wow', 'wowt', 'wowxptr', 'wow_beta', 'wow_alpha', 'wow_classic', 'wow_classic_ptr', 'wow_classic_era',
  'wow_classic_era_ptr', 'wow_anniversary', 'wowf', 'wow_classic_beta', 'wow_classic_titan',
];

export function IconGallery() {
  return (
    <div className="h-full overflow-y-auto bg-canvas px-8 py-6">
      <table className="text-[13px]">
        <tbody>
          {codes.map((c) => (
            <tr key={c} className="border-b border-line">
              {[24, 32, 44, 64].map((s) => (
                <td key={s} className="px-4 py-2">
                  <VersionIcon code={c} size={s} />
                </td>
              ))}
              <td className="px-4 py-2 text-ink">
                <VersionName code={c} />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
