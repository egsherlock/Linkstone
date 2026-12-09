// The real backend: thin typed wrappers around Tauri commands. Not exercised
// yet (there is no Rust side); command names and argument shapes follow
// docs/ARCHITECTURE.md 6.4 so the contract test can compare them later.
import { Channel, invoke } from '@tauri-apps/api/core';
import type { Backend, OnProgress } from './backend';
import type { ProgressEvent } from './types';

function channel(onProgress: OnProgress): Channel<ProgressEvent> {
  const ch = new Channel<ProgressEvent>();
  ch.onmessage = onProgress;
  return ch;
}

export class TauriBackend implements Backend {
  appInfo: Backend['appInfo'] = () => invoke('app_info');
  recoverPending: Backend['recoverPending'] = () => invoke('recover_pending');
  scan: Backend['scan'] = (req) => invoke('scan', req);
  versionDetail: Backend['versionDetail'] = (req) => invoke('version_detail', req);
  proposeMain: Backend['proposeMain'] = (req) => invoke('propose_main', req);
  checkMain: Backend['checkMain'] = (req) => invoke('check_main', req);
  setMain: Backend['setMain'] = (req) => invoke('set_main', req);
  buildPlan: Backend['buildPlan'] = (req) => invoke('build_plan', { ...req });
  blockers: Backend['blockers'] = (req) => invoke('blockers', req);
  applyPlan: Backend['applyPlan'] = (req, onProgress) =>
    invoke('apply_plan', { ...req, onProgress: channel(onProgress) });
  history: Backend['history'] = (req) => invoke('history', req);
  previewUndo: Backend['previewUndo'] = (req) => invoke('preview_undo', req);
  undo: Backend['undo'] = (req, onProgress) => invoke('undo', { ...req, onProgress: channel(onProgress) });
  backupEverything: Backend['backupEverything'] = (req, onProgress) =>
    invoke('backup_everything', { ...req, onProgress: channel(onProgress) });
  getSettings: Backend['getSettings'] = () => invoke('get_settings');
  setSettings: Backend['setSettings'] = (settings) => invoke('set_settings', { settings });
  setAccountPrefs: Backend['setAccountPrefs'] = (req) => invoke('set_account_prefs', req);
  pickFolder: Backend['pickFolder'] = () => invoke('pick_folder');
  openRestorePoint: Backend['openRestorePoint'] = (req) => invoke('open_restore_point', req);
  copyReport: Backend['copyReport'] = () => invoke('copy_report');
  setUpdateNotice: Backend['setUpdateNotice'] = (req) => invoke('set_update_notice', req);
  dismissQuestion: Backend['dismissQuestion'] = (req) => invoke('dismiss_question', req);
}
