import { useEffect, useState } from 'react';
import { useFrame } from '../live';
import type { Shot } from '../render/director';

const WEATHER: Record<string, string> = { Clear: 'Clear skies', Overcast: 'Overcast', Rain: 'Rain', Storm: 'Storm', Snow: 'Snow', Fog: 'Fog' };

/** The on-screen layer of spectator mode: time and weather, the current shot's caption, and a hint. */
export default function SpectatorOverlay({ shot, captions, town, onExit, onNext }: { shot: Shot | null; captions: boolean; town: string; onExit: () => void; onNext: () => void }) {
  const f = useFrame();
  const [hint, setHint] = useState(true);
  useEffect(() => {
    const t = setTimeout(() => setHint(false), 6000);
    return () => clearTimeout(t);
  }, []);
  if (!f) return null;
  const c = f.clock;
  return (
    <div className="spectator" aria-live="polite">
      <div className="spec-time">
        <div className="spec-town">{town}</div>
        <div className="spec-clock">
          {String(c.hour).padStart(2, '0')}:{String(c.minute).padStart(2, '0')}
        </div>
        <div className="spec-date">
          {c.weekday}, {c.season} {c.dayOfSeason}, Year {c.year}. {WEATHER[f.weather.kind] ?? f.weather.kind}, {f.weather.temp.toFixed(0)}°C
        </div>
      </div>
      {captions && shot && (
        <div className="spec-caption" key={shot.key + shot.started}>
          <div className="spec-title">{shot.title}</div>
          <div className="spec-text">{shot.caption}</div>
        </div>
      )}
      <div className={`spec-hint ${hint ? 'show' : ''}`}>
        Esc to leave. N for the next scene. Keys 1 to 6 change speed; Space pauses.
      </div>
      <div className="spec-controls">
        <button className="tool" onClick={onNext}>Next scene</button>
        <button className="tool" onClick={onExit}>Leave spectator mode</button>
      </div>
    </div>
  );
}
