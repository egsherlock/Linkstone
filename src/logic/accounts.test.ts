import { describe, expect, it } from 'vitest';
import type { AccountView, Character, LastPlayed } from '../api/types';
import { cardLines, characterGroups, compareCharacters, displayNames, fitNames, pickTopCharacters, rowLineText, sortCharacters } from './accounts';

const now = new Date(2026, 11, 9, 12);
const ago = (days: number): LastPlayed => ({ kind: 'at', when: new Date(now.getTime() - days * 86_400_000 - 3_600_000).toISOString() });
let n = 0;
const ch = (name: string, lastPlayed: LastPlayed, place: Character['place'] = { kind: 'realm', name: 'Argent Dawn' }, listed = true): Character => ({
  id: `c${n++}`,
  name,
  place,
  lastPlayed,
  listed,
});

function account(over: Partial<AccountView>): AccountView {
  return {
    id: 'a',
    licenceName: 'WoW2',
    licenceIndex: 2,
    oldStyle: false,
    folder: '1#2',
    nickname: null,
    loginGroup: { kind: 'yours' },
    lastPlayed: ago(4),
    characterCount: 0,
    characterCountSource: 'gameList',
    topCharacters: [],
    realmSummary: { kind: 'none' },
    oldCharacterCount: 0,
    leftoverFolderCount: 0,
    isMain: false,
    include: true,
    isNew: false,
    conditions: [],
    reason: null,
    ownThings: [],
    uses: [],
    broken: [],
    notes: [],
    addonDataSize: 'normal',
    ...over,
  };
}

describe('character order (FLOW 4.3, CHARACTERS 2.3)', () => {
  it('puts dated characters first, newest first, then unknown, then not played here, each A to Z', () => {
    const list = [
      ch('Zed', { kind: 'notOnThisPc' }),
      ch('Bram', ago(30)),
      ch('Ash', { kind: 'unknown' }),
      ch('Cael', ago(2)),
      ch('Alder', { kind: 'notOnThisPc' }),
      ch('Abel', ago(30)),
      ch('Yorn', { kind: 'unknown' }),
    ];
    expect(sortCharacters(list).map((c) => c.name)).toEqual(['Cael', 'Abel', 'Bram', 'Ash', 'Yorn', 'Alder', 'Zed']);
    expect(compareCharacters(list[1], list[1])).toBe(0);
  });

  it('never pads the three names with characters not played on this PC (CHARACTERS rule 3)', () => {
    const top = pickTopCharacters([ch('Ravel', ago(2)), ch('Oster', ago(9)), ch('Never', { kind: 'notOnThisPc' }), ch('Nope', { kind: 'notOnThisPc' })]);
    expect(top.map((c) => c.name)).toEqual(['Ravel', 'Oster']);
  });

  it('uses not-played-here characters only when there is nothing else', () => {
    const top = pickTopCharacters([ch('Bree', { kind: 'notOnThisPc' }), ch('Ash', { kind: 'notOnThisPc' })]);
    expect(top.map((c) => c.name)).toEqual(['Ash', 'Bree']);
  });

  it('prefers characters still on the game list over leftover folders', () => {
    const top = pickTopCharacters([ch('Gone', ago(1), null, false), ch('Here', ago(40))]);
    expect(top.map((c) => c.name)).toEqual(['Here']);
  });
});

describe('row size (FLOW 4.7, POLISH 4.20)', () => {
  const fitsUnder = (max: number) => (s: string) => s.length <= max;
  it('writes names with the same separator as cards, then "and N more", then the one realm', () => {
    expect(rowLineText(['Fennwick', 'Lunarae', 'Brisketh'], 3, 'Silvermoon')).toBe('Fennwick · Lunarae · Brisketh · Silvermoon');
    expect(rowLineText(['Ravelin', 'Ostara', 'Duskmantle'], 29, '')).toBe('Ravelin · Ostara · Duskmantle · and 26 more');
  });
  it('drops names from the end and raises the count when the line is too long, never cutting a name', () => {
    const names = ['Thunderhoof', 'Mistweave', 'Embervale'];
    expect(fitNames(names, 64, '', () => true)).toEqual({ shown: 3, place: true });
    expect(fitNames(names, 64, '', fitsUnder(38))).toEqual({ shown: 2, place: true });
    expect(fitNames(names, 64, '', fitsUnder(30))).toEqual({ shown: 1, place: true });
  });
  it('drops the place last, when one name is still too long', () => {
    expect(fitNames(['Ashwin Thorne', 'Mara Vell'], 2, 'PvP', () => true)).toEqual({ shown: 2, place: true });
    expect(fitNames(['Ashwin Thorne', 'Mara Vell'], 2, 'PvP', fitsUnder(20))).toEqual({ shown: 1, place: false });
  });
});

describe('card size (FLOW 4.7)', () => {
  it('puts one realm under the title and adds a second column only when places differ', () => {
    const single = cardLines(account({ characterCount: 3, topCharacters: [ch('A', ago(1)), ch('B', ago(2))], realmSummary: { kind: 'single', place: { kind: 'realm', name: 'Silvermoon' } } }), now);
    expect(single.place).toBe('Silvermoon');
    expect(single.lines.every((l) => l.place === '')).toBe(true);
    expect(single.more).toBe(1);
    const many = cardLines(account({ characterCount: 2, topCharacters: [ch('Ashwin Thorne', ago(1), { kind: 'playstyle', value: 'pvp' }), ch('Mara Vell', ago(2), { kind: 'playstyle', value: 'rp' })], realmSummary: { kind: 'many' } }), now);
    expect(many.lines.map((l) => `${l.name} ${l.place}`)).toEqual(['Ashwin Thorne PvP', 'Mara Vell RP']);
    expect(many.more).toBe(0);
  });

  it('mutes characters not played for over a year', () => {
    const c = cardLines(account({ characterCount: 1, topCharacters: [ch('Corvane', ago(520))] }), now);
    expect(c.lines[0].old).toBe(true);
  });
});

describe('details size: groups and folding (FLOW 4.7, CHARACTERS 4)', () => {
  const list = [
    ch('Ravelin', ago(2)),
    ch('Ostara', ago(9)),
    ch('Grimtusk', ago(90)),
    ch('Oldhand', ago(700)),
    ch('Blank', { kind: 'notOnThisPc' }),
    ch('Leftover', ago(900), null, false),
    ch('Ghost', { kind: 'notOnThisPc' }, null, false),
  ];

  it('groups by when played, folds old, not-played-here and leftover folders', () => {
    const g = characterGroups(list, now);
    expect(g.map((x) => [x.key, x.folded, x.items.length])).toEqual([
      ['recent', false, 2],
      ['earlier', false, 1],
      ['old', true, 1],
      ['notHere', true, 1],
      ['leftover', true, 2],
    ]);
    expect(g.find((x) => x.key === 'leftover')?.explain).toMatch(/deleted, renamed or moved/);
  });

  it('shows no headings when every character falls in one group', () => {
    const g = characterGroups([ch('A', ago(1)), ch('B', ago(3))], now);
    expect(g).toHaveLength(1);
    expect(g[0].heading).toBeNull();
  });

  it('searches names and realms in every group, folded ones too', () => {
    const g = characterGroups(list, now, 'o');
    expect(g).toHaveLength(1);
    expect(g[0].heading).toBe('4 found');
    expect(characterGroups(list, now, 'argent')[0].items.length).toBe(5);
    expect(characterGroups(list, now, 'zzz')[0].heading).toBe('No characters match');
  });
});

describe('display names (DIRECTION ruling 2)', () => {
  it('uses the nickname, else the licence name, and tells two WoW1s apart', () => {
    const names = displayNames([
      { id: 'a', nickname: null, licenceName: 'WoW1', loginGroup: { kind: 'yours' } },
      { id: 'b', nickname: 'Raid alt', licenceName: 'WoW2', loginGroup: { kind: 'yours' } },
      { id: 'c', nickname: null, licenceName: 'WoW1', loginGroup: { kind: 'other', n: 1 } },
      { id: 'd', nickname: null, licenceName: 'BRAMBLEMOOR', loginGroup: { kind: 'yours' } },
    ]);
    expect([...names.values()]).toEqual(['WoW1', 'Raid alt', 'WoW1 (other login)', 'BRAMBLEMOOR']);
  });
});
