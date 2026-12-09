import { useContext, useEffect, useMemo, useState } from 'react';
import { CharacterName } from '../components/Account';
import { VersionCodeContext } from '../ui/versionContext';
import { classColour } from '../ui/classColours';
import { Search } from 'lucide-react';
import type { AccountStatus, AccountView, Character, UiError, VersionDetail } from '../api/types';
import { ActionNotice, ReadFailed } from '../components/Failure';
import { toUiError } from '../logic/failure';
import { useApp } from '../state/app';
import { Sheet } from '../components/Dialog';
import { Button } from '../components/Button';
import { StatusLabel } from '../components/Status';
import { Expander } from '../components/Expander';
import { characterGroups, SEARCH_FROM, titleParts, type CharacterGroup } from '../logic/accounts';
import { thingOrder } from '../logic/loses';
import { linkedOnDisk } from '../logic/status';
import { playedWords } from '../logic/time';
import type { CardAction } from '../logic/card';
import { reasonText, t, thingLabel } from '../text/en';

/**
 * The account Details panel (FLOW 7.3): who it is, its status with the
 * button that fixes it, what it uses from the main, every character, the
 * nickname, and "About this account". The Link switch is pinned at the bottom.
 */
export function Details({
  account,
  name,
  status,
  detail,
  onAction,
  onUnlink,
  onLink,
  onChangeMain,
  onClose,
  onChanged,
}: {
  /** A not-linked account: link it, through the review. */
  onLink: () => void;
  /** The main: change it. */
  onChangeMain?: () => void;
  /** Switching a linked account off unlinks it, through the unlink dialog (IMPROVEMENTS 1.1). */
  onUnlink: () => void;
  account: AccountView;
  name: string;
  status: AccountStatus;
  detail: VersionDetail;
  onAction: (action: CardAction) => Promise<void> | void;
  onClose: () => void;
  onChanged: () => Promise<void>;
}) {
  const { backend, now, info } = useApp();
  const [nick, setNick] = useState(account.nickname ?? '');
  const [saved, setSaved] = useState(false);
  const [saving, setSaving] = useState(false);
  const [busy, setBusy] = useState(false);
  const [prefError, setPrefError] = useState<UiError | null>(null);
  const p = titleParts(account, name);
  const locked = account.reason === 'setUpByAnotherTool' || account.reason === 'managedByAnotherProgram' || account.reason === 'unsupportedFolderSetting';
  // A version Linkstone can only look at, or the build that changes nothing: no action that would change the game.
  const lookOnly = detail.card.kind === 'lookOnly' || !!info.lookOnly;
  const otherTool = account.reason === 'setUpByAnotherTool' || account.reason === 'outsideFolder';
  const isQuestion = detail.card.kind === 'accountQuestion' && detail.card.accountId === account.id;

  // One reason line, never three (CLARITY fix 12).
  const notes: string[] = [];
  switch (account.reason) {
    case 'gameUpdateUnlinked':
      notes.push(t.stakeUnlinked(name, false));
      break;
    case 'linkBroke':
    case 'driveNotConnected':
      notes.push(t.stakeBroke(name));
      break;
    case 'playedWhileUnlinked':
      notes.push(t.playedWhileUnlinkedStake(name));
      break;
    case 'oldCopy':
      notes.push(t.oldCopyNote);
      break;
    case 'setUpByAnotherTool':
      notes.push(t.setUpByAnotherToolNote);
      break;
    case 'managedByAnotherProgram':
      notes.push(t.managedByAnotherProgram(name));
      break;
    case 'unsupportedFolderSetting':
      notes.push(t.unsupportedFolderSetting(name));
      break;
    default:
      break;
  }
  if (account.notes.includes('ownAddonSettings') && !account.uses.length) notes.push(t.ownAddonSettings);
  if (account.notes.includes('copiesKeepChangingBack')) notes.push(`${t.copiesKeepChangingBack(name)} ${t.copiesKeepChangingBackHow(name)}`);

  const fix = status === 'needsFixing' && !lookOnly;
  const linked = !account.isMain && linkedOnDisk(account);
  const run = async (action: CardAction) => {
    setBusy(true);
    try {
      await onAction(action);
    } finally {
      setBusy(false);
    }
  };

  const header = (
    <div>
      <h2 id="details-title" tabIndex={-1} autoFocus className="flex items-baseline gap-2 pr-10 text-title leading-snug font-semibold text-ink outline-none">
        <span className="truncate">{p.title}</span>
        {p.muted && <span className="text-body font-normal text-ink-3">{p.muted}</span>}
      </h2>
      <p className="mt-0.5 text-small text-ink-2">{playedWords(account.lastPlayed, now())}</p>
      {/* The main's panel says what a main is just below; a lone "Main" here would only repeat it. */}
      {status !== 'main' && (
        <div className="mt-3">
          <StatusLabel status={status} reason={account.reason ? reasonText[account.reason] : null} align="left" />
        </div>
      )}
      {notes.length > 0 && <p className="mt-2 text-small leading-snug text-ink-2">{notes[0]}</p>}
      {notes.slice(1).map((n) => (
        <p key={n} className="mt-1.5 text-small leading-snug text-ink-2">
          {n}
        </p>
      ))}
      {(fix || (otherTool && !lookOnly) || isQuestion) && (
        <div className="mt-3 flex justify-end gap-2">
          {otherTool && !lookOnly ? (
            <Button variant="primary" size="sm" busy={busy} onClick={() => void run('manage')}>
              {t.manageThis}
            </Button>
          ) : (
            <Button variant="primary" size="sm" busy={busy} onClick={() => void run('repair')}>
              {detail.card.kind === 'accountQuestion' && detail.card.question === 'unpluggedDrive' ? t.linkToMain : t.fixNow}
            </Button>
          )}
        </div>
      )}
    </div>
  );

  // The bottom bar: one clear action (POLISH 5.6.3, 8.1). A switch here misled (IMPROVEMENTS 1.1).
  const action = account.isMain
    ? onChangeMain && !lookOnly && <Button onClick={onChangeMain}>{t.changeMain}</Button>
    : locked || lookOnly
      ? null
      : linked
        ? <Button onClick={onUnlink}>{t.unlinkName(name)}</Button>
        : <Button variant="primary" onClick={onLink}>{t.linkName(name)}</Button>;
  const bottom =
    action || locked || prefError ? (
      <div>
        {prefError && <ActionNotice plain className="mb-3" error={prefError} onDismiss={() => setPrefError(null)} />}
        <div className="flex items-center justify-end gap-4">
          {locked && <p className="min-w-0 flex-1 text-small text-ink-3">{t.lockedHint}</p>}
          {action}
        </div>
      </div>
    ) : undefined;

  const loginWord = account.loginGroup.kind === 'yours' ? t.loginThis : account.loginGroup.kind === 'legacy' ? t.loginOlder : t.loginAnother;

  return (
    <Sheet header={header} bottom={bottom} onClose={onClose}>
      <section className="border-b border-line px-6 py-5">
        <h3 className="text-small font-medium text-ink-2">{account.isMain ? t.isMainNote : account.uses.length || account.broken.length ? t.usesFromMain : t.notLinkedYetDetails}</h3>
        {!account.isMain && (account.uses.length > 0 || account.broken.length > 0) && (
          <>
            {/* What it uses now, then one quiet line for what is not copied (POLISH 5.6.2). */}
            <ul className="mt-3 flex flex-col gap-1.5 text-small">
              {thingOrder
                .filter((x) => account.uses.includes(x) || account.broken.includes(x))
                .map((x) => {
                  const isBroken = account.broken.includes(x);
                  return (
                    <li key={x} className={`flex items-center gap-2 ${isBroken ? 'text-bad-ink' : 'text-ink'}`}>
                      <span aria-hidden="true" className={`status-dot h-1.5 w-1.5 rounded-full ${isBroken ? 'bg-bad' : 'bg-ink-2'}`} />
                      {thingLabel[x]}
                      {isBroken && <span className="text-caption">({t.brokenThing})</span>}
                    </li>
                  );
                })}
            </ul>
            {thingOrder.some((x) => !account.uses.includes(x) && !account.broken.includes(x)) && (
              <p className="mt-2 text-small text-ink-3">
                {t.notCopied(thingOrder.filter((x) => !account.uses.includes(x) && !account.broken.includes(x)).map((x) => thingLabel[x]))}
              </p>
            )}
            <p className="mt-3 text-small leading-snug text-ink-2">{t.tipInStep}</p>
          </>
        )}
        {account.notes.includes('timesReset') && <p className="mt-3 text-small leading-snug text-ink-2">{t.timesReset}</p>}
      </section>

      <Characters account={account} name={name} versionId={detail.version.id} playstyles={detail.version.code === 'wowf' || detail.version.code === 'wow_classic_beta'} />

      <section className="border-t border-line px-6 py-5">
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            setSaving(true);
            setPrefError(null);
            try {
              await backend.setAccountPrefs({ versionId: detail.version.id, accountId: account.id, nickname: nick });
              await onChanged();
              setSaved(true);
              window.setTimeout(() => setSaved(false), 1200);
            } catch (err) {
              setPrefError(toUiError(err));
            } finally {
              setSaving(false);
            }
          }}
        >
          <label htmlFor="nickname" className="mb-1.5 block text-small font-medium text-ink-2">
            {t.nickname}
          </label>
          <div className="flex gap-2">
            <input
              id="nickname"
              value={nick}
              maxLength={32}
              onChange={(e) => setNick(e.target.value)}
              aria-describedby="nickname-hint"
              className="h-9 min-w-0 flex-1 rounded-control border border-line-input bg-canvas px-3 text-body text-ink transition-colors duration-[var(--dur-fast)] placeholder:text-ink-3 focus-visible:border-accent focus-visible:outline-offset-2"
            />
            <Button type="submit" busy={saving} disabled={!saved && nick.trim() === (account.nickname ?? '')}>
              <span className="grid">
                <span key={saved ? 's' : 'n'} className="fade-in [grid-area:1/1]">
                  {saved ? t.saved : t.save}
                </span>
                <span aria-hidden="true" className="invisible [grid-area:1/1]">
                  {t.saved}
                </span>
              </span>
            </Button>
          </div>
          <p id="nickname-hint" className="mt-1.5 text-caption text-ink-3">
            {t.nicknameHint(account.licenceName)}
          </p>
        </form>
        <Expander className="mt-5" label={t.aboutAccount}>
          <dl className="grid grid-cols-[auto_1fr] gap-x-5 gap-y-1.5 pt-2 pl-6 text-small">
            <dt className="text-ink-3">{t.inGame}</dt>
            <dd className="text-ink-2">{account.licenceName}</dd>
            <dt className="text-ink-3">{t.folder}</dt>
            <dd className="text-ink-2 break-all">{account.folder}</dd>
            <dt className="text-ink-3">{t.battleNetLogin}</dt>
            <dd className="text-ink-2">{loginWord}</dd>
          </dl>
        </Expander>
      </section>
    </Sheet>
  );
}

/** Every character, details size (FLOW 4.7, CHARACTERS 4). */
function Characters({ account, name, versionId, playstyles }: { account: AccountView; name: string; versionId: string; playstyles: boolean }) {
  const { backend, now } = useApp();
  const [list, setList] = useState<Character[] | null>(null);
  const [slow, setSlow] = useState(false);
  const [query, setQuery] = useState('');
  const [error, setError] = useState<UiError | null>(null);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let live = true;
    const id = window.setTimeout(() => live && setSlow(true), 300);
    backend.listCharacters({ versionId, accountId: account.id }).then(
      (c) => {
        if (!live) return;
        window.clearTimeout(id);
        setList(c);
      },
      (e) => {
        if (!live) return;
        window.clearTimeout(id);
        setError(toUiError(e));
      },
    );
    return () => {
      live = false;
      window.clearTimeout(id);
    };
  }, [backend, versionId, account.id, attempt]);
  const groups = useMemo(() => (list ? characterGroups(list, now(), query) : []), [list, query, now]);
  const code = useContext(VersionCodeContext);
  const heading = account.characterCountSource === 'folders' ? t.charactersOnPcHeading(account.characterCount) : t.charactersHeading(account.characterCount);

  if (error) {
    return (
      <section className="px-6 py-5">
        <ReadFailed
          quiet
          what={t.readWhat.characters}
          error={error}
          onRetry={() => {
            setError(null);
            setAttempt((n) => n + 1);
          }}
        />
      </section>
    );
  }
  if (account.characterCount === 0 && (!list || list.length === 0)) {
    return (
      <section className="px-6 py-5">
        <p className="text-small leading-snug text-ink-2">{t.noCharactersDetails(name)}</p>
      </section>
    );
  }

  return (
    <section className="px-6 py-5">
      <div className="flex items-center justify-between gap-3">
        <h3 className="text-small font-medium text-ink-2">{heading}</h3>
      </div>
      {list && list.length >= SEARCH_FROM && (
        <label className="relative mt-3 block">
          <span className="sr-only">{t.searchPlaceholder(playstyles)}</span>
          <Search size={15} className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-ink-3" aria-hidden="true" />
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t.searchPlaceholder(playstyles)}
            className="h-9 w-full rounded-control border border-line-input bg-canvas pr-3 pl-9 text-body text-ink transition-colors duration-[var(--dur-fast)] placeholder:text-ink-3 focus-visible:border-accent focus-visible:outline-offset-2"
          />
        </label>
      )}
      {!list ? (
        slow ? <Skeleton /> : <div className="h-24" />
      ) : (
        <div className="fade-in mt-3 flex flex-col gap-3">
          {groups.map((g) => (
            <Group key={g.key + query} group={g} />
          ))}
          {list.length === 0 && account.characterCount > 0 && <p className="text-small text-ink-3">{t.notPlayedHere()}</p>}
          {/* Shown only where a name is coloured: where the class comes from (CHARACTERS.md 8.6). */}
          {list.some((c) => c.classId && classColour(c.classId, code)) && <p className="text-caption text-ink-3">{t.classSource}</p>}
        </div>
      )}
    </section>
  );
}

function Lines({ group }: { group: CharacterGroup }) {
  return (
    <ul className="flex flex-col">
      {group.items.map(({ character: c, place, time, old }) => (
        <li key={c.id} className="grid grid-cols-[minmax(0,10fr)_minmax(0,9fr)_88px] items-baseline gap-x-3 py-[3px] text-body leading-5" style={{ contentVisibility: 'auto', containIntrinsicSize: 'auto 26px' }}>
          <span className="truncate">
            <CharacterName character={c} muted={old} details />
          </span>
          <span className={`truncate text-small ${old ? 'text-ink-3' : 'text-ink-2'}`}>{place}</span>
          <span className="text-right text-small text-ink-3 tabular-nums">{time}</span>
        </li>
      ))}
    </ul>
  );
}

function Group({ group }: { group: CharacterGroup }) {
  if (!group.heading) return <Lines group={group} />;
  if (group.key === 'found') {
    return (
      <div>
        <p className="mb-1 text-caption font-medium text-ink-3">{group.heading}</p>
        <Lines group={group} />
      </div>
    );
  }
  if (group.folded) {
    return (
      <Expander label={`${group.heading} (${group.items.length})`} labelClass="text-caption font-medium text-ink-3">
        <div className="pt-1">
          {group.explain && <p className="mb-1.5 text-caption leading-snug text-ink-3">{group.explain}</p>}
          <Lines group={group} />
        </div>
      </Expander>
    );
  }
  return (
    <div>
      <p className="mb-1 text-caption font-medium text-ink-3">{group.heading}</p>
      <Lines group={group} />
    </div>
  );
}

/** Blocks the height of real lines; they breathe, no shimmer (MOTION.md 6). */
function Skeleton() {
  return (
    <div className="mt-3 flex flex-col gap-2" aria-hidden="true">
      {[70, 55, 62, 48].map((w, i) => (
        <div key={i} className="flex h-5 items-center gap-3">
          <span className="skeleton h-3 rounded-sm" style={{ width: `${w}%` }} />
        </div>
      ))}
    </div>
  );
}
