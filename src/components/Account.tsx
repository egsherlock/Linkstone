import { useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import type { AccountView } from '../api/types';
import { accountIsOld, cardLines, fitRowLine, rowLineInput, titleParts, type RowLineInput } from '../logic/accounts';
import { playedWords } from '../logic/time';
import { t } from '../text/en';

let canvas: HTMLCanvasElement | null = null;
function measurer(font: string): ((s: string) => number) | null {
  if (typeof document === 'undefined') return null;
  canvas ??= document.createElement('canvas');
  const ctx = canvas.getContext?.('2d');
  if (!ctx) return null;
  ctx.font = font;
  return (s) => ctx.measureText(s).width;
}

/**
 * The row's character line, fitted to its width (FLOW 4.7): names drop from
 * the end and "and N more" rises to match; a name is never cut.
 */
export function FitLine({ input, className = '' }: { input: RowLineInput; className?: string }) {
  const ref = useRef<HTMLSpanElement>(null);
  const full = fitRowLine(input, () => true);
  const key = JSON.stringify(input);
  const [fitted, setFitted] = useState<{ key: string; text: string } | null>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => {
      const width = el.clientWidth;
      // Built from parts: the "font" shorthand reads empty in Chromium when font-variant-numeric is set.
      const cs = getComputedStyle(el);
      const m = width ? measurer(`${cs.fontStyle} ${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`) : null;
      const parsed = JSON.parse(key) as RowLineInput;
      setFitted({ key, text: m ? fitRowLine(parsed, (s) => m(s) <= width + 0.5) : fitRowLine(parsed, () => true) });
    };
    measure();
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [key]);
  const text = fitted && fitted.key === key ? fitted.text : full;
  return (
    <span ref={ref} className={`block min-w-0 overflow-hidden whitespace-nowrap ${className}`} title={text === full ? undefined : full}>
      {text}
    </span>
  );
}

/** The account's title: its display name; with a nickname, the licence name beside it, muted (FLOW 4.2). */
export function AccountTitle({ account, name, old, className = '' }: { account: AccountView; name: string; old?: boolean; className?: string }) {
  const p = titleParts(account, name);
  return (
    <span className={`flex min-w-0 items-baseline gap-2 ${className}`}>
      <span className={`truncate ${old ? 'text-ink-2' : 'text-ink'}`}>{p.title}</span>
      {p.muted && <span className="shrink-0 text-[13px] font-normal text-ink-3">{p.muted}</span>}
    </span>
  );
}

/** Row size (FLOW 4.7): two lines, title then characters · realm · played. */
export function AccountRowText({
  account,
  name,
  now,
  withPlayed = true,
}: {
  account: AccountView;
  name: string;
  now: Date;
  withPlayed?: boolean;
}) {
  const old = accountIsOld(account, now);
  return (
    <span className="flex min-w-0 flex-1 flex-col">
      <AccountTitle account={account} name={name} old={old} className="text-[14px] leading-5 font-medium" />
      <FitLine input={rowLineInput(account, now, withPlayed)} className={`text-[13px] leading-5 ${old ? 'text-ink-3' : 'text-ink-2'}`} />
    </span>
  );
}

/**
 * Card size (FLOW 4.7): title with "Played ..." at the right, the single realm
 * or playstyle once under it, up to three character lines (with a muted
 * second column when they differ), then "and N more".
 */
export function AccountCard({
  account,
  name,
  now,
  right,
  under,
  lead,
}: {
  account: AccountView;
  name: string;
  now: Date;
  /** Replaces "Played ..." at the top right (the review's Link switch puts it under the title). */
  right?: ReactNode;
  /** Lines after the characters: what it loses, notes. */
  under?: ReactNode;
  /** A radio or similar before the title. */
  lead?: ReactNode;
}) {
  const c = cardLines(account, now);
  const old = accountIsOld(account, now);
  const muted = old ? 'text-ink-3' : 'text-ink-2';
  return (
    <div className="flex min-w-0 gap-3">
      {lead}
      <div className="min-w-0 flex-1">
        <div className="flex items-baseline justify-between gap-4">
          <AccountTitle account={account} name={name} old={old} className="text-[15px] leading-6 font-semibold" />
          {right ?? <span className={`shrink-0 text-[13px] ${muted}`}>{playedWords(account.lastPlayed, now)}</span>}
        </div>
        {c.place && <p className={`text-[13px] leading-5 ${muted}`}>{c.place}</p>}
        {c.empty ? (
          <p className={`mt-1 text-[14px] leading-5 ${muted}`}>{t.noCharactersYet}</p>
        ) : c.lines.length === 0 ? (
          <p className={`mt-1 text-[14px] leading-5 ${muted}`}>{account.characterCount === 1 ? '1 character' : `${account.characterCount} characters`}</p>
        ) : (
          <ul className="mt-1 grid grid-cols-[minmax(0,max-content)_1fr] gap-x-6 text-[14px] leading-[22px]">
            {c.lines.map((l, i) => (
              <li key={i} className="contents">
                <span className={`truncate ${l.old || old ? 'text-ink-3' : 'text-ink'}`}>{l.name}</span>
                <span className={`truncate ${l.old || old ? 'text-ink-3' : 'text-ink-2'}`}>{l.place}</span>
              </li>
            ))}
          </ul>
        )}
        {c.more > 0 && c.lines.length > 0 && <p className={`text-[13px] leading-5 ${muted}`}>{t.andMore(c.more)}</p>}
        {under}
      </div>
    </div>
  );
}
