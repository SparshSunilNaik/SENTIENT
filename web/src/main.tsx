import '@fontsource-variable/bricolage-grotesque';
import '@fontsource-variable/literata';
import './styles.css';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import App from './App';
import { live } from './live';

live.connect();
createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
