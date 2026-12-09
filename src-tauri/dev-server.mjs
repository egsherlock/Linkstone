// `tauri dev`'s beforeDevCommand: reuse a Vite dev server already listening on port 1420,
// or start one in this process through Vite's own API (no shell, no child process).
// Stays alive either way, so Tauri sees a running command until it stops it.
import { createServer } from 'vite';

const url = 'http://127.0.0.1:1420/';

async function running() {
  try {
    const res = await fetch(url, { signal: AbortSignal.timeout(1500) });
    return res.ok;
  } catch {
    return false;
  }
}

if (await running()) {
  console.log(`Reusing the dev server already running at ${url}`);
  setInterval(() => {}, 1 << 30);
} else {
  const server = await createServer();
  await server.listen();
  server.printUrls();
}
