// The real backend: one typed wrapper per Tauri command. Command names, argument names
// and shapes are those of src/api/CONTRACT.md (Tauri maps camelCase keys to the Rust
// arguments' snake_case). A rejected call rejects with the command's UiError.
import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { CommandName } from '../bindings/commands';
import type { Backend, OnProgress } from './backend';
import type { ProgressEvent } from './types';

/** `invoke` restricted to the command names the Rust side registers. */
function call<T>(command: CommandName, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(command, args);
}

/** A channel per long operation (ARCHITECTURE 4.5): ordered progress events. */
function channel(onProgress: OnProgress): Channel<ProgressEvent> {
  const ch = new Channel<ProgressEvent>();
  ch.onmessage = onProgress;
  return ch;
}

export class TauriBackend implements Backend {
  appInfo: Backend['appInfo'] = () => call('app_info');
  recoverPending: Backend['recoverPending'] = () => call('recover_pending');
  scan: Backend['scan'] = (req) => call('scan', req);
  versionDetail: Backend['versionDetail'] = (req) => call('version_detail', req);
  listCharacters: Backend['listCharacters'] = (req) => call('list_characters', req);
  proposeMain: Backend['proposeMain'] = (req) => call('propose_main', req);
  setMain: Backend['setMain'] = (req) => call('set_main', req);
  putOffFirstRun: Backend['putOffFirstRun'] = (req) => call('put_off_first_run', req);
  buildPlan: Backend['buildPlan'] = (req) => call('build_plan', { req });
  blockers: Backend['blockers'] = (req) => call('blockers', req);
  applyPlan: Backend['applyPlan'] = (req, onProgress) => call('apply_plan', { ...req, onProgress: channel(onProgress) });
  cancelWaiting: Backend['cancelWaiting'] = (req) => call('cancel_waiting', req);
  history: Backend['history'] = (req) => call('history', req);
  // `accounts` travels only when set: absent means every account of the entry.
  previewUndo: Backend['previewUndo'] = ({ accounts, ...rest }) => call('preview_undo', accounts?.length ? { ...rest, accounts } : rest);
  undo: Backend['undo'] = ({ accounts, ...rest }, onProgress) =>
    call('undo', { ...(accounts?.length ? { ...rest, accounts } : rest), onProgress: channel(onProgress) });
  backupEverything: Backend['backupEverything'] = (req, onProgress) =>
    call('backup_everything', { ...req, onProgress: channel(onProgress) });
  cancelBackup: Backend['cancelBackup'] = () => call('cancel_backup');
  getSettings: Backend['getSettings'] = () => call('get_settings');
  setSettings: Backend['setSettings'] = (settings) => call('set_settings', { settings });
  // The Rust side reads a missing nickname as "leave it" and a blank one as "clear it";
  // null cannot be told apart from missing there, so null travels as "".
  setAccountPrefs: Backend['setAccountPrefs'] = ({ nickname, ...rest }) =>
    call('set_account_prefs', nickname === undefined ? rest : { ...rest, nickname: nickname ?? '' });
  pickFolder: Backend['pickFolder'] = () => call('pick_folder');
  openRestorePoint: Backend['openRestorePoint'] = (req) => call('open_restore_point', req);
  revealVersionFolder: Backend['revealVersionFolder'] = (req) => call('reveal_version_folder', req);
  revealAttention: Backend['revealAttention'] = (req) => call('reveal_attention', req);
  openSystemSettings: Backend['openSystemSettings'] = (req) => call('open_system_settings', req);
  copyReport: Backend['copyReport'] = () => call('copy_report');
  setUpdateNotice: Backend['setUpdateNotice'] = (req) => call('set_update_notice', req);
  dismissQuestion: Backend['dismissQuestion'] = (req) => call('dismiss_question', req);
  dismissFoundLinked: Backend['dismissFoundLinked'] = (req) => call('dismiss_found_linked', req);
  setVersionHidden: Backend['setVersionHidden'] = (req) => call('set_version_hidden', req);
  setVersionRemoved: Backend['setVersionRemoved'] = (req) => call('set_version_removed', req);
  backupsOverview: Backend['backupsOverview'] = () => call('backups_overview');
  // `versionIds` travels only when set: absent means every version that is not hidden.
  backUpNow: Backend['backUpNow'] = ({ versionIds }, onProgress) =>
    call('back_up_now', { ...(versionIds ? { versionIds } : {}), onProgress: channel(onProgress) });
  setBackupSettings: Backend['setBackupSettings'] = (settings) => call('set_backup_settings', { settings });
  changeBackupFolder: Backend['changeBackupFolder'] = () => call('change_backup_folder');
  revealBackupFolder: Backend['revealBackupFolder'] = () => call('reveal_backup_folder');
  onCloseHeld: Backend['onCloseHeld'] = (listener) => {
    let off: (() => void) | null = null;
    let gone = false;
    void listen<{ closesWhenDone: boolean }>('linkstone://close-held', (e) => listener(e.payload)).then((un) => {
      if (gone) un();
      else off = un;
    });
    return () => {
      gone = true;
      off?.();
    };
  };
}
