import { useEffect, useRef, useState } from 'react';
import { ACTIVITY_LABELS, type SimEvent } from '../api';
import BuildingInspector from '../components/BuildingInspector';
import CitizenInspector from '../components/CitizenInspector';
import { live, useFrame } from '../live';
import { CityRenderer, type Quality, type Selection } from '../render/renderer';
import { Director, type Shot } from '../render/director';
import SpectatorOverlay from '../components/Spectator';
import Happening from '../components/Happening';
import { sound } from '../audio';
import { go } from '../route';
import { citizenName, useWorld } from '../worldData';

function loadQuality(): Quality {
  try {
    const q = localStorage.getItem('sentient.quality');
    if (q === 'high' || q === 'balanced' || q === 'low') return q;
  } catch {
    /* storage unavailable */
  }
  return 'high';
}

function loadSpec() {
  try {
    return JSON.parse(localStorage.getItem('sentient.spectator') ?? 'null') ?? { captions: true };
  } catch {
    return { captions: true };
  }
}

export default function WorldView({ arg, cinematic, spectate, onSpectate }: { arg?: string; cinematic: boolean; spectate: boolean; onSpectate: (on: boolean) => void }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const rendererRef = useRef<CityRenderer | null>(null);
  const { world } = useWorld();
  const frame = useFrame();
  const [sel, setSel] = useState<Selection>(null);
  const [hover, setHover] = useState<{ s: Selection; x: number; y: number } | null>(null);
  const [following, setFollowing] = useState<number | null>(null);
  const [toasts, setToasts] = useState<SimEvent[]>([]);
  const [quality, setQuality] = useState<Quality>(loadQuality);
  const [perf, setPerf] = useState(false);
  const [perfText, setPerfText] = useState('');
  const directorRef = useRef<Director | null>(null);
  const [shot, setShot] = useState<Shot | null>(null);
  const specPrefs = loadSpec();

  useEffect(() => {
    const c = canvasRef.current;
    if (!c) return;
    const r = new CityRenderer(c, live);
    r.quality = quality;
    rendererRef.current = r;
    r.onSelect = (s) => {
      setSel(s);
      if (s?.kind !== 'citizen') {
        r.follow = null;
        setFollowing(null);
      }
    };
    r.onHover = (s, x, y) => setHover(s ? { s, x, y } : null);
    r.start();
    const unsub = live.subscribe(() => r.markDirty());
    const kd = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA') return;
      r.keyDown(e.key);
      if (e.key === 'Escape') {
        r.selection = null;
        r.follow = null;
        setSel(null);
        setFollowing(null);
      }
      if (e.key === 'p' || e.key === 'P') setPerf((p) => !p);
      if ((e.key === 'f' || e.key === 'F') && r.selection?.kind === 'citizen') {
        r.follow = r.selection.id;
        setFollowing(r.selection.id);
      }
      if (e.key === 'Home') r.home();
    };
    const ku = (e: KeyboardEvent) => r.keyUp(e.key);
    window.addEventListener('keydown', kd);
    window.addEventListener('keyup', ku);
    (window as any).__renderer = r;
    return () => {
      unsub();
      r.stop();
      window.removeEventListener('keydown', kd);
      window.removeEventListener('keyup', ku);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (world && rendererRef.current) rendererRef.current.setWorld(world);
  }, [world]);

  useEffect(() => {
    rendererRef.current?.setQuality(quality);
    try {
      localStorage.setItem('sentient.quality', quality);
    } catch {
      /* ignore */
    }
  }, [quality]);

  // Deep link: #/world/c12 selects a resident, #/world/b4 a building.
  useEffect(() => {
    const r = rendererRef.current;
    if (!r || !arg || !world) return;
    const id = Number(arg.slice(1));
    if (arg[0] === 'c') {
      r.selection = { kind: 'citizen', id };
      setSel(r.selection);
      r.follow = id;
      setFollowing(id);
    } else if (arg[0] === 'b') {
      r.selection = { kind: 'building', id };
      setSel(r.selection);
      const b = world.buildings[id];
      if (b) r.centerOnTile(b.x + b.w / 2, b.y + b.h / 2);
    }
  }, [arg, world]);

  useEffect(
    () =>
      live.onEvent((e) => {
        if (e.importance < 45 || e.kind === 'Argument') return;
        setToasts((t) => [...t.slice(-3), e]);
        setTimeout(() => setToasts((t) => t.filter((x) => x.id !== e.id)), 7000);
      }),
    [],
  );

  useEffect(() => {
    if (!perf) return;
    const t = setInterval(() => {
      const r = rendererRef.current;
      if (r) setPerfText(`${r.stats.fps} fps, ${r.stats.drawMs.toFixed(1)} ms per frame, ${r.stats.visible} residents on screen, zoom ${r.cam.zoom.toFixed(2)}`);
    }, 500);
    return () => clearInterval(t);
  }, [perf]);

  // Spectator mode: fullscreen, interface hidden, the director chooses scenes.
  useEffect(() => {
    const r = rendererRef.current;
    if (!r) return;
    document.body.classList.toggle('spectating', spectate);
    if (spectate) {
      r.selection = null;
      setSel(null);
      const d = new Director(r, live);
      d.onShot = setShot;
      directorRef.current = d;
      d.start();
      document.documentElement.requestFullscreen?.().catch(() => {});
      const key = (e: KeyboardEvent) => {
        if (e.key === 'Escape') onSpectate(false);
        if (e.key === 'n' || e.key === 'N') d.skip();
      };
      const fs = () => {
        if (!document.fullscreenElement) onSpectate(false);
      };
      window.addEventListener('keydown', key);
      document.addEventListener('fullscreenchange', fs);
      return () => {
        d.stop();
        directorRef.current = null;
        setShot(null);
        window.removeEventListener('keydown', key);
        document.removeEventListener('fullscreenchange', fs);
        document.body.classList.remove('spectating');
        if (document.fullscreenElement) document.exitFullscreen?.().catch(() => {});
      };
    }
  }, [spectate, onSpectate]);

  // The soundscape follows the town.
  useEffect(() => {
    const t = setInterval(() => {
      const f = live.frame;
      if (!f) return;
      const out = f.c.filter((c) => !(c[4] & 2) && !(c[4] & 8)).length;
      sound.update({ daylight: f.daylight, weather: f.weather.kind, intensity: f.weather.intensity, season: f.clock.season, activity: Math.min(1, out / Math.max(10, f.pop * 0.4)), paused: f.paused });
    }, 800);
    const unsub = live.onEvent((e) => {
      if (e.importance >= 55) sound.chime();
    });
    return () => {
      clearInterval(t);
      unsub();
    };
  }, []);

  const showEvent = (e: SimEvent) => {
    const r = rendererRef.current;
    if (!r || !world) return;
    const b = e.building != null ? world.buildings[e.building] : null;
    if (b) {
      r.follow = null;
      r.selection = { kind: 'building', id: b.id };
      setSel(r.selection);
      r.centerOnTile(b.x + b.w / 2, b.y + b.h / 2, 1.7, 0.2);
    } else if (e.actors.length) {
      const id = e.actors[0];
      r.selection = { kind: 'citizen', id };
      setSel(r.selection);
      r.follow = id;
      setFollowing(id);
    }
  };

  const close = () => {
    const r = rendererRef.current;
    if (r) {
      r.selection = null;
      r.follow = null;
      r.markDirty();
    }
    setSel(null);
    setFollowing(null);
  };

  const locate = (building: number) => {
    const r = rendererRef.current;
    const b = world?.buildings[building];
    if (!r || !b) return;
    r.follow = null;
    setFollowing(null);
    r.selection = { kind: 'building', id: building };
    setSel(r.selection);
    r.centerOnTile(b.x + b.w / 2, b.y + b.h / 2);
  };

  const tip = (() => {
    if (!hover?.s || !world) return null;
    if (hover.s.kind === 'citizen') {
      const c = world.citizens[hover.s.id];
      const t = live.tracks.get(hover.s.id);
      return (
        <>
          <b>{c?.name}</b>
          <span>{t ? ACTIVITY_LABELS[t.act] : ''}</span>
        </>
      );
    }
    const b = world.buildings[hover.s.id];
    const occ = frame?.occ[hover.s.id] ?? 0;
    return (
      <>
        <b>{b?.name}</b>
        <span>
          {b && b.label !== b.name ? b.label : ''}
          {occ > 0 ? `${b && b.label !== b.name ? ', ' : ''}${occ} inside` : ''}
        </span>
      </>
    );
  })();

  return (
    <div className={`world ${sel ? 'drawer-open' : ''}`}>
      <canvas ref={canvasRef} aria-label="Isometric view of the town. Drag to pan, scroll to zoom, click a resident or building to inspect." />
      {!world && <div className="loading" style={{ position: 'absolute', inset: 0 }}>Building the town…</div>}
      {hover && tip && !cinematic && (
        <div className="tooltip" style={{ left: hover.x + 14, top: hover.y + 14 }}>
          {tip}
        </div>
      )}
      {perf && <div className="perf">{perfText || 'Measuring…'}</div>}
      {!cinematic && !spectate && <Happening onShow={showEvent} />}
      {spectate && <SpectatorOverlay shot={shot} captions={specPrefs.captions !== false} town={world?.town ?? ''} onExit={() => onSpectate(false)} onNext={() => directorRef.current?.skip()} />}
      {rendererRef.current && !rendererRef.current.selfCheck.ok && (
        <div className="toasts">
          <div className="toast">The browser is not drawing canvases correctly ({rendererRef.current.selfCheck.detail}). Start SENTIENT with run-sentient.cmd, which opens a window with graphics acceleration turned off.</div>
        </div>
      )}
      <div className="toasts" aria-live="polite">
        {toasts.map((e) => (
          <div
            key={e.id}
            className="toast"
            onClick={() => {
              if (e.actors[0] != null) go('residents', e.actors[0]);
              else go('chronicle');
            }}
          >
            <span className="kind">{e.label ?? e.kind}</span>
            {e.text}
          </div>
        ))}
      </div>
      {frame && !cinematic && (
        <div className="ticker" aria-label="Conversations around town">
          {frame.talk.slice(0, 4).map((t) => (
            <div
              key={`${t.tick}-${t.a}-${t.b}`}
              className={`line ${t.tone}`}
              onClick={() => {
                const r = rendererRef.current;
                if (!r) return;
                r.selection = { kind: 'citizen', id: t.a };
                setSel(r.selection);
                r.markDirty();
              }}
            >
              {t.line}
              <div className="where">
                {citizenName(t.a)} and {citizenName(t.b)}
                {t.building != null && world ? `, ${world.buildings[t.building]?.name}` : ''}
              </div>
            </div>
          ))}
        </div>
      )}
      <div className="map-tools">
        <button className="tool" onClick={() => onSpectate(true)} title="Fullscreen spectator mode with an automatic camera">
          Spectate
        </button>
        <button className="tool" onClick={() => rendererRef.current?.home()} title="Show the whole town (Home)">
          Whole town
        </button>
        <button className="tool" onClick={() => rendererRef.current?.zoomBy(1.25)} aria-label="Zoom in">
          +
        </button>
        <button className="tool" onClick={() => rendererRef.current?.zoomBy(0.8)} aria-label="Zoom out">
          −
        </button>
        <select className="tool" value={quality} onChange={(e) => setQuality(e.target.value as Quality)} aria-label="Render quality">
          <option value="high">High quality</option>
          <option value="balanced">Balanced</option>
          <option value="low">Low (15 fps)</option>
        </select>
      </div>
      {sel && (
        <aside className="drawer" aria-label="Inspector">
          <button className="close" onClick={close} aria-label="Close inspector">
            ✕
          </button>
          <div className="drawer-scroll">
            {sel.kind === 'citizen' ? (
              <>
                {following === sel.id && <div className="notice" style={{ marginTop: 0 }}>Following {citizenName(sel.id)}. Drag the map to stop.</div>}
                <CitizenInspector
                  id={sel.id}
                  onLocate={locate}
                  onFollow={() => {
                    const r = rendererRef.current;
                    if (!r) return;
                    r.follow = sel.id;
                    setFollowing(sel.id);
                  }}
                />
              </>
            ) : (
              <BuildingInspector id={sel.id} />
            )}
          </div>
        </aside>
      )}
    </div>
  );
}
