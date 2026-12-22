import { useEffect, useState } from 'react';
import { get } from '../api';
import { LAYERS, sound, type SoundSettings } from '../audio';

function loadSpec() {
  try {
    return JSON.parse(localStorage.getItem('sentient.spectator') ?? 'null') ?? { captions: true };
  } catch {
    return { captions: true };
  }
}

export default function Settings({ onClose, onGuide }: { onClose: () => void; onGuide: () => void }) {
  const [s, setS] = useState<SoundSettings>(sound.current);
  const [spec, setSpec] = useState<{ captions: boolean }>(loadSpec());
  const [version, setVersion] = useState('');
  useEffect(() => {
    get<{ version: string }>('/api/health')
      .then((h) => setVersion(h.version))
      .catch(() => {});
  }, []);
  const update = (n: SoundSettings) => {
    setS(n);
    sound.apply(n);
  };
  const setCaptions = (captions: boolean) => {
    const n = { ...spec, captions };
    setSpec(n);
    try {
      localStorage.setItem('sentient.spectator', JSON.stringify(n));
    } catch {
      /* ignore */
    }
  };
  return (
    <div className="popover surface" role="dialog" aria-label="Settings">
      <button className="close" onClick={onClose} aria-label="Close settings">
        ✕
      </button>
      <h2>Settings</h2>
      <h3>Sound</h3>
      <label style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
        <input type="checkbox" checked={s.enabled} onChange={(e) => update({ ...s, enabled: e.target.checked })} /> Play ambient sound (synthesised on this computer)
      </label>
      <div className="field" style={{ marginTop: 8 }}>
        <label htmlFor="snd-master">Volume</label>
        <input id="snd-master" type="range" min={0} max={1} step={0.05} value={s.master} disabled={!s.enabled} onChange={(e) => update({ ...s, master: Number(e.target.value) })} />
      </div>
      {LAYERS.map((l) => (
        <div className="field" key={l.id}>
          <label htmlFor={`snd-${l.id}`}>{l.label}</label>
          <input id={`snd-${l.id}`} type="range" min={0} max={1} step={0.05} value={s.layers[l.id]} disabled={!s.enabled} onChange={(e) => update({ ...s, layers: { ...s.layers, [l.id]: Number(e.target.value) } })} />
        </div>
      ))}
      <h3>Spectator mode</h3>
      <label style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
        <input type="checkbox" checked={spec.captions !== false} onChange={(e) => setCaptions(e.target.checked)} /> Show captions describing each scene
      </label>
      <h3>Keyboard</h3>
      <dl className="facts" style={{ fontSize: 12.5 }}>
        <dt>Space</dt><dd>Pause or resume</dd>
        <dt>1 to 6</dt><dd>Simulation speed</dd>
        <dt>V</dt><dd>Spectator mode (fullscreen, automatic camera)</dd>
        <dt>H</dt><dd>Hide the interface</dd>
        <dt>F</dt><dd>Follow the selected resident</dd>
        <dt>Arrows, + and −</dt><dd>Pan and zoom</dd>
        <dt>P</dt><dd>Show frame rate</dd>
      </dl>
      <button className="btn" style={{ marginTop: 12 }} onClick={onGuide}>
        Show the welcome guide
      </button>
      <p className="faint" style={{ fontSize: 12, marginBottom: 0 }}>
        SENTIENT {version || '…'}. Runs entirely on this computer.
      </p>
    </div>
  );
}
