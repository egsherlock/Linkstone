import type { Backend } from './backend';
import { isTauri } from './backend';
import { TauriBackend } from './tauri';

export type { Backend } from './backend';

/**
 * The real backend inside Tauri. In a development browser, the mock backend,
 * loaded on demand: `import.meta.env.DEV` is false in a production build, so
 * the bundler drops this branch and the mock never ships.
 */
export async function createBackend(): Promise<Backend> {
  if (isTauri()) return new TauriBackend();
  if (import.meta.env.DEV) {
    const { MockBackend } = await import('./mock/mockBackend');
    const { scenarioFromUrl } = await import('./mock/scenarios');
    const speed = Number(new URLSearchParams(window.location.search).get('speed') ?? '1');
    return new MockBackend(scenarioFromUrl(), { speed: Number.isFinite(speed) ? speed : 1 });
  }
  return new TauriBackend();
}
