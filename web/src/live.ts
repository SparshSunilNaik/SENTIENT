// Live connection to the simulation: WebSocket frames with automatic reconnection,
// plus per-citizen motion tracks the renderer interpolates between frames.

import { useSyncExternalStore } from 'react';
import type { Frame, SimEvent } from './api';

export interface Track {
  px: number;
  py: number;
  x: number;
  y: number;
  t: number;
  flags: number;
  act: number;
  mood: number;
  inside: number;
  dir: 1 | -1;
}

type Listener = () => void;

export class LiveFeed {
  frame: Frame | null = null;
  tracks = new Map<number, Track>();
  interval = 250;
  status: 'connecting' | 'live' | 'offline' = 'connecting';
  private lastArrival = 0;
  private listeners = new Set<Listener>();
  private eventListeners = new Set<(e: SimEvent) => void>();
  private ws: WebSocket | null = null;
  private retry = 500;
  private closed = false;

  connect() {
    this.closed = false;
    const proto = location.protocol === 'https:' ? 'wss' : 'ws';
    const ws = new WebSocket(`${proto}://${location.host}/ws`);
    this.ws = ws;
    ws.onopen = () => {
      this.retry = 500;
      this.status = 'live';
      this.emit();
    };
    ws.onmessage = (m) => {
      try {
        this.ingest(JSON.parse(m.data as string) as Frame, performance.now());
      } catch {
        /* ignore malformed frame */
      }
    };
    ws.onclose = () => {
      this.ws = null;
      if (this.closed) return;
      this.status = 'offline';
      this.emit();
      setTimeout(() => this.connect(), this.retry);
      this.retry = Math.min(this.retry * 2, 8000);
    };
  }

  close() {
    this.closed = true;
    this.ws?.close();
  }

  /** Apply a frame. Exposed for tests. */
  ingest(f: Frame, now: number) {
    if (this.lastArrival > 0) {
      const gap = now - this.lastArrival;
      // Expected spacing between simulation updates; smooth to avoid jitter.
      const expected = f.tps > 0 ? Math.max(1000 / f.tps, Math.min(gap, 400)) : gap;
      this.interval = this.interval * 0.7 + Math.min(Math.max(expected, 50), 1200) * 0.3;
    }
    this.lastArrival = now;
    const seen = new Set<number>();
    for (const c of f.c) {
      const [id, x, y, act, flags, mood, inside] = c;
      seen.add(id);
      const t = this.tracks.get(id);
      if (!t) {
        this.tracks.set(id, { px: x, py: y, x, y, t: now, flags, act, mood, inside, dir: 1 });
        continue;
      }
      // Resolve the current interpolated position as the new start point.
      const a = Math.min(1, (now - t.t) / this.interval);
      const cx = t.px + (t.x - t.px) * a;
      const cy = t.py + (t.y - t.py) * a;
      const jump = Math.abs(x - cx) + Math.abs(y - cy);
      const teleport = jump > 6 || ((t.flags & 2) !== 0) !== ((flags & 2) !== 0);
      t.px = teleport ? x : cx;
      t.py = teleport ? y : cy;
      if (x !== t.x || y !== t.y) {
        // Screen-space direction: moving +x or -y heads right on screen.
        const dsx = x - t.x - (y - t.y);
        if (dsx !== 0) t.dir = dsx > 0 ? 1 : -1;
      }
      t.x = x;
      t.y = y;
      t.t = now;
      t.flags = flags;
      t.act = act;
      t.mood = mood;
      t.inside = inside;
    }
    for (const id of [...this.tracks.keys()]) if (!seen.has(id)) this.tracks.delete(id);
    this.frame = f;
    for (const e of f.events ?? []) this.eventListeners.forEach((l) => l(e));
    this.emit();
  }

  position(id: number, now: number): [number, number] | null {
    const t = this.tracks.get(id);
    if (!t) return null;
    const a = Math.min(1, Math.max(0, (now - t.t) / this.interval));
    return [t.px + (t.x - t.px) * a, t.py + (t.y - t.py) * a];
  }

  subscribe = (l: Listener) => {
    this.listeners.add(l);
    return () => {
      this.listeners.delete(l);
    };
  };

  onEvent(l: (e: SimEvent) => void) {
    this.eventListeners.add(l);
    return () => {
      this.eventListeners.delete(l);
    };
  }

  private emit() {
    this.listeners.forEach((l) => l());
  }
}

export const live = new LiveFeed();

export function useFrame(): Frame | null {
  return useSyncExternalStore(live.subscribe, () => live.frame);
}

export function useLiveStatus() {
  return useSyncExternalStore(live.subscribe, () => live.status);
}
