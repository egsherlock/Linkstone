// One rule for Battle.net login groups everywhere (Home, pick, review, working): this login
// first, older WoW logins folded into it after its other accounts, then one group per other login.
import { describe, expect, it } from 'vitest';
import type { LoginGroup } from '../api/types';
import { groupByLogin } from './groups';
import { t } from '../text/en';

const yours: LoginGroup = { kind: 'yours' };
const legacy: LoginGroup = { kind: 'legacy' };
const other = (n: number): LoginGroup => ({ kind: 'other', n });
type Item = { id: string; g: LoginGroup };
const group = (items: Item[], first?: string) => groupByLogin(items, (x) => x.g, first);

describe('groupByLogin', () => {
  it('folds an older WoW login into this login, after its other accounts, and keeps other logins apart', () => {
    const items: Item[] = [
      { id: 'OLDNAME', g: legacy },
      { id: 'a1', g: yours },
      { id: 'b1', g: other(1) },
      { id: 'a2', g: yours },
      { id: 'c1', g: other(2) },
      { id: 'b2', g: other(1) },
    ];
    const groups = group(items);
    expect(groups.map((g) => g.key)).toEqual(['yours', 'other-1', 'other-2']);
    expect(groups.map((g) => g.items.map((x) => x.id))).toEqual([['a1', 'a2', 'OLDNAME'], ['b1', 'b2'], ['c1']]);
    expect(groups.map((g) => g.kind)).toEqual(['yours', 'other', 'other']);
    expect(groups[1].title).toBe(t.groupOther);
  });

  it('makes no group of its own for older WoW logins alone', () => {
    const groups = group([{ id: 'OLDNAME', g: legacy }]);
    expect(groups).toHaveLength(1);
    expect(groups[0].kind).toBe('yours');
  });

  it('puts the chosen group first when asked (the pick, with the suggestion on another login)', () => {
    const groups = group([{ id: 'a1', g: yours }, { id: 'b1', g: other(1) }], 'other-1');
    expect(groups.map((g) => g.key)).toEqual(['other-1', 'yours']);
  });
});
