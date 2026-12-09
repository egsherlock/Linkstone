import { useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import type { AccountView } from '../api/types';
import { accountIsOld, cardLines, fitRowLine, isEmptyAccount, rowLineInput, titleParts, type RowLineInput } from '../logic/accounts';
import { playedWords } from '../logic/time';
import { joinList, t } from '../text/en';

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

/** The words beside an empty account's title: when it was played, or that it never was here. */
const emptyWords = (a: AccountView, now: Date) => (a.lastPlayed.kind === 'notOnThisPc' ? t.notPlayedHere() : `${t.noCharactersYet} · ${playedWords(a.lastPlayed, now)}`);

/**
 * Row size (FLOW 4.7): two lines, title then characters · realm · played. An
 * account with nothing to show is a single line: its title, then "Not played
 * on this PC" in muted text, so a list with several reads as quiet, not empty.
 */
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
  if (isEmptyAccount(account)) {
    return (
      <span className="flex min-w-0 flex-1 items-baseline gap-2.5">
        <AccountTitle account={account} name={name} old={old} className="text-[14px] leading-5 font-medium" />
        <span className="truncate text-[13px] leading-5 text-ink-3">{emptyWords(account, now)}</span>
      </span>
    );
  }
  return (
    <span className="flex min-w-0 flex-1 flex-col">
      <AccountTitle account={account} name={name} old={old} className="text-[14px] leading-5 font-medium" />
      <FitLine input={rowLineInput(account, now, withPlayed)} className={`text-[13px] leading-5 ${old ? 'text-ink-3' : 'text-ink-2'}`} />
    </span>
  );
}

/**
 * The characters of a card, on one line that may wrap (FLOW 4.7, made compact
 * so four or more accounts can be compared at once). One realm or playstyle on
 * the whole account: the names, then the place once. Several: each name with
 * its place beside it, muted. Then "and N more". A name and its place never
 * split across lines.
 */
export function CharacterLine({ account, now, className = '' }: { account: AccountView; now: Date; className?: string }) {
  const c = cardLines(account, now);
  const old = accountIsOld(account, now);
  const quiet = old ? 'text-ink-3' : 'text-ink-2';
  const strong = (o: boolean) => (o || old ? 'text-ink-3' : 'text-ink');
  const dot = (
    <span aria-hidden="true" className="px-1.5 text-ink-3">
      ·
    </span>
  );
  if (c.empty) return <p className={`${quiet} ${className}`}>{t.noCharactersYet}</p>;
  if (c.lines.length === 0) return <p className={`${quiet} ${className}`}>{account.lastPlayed.kind === 'notOnThisPc' ? t.charactersCount(account.characterCount) : t.charactersNotHere(account.characterCount)}</p>;
  const many = c.lines.some((l) => l.place);
  if (!many) {
    const names = c.lines.map((l) => l.name);
    return (
      <p className={className}>
        <span className={strong(false)}>{c.more > 0 ? names.join(', ') : joinList(names)}</span>
        {c.more > 0 && <span className={quiet}> {t.andMore(c.more)}</span>}
        {c.place && (
          <>
            {dot}
            <span className={quiet}>{c.place}</span>
          </>
        )}
      </p>
    );
  }
  return (
    <p className={className}>
      {c.lines.map((l, i) => (
        <span key={i}>
          {i > 0 && dot}
          <span className="whitespace-nowrap">
            <span className={strong(l.old)}>{l.name}</span>
            {l.place && <span className={quiet}> {l.place}</span>}
          </span>
        </span>
      ))}
      {c.more > 0 && (
        <>
          {dot}
          <span className={`whitespace-nowrap ${quiet}`}>{t.andMore(c.more)}</span>
        </>
      )}
    </p>
  );
}

/**
 * Card size, compact: the title with when it was played beside it, then the
 * character line. Used where accounts are compared or confirmed (pick your
 * main, the review, the run), so the same account looks the same from one
 * step to the next.
 */
export function AccountCard({
  account,
  name,
  now,
  under,
  lead,
  right,
}: {
  account: AccountView;
  name: string;
  now: Date;
  /** Lines after the characters: what it loses, notes. */
  under?: ReactNode;
  /** A radio or similar before the title. */
  lead?: ReactNode;
  /** A control or status at the right, level with the title. */
  right?: ReactNode;
}) {
  const old = accountIsOld(account, now);
  return (
    <div className="flex min-w-0 items-start gap-3">
      {lead}
      <div className="min-w-0 flex-1">
        {/* The control sits on the title line only, so the lines below keep the same width on every screen. */}
        <div className="flex min-w-0 items-center gap-2.5">
          <AccountTitle account={account} name={name} old={old} className="text-[15px] leading-[22px] font-semibold" />
          <span className={`shrink-0 text-[13px] leading-[22px] whitespace-nowrap ${old ? 'text-ink-3' : 'text-ink-2'}`}>{playedWords(account.lastPlayed, now)}</span>
          {right && <span className="ml-auto flex shrink-0 items-center pl-3">{right}</span>}
        </div>
        {!isEmptyAccount(account) && <CharacterLine account={account} now={now} className="text-[13px] leading-5" />}
        {under}
      </div>
    </div>
  );
}
