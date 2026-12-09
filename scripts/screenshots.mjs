// Captures every scenario and screen with headless Microsoft Edge against the
// running dev server (npm run dev), at 980 x 680 and at 860 x 600.
// Usage (from PowerShell, in the repo): node scripts/screenshots.mjs [filter]
// Output: .dev/screenshots/*.png and .dev/screenshots/860/*.png (relative to
// the repo). The Edge profile is a new folder under the system temp folder,
// removed at the end.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const EDGE = [
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
].find((p) => existsSync(p));
if (!EDGE) throw new Error('Microsoft Edge not found');

const BASE = 'http://127.0.0.1:1420/';
const OUT = '.dev/screenshots';
const SIZES = [
  { w: 980, h: 680, dir: OUT },
  { w: 860, h: 600, dir: `${OUT}/860` },
  // Text at 150 percent at the small window: Windows' text-size setting scales the page, so the
  // layout has 860 / 1.5 by 600 / 1.5 CSS pixels (POLISH 2.13, 9).
  { w: 860, h: 600, scale: 1.5, dir: `${OUT}/860-150`, key: '150' },
].filter((s) => !process.env.SHOT_SIZES || process.env.SHOT_SIZES.split(',').includes(s.key ?? String(s.w)));

/**
 * [file name, query, milliseconds to let the page run before capturing, buttons to press by their
 * text?]. A number among the presses waits that many milliseconds more (a run to finish); a
 * string starting "js:" is run in the page instead, and "key:Tab" presses that key (keyboard focus).
 */
const shots = [
  // First open
  ['01-starting', 'scenario=firstRun', 700],
  ['02-looking', 'scenario=firstRun', 1000],
  ['03-pick-main', 'scenario=firstRun&screen=pick', 2400],
  ['04-pick-already-linked', 'scenario=alreadyLinkedMain&screen=pick', 1500],
  ['05-pick-two-mains', 'scenario=twoMainsFirstRun&screen=pick', 1500],
  ['06-pick-eight-licences', 'scenario=eightLicences&screen=pick', 1500],
  ['07-pick-forever', 'scenario=firstRun&screen=pick&version=wowf', 2400],
  ['08-accounts', 'scenario=firstRun&screen=accounts', 2400],
  ['08-copy', 'scenario=firstRun&screen=copy', 2400],
  ['09-copy-camera', 'scenario=firstRun&screen=copy', 2400, ['Camera']],
  ['10-accounts-notes', 'scenario=reviewNotes&screen=accounts', 1500],
  ['10-copy-notes', 'scenario=reviewNotes&screen=copy', 1500],
  ['11-copy-game-open', 'scenario=gameOpenReview&screen=copy', 2400],
  ['12-linking', 'scenario=firstRun&screen=working', 3000],
  ['13-linked', 'scenario=firstRun&screen=working', 9500],
  ['14-linked-notes', 'scenario=finishNotes&screen=working', 9500],
  ['15-one-fails', 'scenario=oneFails&screen=working', 12000],
  ['16-no-wow', 'scenario=noWow', 2600],
  ['17-only-one-account', 'scenario=oneAccount', 1500],
  ['18-safe-panel', 'scenario=linked&screen=safe', 1500],
  ['19-interrupted-first-run', 'scenario=interruptedFirstRun', 1500],
  // Home
  ['20-home-linked', 'scenario=linked', 1500],
  ['21-home-patch-unlinked', 'scenario=patchUnlinked', 1500],
  ['22-home-link-broke', 'scenario=linkBroke', 1500],
  ['23-home-small-fix', 'scenario=smallFix', 1500],
  ['24-home-played-while-unlinked', 'scenario=playedWhileUnlinked', 1500],
  ['25-home-unplugged-drive', 'scenario=unpluggedDrive', 1500],
  ['26-home-outside-folder', 'scenario=outsideFolder', 1500],
  ['27-home-settings-reset', 'scenario=settingsReset', 1500],
  ['28-home-main-changed', 'scenario=mainChanged', 1500],
  ['29-home-new-account', 'scenario=newAccount', 1500],
  ['30-home-some-not-linked', 'scenario=someNotLinked', 1500],
  ['31-home-never-played', 'scenario=neverPlayed&version=wow_classic_era', 1500],
  ['32-home-old-install', 'scenario=oldInstall', 1500],
  ['33-home-test-versions', 'scenario=testVersions&version=wowt', 1500],
  ['34-home-all-versions', 'scenario=allVersions&version=wow_classic', 1500],
  ['35-home-classic-plain', 'scenario=classicNoExpansion&version=wow_classic', 1500],
  ['36-home-two-logins', 'scenario=twoBattleNet', 1500],
  ['37-home-other-tools', 'scenario=otherTools', 1500],
  ['38-home-eight-linked', 'scenario=eightLinked', 1500],
  ['39-home-forever', 'scenario=linked&version=wowf', 1500],
  ['40-home-found-linked', 'scenario=foundLinked', 1500],
  ['40-home-found-linked-mixed', 'scenario=foundLinkedMixed', 1500],
  ['40-accounts-found-linked-mixed', 'scenario=foundLinkedMixed&screen=accounts', 2400],
  ['40-copy-found-linked-mixed', 'scenario=foundLinkedMixed&screen=copy', 2400],
  ['41-home-not-linked-yet', 'scenario=testVersions&version=wowt', 1500],
  ['42-home-real-machine', 'scenario=realMachine', 1500],
  ['43-real-machine-classic-era', 'scenario=realMachine&version=wow_classic_era', 1500],
  ['44-real-machine-pick', 'scenario=realMachine&screen=pick', 1500],
  // Details
  ['45-details-64', 'scenario=linked&screen=details&account=314159265%231', 1800],
  ['46-details-140', 'scenario=linked&screen=details&account=314159265%232', 1800],
  ['47-details-folders', 'scenario=linked&screen=details&account=314159265%233', 1800],
  ['48-details-reset-times', 'scenario=linked&screen=details&account=314159265%235', 1800],
  ['49-details-never-played', 'scenario=linked&screen=details&account=314159265%234', 1800],
  ['50-details-forever', 'scenario=linked&screen=details&version=wowf&account=314159265%231', 1800],
  ['51-details-broken', 'scenario=patchUnlinked&screen=details&account=314159265%233', 1800],
  ['52-details-other-login', 'scenario=twoBattleNet&screen=details&account=271828182%231', 1800],
  ['53-details-other-tool', 'scenario=otherTools&screen=details&account=314159265%233', 1800],
  ['54-details-keeps-changing', 'scenario=mainChanged&screen=details&account=314159265%233', 1800],
  ['55-details-old-style', 'scenario=eightLinked&screen=details&account=BRAMBLEMOOR', 1800],
  // Waiting, failing, refusing
  ['60-waiting-game', 'scenario=gameRunning&screen=working', 2000],
  ['61-waiting-battlenet', 'scenario=battleNetUpdating&screen=working', 2000],
  ['62-fail-curseforge', 'scenario=fileInUseKnown&screen=working', 8000],
  ['63-fail-access', 'scenario=accessDenied&screen=working', 6500],
  ['64-refused-ransomware', 'scenario=ransomware&screen=working', 2000],
  ['65-refused-space', 'scenario=notEnoughSpace&screen=working', 2000],
  ['66-fixed', 'scenario=patchUnlinked&screen=working', 4500],
  ['67-updated', 'scenario=mainChanged&screen=working', 7500],
  ['68-many-accounts', 'scenario=manyAccountsRun&screen=working', 6000],
  ['69-manage-review', 'scenario=outsideFolder&screen=manage', 1500],
  // History, Settings, Change main
  ['70-history', 'scenario=linked&screen=history', 1500],
  ['71-history-undo', 'scenario=linked&screen=undo', 1800],
  ['72-history-missing', 'scenario=backupMissing&screen=history', 1500],
  ['73-settings', 'scenario=linked&screen=settings', 1500],
  ['76-change-main-pick', 'scenario=changeMain&screen=changeMain', 1500],
  ['77-change-main-which', 'scenario=changeMain&screen=changeMainConfirm&account=314159265%233', 1800],
  ['78-change-main-simple', 'scenario=changeMain&screen=changeMainConfirm&account=314159265%232', 1800],
  ['79-change-main-refused', 'scenario=changeMain&screen=changeMain&account=314159265%234', 1800],
  ['80-change-main-missing', 'scenario=changeMainMissing&screen=changeMainConfirm&account=314159265%232', 1800],
  ['81-mac-settings', 'scenario=macPreview&screen=settings', 1500],
  // Notices
  ['85-interrupted', 'scenario=interrupted', 1500],
  ['86-interrupted-game-open', 'scenario=interruptedGameOpen', 1500],
  ['87-preferences', 'scenario=preferencesReadOnly', 1500],
  ['88-run-from-zip', 'scenario=runFromZip', 1200],
  ['89-icons', 'screen=icons', 1200],
  // Rejected commands (MockBackend ?fail=command:code)
  ['91-fail-read-scan', 'scenario=linked&fail=scan:unknown', 1500],
  ['91-fail-read-version', 'scenario=linked&fail=versionDetail:unknown', 1500],
  ['91-fail-read-history', 'scenario=linked&screen=history&fail=history:unknown', 1500],
  ['91-fail-read-characters', 'scenario=linked&screen=details&account=314159265%232&fail=listCharacters:unknown', 1800],
  ['91-fail-preview-review', 'scenario=firstRun&screen=working&fail=applyPlan:notAvailableYet', 2600],
  ['91-fail-preview-home', 'scenario=patchUnlinked&screen=working&fail=applyPlan:notAvailableYet', 2000],
  ['91-fail-stopped', 'scenario=patchUnlinked&screen=working&fail=applyPlan:unknown', 2000],
  ['91-fail-settings', 'scenario=linked&screen=settings&fail=setSettings:unknown', 1500],
  // The look-only build (AppInfo.lookOnly) and what the core answers
  ['92-look-only-pick', 'scenario=firstRun&screen=pick&lookOnly=1', 2400],
  ['92-look-only-accounts', 'scenario=firstRun&screen=accounts&lookOnly=1', 2400],
  ['92-look-only-copy', 'scenario=firstRun&screen=copy&lookOnly=1', 2400],
  ['92-look-only-home', 'scenario=patchUnlinked&lookOnly=1', 1500],
  ['92-look-only-history', 'scenario=linked&screen=history&lookOnly=1', 1500],
  ['92-plan-changed', 'scenario=planChanged&screen=working', 3000],
  ['92-busy', 'scenario=busyRefused&screen=working', 2000],
  ['92-refused-unknown', 'scenario=refusedUnknown&screen=working', 2000],
  ['92-held-folder', 'scenario=heldFolder&screen=working', 8000],
  ['92-recovery-step', 'scenario=mainFolderStep', 1500],
  ['93-main-folder-changed', 'scenario=mainFolderChanged&screen=working', 6000],
  ['93-run-attention', 'scenario=runAttention&screen=working', 9500],
  ['93-recovery-attention', 'scenario=recoveryAttention', 1500],
  ['93-accounts-more-notes', 'scenario=reviewMoreNotes&screen=accounts', 2400],
  ['93-copy-held-back', 'scenario=moreRowNotes&screen=copy', 2400],
  ['93-history-adopted', 'scenario=undoAcrossMain&screen=history', 1500],
  // Unlinking with the version, and the combined History
  ['94-unlink-one', 'scenario=linked&screen=unlink&account=314159265%232', 1800],
  ['94-unlink-adopted', 'scenario=unlinkAdopted&screen=unlink&account=314159265%233', 1800],
  ['94-unlink-all', 'scenario=linked&screen=unlinkAll', 1800],
  ['94-unlink-no-space', 'scenario=unlinkNoSpace&screen=unlink&account=314159265%232', 1800],
  ['94-history-three', 'scenario=historyThree&screen=history', 1800],
  ['94-history-from-version', 'scenario=historyThree&screen=history&version=wowf', 1800],
  ['94-all-unlinked', 'scenario=allUnlinked', 1500],
  ['94-unlink-backup-gone', 'scenario=backupMissing&screen=unlink&account=314159265%232', 1800],
  ['94-close-held', 'scenario=patchUnlinked&screen=working&closeHeld=900', 1600],
  // The polish pass: copy switches, the reset question, backup, unlink one
  ['98-reset-question', 'scenario=mainLooksReset', 1500, ['Update 3 accounts']],
  ['98-copy-select-all', 'scenario=foundLinkedMixed&screen=copy', 2400, ['Select all']],
  ['98-unlink-pick', 'scenario=linked', 1500, ['Unlink one account']],
  ['98-details-linked', 'scenario=linked&screen=details&account=314159265%232', 1800],
  ['98-backup-running', 'scenario=backupSlow&screen=history', 1500, ['Back up everything now']],
  ['98-backup-done', 'scenario=linked&screen=history', 1500, ['Back up everything now']],
  ['98-backup-stopped', 'scenario=backupStopped&screen=history', 1500, ['Back up everything now']],
  ['98-backup-refused', 'scenario=backupInsideGame&screen=history', 1500, ['Back up everything now']],
  ['98-copy-backup', 'scenario=firstRun&screen=copy', 2000, ['Back up everything first']],
  ['98-mac-zip', 'scenario=runFromZipMac', 1500],
  ['99-first-copy-row', 'scenario=firstCopyFewer&screen=copy', 2000],
  ['99-first-copy-question', 'scenario=firstCopyFewer&screen=copy', 2000, ['Link now']],
  ['99-unlinked-by-choice', 'scenario=unlinkedByChoice', 1500, ['Not linked']],
  ['99-shared-main', 'scenario=sharedByAnotherTool', 2400, ['WoW2', 'Continue']],
  ['99-changed-links', 'scenario=changedLinksUndo&screen=history', 1500, ['Undo']],
  ['99-undo-three-1', 'scenario=undoThreeQuestions&screen=history', 1500, ['Undo']],
  ['99-undo-three-2', 'scenario=undoThreeQuestions&screen=history', 1500, ['Undo', "Bring back what's there"]],
  ['99-undo-two-back', 'scenario=undoTwoQuestions&screen=history', 1500, ['Undo', 'Undo anyway']],
  ['99-change-main-which', 'scenario=changeMain&screen=changeMainConfirm', 1800],
  ['99-temp-item', 'scenario=tempItemLeft&screen=working', 6000],
  ['99-link-not-recreated', 'scenario=linkNotRecreated', 1500],
  ['98-roster-era', 'scenario=allVersions&version=wow_classic_era', 1500],
  // The link flow for every version (the owner's decision 3): a main page for Forever, then accounts, then what to copy
  ['99-all-entry', 'scenario=linkAllTwo', 1500],
  ['99-all-main', 'scenario=linkAllTwo&screen=linkAll', 2000],
  ['99-all-accounts', 'scenario=linkAllTwo&screen=linkAll', 2000, ['Continue', 900]],
  ['99-all-accounts-open', 'scenario=linkAllTwo&screen=linkAll', 2000, ['Continue', 900, 'Show the 5 accounts', 'Not linking']],
  ['99-all-copy', 'scenario=linkAllTwo&screen=linkAll', 2000, ['Continue', 900, 'Continue', 900]],
  ['99-all-closer-look', 'scenario=linkAllLook&screen=linkAll', 2000, ['Skip Burning Crusade Anniversary', 900]],
  ['99-all-preview', 'scenario=linkAllTwo&screen=linkAll&lookOnly=1', 2000, ['Continue', 900, 'Continue', 900]],
  ['99-all-running', 'scenario=linkAllTwo&screen=linkAll', 2000, ['Continue', 900, 'Continue', 900, 'Link now', 2500]],
  ['99-all-done', 'scenario=linkAllTwo&screen=linkAll', 2000, ['Continue', 900, 'Continue', 900, 'Link now', 15000]],
  ['99-all-stopped', 'scenario=linkAllFails&screen=linkAll', 2000, ['Continue', 900, 'Link now', 17000]],
  // The Backups page (the owner's picture, the parts built)
  ['97-backups-none', 'scenario=backupsNone&screen=backups', 1500],
  ['97-backups-several', 'scenario=backupsSeveral&screen=backups', 1500],
  ['97-backups-running', 'scenario=backupsSeveral&screen=backups', 1500, ['Back up now', 600]],
  ['97-backups-done', 'scenario=backupsSeveral&screen=backups', 1500, ['Back up now', 5000]],
  ['97-backups-game-running', 'scenario=backupsGameRunning&screen=backups', 1500, ['Back up now', 4000]],
  ['97-backups-game-opened', 'scenario=backupsGameOpened&screen=backups', 1500, ['Back up now', 4000]],
  ['97-backups-folder-missing', 'scenario=backupsFolderMissing&screen=backups', 1500, ['Back up now', 800]],
  ['97-backups-folder-warnings', 'scenario=backupsFolderWarnings&screen=backups', 1500],
  ['97-backups-folder-refused', 'scenario=backupsFolderNotUsable&screen=backups', 1500],
  ['97-backups-folder-changed', 'scenario=backupsSeveral&screen=backups', 1500, ['Change', 1200]],
  ['97-backups-record-damaged', 'scenario=backupsRecordDamaged&screen=backups', 1500],
  ['97-backups-elsewhere', 'scenario=backupsElsewhere&screen=backups', 1500],
  ['97-backups-busy', 'scenario=backupsBusy&screen=backups', 1500, ['Back up now', 800]],
  ['97-backups-look-only', 'scenario=backupsNone&screen=backups&lookOnly=1', 1500],
  // The version list: an old install shown, Hide, the Hidden line and its drawer (DECISIONS 2026-12-09, late).
  ['99-list-old-install', 'scenario=oldInstall', 1500],
  ['99-list-hide-focused', 'scenario=oldInstall', 1500, [`js:[...document.querySelectorAll('nav button')].find((b) => b.title === 'Forever')?.focus()`, 'key:Tab']],
  ['99-list-one-hidden', 'scenario=oneHidden', 1500],
  ['99-list-drawer', 'scenario=oneHidden', 1500, ['Hidden']],
  ['99-list-drawer-several', 'scenario=severalHidden', 1500, ['Hidden']],
  ['99-list-one-shown', 'scenario=oneShown', 1500, ['Hidden']],
  // One account refused because something about it changed after the review.
  ['95-account-changed', 'scenario=accountChanged&screen=working', 12000],
  ...[
    'safeMode', 'otherWindowsUser', 'movedByAnotherTool', 'restorePointsMoved', 'otherWindow', 'historyDamaged', 'newerHistory',
    'programFiles', 'mainKeptOutside', 'mainFolderMissing', 'twoMains', 'unsupportedDrive', 'cloudFolder', 'waitingToTidy',
  ].map((s) => [`90-look-${s}`, `scenario=${s}`, 1500]),
];

/**
 * The "Link now" sequence with motion on, captured at several moments of one
 * run: [file prefix, query, [ms...], reduced motion?]. speed=0 makes the mock
 * backend instant, so the presenter's pacing is what shows.
 */
const sequences = [
  ['95-seq', 'scenario=firstRun&screen=working&speed=0', [650, 1300, 2300, 3700, 4400, 5200], false],
  ['96-seq-fail', 'scenario=oneFails&screen=working&speed=0', [1500, 2900, 4800], false],
  ['97-seq-reduced', 'scenario=firstRun&screen=working&speed=0', [650, 2300, 5200], true],
];

const filter = process.argv[2];
for (const s of SIZES) mkdirSync(s.dir, { recursive: true });
const profile = mkdtempSync(join(tmpdir(), 'linkstone-edge-'));
const PORT = 9333;

// Edge runs headless with its DevTools port open. The only path given to it
// is its own temp profile folder, which has no spaces.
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

const motion = (reduce) =>
  send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: reduce ? 'reduce' : 'no-preference' }] });
async function capture(path) {
  const shot = await send('Page.captureScreenshot', { format: 'png' });
  const ok = Boolean(shot.result?.data);
  if (ok) writeFileSync(path, Buffer.from(shot.result.data, 'base64'));
  return ok;
}

await send('Page.enable');
// Warm up: the first load of a fresh profile compiles every module, which can
// outlast a shot's budget and leave a blank capture.
await send('Page.navigate', { url: `${BASE}?scenario=linked&shots=1` });
await sleep(4000);
let count = 0;
const failures = [];
for (const size of SIZES) {
  const scale = size.scale ?? 1;
  await send('Emulation.setDeviceMetricsOverride', { width: Math.round(size.w / scale), height: Math.round(size.h / scale), deviceScaleFactor: scale, mobile: false });
  // Still screens are captured with reduced motion so no frame is caught mid-animation (MOTION.md 8).
  await motion(true);
  for (const [name, query, budget, press] of shots) {
    if (filter && !name.includes(filter)) continue;
    await send('Page.navigate', { url: `${BASE}?${query}&shots=1` });
    await sleep(budget);
    for (const label of press ?? []) {
      if (typeof label === 'number') {
        await sleep(label);
        continue;
      }
      if (label.startsWith('key:')) {
        const key = label.slice(4);
        await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code: key, windowsVirtualKeyCode: key === 'Tab' ? 9 : 0 });
        await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code: key, windowsVirtualKeyCode: key === 'Tab' ? 9 : 0 });
        await sleep(400);
        continue;
      }
      if (label.startsWith('js:')) {
        await send('Runtime.evaluate', { expression: label.slice(3) });
        await sleep(400);
        continue;
      }
      await send('Runtime.evaluate', {
        // A button's own text, or for a switch its label's (the copy switches have no text of their own).
        expression: `[...document.querySelectorAll('button')].find((b) => (b.textContent.trim() || [...(b.labels ?? [])].map((l) => l.textContent).join(' ').trim()).startsWith(${JSON.stringify(label)}))?.click()`,
      });
      await sleep(900);
    }
    const ok = await capture(`${size.dir}/${name}.png`);
    count += ok ? 1 : 0;
    // A dialog footer must never clip its buttons (POLISH 4.11): checked in the real browser.
    const clipped = await send('Runtime.evaluate', {
      // Each button against the footer's box: a right-aligned row spills out on the left, which never scrolls.
      expression: `[...document.querySelectorAll('.dialog-footer')].filter((f) => {
        const b = f.getBoundingClientRect(); const cs = getComputedStyle(f);
        const l = b.left + parseFloat(cs.paddingLeft) - 0.5, r = b.right - parseFloat(cs.paddingRight) + 0.5;
        return f.scrollWidth > f.clientWidth + 1 || [...f.children].some((c) => { const x = c.getBoundingClientRect(); return x.width > 0 && (x.left < l || x.right > r); });
      }).length`,
      returnByValue: true,
    });
    const overflow = clipped.result?.result?.value ?? 0;
    if (overflow) failures.push(`${size.key ?? size.w} ${name}: dialog footer overflows`);
    console.log(`${ok && !overflow ? 'ok  ' : 'FAIL'} ${size.key ?? size.w} ${name}${overflow ? ' (dialog footer overflows)' : ''}`);
  }
  if (size.w !== 980) continue;
  for (const [prefix, query, moments, reduce] of sequences) {
    if (filter && !prefix.includes(filter)) continue;
    await motion(reduce);
    await send('Page.navigate', { url: `${BASE}?${query}&shots=1` });
    const t0 = Date.now();
    for (const ms of moments) {
      await sleep(Math.max(0, ms - (Date.now() - t0)));
      const ok = await capture(`${size.dir}/${prefix}-${String(ms).padStart(4, '0')}ms.png`);
      count += ok ? 1 : 0;
      console.log(`${ok ? 'ok  ' : 'FAIL'} ${size.w} ${prefix} ${ms}ms`);
    }
  }
}

await send('Browser.close');
ws.close();
await new Promise((r) => (edge.exitCode !== null ? r() : edge.once('exit', r)));
// Remove only the profile this run created.
try {
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
} catch {
  console.log(`Could not remove the Edge profile folder: ${profile}`);
}
console.log(`${count} screenshots`);
if (failures.length) {
  console.log(`FAIL ${failures.length} dialog footer overflow(s):`);
  for (const f of failures) console.log(`FAIL ${f}`);
  process.exitCode = 1;
}
