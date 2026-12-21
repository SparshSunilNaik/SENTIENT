import { useEffect, useState } from 'react';
import { post, SPEED_LABELS } from './api';
import { useFrame, useLiveStatus } from './live';
import { go, useRoute, type Page } from './route';
import { useWorld } from './worldData';
import WorldView from './views/WorldView';
import ResidentsView from './views/ResidentsView';
import SocietyView from './views/SocietyView';
import EconomyView from './views/EconomyView';
import ChronicleView from './views/ChronicleView';
import LabView from './views/LabView';

const PAGES: { id: Page; label: string }[] = [
  { id: 'world', label: 'World' },
  { id: 'residents', label: 'Residents' },
  { id: 'society', label: 'Society' },
  { id: 'economy', label: 'Economy' },
  { id: 'chronicle', label: 'Chronicle' },
  { id: 'lab', label: 'Laboratory' },
];

const WEATHER_GLYPH: Record<string, string> = { Clear: '☀', Overcast: '☁', Rain: '☂', Storm: '⚡', Snow: '❄', Fog: '≋' };

export function TimeControls() {
  const f = useFrame();
  if (!f) return null;
  const setSpeed = (s: number) => post('/api/control', { action: 'speed', speed: s });
  const toggle = () => post('/api/control', { action: f.paused ? 'resume' : 'pause' });
  return (
    <div className="speed" role="group" aria-label="Simulation speed">
      <button className="play" onClick={toggle} aria-label={f.paused ? 'Resume' : 'Pause'} title={f.paused ? 'Resume (Space)' : 'Pause (Space)'}>
        {f.paused ? '▶' : '❚❚'}
      </button>
      {SPEED_LABELS.map((l, i) => (
        <button key={l} className={!f.paused && f.speed === i ? 'on' : ''} onClick={() => setSpeed(i)} title={`${l} speed (key ${i + 1})`}>
          {l}
        </button>
      ))}
    </div>
  );
}

function TopBar({ page }: { page: Page }) {
  const f = useFrame();
  const status = useLiveStatus();
  const { world } = useWorld();
  const c = f?.clock;
  return (
    <header className="topbar">
      <div className="brand">
        <span className="town">{world?.town ?? 'SENTIENT'}</span>
        <span className="sub">
          <span className={`status-dot ${status === 'live' ? '' : 'offline'}`} aria-hidden /> {status === 'live' ? `${f?.pop ?? '…'} residents` : status === 'offline' ? 'Reconnecting…' : 'Connecting…'}
          {f && f.mode !== 'Observer' ? `, ${f.mode === 'God' ? 'God Mode' : 'Experiment mode'}` : ''}
        </span>
      </div>
      <nav className="nav" aria-label="Main">
        {PAGES.map((p) => (
          <button key={p.id} aria-current={page === p.id ? 'page' : undefined} onClick={() => go(p.id)}>
            {p.label}
          </button>
        ))}
      </nav>
      <div className="timebox">
        {f && (
          <span className="weather-chip" title={`${f.weather.kind}, ${f.weather.temp.toFixed(0)}°C`}>
            <span aria-hidden>{WEATHER_GLYPH[f.weather.kind] ?? '☀'}</span> {f.weather.temp.toFixed(0)}°
          </span>
        )}
        {c && (
          <div className="clock">
            <div className="t">
              {String(c.hour).padStart(2, '0')}:{String(c.minute).padStart(2, '0')}
            </div>
            <div className="d">
              {c.weekday}, {c.season} {c.dayOfSeason}
            </div>
          </div>
        )}
        <TimeControls />
      </div>
    </header>
  );
}

export default function App() {
  const route = useRoute();
  const { error } = useWorld();
  const status = useLiveStatus();
  const [cinematic, setCinematic] = useState(false);
  const isWorld = route.page === 'world';

  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      const f = (window as any).__frame;
      if (e.key === ' ') {
        e.preventDefault();
        post('/api/control', { action: f?.paused ? 'resume' : 'pause' });
      } else if (/^[1-6]$/.test(e.key)) {
        post('/api/control', { action: 'speed', speed: Number(e.key) - 1 });
      } else if ((e.key === 'h' || e.key === 'H') && isWorld) {
        setCinematic((c) => !c);
      } else if (e.key === 'Escape') {
        setCinematic(false);
      }
    };
    window.addEventListener('keydown', on);
    return () => window.removeEventListener('keydown', on);
  }, [isWorld]);

  const frame = useFrame();
  (window as any).__frame = frame;

  return (
    <div className={`app ${isWorld ? '' : 'page-mode'} ${cinematic && isWorld ? 'cinematic' : ''}`}>
      <TopBar page={route.page} />
      {error && status !== 'live' && (
        <div className="page">
          <div className="error">{error}</div>
        </div>
      )}
      {isWorld && <WorldView arg={route.arg} cinematic={cinematic} />}
      {route.page === 'residents' && <ResidentsView arg={route.arg} />}
      {route.page === 'society' && <SocietyView />}
      {route.page === 'economy' && <EconomyView />}
      {route.page === 'chronicle' && <ChronicleView arg={route.arg} />}
      {route.page === 'lab' && <LabView />}
      {cinematic && isWorld && <div className="cinematic-hint">Press H to show the interface</div>}
    </div>
  );
}
