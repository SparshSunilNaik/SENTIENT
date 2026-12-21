// Optional ambient soundscape, synthesised with Web Audio (no audio files, no streaming).
// Off by default. Layers follow the simulation: rain and wind with the weather, birds by day,
// crickets on warm nights, a street murmur that grows with activity, a soft chime for big news.

export type Layer = 'rain' | 'wind' | 'street' | 'birds' | 'night' | 'chime';
export const LAYERS: { id: Layer; label: string }[] = [
  { id: 'rain', label: 'Rain' },
  { id: 'wind', label: 'Wind' },
  { id: 'street', label: 'Street murmur' },
  { id: 'birds', label: 'Birdsong' },
  { id: 'night', label: 'Night insects' },
  { id: 'chime', label: 'News chime' },
];

export interface SoundSettings {
  enabled: boolean;
  master: number;
  layers: Record<Layer, number>;
}

const DEFAULTS: SoundSettings = { enabled: false, master: 0.5, layers: { rain: 0.8, wind: 0.5, street: 0.45, birds: 0.6, night: 0.5, chime: 0.5 } };

export function loadSound(): SoundSettings {
  try {
    const s = JSON.parse(localStorage.getItem('sentient.sound') ?? 'null');
    if (s && typeof s === 'object') return { ...DEFAULTS, ...s, layers: { ...DEFAULTS.layers, ...(s.layers ?? {}) } };
  } catch {
    /* ignore */
  }
  return { ...DEFAULTS, layers: { ...DEFAULTS.layers } };
}

export function saveSound(s: SoundSettings) {
  try {
    localStorage.setItem('sentient.sound', JSON.stringify(s));
  } catch {
    /* ignore */
  }
}

export interface Ambience {
  daylight: number;
  weather: string;
  intensity: number;
  season: string;
  activity: number; // 0..1, people out and about
  paused: boolean;
}

class SoundEngine {
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
  private gains: Partial<Record<Layer, GainNode>> = {};
  private targets: Partial<Record<Layer, number>> = {};
  private settings = loadSound();
  private amb: Ambience = { daylight: 1, weather: 'Clear', intensity: 0, season: 'Spring', activity: 0.3, paused: false };

  get current() {
    return this.settings;
  }

  apply(s: SoundSettings) {
    this.settings = s;
    saveSound(s);
    if (s.enabled) this.ensure();
    if (this.master && this.ctx) this.master.gain.setTargetAtTime(s.enabled ? s.master : 0, this.ctx.currentTime, 0.3);
    this.refresh();
    if (!s.enabled && this.ctx) this.ctx.suspend().catch(() => {});
    if (s.enabled && this.ctx?.state === 'suspended') this.ctx.resume().catch(() => {});
  }

  private noise(): AudioBuffer {
    const ctx = this.ctx!;
    const buf = ctx.createBuffer(1, ctx.sampleRate * 2, ctx.sampleRate);
    const d = buf.getChannelData(0);
    let b = 0;
    for (let i = 0; i < d.length; i++) {
      // Gently coloured noise (a touch of brown for warmth).
      const white = Math.random() * 2 - 1;
      b = (b + 0.02 * white) / 1.02;
      d[i] = white * 0.6 + b * 3;
    }
    return buf;
  }

  private loop(buf: AudioBuffer, chain: AudioNode[], layer: Layer) {
    const ctx = this.ctx!;
    const src = ctx.createBufferSource();
    src.buffer = buf;
    src.loop = true;
    const g = ctx.createGain();
    g.gain.value = 0;
    let node: AudioNode = src;
    for (const n of chain) {
      node.connect(n);
      node = n;
    }
    node.connect(g);
    g.connect(this.master!);
    src.start();
    this.gains[layer] = g;
  }

  private ensure() {
    if (this.ctx) return;
    const AC = window.AudioContext ?? (window as any).webkitAudioContext;
    if (!AC) return;
    const ctx = new AC();
    this.ctx = ctx;
    this.master = ctx.createGain();
    this.master.gain.value = 0;
    this.master.connect(ctx.destination);
    const buf = this.noise();
    const filt = (type: BiquadFilterType, f: number, q = 0.7) => {
      const n = ctx.createBiquadFilter();
      n.type = type;
      n.frequency.value = f;
      n.Q.value = q;
      return n;
    };
    this.loop(buf, [filt('highpass', 500), filt('lowpass', 6000)], 'rain');
    const windLp = filt('lowpass', 380, 1.2);
    const lfo = ctx.createOscillator();
    lfo.frequency.value = 0.07;
    const lfoGain = ctx.createGain();
    lfoGain.gain.value = 180;
    lfo.connect(lfoGain).connect(windLp.frequency);
    lfo.start();
    this.loop(buf, [windLp], 'wind');
    this.loop(buf, [filt('bandpass', 520, 0.9), filt('lowpass', 1400)], 'street');
    // Night insects: a high tone pulsed by a slow oscillator.
    const cr = ctx.createOscillator();
    cr.frequency.value = 4400;
    const crAm = ctx.createGain();
    crAm.gain.value = 0;
    const pulse = ctx.createOscillator();
    pulse.type = 'square';
    pulse.frequency.value = 9;
    const pulseDepth = ctx.createGain();
    pulseDepth.gain.value = 0.5;
    pulse.connect(pulseDepth).connect(crAm.gain);
    const crG = ctx.createGain();
    crG.gain.value = 0;
    cr.connect(crAm).connect(crG).connect(this.master);
    cr.start();
    pulse.start();
    this.gains.night = crG;
    this.scheduleBirds();
  }

  private scheduleBirds() {
    const tick = () => {
      window.setTimeout(tick, 700 + Math.random() * 3200);
      const vol = this.targets.birds ?? 0;
      if (!this.ctx || vol < 0.01 || this.ctx.state !== 'running') return;
      const ctx = this.ctx;
      const t0 = ctx.currentTime;
      const notes = 2 + Math.floor(Math.random() * 3);
      const base = 2200 + Math.random() * 1800;
      for (let i = 0; i < notes; i++) {
        const o = ctx.createOscillator();
        const g = ctx.createGain();
        const t = t0 + i * (0.09 + Math.random() * 0.05);
        o.frequency.setValueAtTime(base, t);
        o.frequency.exponentialRampToValueAtTime(base * (1.25 + Math.random() * 0.4), t + 0.07);
        g.gain.setValueAtTime(0, t);
        g.gain.linearRampToValueAtTime(0.05 * vol, t + 0.01);
        g.gain.exponentialRampToValueAtTime(0.0001, t + 0.09);
        o.connect(g).connect(this.master!);
        o.start(t);
        o.stop(t + 0.1);
      }
    };
    tick();
  }

  /** Update the soundscape from the simulation (call a few times per second). */
  update(a: Ambience) {
    this.amb = a;
    this.refresh();
  }

  private refresh() {
    const s = this.settings;
    const a = this.amb;
    const wet = a.weather === 'Rain' || a.weather === 'Storm';
    const warm = a.season === 'Summer' || a.season === 'Spring';
    const on = s.enabled && !a.paused;
    const t: Record<Layer, number> = {
      rain: on && wet ? (a.weather === 'Storm' ? 0.55 : 0.35) * (0.6 + a.intensity * 0.4) : 0,
      wind: on ? (a.weather === 'Storm' ? 0.35 : a.weather === 'Snow' || a.weather === 'Fog' ? 0.16 : 0.07) : 0,
      street: on ? 0.05 + a.activity * 0.18 * (0.4 + a.daylight * 0.6) : 0,
      birds: on && !wet && a.daylight > 0.3 && a.season !== 'Winter' ? 1 : 0,
      night: on && warm && a.daylight < 0.15 && !wet ? 0.025 : 0,
      chime: 0,
    };
    for (const l of LAYERS) {
      const v = t[l.id] * s.layers[l.id];
      this.targets[l.id] = v;
      const g = this.gains[l.id];
      if (g && this.ctx) g.gain.setTargetAtTime(v, this.ctx.currentTime, 1.2);
    }
  }

  /** A soft two-note bell for important news. */
  chime() {
    const s = this.settings;
    if (!s.enabled || !this.ctx || this.ctx.state !== 'running' || s.layers.chime <= 0) return;
    const ctx = this.ctx;
    const t = ctx.currentTime;
    for (const [f, d] of [[880, 0], [1320, 0.12]] as const) {
      const o = ctx.createOscillator();
      const g = ctx.createGain();
      o.frequency.value = f;
      g.gain.setValueAtTime(0, t + d);
      g.gain.linearRampToValueAtTime(0.06 * s.layers.chime, t + d + 0.02);
      g.gain.exponentialRampToValueAtTime(0.0001, t + d + 1.1);
      o.connect(g).connect(this.master!);
      o.start(t + d);
      o.stop(t + d + 1.2);
    }
  }
}

export const sound = new SoundEngine();
