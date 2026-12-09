import type { Backend } from './backend';
import { isTauri } from './backend';
import { TauriBackend } from './tauri';

export type { Backend } from './backend';

/**
 * The window starts hidden (no white flash, ARCHITECTURE 3.3) and shows itself once the
 * first screen has painted: two animation frames after the app is created, which is after
 * main.tsx's first render. A hidden webview may not run animation frames, so a short timer
 * does the same if they never come. The Rust side shows the window anyway after a few
 * seconds if neither runs.
 */
function showWindowAfterFirstPaint(): void {
  let shown = false;
  const show = () => {
    if (shown) return;
    shown = true;
    void import('@tauri-apps/api/window')
      .then(({ getCurrentWindow }) => getCurrentWindow().show())
      .catch(() => undefined);
  };
  requestAnimationFrame(() => requestAnimationFrame(show));
  setTimeout(show, 200);
}

/**
 * The real backend inside Tauri. In a development browser, the mock backend, loaded on
 * demand: `import.meta.env.DEV` is false in a production build, so the bundler drops
 * this branch and the mock never ships.
 */
export async function createBackend(): Promise<Backend> {
  if (isTauri()) {
    showWindowAfterFirstPaint();
    return new TauriBackend();
  }
  if (import.meta.env.DEV) {
    const { MockBackend } = await import('./mock/mockBackend');
    const { scenarioFromUrl } = await import('./mock/scenarios');
    const speed = Number(new URLSearchParams(window.location.search).get('speed') ?? '1');
    return new MockBackend(scenarioFromUrl(), { speed: Number.isFinite(speed) ? speed : 1 });
  }
  return new TauriBackend();
}
