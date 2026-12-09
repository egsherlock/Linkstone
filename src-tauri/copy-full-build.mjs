// `npm run app:build:full`, last step: copies the full build (with the `changes`
// feature, built into its own folder `target/full` so the look-only exe is never
// overwritten) beside the look-only one as `target/release/linkstone-full(.exe)`.
// Relative paths only, run from the repo root; no shell.
import { copyFileSync, existsSync, mkdirSync } from 'node:fs';

const exe = process.platform === 'win32' ? '.exe' : '';
const from = `target/full/release/linkstone${exe}`;
const to = `target/release/linkstone-full${exe}`;

if (!existsSync(from)) {
  console.error(`The full build is missing: ${from}`);
  process.exit(1);
}
mkdirSync('target/release', { recursive: true });
copyFileSync(from, to);
console.log(`Full build (changes game files): ${to}`);
