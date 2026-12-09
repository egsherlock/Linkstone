import { describe, expect, it } from 'vitest';
import { footerClips } from './footer';

const rect = (left: number, width: number) => ({ left, right: left + width, width, top: 0, bottom: 36, height: 36, x: left, y: 0, toJSON: () => ({}) }) as DOMRect;

/** A footer 440 wide with 24 px padding, holding buttons at the given positions. */
function footer(buttons: [number, number][]) {
  const el = document.createElement('div');
  el.style.paddingLeft = '24px';
  el.style.paddingRight = '24px';
  el.getBoundingClientRect = () => rect(0, 440);
  for (const [l, w] of buttons) {
    const b = document.createElement('button');
    b.getBoundingClientRect = () => rect(l, w);
    el.appendChild(b);
  }
  document.body.appendChild(el);
  return el;
}

describe('a dialog footer never clips (POLISH 4.11)', () => {
  it('passes when every button is inside the padded box', () => {
    expect(footerClips(footer([[150, 88], [246, 170]]))).toBe(false);
  });
  it('fails when a right-aligned row spills out on the left (which never scrolls)', () => {
    expect(footerClips(footer([[-6, 70], [72, 180], [260, 156]]))).toBe(true);
  });
  it('fails when a button runs past the right edge', () => {
    expect(footerClips(footer([[300, 140]]))).toBe(true);
  });
});
