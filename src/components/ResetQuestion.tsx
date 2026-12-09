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
export function ResetQuestion({
  questions,
  onDone,
  onCancel,
  nameOf,
}: {
  questions: Reset[];
  onDone: (copyAnyway: LinkThing[]) => void;
  onCancel: () => void;
  /** Names the account a first copy is compared with. */
  nameOf: (id: string) => string;
}) {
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
      // A first copy (`comparedWith`) has no "before": it says plainly that the main has far fewer.
      title={q.comparedWith ? t.firstCopyTitle(thingName[q.thing]) : t.mainLooksResetTitle(thingName[q.thing])}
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
      <p className="font-medium text-ink">
        {q.comparedWith ? t.firstCopy(q.thing, q.now, nameOf(q.comparedWith), q.before) : t.mainLooksReset(thingName[q.thing], q.before, q.now)}
      </p>
    </Modal>
  );
}
