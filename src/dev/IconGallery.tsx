// Development only: every version icon at every size it is used, with its
// name. Never in a production build (App.tsx loads it behind import.meta.env.DEV).
import type { VersionCode } from '../api/types';
import { VersionIcon } from '../components/VersionIcon';
import { versionLabel } from '../logic/versions';

const codes: VersionCode[] = [
  'wow', 'wowt', 'wowxptr', 'wow_beta', 'wowdev', 'wow_classic', 'wow_classic_ptr', 'wow_classic_era',
  'wow_classic_era_ptr', 'wow_anniversary', 'wowf', 'wow_classic_beta', 'wow_classic_titan',
];

export default function IconGallery() {
  return (
    <div className="h-full overflow-y-auto bg-canvas px-8 py-6">
      <table className="text-[13px]">
        <tbody>
          {codes.map((c) => (
            <tr key={c} className="border-b border-line">
              {[20, 24, 28, 40].map((s) => (
                <td key={s} className="px-4 py-2">
                  <VersionIcon code={c} size={s} />
                </td>
              ))}
              <td className="px-4 py-2 text-ink">{versionLabel(c, c === 'wow_classic' || c === 'wow_classic_ptr' ? 'mistsOfPandaria' : null)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
