import { Archive, Gamepad2, ShieldCheck, Undo2 } from 'lucide-react';
import { t } from '../text/en';
import { Button } from './Button';
import { Modal } from './Dialog';

const icons = [ShieldCheck, Gamepad2, Archive, Undo2];

/** Four lines, no more (CLARITY feature 12). Reached from the first screen and from Settings. */
export function SafePanel({ onClose }: { onClose: () => void }) {
  return (
    <Modal
      title={t.safeTitle}
      labelledBy="safe-title"
      onClose={onClose}
      footer={(close) => (
        <Button variant="primary" main autoFocus onClick={close}>
          {t.gotIt}
        </Button>
      )}
    >
      <ul className="mt-2 flex flex-col gap-3">
        {t.safeLines().map((line, i) => {
          const Icon = icons[i];
          return (
            <li key={i} className="flex gap-3 text-ink">
              <Icon size={16} className="mt-[3px] shrink-0 text-ink-2" aria-hidden="true" />
              <span>{line}</span>
            </li>
          );
        })}
      </ul>
    </Modal>
  );
}
