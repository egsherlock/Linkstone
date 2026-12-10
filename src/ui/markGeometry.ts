// Linkstone's mark (src/assets/linkstone-mark.svg), for the finished screen's LinkMark,
// which draws it inline so the two stones can slide together. In the file's 32-unit
// space; its view box crops to 1.5 to 30.5.
// Each stone is a superellipse (exponent 3.2) of these half-widths around its centre,
// drawn as eight cubic curves (within 0.001 units of the true curve); the gold stone is
// the grey one moved 8.8 right and 7.2 down. The file's paths are this function's output.
const HALF = { x: 8.3, y: 6.9 } as const;
export const STONE_AT = { x: 11.6, y: 12.4 } as const;
export const GOLD_AT = { x: 20.4, y: 19.6 } as const;
export const STROKE = 3.7;
export const CUT = 6.4;
// The crossings sit either side of y = 16: the top one is cut by the grey stone, the bottom by the gold.
export const SPLIT = 16;
export const VIEW_BOX = '1.5 1.5 29 29';

/** One stone's outline around (cx, cy), as the mark file draws it. */
export function stonePath(cx: number, cy: number): string {
  const p = 2 ** (-1 / 3.2);
  const h1 = 0.286;
  const h2 = 0.2;
  // A quarter from (1, 0) to (0, 1) in the unit stone: two curves meeting on the diagonal.
  const quarter = [
    [1, h1], [p + h2, p - h2], [p, p],
    [p - h2, p + h2], [h1, 1], [0, 1],
  ];
  const back = [[1, 0], ...quarter].reverse().slice(1);
  const n = (v: number) => String(Number(v.toFixed(3)));
  const at = (sx: number, sy: number, [x, y]: number[]) => `${n(cx + sx * x * HALF.x)} ${n(cy + sy * y * HALF.y)}`;
  let d = `M${n(cx + HALF.x)} ${n(cy)}`;
  for (const [sx, sy, pts] of [[1, 1, quarter], [-1, 1, back], [-1, -1, quarter], [1, -1, back]] as const) {
    for (let i = 0; i < 6; i += 3) d += `C${pts.slice(i, i + 3).map((q) => at(sx, sy, q)).join(' ')}`;
  }
  return `${d}Z`;
}
