// Captures every scenario and screen with headless Microsoft Edge at the
// target window size, against the running dev server (npm run dev).
// Usage: node scripts/screenshots.mjs [filter]
// Output: .dev/screenshots/*.png (relative to the repo). The Edge profile is a
// new folder under the system temp directory; its path is printed at the end.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const EDGE = [
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
].find((p) => existsSync(p));
if (!EDGE) throw new Error('Microsoft Edge not found');

const BASE = 'http://127.0.0.1:1420/';
const OUT = '.dev/screenshots';
const W = Number(process.env.SHOT_W ?? 980);
const H = Number(process.env.SHOT_H ?? 680);

/** [file name, query, milliseconds to let the page run before capturing] */
const shots = [
  ['01-finding', 'scenario=firstRun', 1200],
  ['02-is-this-your-main', 'scenario=firstRun&screen=main', 2500],
  ['03-pick-another', 'scenario=firstRun&screen=pick', 2500],
  ['04-review', 'scenario=firstRun&screen=review', 2500],
  ['05-review-change', 'scenario=firstRun&screen=change', 2500],
  ['06-working', 'scenario=firstRun&screen=working', 4300],
  ['07-finished', 'scenario=firstRun&screen=working', 12000],
  ['08-one-fails', 'scenario=oneFails&screen=working', 14000],
  ['09-review-notes', 'scenario=reviewNotes&screen=review', 2500],
  ['10-already-shared-main', 'scenario=alreadySharedMain', 2500],
  ['11-finish-notes', 'scenario=finishNotes&screen=working', 12000],
  ['12-no-wow', 'scenario=noWow', 3000],
  ['13-only-one-account', 'scenario=oneAccount', 2000],
  ['20-home-up-to-date', 'scenario=upToDate', 2000],
  ['21-home-patch-undid', 'scenario=patchUndid', 2000],
  ['22-home-sharing-broke', 'scenario=sharingBroke', 2000],
  ['23-home-small-fix', 'scenario=smallFix', 2000],
  ['24-home-played-while-off', 'scenario=playedWhileOff', 2000],
  ['25-home-unplugged-drive', 'scenario=unpluggedDrive', 2000],
  ['26-home-outside-folder', 'scenario=outsideFolder', 2000],
  ['27-home-settings-reset', 'scenario=settingsReset', 2000],
  ['28-home-main-changed', 'scenario=mainChanged', 2000],
  ['29-home-new-licence', 'scenario=newLicence', 2000],
  ['30-home-never-played', 'scenario=neverPlayed&version=wow_classic_era', 2000],
  ['31-home-old-install', 'scenario=oldInstall', 2000],
  ['32-home-test-versions', 'scenario=testVersions&version=wowt', 2000],
  ['33-home-all-versions', 'scenario=allVersions&version=wow_classic_era', 2000],
  ['34-home-two-logins', 'scenario=twoBattleNet', 2000],
  ['35-home-other-tools', 'scenario=otherTools', 2000],
  ['40-details-other-login', 'scenario=twoBattleNet&screen=details&account=987654321%231', 2000],
  ['41-details-undid', 'scenario=patchUndid&screen=details', 2000],
  ['42-details-keep-changing', 'scenario=mainChanged&screen=details&account=123456789%233', 2000],
  ['43-details-other-tool', 'scenario=otherTools&screen=details&account=123456789%233', 2000],
  ['50-waiting-game', 'scenario=gameRunning&screen=working', 3000],
  ['51-waiting-battlenet', 'scenario=battleNetUpdating&screen=working', 3000],
  ['52-fail-curseforge', 'scenario=fileInUseKnown&screen=working', 9000],
  ['53-fail-access', 'scenario=accessDenied&screen=working', 6000],
  ['54-refused-ransomware', 'scenario=ransomware&screen=working', 3000],
  ['55-refused-space', 'scenario=notEnoughSpace&screen=working', 3000],
  ['60-history', 'scenario=upToDate&screen=history', 2000],
  ['61-history-undo', 'scenario=upToDate&screen=undo', 2500],
  ['62-history-missing', 'scenario=backupMissing&screen=history', 2000],
  ['63-settings', 'scenario=upToDate&screen=settings', 2000],
  ['64-settings-stop-no-space', 'scenario=stopSharingNoSpace&screen=stopSharing', 2500],
  ['65-settings-change-main-warning', 'scenario=upToDate&screen=changeMainWarn', 2000],
  ['66-change-main-which', 'scenario=changeMain&screen=changeMain&account=123456789%233', 2500],
  ['67-change-main-simple', 'scenario=changeMain&screen=changeMain&account=123456789%232', 2500],
  ['68-change-main-refused', 'scenario=changeMain&screen=changeMain&account=123456789%234', 2500],
  ['69-change-main-missing', 'scenario=changeMainMissing&screen=changeMain&account=123456789%233', 2500],
  ['70-interrupted', 'scenario=interrupted', 2000],
  ['71-interrupted-game-open', 'scenario=interruptedGameOpen', 1500],
  ['72-preferences', 'scenario=preferencesReadOnly', 2000],
  ['73-run-from-zip', 'scenario=runFromZip', 1500],
  ['74-mac-settings', 'scenario=macPreview&screen=settings', 2000],
  ['80-icons', 'screen=icons', 1500],
  ...[
    'safeMode', 'otherWindowsUser', 'movedByAnotherTool', 'restorePointsMoved', 'otherWindow', 'historyDamaged',
    'newerHistory', 'programFiles', 'mainKeptOutside', 'mainFolderMissing', 'twoMains', 'unsupportedDrive', 'cloudFolder',
  ].map((s) => [`90-look-${s}`, `scenario=${s}`, 2000]),
];

const filter = process.argv[2];
mkdirSync(OUT, { recursive: true });
const profile = mkdtempSync(join(tmpdir(), 'linkstone-edge-'));
const PORT = 9333;

// Edge runs headless with its DevTools port open; pages are captured in real
// time, so each file shows what a user would see after waiting that long.
// No path is passed to Edge except its own temp profile folder.
const edge = spawn(
  EDGE,
  [
    '--headless=new',
    '--disable-gpu',
    '--hide-scrollbars',
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-extensions',
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${profile}`,
    'about:blank',
  ],
  { stdio: 'ignore' },
);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function pageSocket() {
  for (let i = 0; i < 50; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
      const page = list.find((x) => x.type === 'page');
      if (page) return page.webSocketDebuggerUrl;
    } catch {
      // not up yet
    }
    await sleep(200);
  }
  throw new Error('Edge did not start');
}

const ws = new WebSocket(await pageSocket());
await new Promise((r) => ws.addEventListener('open', r, { once: true }));
let seq = 0;
const pending = new Map();
ws.addEventListener('message', (e) => {
  const msg = JSON.parse(e.data);
  if (msg.id && pending.has(msg.id)) {
    pending.get(msg.id)(msg);
    pending.delete(msg.id);
  }
});
const send = (method, params = {}) =>
  new Promise((resolve) => {
    seq += 1;
    pending.set(seq, resolve);
    ws.send(JSON.stringify({ id: seq, method, params }));
  });

await send('Page.enable');
await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 1, mobile: false });
await send('Emulation.setEmulatedMedia', {
  features: [{ name: 'prefers-reduced-motion', value: process.env.SHOT_MOTION ?? 'reduce' }],
});

for (const [name, query, budget] of shots) {
  if (filter && !name.includes(filter)) continue;
  await send('Page.navigate', { url: `${BASE}?${query}&shots=1` });
  await sleep(budget);
  const shot = await send('Page.captureScreenshot', { format: 'png' });
  const ok = Boolean(shot.result?.data);
  if (ok) writeFileSync(`${OUT}/${name}${process.env.SHOT_SUFFIX ?? ''}.png`, Buffer.from(shot.result.data, 'base64'));
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}`);
}

await send('Browser.close');
ws.close();
await new Promise((r) => (edge.exitCode !== null ? r() : edge.once('exit', r)));
console.log(`Edge profile folder: ${profile}`);
