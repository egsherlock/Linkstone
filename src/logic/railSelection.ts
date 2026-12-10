/**
 * Where each group of the left rail draws its selection background (MOTION.md 4, "Rail
 * selection"). The rail has two groups, the versions and the pages (Backups, History,
 * Settings), and each has its own background: it slides between two items of its own group,
 * and never travels from one group to the other. When the selection crosses groups, the old
 * group's background fades out where it is and the new group's fades in where it lands.
 *
 * Pure, so the rules are tested without a browser; `Rail` keeps one of these per group.
 */
export interface GroupSelection {
  /** The item the background sits on, shown or fading; null before the group is first chosen. */
  at: string | null;
  /** Shown (true) or faded out (false) because the selection is in the other group. */
  on: boolean;
  /**
   * Bumped whenever the background must appear on a new item without sliding there. Each
   * generation is its own element with its own layout id, so it has nothing to slide from.
   */
  gen: number;
  /** The previous generation, still fading out on the item it was on. */
  ghost: { at: string; gen: number } | null;
}

/** The first paint: drawn in place, no animation. */
export function firstSelection(selected: string | null): GroupSelection {
  return { at: selected, on: selected !== null, gen: 0, ghost: null };
}

/** The item this group shows as selected right now, or null if the selection is elsewhere. */
export function shownItem(s: GroupSelection): string | null {
  return s.on ? s.at : null;
}

/**
 * The next state when the group's selected item becomes `selected` (null: the selection is in
 * the other group). Returns the same object when nothing changes.
 *
 * - Within the group, from one item to another: the same element slides (reduced motion: a new
 *   one fades in while the old one fades out, as nothing may travel).
 * - Leaving the group: the background stays where it is and fades out.
 * - Coming back to the item it faded out on: the same element fades back in from wherever its
 *   fade had got to, so a quick click back and forth never flashes.
 * - Coming back to another item: a new element fades in there; the old one finishes fading out.
 */
export function nextSelection(s: GroupSelection, selected: string | null, reduced: boolean): GroupSelection {
  if (shownItem(s) === selected) return s;
  if (selected === null) return { ...s, on: false };
  if (s.at === selected) return { ...s, on: true };
  if (s.on && !reduced) return { ...s, at: selected };
  return { at: selected, on: true, gen: s.gen + 1, ghost: s.at === null ? null : { at: s.at, gen: s.gen } };
}

/** The backgrounds to draw on one item: its current one and any older one still fading out. */
export function pillsOn(s: GroupSelection, item: string): { gen: number; on: boolean }[] {
  const out: { gen: number; on: boolean }[] = [];
  if (s.ghost?.at === item && s.ghost.gen !== s.gen) out.push({ gen: s.ghost.gen, on: false });
  if (s.at === item) out.push({ gen: s.gen, on: s.on });
  return out;
}
