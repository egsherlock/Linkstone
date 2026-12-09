import { Fragment, useContext, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import type { AccountView, Character } from '../api/types';
import { accountIsOld, cardLines, fitNames, isEmptyAccount, titleParts } from '../logic/accounts';
import { VersionCodeContext } from '../ui/versionContext';
import { isOld, playedWords } from '../logic/time';
import { t } from '../text/en';
import { classColour, className as classWord } from '../ui/classColours';

let canvas: HTMLCanvasElement | null = null;
function measurer(el: HTMLElement): ((s: string) => number) | null {
  if (typeof document === 'undefined') return null;
  canvas ??= document.createElement('canvas');
  const ctx = canvas.getContext?.('2d');
  if (!ctx) return null;
  // Built from parts: the "font" shorthand reads empty in Chromium when font-variant-numeric is set.
  const cs = getComputedStyle(el);
  ctx.font = `500 ${cs.fontSize} ${cs.fontFamily}`;
  return (s) => ctx.measureText(s).width;
}

const SEP = ' · ';

/** A character's name: class colour when known (POLISH 3), plain `ink` otherwise; muted when old. */
export function CharacterName({ character, muted, details }: { character: Pick<Character, 'name' | 'classId'>; muted?: boolean; details?: boolean }) {
  const code = useContext(VersionCodeContext);
  const colour = muted ? null : classColour(character.classId, code);
  const word = colour && character.classId ? classWord[character.classId] : undefined;
  return (
    <span
      className={`font-medium ${muted ? 'text-ink-3' : colour ? '' : 'text-ink'}`}
      style={colour ? { color: colour } : undefined}
      // The class as a word only in Details (POLISH 3.4): a tooltip and the screen reader's name.
      title={details ? word : undefined}
      aria-label={details && word ? `${character.name}, ${word}` : undefined}
    >
      {character.name}
    </span>
  );
}

/** The account's title: its display name; with a nickname, the licence name beside it, muted (FLOW 4.2). */
export function AccountTitle({ account, name, old, className = '' }: { account: AccountView; name: string; old?: boolean; className?: string }) {
  const p = titleParts(account, name);
  return (
    <span className={`flex min-w-0 items-baseline gap-2 ${className}`}>
      <span className={`truncate ${old ? 'text-ink-2' : 'text-ink'}`}>{p.title}</span>
      {p.muted && <span className="shrink-0 text-small font-normal text-ink-3">{p.muted}</span>}
    </span>
  );
}

/**
 * Beside the title: when it was played, or for an account with nothing to show, that it never
 * was here. An older WoW login says so first ("Older WoW login · Not played on this PC"): it is
 * listed with this login's accounts, not as a group of its own.
 */
function titleMeta(a: AccountView, now: Date): string {
  const played = isEmptyAccount(a)
    ? a.lastPlayed.kind === 'notOnThisPc'
      ? t.notPlayedHere()
      : `${t.noCharactersYet}${SEP}${playedWords(a.lastPlayed, now)}`
    : playedWords(a.lastPlayed, now);
  return a.loginGroup.kind === 'legacy' ? `${t.groupLegacy}${SEP}${played}` : played;
}

const Dot = () => (
  <span aria-hidden="true" className="text-ink-3">
    {SEP}
  </span>
);

/**
 * The character line, one format everywhere (POLISH 4.13, 4.20): names separated by " · ",
 * then "and N more", then the account's one realm or playstyle. In card size, when the
 * characters are on different realms, each name carries its realm. In row size (`fit`) the
 * line never wraps: names drop from the end and "and N more" rises to match; a name is
 * never cut. Names in class colour; realms `ink-2`; separators and "and N more" `ink-3`.
 */
export function CharacterLine({ account, now, fit, dim, className = '' }: { account: AccountView; now: Date; fit?: boolean; dim?: boolean; className?: string }) {
  const c = cardLines(account, now);
  const old = dim || accountIsOld(account, now);
  const ref = useRef<HTMLParagraphElement>(null);
  const chars = account.topCharacters;
  const perName = !fit && c.lines.some((l) => l.place);
  const key = `${account.id}:${chars.map((x) => x.name).join(',')}:${account.characterCount}:${c.place}`;
  const [fitted, setFitted] = useState<{ key: string; shown: number; place: boolean } | null>(null);

  useLayoutEffect(() => {
    const el = ref.current;
    if (!fit || !el) return;
    const measure = () => {
      const width = el.clientWidth;
      const m = width ? measurer(el) : null;
      const r = fitNames(
        chars.map((x) => x.name),
        account.characterCount,
        c.place,
        m ? (s) => m(s) <= width + 0.5 : () => true,
      );
      setFitted({ key, ...r });
    };
    measure();
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
    // `key` stands for the account's names and counts.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [fit, key]);

  if (c.empty) return null;
  const quiet = old ? 'text-ink-3' : 'text-ink-2';
  if (c.lines.length === 0) return <p className={`${quiet} ${className}`}>{account.lastPlayed.kind === 'notOnThisPc' ? t.charactersCount(account.characterCount) : t.charactersNotHere(account.characterCount)}</p>;

  const fitNow = fit && fitted && fitted.key === key ? fitted : null;
  const shown = fitNow ? fitNow.shown : chars.length;
  const withPlace = fitNow ? fitNow.place : true;
  const more = account.characterCount - shown;
  const full = fit ? [chars.map((x) => x.name).join(SEP), account.characterCount > chars.length ? t.andMore(account.characterCount - chars.length) : '', c.place].filter(Boolean).join(SEP) : undefined;

  return (
    <p ref={ref} className={`${fit ? 'overflow-hidden whitespace-nowrap' : ''} ${className}`} title={fitNow && (shown < chars.length || !withPlace) ? full : undefined}>
      {/* The separator sits outside each name's no-wrap group, so a card line wraps between names, never inside one. */}
      {chars.slice(0, shown).map((ch, i) => (
        <Fragment key={ch.id}>
          {i > 0 && <Dot />}
          <span className={perName ? 'whitespace-nowrap' : undefined}>
            <CharacterName character={ch} muted={old || isOld(ch.lastPlayed, now)} />
            {perName && c.lines[i]?.place && <span className={quiet}> {c.lines[i].place}</span>}
          </span>
        </Fragment>
      ))}
      {more > 0 && (
        <>
          <Dot />
          <span className="whitespace-nowrap text-ink-3">{t.andMore(more)}</span>
        </>
      )}
      {!perName && c.place && withPlace && (
        <>
          <Dot />
          <span className={`whitespace-nowrap ${quiet}`}>{c.place}</span>
        </>
      )}
    </p>
  );
}

/**
 * One account line, both sizes (POLISH 4.13): line 1 the title (body 600) with "Played …"
 * beside it (small, ink-3) and an optional control at the right; line 2 the character line.
 * An account with nothing to show is one line. `row` fits the characters to one line.
 */
export function AccountLine({
  account,
  name,
  now,
  row,
  right,
  under,
  dim,
  tag,
}: {
  /** A dimmed account ("Not linking"): names in plain muted text, so dimming still reads as dimming. */
  dim?: boolean;
  account: AccountView;
  name: string;
  now: Date;
  /** Row size: the character line on one line, fitted. */
  row?: boolean;
  /** A control or status at the right, level with the title. */
  right?: ReactNode;
  /** Lines after the characters: what it loses, notes. */
  under?: ReactNode;
  /** A quiet tag after the played time on the title line ("Linked" on the review). Never wraps the name. */
  tag?: ReactNode;
}) {
  const old = accountIsOld(account, now);
  return (
    <div className="min-w-0 flex-1">
      <div className="flex min-w-0 items-center gap-2.5">
        {/* The name never gives way: the played time truncates first when the row is narrow (larger text). */}
        <AccountTitle account={account} name={name} old={old} className="max-w-[70%] shrink-0 text-body font-semibold" />
        <span className="min-w-0 truncate text-small text-ink-3">{titleMeta(account, now)}</span>
        {tag && <span className="flex shrink-0 items-center text-small text-ink-2">{tag}</span>}
        {right && <span className="ml-auto flex shrink-0 items-center pl-3">{right}</span>}
      </div>
      <CharacterLine account={account} now={now} fit={row} dim={dim} className="mt-0.5 text-small" />
      {under}
    </div>
  );
}

/** Card size: the same line, characters free to wrap (pick, review, working). */
export function AccountCard(props: { account: AccountView; name: string; now: Date; under?: ReactNode; right?: ReactNode; dim?: boolean; tag?: ReactNode }) {
  return <AccountLine {...props} />;
}

/** Row size: the same line, characters fitted to one line (Home, the one-account screen). */
export function AccountRowText({ account, name, now }: { account: AccountView; name: string; now: Date }) {
  return <AccountLine account={account} name={name} now={now} row />;
}

