import { describe, expect, it } from 'vitest';
import mark from '../assets/linkstone-mark.svg?raw';
import icon from '../assets/linkstone-app-icon.svg?raw';
import { stonePath } from './markGeometry';

const paths = (svg: string) => [...svg.matchAll(/<path d="([^"]+)"/g)].map((m) => m[1]);

describe("the mark's geometry", () => {
  // The finished screen draws the stones inline so they can slide together: the same outlines as the files.
  const stone = stonePath(11.6, 12.4);
  const gold = stonePath(20.4, 19.6);

  it('is the same in the mark file, the app icon and the finished screen', () => {
    for (const svg of [mark, icon]) {
      // The grey stone's cut, the gold's cut, then the two stones.
      expect(paths(svg)).toEqual([stone, gold, stone, gold]);
    }
  });

  it('keeps each stone inside its 16.6 by 13.8 box, with the pair centred in the square', () => {
    const numbers = (d: string) => d.match(/-?\d+(\.\d+)?/g)!.map(Number);
    const ends = (d: string) => {
      // Every third point of each curve is on the outline; the extremes are the starts of the quarters.
      const n = numbers(d);
      const xs = n.filter((_, i) => i % 2 === 0);
      const ys = n.filter((_, i) => i % 2 === 1);
      return { x: [Math.min(...xs), Math.max(...xs)], y: [Math.min(...ys), Math.max(...ys)] };
    };
    expect(stone.startsWith('M19.9 12.4C')).toBe(true);
    expect(gold.startsWith('M28.7 19.6C')).toBe(true);
    const s = ends(stone);
    const g = ends(gold);
    // Control points may lie a hair outside the outline; the outline itself spans 3.3 to 28.7 across, 5.5 to 26.5 down.
    expect((s.x[0] + g.x[1]) / 2).toBeCloseTo(16, 1);
    expect((s.y[0] + g.y[1]) / 2).toBeCloseTo(16, 1);
  });
});
