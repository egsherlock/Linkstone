import { useState } from 'react';
import type { LinkThing } from '../api/types';
import type { Reset } from '../logic/resetQuestions';
import { t, thingName } from '../text/en';
import { Button } from './Button';
import { Modal } from './Dialog';

/**
 * "Your main's macros look reset (53 before, none now). Copy them to your other accounts anyway?"
 * One small dialog per thing, before any plan runs; the safe choice first and default. The
 * answer is the list to copy anyway, sent back on the request as `copyResetMain`.
 */
export function ResetQuestion({ questions, onDone, onCancel }: { questions: Reset[]; onDone: (copyAnyway: LinkThing[]) => void; onCancel: () => void }) {
  const [i, setI] = useState(0);
  const [copy, setCopy] = useState<LinkThing[]>([]);
  const q = questions[i];
  const answer = (yes: boolean) => {
    const next = yes ? [...copy, q.thing] : copy;
    if (i + 1 < questions.length) {
      setCopy(next);
      setI(i + 1);
    } else onDone(next);
  };
  return (
    <Modal
      key={q.thing}
      title={t.mainLooksResetTitle(thingName[q.thing])}
      onClose={onCancel}
      footer={() => (
        <>
          <Button onClick={() => answer(true)}>{t.copyAnyway}</Button>
          <Button variant="primary" main autoFocus onClick={() => answer(false)}>
            {t.skipThisTime(thingName[q.thing])}
          </Button>
        </>
      )}
    >
      <p className="font-medium text-ink">{t.mainLooksReset(thingName[q.thing], q.before, q.now)}</p>
    </Modal>
  );
}
