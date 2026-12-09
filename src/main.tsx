import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import '@fontsource-variable/cinzel/wght.css';
import './index.css';
import { App } from './App';
import { createBackend } from './api';
import { DevPanel } from './dev/DevPanel';

const backend = createBackend();

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App backend={backend} />
    {import.meta.env.DEV && <DevPanel />}
  </StrictMode>,
);
