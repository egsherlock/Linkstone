import { describe, expect, it } from 'vitest';
import { firstSelection, nextSelection, pillsOn, shownItem, type GroupSelection } from './railSelection';

/** Runs a group through a list of selections, as the rail would on each render. */
const run = (start: string | null, steps: (string | null)[], reduced = false): GroupSelection =>
  steps.reduce((s, sel) => nextSelection(s, sel, reduced), firstSelection(start));

describe('the rail selection, per group', () => {
  it('draws in place on the first paint, and nothing in a group not chosen', () => {
    expect(pillsOn(firstSelection('retail'), 'retail')).toEqual([{ gen: 0, on: true }]);
    expect(pillsOn(firstSelection(null), 'settings')).toEqual([]);
  });

  it('keeps the same element between two items of its own group, so it slides', () => {
    const s = run('retail', ['classic']);
    expect(s.gen).toBe(0);
    expect(pillsOn(s, 'classic')).toEqual([{ gen: 0, on: true }]);
    expect(pillsOn(s, 'retail')).toEqual([]);
  });

  it('fades out where it is when the selection goes to the other group', () => {
    const s = run('retail', [null]);
    expect(shownItem(s)).toBeNull();
    expect(pillsOn(s, 'retail')).toEqual([{ gen: 0, on: false }]);
  });

  it('arrives in a group with a new element, which has nothing to slide from', () => {
    const s = run(null, ['settings']);
    expect(pillsOn(s, 'settings')).toEqual([{ gen: 1, on: true }]);
  });

  it('fades back in on the same element when the selection comes back to the same item', () => {
    const s = run('retail', [null, 'retail']);
    expect(pillsOn(s, 'retail')).toEqual([{ gen: 0, on: true }]);
  });

  it('comes back to another item with a new element, while the old one finishes fading out', () => {
    const s = run('retail', [null, 'classic']);
    expect(pillsOn(s, 'classic')).toEqual([{ gen: 1, on: true }]);
    expect(pillsOn(s, 'retail')).toEqual([{ gen: 0, on: false }]);
  });

  it('under reduced motion never slides: a new element fades in and the old one fades out', () => {
    const s = run('retail', ['classic'], true);
    expect(pillsOn(s, 'classic')).toEqual([{ gen: 1, on: true }]);
    expect(pillsOn(s, 'retail')).toEqual([{ gen: 0, on: false }]);
  });

  it('changes nothing when the selection has not moved', () => {
    const s = firstSelection('retail');
    expect(nextSelection(s, 'retail', false)).toBe(s);
    const off = nextSelection(s, null, false);
    expect(nextSelection(off, null, false)).toBe(off);
  });
});
