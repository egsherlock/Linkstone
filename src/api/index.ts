import type { Backend } from './backend';
import { isTauri } from './backend';
import { MockBackend } from './mock/mockBackend';
import { isScenario, type ScenarioName } from './mock/scenarios';
import { TauriBackend } from './tauri';

export type { Backend } from './backend';

/** The scenario named in the URL (`?scenario=…`), or the first-run default. */
export function scenarioFromUrl(search = window.location.search): ScenarioName {
  const name = new URLSearchParams(search).get('scenario');
  return isScenario(name) ? name : 'firstRun';
}

/** The real backend inside Tauri; the mock anywhere else. */
export function createBackend(): Backend {
  if (isTauri()) return new TauriBackend();
  return new MockBackend(scenarioFromUrl());
}
