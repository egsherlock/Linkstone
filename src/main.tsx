import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import '@fontsource-variable/cinzel/wght.css';
import './index.css';
import { App } from './App';
import { createBackend } from './api';

// Loops (spinner, waiting dot, skeleton) pause while the window is hidden (MOTION.md 8).
const markHidden = () => document.documentElement.setAttribute('data-hidden', String(document.visibilityState === 'hidden'));
document.addEventListener('visibilitychange', markHidden);
markHidden();

const backend = await createBackend();
const root = createRoot(document.getElementById('root')!);

// The scenario switcher exists only in development; a production build drops this branch.
const DevPanel = import.meta.env.DEV ? (await import('./dev/DevPanel')).DevPanel : null;

root.render(
  <StrictMode>
    <App backend={backend} />
    {DevPanel && <DevPanel />}
  </StrictMode>,
);
