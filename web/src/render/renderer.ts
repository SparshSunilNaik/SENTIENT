// The city renderer: Canvas 2D, CPU-friendly. Static art is cached; each frame
// draws visible ground chunks and depth-sorted sprites, then lighting and weather.

import { FLAG_HIDDEN, FLAG_TALKING, FLAG_TRAVEL, type BuildingInfo, type WorldStatic } from '../api';
import type { LiveFeed, Track } from '../live';
import { Ground } from './ground';
import { hash, iso, pointInPoly, unIso } from './iso';
import { buildingHull, buildingSprite, canvasSelfCheck, decorSprite, makeCanvas, personSprites, type PersonSprites, type Sprite } from './sprites';
import { WeatherFx } from './weather';

export type Quality = 'high' | 'balanced' | 'low';
export type Selection = { kind: 'citizen'; id: number } | { kind: 'building'; id: number } | null;

interface Camera {
  x: number;
  y: number;
  zoom: number;
}

export interface RenderStats {
  fps: number;
  drawMs: number;
  visible: number;
}

const QUALITY: Record<Quality, { fps: number; dpr: number; particles: boolean }> = {
  high: { fps: 30, dpr: 1.75, particles: true },
  balanced: { fps: 30, dpr: 1, particles: true },
  low: { fps: 15, dpr: 1, particles: false },
};

export class CityRenderer {
  cam: Camera = { x: 0, y: 0, zoom: 1 };
  selfCheck: { ok: boolean; detail: string } = { ok: true, detail: '' };
  quality: Quality = 'high';
  selection: Selection = null;
  hover: Selection = null;
  follow: number | null = null;
  stats: RenderStats = { fps: 0, drawMs: 0, visible: 0 };
  onSelect: (s: Selection) => void = () => {};
  onHover: (s: Selection, x: number, y: number) => void = () => {};

  private g: CanvasRenderingContext2D;
  private world!: WorldStatic;
  private ground!: Ground;
  private buildings: { b: BuildingInfo; sprite: Sprite; hull: [number, number][]; ax: number; ay: number; depth: number; box?: [number, number, number, number] }[] = [];
  private decor: { sprite: Sprite; x: number; y: number; ax: number; ay: number; depth: number; lamp: boolean; occ: [number, number, number, number] | null }[] = [];
  private people = new Map<number, PersonSprites>();
  private weather = new WeatherFx();
  private raf = 0;
  private lastDraw = 0;
  private dirty = true;
  private spriteScale = 2;
  private camTarget: Camera | null = null;
  private dragging = false;
  private dragStart: [number, number, number, number] | null = null;
  private moved = false;
  private dpr = 1;
  private cssW = 1;
  private cssH = 1;
  private keys = new Set<string>();
  private fpsAcc: number[] = [];
  private lampGlow: HTMLCanvasElement | null = null;
  private resizeObs: ResizeObserver;
  private staticCanvas: HTMLCanvasElement | null = null;
  private staticKey = '';
  private staticCam: Camera | null = null;
  private staticSize: [number, number] = [1, 1];
  staticBuilds = 0;
  private worldVersion = 0;

  constructor(
    private canvas: HTMLCanvasElement,
    private feed: LiveFeed,
  ) {
    // CPU-backed even for the visible canvas: no dependence on GPU acceleration.
    this.g = canvas.getContext('2d', { alpha: false, willReadFrequently: true })!;
    this.selfCheck = canvasSelfCheck();
    (window as any).__renderCheck = this.selfCheck;
    this.resizeObs = new ResizeObserver(() => this.resize());
    this.resizeObs.observe(canvas);
    this.bindInput();
    this.resize();
  }

  setWorld(world: WorldStatic) {
    const first = !this.world;
    this.world = world;
    const area = (world.width + world.height) * 32 * (world.width + world.height) * 16;
    this.spriteScale = area > 9_000_000 ? 1.25 : area > 4_000_000 ? 1.5 : 2;
    this.ground = new Ground(world, Math.min(this.spriteScale, 1.5));
    this.buildings = world.buildings
      .filter((b) => b.kind !== 'Park')
      .map((b) => {
        const [ax, ay] = iso(b.x, b.y);
        return { b, sprite: buildingSprite(b, this.spriteScale), hull: buildingHull(b).map(([x, y]) => [x + ax, y + ay] as [number, number]), ax, ay, depth: b.x + b.y + (b.w + b.h) / 2 };
      });
    const cache = new Map<string, Sprite>();
    this.decor = world.decor
      .filter((d) => d[2] !== 'Flowers')
      .map(([x, y, kind]) => {
        const variant = kind.startsWith('Tree') || kind === 'Bush' ? Math.floor(hash(x, y, 3) * 6) : 0;
        const key = `${kind}:${variant}`;
        let s = cache.get(key);
        if (!s) {
          s = decorSprite(kind, variant * 977 + 13, this.spriteScale);
          cache.set(key, s);
        }
        const jx = kind === 'Lamp' || kind === 'Fountain' || kind === 'Bench' ? 0 : (hash(x, y, 1) - 0.5) * 0.3;
        const jy = kind === 'Lamp' || kind === 'Fountain' || kind === 'Bench' ? 0 : (hash(x, y, 2) - 0.5) * 0.3;
        const [ax, ay] = iso(x + 0.5 + jx, y + 0.5 + jy);
        // Tight screen bounds of what can hide a resident (thin props never occlude).
        const tight: Record<string, [number, number, number, number]> = {
          TreeRound: [-16, -46, 16, 2], TreeBlossom: [-16, -46, 16, 2], TreePine: [-14, -52, 14, 2], Bush: [-10, -16, 10, 2], Fountain: [-24, -26, 24, 8],
        };
        const b = tight[kind];
        return { sprite: s, x: x + 0.5 + jx, y: y + 0.5 + jy, ax, ay, depth: x + y + 1 + jx + jy, lamp: kind === 'Lamp', occ: b ? [ax + b[0], ay + b[1], ax + b[2], ay + b[3]] : null };
      });
    this.people.clear();
    this.worldVersion++;
    if (first) this.home();
    this.dirty = true;
  }

  /** Re-render one building (e.g. a business opened or closed there). */
  refreshBuilding(b: BuildingInfo) {
    const i = this.buildings.findIndex((x) => x.b.id === b.id);
    if (i < 0) return;
    const [ax, ay] = iso(b.x, b.y);
    this.buildings[i] = { b, sprite: buildingSprite(b, this.spriteScale), hull: buildingHull(b).map(([x, y]) => [x + ax, y + ay] as [number, number]), ax, ay, depth: b.x + b.y + (b.w + b.h) / 2 };
    this.worldVersion++;
    this.dirty = true;
  }

  home() {
    const [cx, cy] = iso(this.world.width / 2, this.world.height / 2);
    const fit = Math.min(this.cssW / ((this.world.width + this.world.height) * 32), this.cssH / ((this.world.width + this.world.height) * 16 + 120));
    this.cam = { x: cx, y: cy - 30, zoom: Math.max(0.35, Math.min(1.6, fit * 1.55)) };
    this.dirty = true;
  }

  start() {
    const loop = (t: number) => {
      this.raf = requestAnimationFrame(loop);
      this.tick(t);
    };
    this.raf = requestAnimationFrame(loop);
  }

  stop() {
    cancelAnimationFrame(this.raf);
    this.resizeObs.disconnect();
  }

  markDirty() {
    this.dirty = true;
  }

  setQuality(q: Quality) {
    this.quality = q;
    this.resize();
  }

  centerOnTile(x: number, y: number, zoom?: number) {
    const [sx, sy] = iso(x, y);
    this.camTarget = { x: sx, y: sy - 10, zoom: zoom ?? Math.max(this.cam.zoom, 1.4) };
    this.dirty = true;
  }

  private resize() {
    const r = this.canvas.getBoundingClientRect();
    this.cssW = Math.max(1, r.width);
    this.cssH = Math.max(1, r.height);
    this.dpr = Math.min(window.devicePixelRatio || 1, QUALITY[this.quality].dpr);
    this.canvas.width = Math.round(this.cssW * this.dpr);
    this.canvas.height = Math.round(this.cssH * this.dpr);
    this.dirty = true;
  }

  private animating(): boolean {
    const f = this.feed.frame;
    if (this.camTarget || this.follow != null || this.keys.size) return true;
    if (!f) return false;
    if (!f.paused) return true;
    return QUALITY[this.quality].particles && this.weather.active(f.weather.kind);
  }

  private tick(t: number) {
    const q = QUALITY[this.quality];
    const minGap = 1000 / q.fps - 1;
    if (t - this.lastDraw < minGap) return;
    if (!this.dirty && !this.animating()) return;
    const dt = this.lastDraw ? (t - this.lastDraw) / 1000 : 0.016;
    this.fpsAcc.push(t);
    while (this.fpsAcc.length && t - this.fpsAcc[0] > 1000) this.fpsAcc.shift();
    this.lastDraw = t;
    const start = performance.now();
    this.updateCamera(dt);
    this.draw(t, dt);
    this.dirty = false;
    const cost = performance.now() - start;
    this.stats = { fps: this.fpsAcc.length, drawMs: this.stats.drawMs * 0.9 + cost * 0.1, visible: this.stats.visible };
  }

  private updateCamera(dt: number) {
    const pan = 520 * dt / this.cam.zoom;
    if (this.keys.has('ArrowLeft') || this.keys.has('a')) this.cam.x -= pan;
    if (this.keys.has('ArrowRight') || this.keys.has('d')) this.cam.x += pan;
    if (this.keys.has('ArrowUp') || this.keys.has('w')) this.cam.y -= pan;
    if (this.keys.has('ArrowDown') || this.keys.has('s')) this.cam.y += pan;
    if (this.follow != null) {
      const p = this.feed.position(this.follow, performance.now());
      if (p) this.camTarget = { x: iso(p[0] + 0.5, p[1] + 0.5)[0], y: iso(p[0] + 0.5, p[1] + 0.5)[1] - 10, zoom: this.camTarget?.zoom ?? this.cam.zoom };
    }
    if (this.camTarget) {
      this.hover = null; // the cursor is now over something else
      const k = 1 - Math.pow(0.002, dt);
      this.cam.x += (this.camTarget.x - this.cam.x) * k;
      this.cam.y += (this.camTarget.y - this.cam.y) * k;
      this.cam.zoom += (this.camTarget.zoom - this.cam.zoom) * k;
      if (this.follow == null && Math.abs(this.camTarget.x - this.cam.x) < 0.5 && Math.abs(this.camTarget.y - this.cam.y) < 0.5 && Math.abs(this.camTarget.zoom - this.cam.zoom) < 0.002) this.camTarget = null;
    }
  }

  private toWorld(sx: number, sy: number): [number, number] {
    return [(sx - this.cssW / 2) / this.cam.zoom + this.cam.x, (sy - this.cssH / 2) / this.cam.zoom + this.cam.y];
  }

  private personFor(id: number): PersonSprites | null {
    let p = this.people.get(id);
    if (!p) {
      const c = this.world.citizens[id];
      if (!c) return null;
      p = personSprites(c.look, this.spriteScale);
      this.people.set(id, p);
    }
    return p;
  }

  /** Where a resident is drawn (world-screen px of their feet), if visible. */
  personScreen(id: number, now: number): [number, number] | null {
    const t = this.feed.tracks.get(id);
    if (!t || t.flags & FLAG_HIDDEN) return null;
    const p = this.feed.position(id, now);
    if (!p) return null;
    const side = hash(id, 7) < 0.5 ? -1 : 1;
    const [ox, oy] = this.ground.laneOffset(p[0] + 0.5, p[1] + 0.5, side);
    const park = !(t.flags & FLAG_TRAVEL) && t.inside >= 0;
    const jx = park ? (hash(id, 1) - 0.5) * 0.6 : 0;
    const jy = park ? (hash(id, 2) - 0.5) * 0.6 : 0;
    return iso(p[0] + 0.5 + ox + jx, p[1] + 0.5 + oy + jy);
  }

  /** Lit-window level per building, quantised so the static cache only rebuilds on real changes. */
  private litLevel(b: BuildingInfo, hour: number, night: number): number {
    const f = this.feed.frame;
    const occ = f?.occ[b.id] ?? 0;
    const open = f?.open[b.id] ?? 0;
    const awake = (hour >= 17 && hour < 23.5) || (hour >= 5.5 && hour < 8.5);
    let lit: number;
    if (b.kind === 'House' || b.kind === 'Apartment') lit = occ > 0 ? (awake ? Math.min(1, 0.45 + occ * 0.2) : 0.12) : 0;
    else if (b.kind === 'TownHall') lit = 0.7;
    else lit = open ? 1 : occ > 0 ? 0.35 : 0;
    if (night <= 0.15) return 0;
    return Math.round(lit * (0.15 + night * 0.85) * 4) / 4;
  }

  private drawSprite(g: CanvasRenderingContext2D, s: Sprite, ax: number, ay: number, night: number, lit: number) {
    if (night < 0.98) g.drawImage(s.day, ax + s.ox, ay + s.oy, s.w, s.h);
    if (night > 0.02) {
      g.globalAlpha = night;
      g.drawImage(s.night, ax + s.ox, ay + s.oy, s.w, s.h);
      g.globalAlpha = 1;
    }
    if (s.lit && lit > 0.01) {
      g.globalAlpha = Math.min(1, lit);
      g.drawImage(s.lit, ax + s.ox, ay + s.oy, s.w, s.h);
      g.globalAlpha = 1;
    }
  }

  /** Render terrain, buildings, trees and lights into an oversized cache at the current zoom. */
  private buildStatic(night: number, hour: number, key: string) {
    const W = this.cssW;
    const H = this.cssH;
    const cw = Math.round(W * 1.6);
    const ch = Math.round(H * 1.6);
    if (!this.staticCanvas || this.staticCanvas.width !== Math.round(cw * this.dpr) || this.staticCanvas.height !== Math.round(ch * this.dpr)) {
      this.staticCanvas = makeCanvas(cw * this.dpr, ch * this.dpr);
    }
    const sc = this.staticCanvas;
    const g = sc.getContext('2d')!;
    const z = this.cam.zoom;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, sc.width, sc.height);
    // World transform centred on the camera, covering 1.6× the screen.
    g.setTransform(this.dpr * z, 0, 0, this.dpr * z, this.dpr * (cw / 2 - this.cam.x * z), this.dpr * (ch / 2 - this.cam.y * z));
    const vx0 = this.cam.x - cw / 2 / z;
    const vy0 = this.cam.y - ch / 2 / z;
    const vx1 = this.cam.x + cw / 2 / z;
    const vy1 = this.cam.y + ch / 2 / z;
    const visible = (x: number, y: number, w: number, h: number) => x + w >= vx0 && x <= vx1 && y + h >= vy0 && y <= vy1;
    this.drawSlab(g, night);
    for (const c of this.ground.chunks) {
      if (!visible(c.x, c.y, c.w, c.h)) continue;
      if (night < 0.98) g.drawImage(c.day, c.x, c.y, c.w, c.h);
      if (night > 0.02) {
        g.globalAlpha = night;
        g.drawImage(c.night, c.x, c.y, c.w, c.h);
        g.globalAlpha = 1;
      }
    }
    const items: { depth: number; order: number; s: Sprite; ax: number; ay: number; lit: number }[] = [];
    for (const it of this.buildings) {
      const s = it.sprite;
      if (!visible(it.ax + s.ox, it.ay + s.oy, s.w, s.h)) continue;
      items.push({ depth: it.depth, order: 1, s, ax: it.ax, ay: it.ay, lit: this.litLevel(it.b, hour, night) });
    }
    for (const d of this.decor) {
      const s = d.sprite;
      if (!visible(d.ax + s.ox, d.ay + s.oy, s.w, s.h)) continue;
      items.push({ depth: d.depth, order: 0, s, ax: d.ax, ay: d.ay, lit: night > 0.25 ? night : 0 });
    }
    items.sort((a, b) => a.depth - b.depth || a.order - b.order);
    for (const it of items) this.drawSprite(g, it.s, it.ax, it.ay, night, it.lit);
    if (night > 0.3) {
      const glow = this.glowSprite();
      g.globalCompositeOperation = 'lighter';
      g.globalAlpha = (night - 0.3) / 0.7;
      for (const d of this.decor) {
        if (!d.lamp || !visible(d.ax - 40, d.ay - 80, 80, 80)) continue;
        g.drawImage(glow, d.ax - 30, d.ay - 63, 60, 60);
      }
      g.globalAlpha = 1;
      g.globalCompositeOperation = 'source-over';
    }
    this.staticKey = key;
    this.staticCam = { ...this.cam };
    this.staticSize = [cw, ch];
    this.staticBuilds++;
  }

  private draw(now: number, dt: number) {
    const g = this.g;
    const f = this.feed.frame;
    const daylight = f ? f.daylight : 1;
    const night = Math.max(0, Math.min(1, 1 - daylight));
    const hour = f ? f.clock.minuteOfDay / 60 : 12;
    const W = this.cssW;
    const H = this.cssH;
    const z = this.cam.zoom;
    g.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    g.drawImage(this.backdrop(night > 0.5), 0, 0, W, H);
    if (!this.world) return;

    // Static layer: rebuild only when zoom, lighting or lit windows change, or the camera leaves the cached margin.
    const nightBucket = Math.round(night * 25) / 25;
    let litKey = '';
    for (const it of this.buildings) litKey += this.litLevel(it.b, hour, nightBucket) * 4;
    const key = `${z.toFixed(4)}|${nightBucket}|${litKey}|${this.worldVersion}|${this.dpr}|${W}x${H}`;
    const sc = this.staticCam;
    const drift = sc ? Math.max(Math.abs(sc.x - this.cam.x) * z, Math.abs(sc.y - this.cam.y) * z) : Infinity;
    if (!this.staticCanvas || key !== this.staticKey || drift > Math.min(W, H) * 0.28) this.buildStatic(nightBucket, hour, key);
    const [cw, ch] = this.staticSize;
    const offX = W / 2 - cw / 2 + (this.staticCam!.x - this.cam.x) * z;
    const offY = H / 2 - ch / 2 + (this.staticCam!.y - this.cam.y) * z;
    g.drawImage(this.staticCanvas!, offX, offY, cw, ch);

    g.setTransform(this.dpr * z, 0, 0, this.dpr * z, this.dpr * (W / 2 - this.cam.x * z), this.dpr * (H / 2 - this.cam.y * z));
    const [vx0, vy0] = this.toWorld(0, 0);
    const [vx1, vy1] = this.toWorld(W, H);

    // Residents, with buildings and trees in front of them redrawn clipped to the resident's box.
    let shown = 0;
    if (f) {
      const sel = this.selection?.kind === 'citizen' ? this.selection.id : -1;
      const people: { depth: number; sx: number; sy: number; id: number; t: Track; p: [number, number] }[] = [];
      for (const [id, t] of this.feed.tracks) {
        if (t.flags & FLAG_HIDDEN) continue;
        const p = this.feed.position(id, now);
        if (!p) continue;
        const at = this.personScreen(id, now);
        if (!at) continue;
        const [sx, sy] = at;
        if (sx < vx0 - 20 || sx > vx1 + 20 || sy < vy0 - 10 || sy > vy1 + 40) continue;
        people.push({ depth: p[0] + p[1] + 1.01, sx, sy, id, t, p });
      }
      people.sort((a, b) => a.depth - b.depth);
      for (const pp of people) {
        const { sx, sy, id, t, p } = pp;
        const spr = this.personFor(id);
        if (!spr) continue;
        shown++;
        const moving = Math.abs(t.x - p[0]) + Math.abs(t.y - p[1]) > 0.02 || (t.flags & FLAG_TRAVEL && !f.paused);
        const step = moving ? 1 + (Math.floor(now / 160 + id) % 2) : 0;
        g.save();
        g.translate(sx, sy);
        if (t.dir < 0) g.scale(-1, 1);
        g.drawImage(night > 0.5 ? spr.night[step] : spr.frames[step], spr.ox, spr.oy, spr.w, spr.h);
        g.restore();
        // Occlusion: anything with greater depth overlapping this resident is drawn again on top, clipped.
        const bx0 = sx - 9;
        const by0 = sy - 28;
        const bx1 = sx + 9;
        const by1 = sy + 3;
        const hit = (bb: [number, number, number, number]) => bb[0] < bx1 && bb[2] > bx0 && bb[1] < by1 && bb[3] > by0;
        let clipped = false;
        const occlude = (s: Sprite, ax: number, ay: number, lit: number) => {
          if (!clipped) {
            g.save();
            g.beginPath();
            g.rect(bx0, by0, bx1 - bx0, by1 - by0);
            g.clip();
            clipped = true;
          }
          this.drawSprite(g, s, ax, ay, nightBucket, lit);
        };
        // Far out, residents are a few pixels tall and occlusion is imperceptible; skip the work.
        if (z >= 0.6) {
          for (const it of this.buildings) {
            if (it.depth <= pp.depth) continue;
            if (!it.box) {
              const xs = it.hull.map((q) => q[0]);
              const ys = it.hull.map((q) => q[1]);
              it.box = [Math.min(...xs) - 4, Math.min(...ys) - 30, Math.max(...xs) + 4, Math.max(...ys)];
            }
            if (hit(it.box)) occlude(it.sprite, it.ax, it.ay, this.litLevel(it.b, hour, nightBucket));
          }
          for (const d of this.decor) if (d.occ && d.depth > pp.depth && hit(d.occ)) occlude(d.sprite, d.ax, d.ay, nightBucket > 0.25 ? nightBucket : 0);
        }
        if (clipped) g.restore();
        if (id === sel) {
          g.strokeStyle = '#F4B860';
          g.lineWidth = 1.5 / Math.max(0.6, z);
          g.beginPath();
          g.ellipse(sx, sy, 7, 3.5, 0, 0, Math.PI * 2);
          g.stroke();
        }
        if (t.flags & FLAG_TALKING && z > 0.55) {
          g.fillStyle = 'rgba(250,246,235,0.95)';
          g.beginPath();
          g.ellipse(sx + 7, sy - 31, 5.5, 4, 0, 0, Math.PI * 2);
          g.fill();
          g.beginPath();
          g.moveTo(sx + 4, sy - 28.5);
          g.lineTo(sx + 2.5, sy - 25.5);
          g.lineTo(sx + 6.5, sy - 28);
          g.fill();
          g.fillStyle = '#4A5068';
          for (let i = -1; i <= 1; i++) g.fillRect(sx + 7 + i * 2.2 - 0.6, sy - 31.6, 1.2, 1.2);
        }
      }
    }
    this.stats.visible = shown;

    // Selection / hover outlines for buildings
    const outline = (sel: Selection, color: string, width: number) => {
      if (sel?.kind !== 'building') return;
      const it = this.buildings.find((x) => x.b.id === sel.id);
      if (!it) {
        const b = this.world.buildings[sel.id];
        if (b?.kind === 'Park') {
          const pts = [iso(b.x, b.y), iso(b.x + b.w, b.y), iso(b.x + b.w, b.y + b.h), iso(b.x, b.y + b.h)];
          this.strokePoly(pts, color, width / z);
        }
        return;
      }
      this.strokePoly(it.hull, color, width / z);
    };
    outline(this.hover?.kind === 'building' && this.hover.id !== (this.selection as any)?.id ? this.hover : null, 'rgba(244,184,96,0.45)', 1.5);
    outline(this.selection, '#F4B860', 2);

    // Screen-space atmosphere
    g.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    const dusk = Math.max(0, 1 - Math.abs(daylight - 0.45) / 0.35) * (daylight > 0.05 && daylight < 0.95 ? 1 : 0);
    if (dusk > 0) {
      g.fillStyle = hour < 12 ? `rgba(255,190,150,${0.12 * dusk})` : `rgba(255,140,80,${0.16 * dusk})`;
      g.fillRect(0, 0, W, H);
    }
    if (f) this.weather.draw(g, W, H, f.weather.kind, f.weather.intensity, dt, night, QUALITY[this.quality].particles);
    g.drawImage(this.vignette(), 0, 0, W, H);
  }

  private backdropCache: Record<string, HTMLCanvasElement> = {};
  private backdrop(dark: boolean): HTMLCanvasElement {
    const k = `${dark}:${this.cssW}x${this.cssH}`;
    if (!this.backdropCache[k]) {
      this.backdropCache = {};
      const c = makeCanvas(Math.max(1, this.cssW / 4), Math.max(1, this.cssH / 4));
      const g = c.getContext('2d')!;
      const sky = g.createLinearGradient(0, 0, 0, c.height);
      sky.addColorStop(0, dark ? '#121A2C' : '#26324A');
      sky.addColorStop(1, dark ? '#0E1422' : '#1B2335');
      g.fillStyle = sky;
      g.fillRect(0, 0, c.width, c.height);
      this.backdropCache[k] = c;
    }
    return this.backdropCache[k];
  }

  private vignetteCache: { k: string; c: HTMLCanvasElement } | null = null;
  private vignette(): HTMLCanvasElement {
    const k = `${this.cssW}x${this.cssH}`;
    if (this.vignetteCache?.k !== k) {
      const w = Math.max(1, Math.round(this.cssW / 4));
      const h = Math.max(1, Math.round(this.cssH / 4));
      const c = makeCanvas(w, h);
      const g = c.getContext('2d')!;
      const v = g.createRadialGradient(w / 2, h / 2, Math.min(w, h) * 0.35, w / 2, h / 2, Math.max(w, h) * 0.75);
      v.addColorStop(0, 'rgba(0,0,0,0)');
      v.addColorStop(1, 'rgba(6,10,20,0.45)');
      g.fillStyle = v;
      g.fillRect(0, 0, w, h);
      this.vignetteCache = { k, c };
    }
    return this.vignetteCache.c;
  }

  private strokePoly(pts: [number, number][], color: string, width: number) {
    const g = this.g;
    g.strokeStyle = color;
    g.lineWidth = width;
    g.lineJoin = 'round';
    g.beginPath();
    pts.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
    g.closePath();
    g.stroke();
  }

  private drawSlab(g: CanvasRenderingContext2D, night: number) {
    const { width: w, height: h } = this.world;
    const Wc = iso(0, h);
    const S = iso(w, h);
    const E = iso(w, 0);
    const depth = 34;
    const left = night > 0.5 ? '#3A2E28' : '#6B4E3A';
    const right = night > 0.5 ? '#2C231F' : '#553D2E';
    g.fillStyle = left;
    g.beginPath();
    g.moveTo(Wc[0], Wc[1]);
    g.lineTo(S[0], S[1]);
    g.lineTo(S[0], S[1] + depth);
    g.lineTo(Wc[0], Wc[1] + depth);
    g.closePath();
    g.fill();
    g.fillStyle = right;
    g.beginPath();
    g.moveTo(S[0], S[1]);
    g.lineTo(E[0], E[1]);
    g.lineTo(E[0], E[1] + depth);
    g.lineTo(S[0], S[1] + depth);
    g.closePath();
    g.fill();
    // soil strata
    g.strokeStyle = 'rgba(0,0,0,0.18)';
    g.lineWidth = 2;
    for (const k of [12, 22]) {
      g.beginPath();
      g.moveTo(Wc[0], Wc[1] + k);
      g.lineTo(S[0], S[1] + k);
      g.lineTo(E[0], E[1] + k);
      g.stroke();
    }
  }

  private glowSprite(): HTMLCanvasElement {
    if (this.lampGlow) return this.lampGlow;
    const c = makeCanvas(64, 64);
    const g = c.getContext('2d')!;
    const grad = g.createRadialGradient(32, 32, 0, 32, 32, 32);
    grad.addColorStop(0, 'rgba(255,214,140,0.85)');
    grad.addColorStop(0.25, 'rgba(255,190,100,0.35)');
    grad.addColorStop(1, 'rgba(255,170,80,0)');
    g.fillStyle = grad;
    g.fillRect(0, 0, 64, 64);
    this.lampGlow = c;
    return c;
  }

  pick(sx: number, sy: number): Selection {
    if (!this.world) return null;
    const [wx, wy] = this.toWorld(sx, sy);
    const now = performance.now();
    let best: { id: number; d: number; depth: number } | null = null;
    for (const [id, t] of this.feed.tracks) {
      if (t.flags & FLAG_HIDDEN) continue;
      const at = this.personScreen(id, now);
      if (!at) continue;
      const dx = wx - at[0];
      const dy = wy - (at[1] - 11);
      const d = Math.abs(dx) / 7 + Math.abs(dy) / 14;
      if (d < 1.2) {
        const depth = at[1];
        if (!best || depth > best.depth) best = { id, d, depth };
      }
    }
    if (best) return { kind: 'citizen', id: best.id };
    const sorted = [...this.buildings].sort((a, b) => b.depth - a.depth);
    for (const it of sorted) if (pointInPoly(wx, wy, it.hull)) return { kind: 'building', id: it.b.id };
    const [tx, ty] = unIso(wx, wy);
    const park = this.world.buildings.find((b) => b.kind === 'Park' && tx >= b.x && ty >= b.y && tx < b.x + b.w && ty < b.y + b.h);
    if (park) return { kind: 'building', id: park.id };
    return null;
  }

  private bindInput() {
    const c = this.canvas;
    c.addEventListener('pointerdown', (e) => {
      c.setPointerCapture(e.pointerId);
      this.dragging = true;
      this.moved = false;
      this.dragStart = [e.clientX, e.clientY, this.cam.x, this.cam.y];
    });
    c.addEventListener('pointermove', (e) => {
      const r = c.getBoundingClientRect();
      if (this.dragging && this.dragStart) {
        const dx = e.clientX - this.dragStart[0];
        const dy = e.clientY - this.dragStart[1];
        if (Math.abs(dx) + Math.abs(dy) > 4) {
          this.moved = true;
          this.follow = null;
          this.camTarget = null;
        }
        if (this.moved) {
          this.cam.x = this.dragStart[2] - dx / this.cam.zoom;
          this.cam.y = this.dragStart[3] - dy / this.cam.zoom;
          this.dirty = true;
        }
        return;
      }
      const h = this.pick(e.clientX - r.left, e.clientY - r.top);
      if (JSON.stringify(h) !== JSON.stringify(this.hover)) {
        this.hover = h;
        this.dirty = true;
      }
      c.style.cursor = h ? 'pointer' : 'grab';
      this.onHover(h, e.clientX - r.left, e.clientY - r.top);
    });
    c.addEventListener('pointerup', (e) => {
      this.dragging = false;
      if (!this.moved) {
        const r = c.getBoundingClientRect();
        const s = this.pick(e.clientX - r.left, e.clientY - r.top);
        this.selection = s;
        this.dirty = true;
        this.onSelect(s);
      }
    });
    c.addEventListener('pointerleave', () => {
      this.hover = null;
      this.onHover(null, 0, 0);
      this.dirty = true;
    });
    c.addEventListener(
      'wheel',
      (e) => {
        e.preventDefault();
        const r = c.getBoundingClientRect();
        const mx = e.clientX - r.left;
        const my = e.clientY - r.top;
        const [wx, wy] = this.toWorld(mx, my);
        const factor = Math.exp(-e.deltaY * 0.0015);
        const zoom = Math.max(0.3, Math.min(3, this.cam.zoom * factor));
        this.cam.zoom = zoom;
        // keep the point under the cursor fixed
        this.cam.x = wx - (mx - this.cssW / 2) / zoom;
        this.cam.y = wy - (my - this.cssH / 2) / zoom;
        this.camTarget = null;
        this.dirty = true;
      },
      { passive: false },
    );
  }

  keyDown(k: string) {
    if (['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'w', 'a', 's', 'd'].includes(k)) {
      this.keys.add(k);
      this.follow = null;
      this.camTarget = null;
    }
    if (k === '+' || k === '=') this.zoomBy(1.2);
    if (k === '-' || k === '_') this.zoomBy(1 / 1.2);
  }

  keyUp(k: string) {
    this.keys.delete(k);
  }

  zoomBy(f: number) {
    this.camTarget = { x: this.cam.x, y: this.cam.y, zoom: Math.max(0.3, Math.min(3, this.cam.zoom * f)) };
  }

  buildingScreen(id: number): [number, number] | null {
    const b = this.world?.buildings[id];
    if (!b) return null;
    const [x, y] = iso(b.x + b.w / 2, b.y + b.h / 2);
    return [(x - this.cam.x) * this.cam.zoom + this.cssW / 2, (y - this.cam.y) * this.cam.zoom + this.cssH / 2];
  }
}
