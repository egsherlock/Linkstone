/// <reference types="node" />
// MOTION.md 8: the tokens exist, reduced motion removes travel but keeps time,
// the old blanket rule is gone, and nothing animates width or height.
import { describe, expect, it } from 'vitest';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

const root = join(process.cwd(), 'src');
const css = readFileSync(join(root, 'index.css'), 'utf8');

describe('motion tokens', () => {
  it.each([
    '--dur-instant', '--dur-press', '--dur-fast', '--dur-quick', '--dur-base', '--dur-expand', '--dur-screen', '--dur-bar',
    '--dur-highlight', '--dur-breathe', '--dur-spin', '--ease-out', '--ease-in', '--ease-in-out', '--dist-nudge', '--dist-rise',
    '--dist-lift', '--dist-step', '--dist-sheet', '--scale-press', '--scale-dialog', '--stagger-list', '--stagger-reveal', '--stagger-tips',
  ])('defines %s', (token) => {
    expect(css).toContain(`${token}:`);
  });

  it('sets every distance to 0px under reduced motion', () => {
    const block = css.slice(css.indexOf('@media (prefers-reduced-motion: reduce)'));
    for (const d of ['--dist-nudge', '--dist-rise', '--dist-lift', '--dist-step', '--dist-sheet']) expect(block).toMatch(new RegExp(`${d}: 0px`));
  });

  it('has no blanket rule that kills every animation', () => {
    expect(css).not.toContain('animation-duration: 0.01ms');
  });
});

describe('no injected style elements', () => {
  // `AnimatePresence mode="popLayout"` takes the leaving child out of the flow by injecting a <style>
  // element. The app's Content-Security-Policy is `style-src 'self'` (src-tauri/tauri.conf.json), which
  // blocks it in the real app (the dev browser has no CSP), so the arriving step was drawn under the
  // leaving one and then jumped. Steps share one grid cell instead (FocusedLayout).
  const sources: string[] = [];
  const walk = (dir: string) => {
    for (const f of readdirSync(dir)) {
      const p = join(dir, f);
      if (statSync(p).isDirectory()) walk(p);
      else if (/\.(tsx?|css)$/.test(f) && !/\.test\.tsx?$/.test(f)) sources.push(p);
    }
  };
  walk(root);
  it('never uses popLayout', () => {
    expect(sources.filter((file) => readFileSync(file, 'utf8').includes('popLayout'))).toEqual([]);
  });
});

describe('no layout animation', () => {
  const files: string[] = [];
  const walk = (dir: string) => {
    for (const f of readdirSync(dir)) {
      const p = join(dir, f);
      if (statSync(p).isDirectory()) walk(p);
      else if (/\.(tsx|css)$/.test(f)) files.push(p);
    }
  };
  walk(root);
  it('found the sources', () => expect(files.length).toBeGreaterThan(20));
  it.each(files)('%s', (file) => {
    const text = readFileSync(file, 'utf8');
    expect(text).not.toMatch(/transition:\s*width|transition-property:\s*width|animate=\{\{\s*(height|width)/);
    expect(text).not.toMatch(/transition-\[width\]|transition-\[height\]/);
  });
});
