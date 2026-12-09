/**
 * Whether a footer's buttons reach outside it. Not `scrollWidth`: a right-aligned row that is too
 * wide spills out on the left, which never scrolls; so each button is checked against the box.
 */
export function footerClips(el: HTMLElement): boolean {
  const box = el.getBoundingClientRect();
  const cs = getComputedStyle(el);
  const left = box.left + parseFloat(cs.paddingLeft || '0') - 0.5;
  const right = box.right - parseFloat(cs.paddingRight || '0') + 0.5;
  return [...el.children].some((c) => {
    const r = c.getBoundingClientRect();
    return r.width > 0 && (r.left < left || r.right > right);
  });
}
