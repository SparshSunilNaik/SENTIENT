// Procedural isometric artwork: buildings, trees, street furniture and residents.
// Everything is drawn from code (no external assets) and cached as day / night /
// lit-window layers so lighting can blend cheaply every frame.

import type { BuildingInfo, Look } from '../api';
import { BOTTOMS, BRICK, HAIR, PLASTER, ROOFS, SKIN, TOPS, mix, shade, toHex } from './color';
import { FLOOR, HALF_H, HALF_W, hash, iso } from './iso';

export interface Sprite {
  day: HTMLCanvasElement;
  night: HTMLCanvasElement;
  lit: HTMLCanvasElement | null;
  /** Offset of the canvas's top-left corner from the anchor point, in world px. */
  ox: number;
  oy: number;
  w: number;
  h: number;
}

const NIGHT_TINT = 'rgba(14,22,48,0.62)';

/**
 * Create an offscreen canvas backed by CPU memory. `willReadFrequently` tells the browser
 * not to place it on the GPU, so the city renders identically on machines whose graphics
 * acceleration is missing or broken (the target laptop's discrete GPU is unreliable).
 */
export function makeCanvas(w: number, h: number): HTMLCanvasElement {
  const c = document.createElement('canvas');
  c.width = Math.max(1, Math.ceil(w));
  c.height = Math.max(1, Math.ceil(h));
  c.getContext('2d', { willReadFrequently: true });
  return c;
}

/** Draw a known shape into a software canvas and verify the pixels actually landed. */
export function canvasSelfCheck(): { ok: boolean; detail: string } {
  try {
    const a = makeCanvas(8, 8);
    const g = a.getContext('2d')!;
    g.fillStyle = '#ff8800';
    g.fillRect(0, 0, 8, 8);
    const b = makeCanvas(8, 8);
    const h = b.getContext('2d')!;
    h.drawImage(a, 0, 0);
    const d = h.getImageData(4, 4, 1, 1).data;
    const ok = d[3] === 255 && d[0] > 200;
    return { ok, detail: ok ? 'software canvas OK' : `unexpected pixel ${Array.from(d).join(',')}` };
  } catch (e) {
    return { ok: false, detail: String(e) };
  }
}

function nightOf(day: HTMLCanvasElement, tint = NIGHT_TINT): HTMLCanvasElement {
  const n = makeCanvas(day.width, day.height);
  const g = n.getContext('2d')!;
  g.drawImage(day, 0, 0);
  g.globalCompositeOperation = 'source-atop';
  g.fillStyle = tint;
  g.fillRect(0, 0, n.width, n.height);
  return n;
}

type Pt = [number, number];

class Painter {
  lights: Pt[][] = [];
  constructor(
    public g: CanvasRenderingContext2D,
    public w: number,
    public h: number,
  ) {}
  /** Local point: tile offset (tx, ty) from the building's north corner, height z. */
  P(tx: number, ty: number, z: number): Pt {
    const [sx, sy] = iso(tx, ty);
    return [sx, sy - z];
  }
  poly(pts: Pt[], fill: string, stroke?: string, lw = 1) {
    const g = this.g;
    g.beginPath();
    g.moveTo(pts[0][0], pts[0][1]);
    for (let i = 1; i < pts.length; i++) g.lineTo(pts[i][0], pts[i][1]);
    g.closePath();
    g.fillStyle = fill;
    g.fill();
    if (stroke) {
      g.strokeStyle = stroke;
      g.lineWidth = lw;
      g.stroke();
    }
  }
  /** Point on the south (left, visible) face: u along x (0..w), v height. */
  L(u: number, v: number): Pt {
    return this.P(u, this.h, v);
  }
  /** Point on the east (right, visible) face: u from the south corner (0..h), v height. */
  R(u: number, v: number): Pt {
    return this.P(this.w, this.h - u, v);
  }
  quadL(u0: number, v0: number, u1: number, v1: number, fill: string, stroke?: string) {
    this.poly([this.L(u0, v0), this.L(u1, v0), this.L(u1, v1), this.L(u0, v1)], fill, stroke);
  }
  quadR(u0: number, v0: number, u1: number, v1: number, fill: string, stroke?: string) {
    this.poly([this.R(u0, v0), this.R(u1, v0), this.R(u1, v1), this.R(u0, v1)], fill, stroke);
  }
  windowL(u0: number, v0: number, u1: number, v1: number, glass: string, frame: string, light = true) {
    this.quadL(u0, v0, u1, v1, frame);
    const pad = 0.025;
    const pts: Pt[] = [this.L(u0 + pad, v0 + 1), this.L(u1 - pad, v0 + 1), this.L(u1 - pad, v1 - 1), this.L(u0 + pad, v1 - 1)];
    this.poly(pts, glass);
    // glint
    this.poly([this.L(u0 + pad, v1 - 1), this.L(u0 + (u1 - u0) * 0.45, v1 - 1), this.L(u0 + pad, v0 + (v1 - v0) * 0.4)], 'rgba(255,255,255,0.28)');
    if (light) this.lights.push(pts);
  }
  windowR(u0: number, v0: number, u1: number, v1: number, glass: string, frame: string, light = true) {
    this.quadR(u0, v0, u1, v1, frame);
    const pad = 0.025;
    const pts: Pt[] = [this.R(u0 + pad, v0 + 1), this.R(u1 - pad, v0 + 1), this.R(u1 - pad, v1 - 1), this.R(u0 + pad, v1 - 1)];
    this.poly(pts, glass);
    this.poly([this.R(u0 + pad, v1 - 1), this.R(u0 + (u1 - u0) * 0.45, v1 - 1), this.R(u0 + pad, v0 + (v1 - v0) * 0.4)], 'rgba(255,255,255,0.2)');
    if (light) this.lights.push(pts);
  }
  /** Text painted flat onto a face (sheared to the wall's direction). */
  textOn(face: 'L' | 'R', u: number, v: number, text: string, color: string, size: number) {
    const g = this.g;
    const [x, y] = face === 'L' ? this.L(u, v) : this.R(u, v);
    g.save();
    g.translate(x, y);
    g.transform(1, face === 'L' ? 0.5 : -0.5, 0, 1, 0, 0);
    g.font = `700 ${size}px "Bricolage Grotesque Variable", system-ui, sans-serif`;
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    g.fillStyle = color;
    g.fillText(text, 0, 0);
    g.restore();
  }
}

const SIGN: Record<string, string> = {
  Grocery: 'MARKET',
  Cafe: 'CAFÉ',
  Restaurant: 'DINER',
  Bar: 'TAVERN',
  Bakery: 'BAKERY',
  Bookstore: 'BOOKS',
  Workshop: 'WORKS',
  Vacant: 'TO LET',
};

interface Style {
  wall: string;
  roof: string;
  trim: string;
  roofType: 'gable' | 'flat' | 'saw' | 'civic' | 'hip';
  awning?: [string, string];
  sign?: string;
  glass: string;
}

function styleFor(b: BuildingInfo): Style {
  const r = (k: number) => hash(b.style, k);
  const pick = <T,>(arr: T[], k: number) => arr[Math.floor(r(k) * arr.length) % arr.length];
  const glass = '#8FB3C9';
  switch (b.kind) {
    case 'House':
      return { wall: pick(PLASTER, 1), roof: pick(ROOFS, 2), trim: '#F6F1E6', roofType: r(5) < 0.35 ? 'hip' : 'gable', glass };
    case 'School':
      return { wall: '#B9654A', roof: '#3F6E6A', trim: '#F3E9D2', roofType: 'flat', glass, sign: 'SCHOOL', awning: undefined };
    case 'Construction':
      return { wall: '#C9B79A', roof: '#8A7B66', trim: '#E8DCC6', roofType: 'flat', glass: '#5D6670' };
    case 'Apartment':
      return { wall: r(3) < 0.5 ? pick(BRICK, 1) : pick(PLASTER, 1), roof: '#6B6F78', trim: '#EFE8DA', roofType: 'flat', glass };
    case 'Office':
      return { wall: pick(['#8EA3B8', '#9AA7A6', '#7F93AE', '#A9B2BD'], 1), roof: '#5B6372', trim: '#D8DEE6', roofType: 'flat', glass: '#6E93B5' };
    case 'Workshop':
      return { wall: pick(BRICK, 1), roof: '#5E6670', trim: '#D9CBB2', roofType: 'saw', glass, sign: SIGN.Workshop };
    case 'Grocery':
      return { wall: pick(['#E6DCC2', '#D7E2CB', '#EFD8B0'], 1), roof: '#6B5A4D', trim: '#F7F2E6', roofType: 'flat', awning: ['#3E8A57', '#F3EFE4'], sign: SIGN.Grocery, glass };
    case 'Cafe':
      return { wall: pick(['#F0C9B8', '#CFE0D8', '#F3E1B5', '#D8CBE6'], 1), roof: pick(ROOFS, 2), trim: '#FFF8EC', roofType: 'gable', awning: ['#C8473D', '#F7EFE2'], sign: SIGN.Cafe, glass };
    case 'Restaurant':
      return { wall: pick(['#3F5E4A', '#7A3B33', '#46536B'], 1), roof: '#3B3530', trim: '#E8D8B8', roofType: 'flat', awning: ['#7C2D3A', '#E8D8B8'], sign: SIGN.Restaurant, glass };
    case 'Bar':
      return { wall: pick(['#5A3D2E', '#4B3B35', '#6A4632'], 1), roof: '#2F2B2A', trim: '#D9A85C', roofType: 'gable', awning: ['#2E4A3E', '#D9A85C'], sign: SIGN.Bar, glass: '#7A8E9E' };
    case 'Bakery':
      return { wall: '#F2DDA4', roof: '#9C5B3C', trim: '#FFF7E4', roofType: 'gable', awning: ['#8A5A3C', '#FBF1DC'], sign: SIGN.Bakery, glass };
    case 'Bookstore':
      return { wall: pick(['#2F5D5A', '#3A4F73', '#5B3E5E'], 1), roof: '#3A3A44', trim: '#E9D9B0', roofType: 'flat', awning: ['#E9D9B0', '#2F5D5A'], sign: SIGN.Bookstore, glass };
    case 'TownHall':
      return { wall: '#E4DCCB', roof: '#4E7F7A', trim: '#F7F3EA', roofType: 'civic', glass };
    default:
      return { wall: '#B9B4AA', roof: '#55585E', trim: '#D8D2C6', roofType: 'flat', sign: SIGN.Vacant, glass: '#5D6670' };
  }
}

function heightOf(b: BuildingInfo): number {
  return Math.max(1, b.floors) * FLOOR + 6;
}

/** Paint a building. Returns the list of window polygons that can light up. */
function paintConstruction(p: Painter, b: BuildingInfo) {
  const { w, h } = p;
  const g = p.g;
  const outline = 'rgba(24,20,30,0.35)';
  const r = (k: number) => hash(b.style, k);
  // Dug-over ground and a site fence.
  p.poly([p.P(-0.1, -0.1, 0), p.P(w + 0.1, -0.1, 0), p.P(w + 0.1, h + 0.1, 0), p.P(-0.1, h + 0.1, 0)], '#8C7556', outline);
  for (let i = 0; i < 18; i++) {
    const [x, y] = p.P(r(i) * w, r(i + 40) * h, 0);
    g.fillStyle = i % 2 ? '#7A6448' : '#A38B68';
    g.fillRect(x - 2, y - 1, 4, 2);
  }
  // Half-built walls rising.
  const H = FLOOR * 1.4 + 6;
  p.poly([p.P(0.2, h - 0.2, 0), p.P(w - 0.2, h - 0.2, 0), p.P(w - 0.2, h - 0.2, H), p.P(0.2, h - 0.2, H)], '#C9B79A', outline);
  p.poly([p.P(w - 0.2, h - 0.2, 0), p.P(w - 0.2, 0.2, 0), p.P(w - 0.2, 0.2, H * 0.7), p.P(w - 0.2, h - 0.2, H)], '#A89778', outline);
  for (let u = 0.5; u < w - 0.3; u += 0.6) p.poly([p.P(u, h - 0.2, 8), p.P(u + 0.25, h - 0.2, 8), p.P(u + 0.25, h - 0.2, 18), p.P(u, h - 0.2, 18)], '#3E4652');
  // Scaffolding
  g.strokeStyle = '#6F7A86';
  g.lineWidth = 1;
  for (let u = 0; u <= w; u += w / 3) {
    const [x0, y0] = p.P(u, h + 0.25, 0);
    const [, y1] = p.P(u, h + 0.25, H + 16);
    g.beginPath();
    g.moveTo(x0, y0);
    g.lineTo(x0, y1);
    g.stroke();
  }
  for (const z of [10, 22, H + 8]) {
    const [ax, ay] = p.P(0, h + 0.25, z);
    const [bx, by] = p.P(w, h + 0.25, z);
    g.strokeStyle = '#D9A441';
    g.beginPath();
    g.moveTo(ax, ay);
    g.lineTo(bx, by);
    g.stroke();
  }
  // Crane
  const [cx, cy] = p.P(w * 0.25, h * 0.3, 0);
  g.strokeStyle = '#E0A33A';
  g.lineWidth = 2;
  g.beginPath();
  g.moveTo(cx, cy);
  g.lineTo(cx, cy - 95);
  g.lineTo(cx + 62, cy - 95);
  g.moveTo(cx, cy - 95);
  g.lineTo(cx - 18, cy - 95);
  g.stroke();
  g.lineWidth = 0.8;
  g.beginPath();
  g.moveTo(cx, cy - 108);
  g.lineTo(cx + 62, cy - 95);
  g.moveTo(cx, cy - 108);
  g.lineTo(cx - 18, cy - 95);
  g.moveTo(cx + 44, cy - 95);
  g.lineTo(cx + 44, cy - 48);
  g.stroke();
  g.fillStyle = '#6F7A86';
  g.fillRect(cx - 22, cy - 98, 8, 7);
  g.fillStyle = '#B9A27E';
  g.fillRect(cx + 38, cy - 48, 12, 6);
  // Fence along the front
  for (let u = 0; u < w; u += 0.25) p.quadL(u, 0, u + 0.18, 7, u % 0.5 < 0.25 ? '#D94B3B' : '#F3EFE4');
}

function paintBuilding(p: Painter, b: BuildingInfo, s: Style) {
  const { w, h } = p;
  const H = heightOf(b);
  const g = p.g;
  const outline = 'rgba(24,20,30,0.35)';
  if (b.kind === 'Construction') {
    paintConstruction(p, b);
    return;
  }
  // Ground shadow (towards the bottom-right, sun from the upper left).
  g.fillStyle = 'rgba(20,24,30,0.22)';
  p.poly([p.P(w, 0, 0), p.P(w + 0.6, 0.3, 0), p.P(w + 0.6, h + 0.6, 0), p.P(0.3, h + 0.6, 0), p.P(0, h, 0), p.P(w, h, 0)], 'rgba(20,24,30,0.2)');
  // Walls
  const left = shade(s.wall, -0.04);
  const right = shade(s.wall, -0.22);
  p.poly([p.P(0, h, 0), p.P(w, h, 0), p.P(w, h, H), p.P(0, h, H)], left, outline);
  p.poly([p.P(w, h, 0), p.P(w, 0, 0), p.P(w, 0, H), p.P(w, h, H)], right, outline);
  // Brick texture
  if (BRICK.includes(s.wall)) {
    g.save();
    g.globalAlpha = 0.18;
    for (let v = 8; v < H; v += 4) {
      for (let u = (v / 4) % 2 ? 0.05 : 0.15; u < w; u += 0.2) p.quadL(u, v, u + 0.01, v + 3, '#3a1f16');
      for (let u = (v / 4) % 2 ? 0.05 : 0.15; u < h; u += 0.2) p.quadR(u, v, u + 0.01, v + 3, '#3a1f16');
    }
    g.restore();
  }
  // Plinth & trims
  p.quadL(0, 0, w, 5, shade(s.wall, -0.35));
  p.quadR(0, 0, h, 5, shade(s.wall, -0.45));
  p.quadL(0, 5, 0.06, H, s.trim);
  p.quadR(h - 0.06, 5, h, H, shade(s.trim, -0.2));
  for (let f = 1; f < b.floors; f++) {
    p.quadL(0, 6 + f * FLOOR - 1, w, 6 + f * FLOOR + 0.5, shade(s.wall, -0.12));
    p.quadR(0, 6 + f * FLOOR - 1, h, 6 + f * FLOOR + 0.5, shade(s.wall, -0.3));
  }

  const commercial = !!s.awning || b.kind === 'Vacant' || b.kind === 'Workshop';
  const doorFace: 'L' | 'R' | null = b.facing === 'South' ? 'L' : b.facing === 'East' ? 'R' : null;
  const doorU = doorFace === 'L' ? b.door[0] - b.x + 0.5 : doorFace === 'R' ? b.y + b.h - (b.door[1] + 0.5) : -1;
  const frame = s.trim;
  const glass = s.glass;
  const boarded = b.kind === 'Vacant';

  const faceLen = { L: w, R: h };
  for (const face of ['L', 'R'] as const) {
    const len = faceLen[face];
    const win = face === 'L' ? p.windowL.bind(p) : p.windowR.bind(p);
    const quad = face === 'L' ? p.quadL.bind(p) : p.quadR.bind(p);
    const glassFace = face === 'L' ? glass : shade(glass, -0.15);
    for (let f = 0; f < b.floors; f++) {
      const base = 6 + f * FLOOR;
      if (f === 0 && commercial && face === doorFace) {
        // Shopfront: wide display windows around the door.
        const du = doorU;
        if (du - 0.25 > 0.18) win(0.15, base + 2, du - 0.25, base + 14, boarded ? '#6B5844' : glassFace, frame);
        if (du + 0.25 < len - 0.18) win(du + 0.25, base + 2, len - 0.15, base + 14, boarded ? '#6B5844' : glassFace, frame);
        continue;
      }
      if (b.kind === 'Office') {
        // Ribbon glazing
        win(0.1, base + 4, len - 0.1, base + 15, glassFace, shade(s.wall, -0.3));
        for (let u = 0.35; u < len - 0.1; u += 0.35) quad(u - 0.015, base + 4, u + 0.015, base + 15, shade(s.wall, -0.35));
        continue;
      }
      if (b.kind === 'Workshop' && f === 0) {
        win(0.2, base + 6, len - 0.2, base + 13, glassFace, frame);
        continue;
      }
      const n = Math.max(1, Math.round(len * (b.kind === 'Apartment' ? 2 : 1.5)));
      for (let i = 0; i < n; i++) {
        const c = ((i + 0.5) * len) / n;
        if (f === 0 && face === doorFace && Math.abs(c - doorU) < 0.35) continue;
        const ww = b.kind === 'TownHall' ? 0.12 : 0.15;
        if (boarded) {
          quad(c - ww, base + 4, c + ww, base + 14, '#7A6650');
          quad(c - ww, base + 8, c + ww, base + 9.5, '#5B4A3A');
          continue;
        }
        win(c - ww, base + 4, c + ww, base + 15, glassFace, frame);
        if (b.kind === 'House' && hash(b.style, i, f) < 0.7) {
          // shutters
          const sh = shade(s.roof, 0.1);
          quad(c - ww - 0.06, base + 4, c - ww, base + 15, sh);
          quad(c + ww, base + 4, c + ww + 0.06, base + 15, sh);
        }
        if ((b.kind === 'Apartment' || b.kind === 'House') && hash(b.style, i + 9, f) < 0.4) {
          // flower box
          quad(c - ww, base + 2.5, c + ww, base + 4.2, '#6B4A33');
          for (let k = 0; k < 3; k++) quad(c - ww + 0.03 + k * 0.09, base + 4, c - ww + 0.07 + k * 0.09, base + 5.5, ['#E46A7E', '#F2C14E', '#C77DDB'][k]);
        }
      }
      if (b.kind === 'Apartment' && f > 0 && face === 'L') {
        // balconies
        for (let i = 0; i < len; i += 1) {
          const c = i + 0.5;
          p.poly([p.L(c - 0.3, base + 1), p.L(c + 0.3, base + 1), p.P(c + 0.3 + 0.0, h + 0.18, base + 1), p.P(c - 0.3, h + 0.18, base + 1)], shade(s.trim, -0.15));
          p.poly([p.P(c - 0.3, h + 0.18, base + 1), p.P(c + 0.3, h + 0.18, base + 1), p.P(c + 0.3, h + 0.18, base + 5), p.P(c - 0.3, h + 0.18, base + 5)], 'rgba(40,40,50,0.55)');
        }
      }
    }
  }
  // Door
  if (doorFace) {
    const quad = doorFace === 'L' ? p.quadL.bind(p) : p.quadR.bind(p);
    const doorCol = b.kind === 'TownHall' ? '#5A4636' : shade(s.roof, -0.1);
    quad(doorU - 0.14, 5, doorU + 0.14, 16, frame);
    quad(doorU - 0.11, 5, doorU + 0.11, 15, doorCol);
    quad(doorU + 0.05, 9.5, doorU + 0.08, 10.5, '#E8C46A');
    if (b.kind === 'Workshop') {
      quad(doorU - 0.4, 5, doorU + 0.4, 17, '#59606B');
      for (let v = 7; v < 17; v += 2.5) quad(doorU - 0.4, v, doorU + 0.4, v + 0.6, '#454B55');
    }
  }
  // Awning
  if (s.awning && doorFace) {
    const len = faceLen[doorFace];
    const v = 6 + 15;
    const stripes = Math.round(len * 6);
    for (let i = 0; i < stripes; i++) {
      const u0 = (i / stripes) * len;
      const u1 = ((i + 1) / stripes) * len;
      const col = i % 2 ? s.awning[1] : s.awning[0];
      if (doorFace === 'L') p.poly([p.L(u0, v), p.L(u1, v), p.P(u1, h + 0.45, v - 6), p.P(u0, h + 0.45, v - 6)], col, 'rgba(0,0,0,0.12)');
      else p.poly([p.R(u0, v), p.R(u1, v), p.P(w + 0.45, h - u1, v - 6), p.P(w + 0.45, h - u0, v - 6)], shade(col, -0.12), 'rgba(0,0,0,0.12)');
    }
  }
  // Painted sign on the shopfront
  if (s.sign && doorFace) {
    const len = faceLen[doorFace];
    const quad = doorFace === 'L' ? p.quadL.bind(p) : p.quadR.bind(p);
    const v0 = b.floors > 1 ? 6 + FLOOR + 2 : 6 + 15.5;
    const v1 = v0 + 7;
    const signW = Math.min(len - 0.3, 0.25 + s.sign.length * 0.11);
    const c = len / 2;
    quad(c - signW / 2, b.floors > 1 ? v0 : H - 8, c + signW / 2, b.floors > 1 ? v1 : H - 1, shade(s.awning?.[0] ?? '#3E4A61', -0.2));
    p.textOn(doorFace, c, (b.floors > 1 ? (v0 + v1) / 2 : H - 4.5), s.sign, '#FFF4D6', 6);
  }

  // Roof
  roof(p, b, s, H, outline);

  if (b.kind === 'School') {
    // Bell tower and flag
    const tx = w * 0.5 - 0.3;
    const ty = h * 0.5 - 0.3;
    const T = H + 26;
    p.poly([p.P(tx, ty + 0.6, H), p.P(tx + 0.6, ty + 0.6, H), p.P(tx + 0.6, ty + 0.6, T), p.P(tx, ty + 0.6, T)], '#C47A5A', outline);
    p.poly([p.P(tx + 0.6, ty + 0.6, H), p.P(tx + 0.6, ty, H), p.P(tx + 0.6, ty, T), p.P(tx + 0.6, ty + 0.6, T)], '#9A5A45', outline);
    p.poly([p.P(tx - 0.08, ty + 0.68, T), p.P(tx + 0.68, ty + 0.68, T), p.P(tx + 0.3, ty + 0.3, T + 16)], '#3F6E6A', outline);
    const [bx, by] = p.P(tx + 0.3, ty + 0.6, T - 8);
    g.fillStyle = '#E8C46A';
    g.beginPath();
    g.arc(bx, by, 2.6, 0, Math.PI * 2);
    g.fill();
    const [fx, fy] = p.P(w - 0.3, h * 0.2, H);
    g.strokeStyle = '#3E4652';
    g.beginPath();
    g.moveTo(fx, fy);
    g.lineTo(fx, fy - 30);
    g.stroke();
    g.fillStyle = '#F4B860';
    g.fillRect(fx, fy - 30, 11, 7);
  }

  // Outdoor details
  if (b.kind === 'Cafe' && doorFace === 'L') {
    for (const u of [0.35, w - 0.35]) {
      const [x, y] = p.P(u, h + 0.55, 0);
      g.fillStyle = 'rgba(0,0,0,0.18)';
      g.beginPath();
      g.ellipse(x, y + 1, 5, 2.5, 0, 0, Math.PI * 2);
      g.fill();
      g.fillStyle = '#F7EFE2';
      g.beginPath();
      g.ellipse(x, y - 5, 4, 2, 0, 0, Math.PI * 2);
      g.fill();
      g.fillStyle = '#6B5B50';
      g.fillRect(x - 0.5, y - 5, 1, 5);
    }
  }
  if (b.kind === 'Grocery' && doorFace) {
    const quad = doorFace === 'L' ? p.quadL.bind(p) : p.quadR.bind(p);
    const len = faceLen[doorFace];
    const cols = ['#D94B3B', '#F2B33D', '#7FB04A', '#E9853A'];
    for (let i = 0; i < 4; i++) {
      const u = 0.2 + (i * (len - 0.4)) / 4;
      quad(u, 0, u + 0.18, 4, '#8A6A48');
      quad(u + 0.02, 3.5, u + 0.16, 5.5, cols[i]);
    }
  }
}

function roof(p: Painter, b: BuildingInfo, s: Style, H: number, outline: string) {
  const { w, h } = p;
  const g = p.g;
  if (s.roofType === 'flat' || s.roofType === 'saw') {
    p.poly([p.P(0, 0, H), p.P(w, 0, H), p.P(w, h, H), p.P(0, h, H)], shade(s.roof, 0.1), outline);
    // parapet
    const t = 0.1;
    p.poly([p.P(t, t, H), p.P(w - t, t, H), p.P(w - t, h - t, H), p.P(t, h - t, H)], shade(s.roof, -0.05));
    p.poly([p.P(t, t, H), p.P(w - t, t, H), p.P(w - t, t, H - 2), p.P(t, t, H - 2)], shade(s.roof, -0.25));
    p.poly([p.P(t, t, H), p.P(t, h - t, H), p.P(t, h - t, H - 2), p.P(t, t, H - 2)], shade(s.roof, -0.2));
    if (s.roofType === 'saw') {
      for (let i = 0; i < Math.floor(w * 1.5); i++) {
        const x0 = 0.2 + i * 0.65;
        if (x0 + 0.5 > w - 0.1) break;
        p.poly([p.P(x0, 0.15, H), p.P(x0, h - 0.15, H), p.P(x0 + 0.5, h - 0.15, H + 9), p.P(x0 + 0.5, 0.15, H + 9)], shade(s.roof, 0.18), outline);
        p.poly([p.P(x0 + 0.5, 0.15, H), p.P(x0 + 0.5, h - 0.15, H), p.P(x0 + 0.5, h - 0.15, H + 9), p.P(x0 + 0.5, 0.15, H + 9)], '#9DC3D6', outline);
        p.lights.push([p.P(x0 + 0.5, 0.3, H + 1), p.P(x0 + 0.5, h - 0.3, H + 1), p.P(x0 + 0.5, h - 0.3, H + 8), p.P(x0 + 0.5, 0.3, H + 8)]);
      }
      // chimney stack
      const cx = w - 0.45;
      const cy = 0.45;
      p.poly([p.P(cx, cy + 0.25, H), p.P(cx + 0.25, cy + 0.25, H), p.P(cx + 0.25, cy + 0.25, H + 26), p.P(cx, cy + 0.25, H + 26)], '#8E4E3D', outline);
      p.poly([p.P(cx + 0.25, cy + 0.25, H), p.P(cx + 0.25, cy, H), p.P(cx + 0.25, cy, H + 26), p.P(cx + 0.25, cy + 0.25, H + 26)], '#6E3A2D', outline);
    } else {
      // rooftop equipment
      const k = hash(b.style, 7);
      const box = (bx: number, by: number, bw: number, bh: number, z: number, col: string) => {
        p.poly([p.P(bx, by, H + z), p.P(bx + bw, by, H + z), p.P(bx + bw, by + bh, H + z), p.P(bx, by + bh, H + z)], shade(col, 0.15), outline);
        p.poly([p.P(bx, by + bh, H), p.P(bx + bw, by + bh, H), p.P(bx + bw, by + bh, H + z), p.P(bx, by + bh, H + z)], col, outline);
        p.poly([p.P(bx + bw, by + bh, H), p.P(bx + bw, by, H), p.P(bx + bw, by, H + z), p.P(bx + bw, by + bh, H + z)], shade(col, -0.2), outline);
      };
      box(0.35, 0.35, 0.5, 0.4, 6, '#A3A8AF');
      if (w > 2 || k > 0.5) box(w - 0.9, 0.3, 0.45, 0.45, 5, '#8E949C');
      if (b.kind === 'Apartment' && k > 0.35) {
        // water tower
        const [x, y] = p.P(w * 0.6, h * 0.5, H + 4);
        g.fillStyle = '#7A5A43';
        g.fillRect(x - 6, y - 16, 12, 16);
        g.fillStyle = '#5E4433';
        g.fillRect(x - 6, y - 16, 4, 16);
        p.poly([[x - 7, y - 16], [x + 7, y - 16], [x, y - 23]], '#4E3A2C');
      }
      if (b.kind === 'Office') {
        const [x, y] = p.P(w * 0.5, h * 0.5, H);
        g.strokeStyle = '#4A505A';
        g.lineWidth = 1.2;
        g.beginPath();
        g.moveTo(x, y);
        g.lineTo(x, y - 26);
        g.stroke();
        g.fillStyle = '#E0565B';
        g.beginPath();
        g.arc(x, y - 27, 1.6, 0, Math.PI * 2);
        g.fill();
        p.lights.push([[x - 1.6, y - 28.6], [x + 1.6, y - 28.6], [x + 1.6, y - 25.4], [x - 1.6, y - 25.4]]);
      }
    }
    // Rooftop sign for shops whose entrance faces away from the viewer
    if (s.sign && (b.facing === 'North' || b.facing === 'West') && b.kind !== 'Workshop') {
      const [x, y] = p.P(w / 2, h / 2, H);
      g.fillStyle = shade(s.awning?.[0] ?? '#3E4A61', -0.25);
      g.fillRect(x - 3 - s.sign.length * 2.6, y - 14, 6 + s.sign.length * 5.2, 9);
      g.fillStyle = '#5A5050';
      g.fillRect(x - 6, y - 5, 1.5, 5);
      g.fillRect(x + 5, y - 5, 1.5, 5);
      g.font = '700 7px "Bricolage Grotesque Variable", system-ui, sans-serif';
      g.textAlign = 'center';
      g.textBaseline = 'middle';
      g.fillStyle = '#FFF4D6';
      g.fillText(s.sign, x, y - 9.3);
    }
    return;
  }
  if (s.roofType === 'civic') {
    p.poly([p.P(0, 0, H), p.P(w, 0, H), p.P(w, h, H), p.P(0, h, H)], shade(s.wall, 0.05), outline);
    // columns across the front
    for (let u = 0.3; u < w; u += 0.55) {
      p.quadL(u - 0.06, 5, u + 0.06, H - 4, '#F8F4EC', outline);
    }
    // pediment on the left face
    p.poly([p.L(0, H), p.L(w, H), p.P(w / 2, h, H + 18)], shade(s.wall, 0.08), outline);
    p.poly([p.L(0.3, H + 2), p.L(w - 0.3, H + 2), p.P(w / 2, h, H + 14)], shade(s.wall, -0.06));
    // clock tower
    const tx = w / 2 - 0.5;
    const ty = h / 2 - 0.5;
    const T = H + 34;
    p.poly([p.P(tx, ty + 1, H), p.P(tx + 1, ty + 1, H), p.P(tx + 1, ty + 1, T), p.P(tx, ty + 1, T)], shade(s.wall, -0.04), outline);
    p.poly([p.P(tx + 1, ty + 1, H), p.P(tx + 1, ty, H), p.P(tx + 1, ty, T), p.P(tx + 1, ty + 1, T)], shade(s.wall, -0.2), outline);
    const [cx, cy] = p.P(tx + 0.5, ty + 1, T - 14);
    g.fillStyle = '#FFF8E6';
    g.beginPath();
    g.ellipse(cx, cy, 6, 6, 0, 0, Math.PI * 2);
    g.fill();
    g.strokeStyle = '#3C3A36';
    g.lineWidth = 1;
    g.stroke();
    g.beginPath();
    g.moveTo(cx, cy);
    g.lineTo(cx, cy - 4);
    g.moveTo(cx, cy);
    g.lineTo(cx + 3, cy + 1);
    g.stroke();
    p.lights.push([[cx - 5, cy - 5], [cx + 5, cy - 5], [cx + 5, cy + 5], [cx - 5, cy + 5]]);
    // copper dome
    const [dx, dy] = p.P(tx + 0.5, ty + 0.5, T);
    g.fillStyle = s.roof;
    g.beginPath();
    g.ellipse(dx, dy, 20, 12, 0, Math.PI, 0);
    g.fill();
    g.fillStyle = shade(s.roof, 0.25);
    g.beginPath();
    g.ellipse(dx - 6, dy - 4, 6, 4, 0, Math.PI, 0);
    g.fill();
    g.strokeStyle = '#C9A74E';
    g.lineWidth = 1.5;
    g.beginPath();
    g.moveTo(dx, dy - 12);
    g.lineTo(dx, dy - 20);
    g.stroke();
    return;
  }
  if (s.roofType === 'hip') {
    const R = Math.min(w, h) * 11 + 6;
    const ov = 0.12;
    const inset = Math.min(w, h) / 2;
    const a: Pt = p.P(inset, h / 2, H + R);
    const bb: Pt = p.P(w - inset + 0.001, h / 2, H + R);
    p.poly([p.P(-ov, -ov, H), p.P(w + ov, -ov, H), bb, a], shade(s.roof, -0.2), outline);
    p.poly([p.P(-ov, -ov, H), a, p.P(-ov, h + ov, H - 2)], shade(s.roof, 0.05), outline);
    p.poly([p.P(w + ov, h + ov, H - 2), p.P(w + ov, -ov, H), bb], shade(s.roof, -0.15), outline);
    p.poly([p.P(-ov, h + ov, H - 2), p.P(w + ov, h + ov, H - 2), bb, a], s.roof, outline);
    roofLines(p, s, (t) => [p.P(-ov + t * (w + 2 * ov), h + ov, H - 2), p.P(Math.min(Math.max(-ov + t * (w + 2 * ov), inset), w - inset), h / 2, H + R)], w * 5);
    const cx = w * 0.72;
    const cy = h * 0.35;
    const z0 = H + R * 0.35;
    p.poly([p.P(cx, cy + 0.22, z0), p.P(cx + 0.22, cy + 0.22, z0), p.P(cx + 0.22, cy + 0.22, z0 + 14), p.P(cx, cy + 0.22, z0 + 14)], '#9A5A45', outline);
    p.poly([p.P(cx + 0.22, cy + 0.22, z0), p.P(cx + 0.22, cy, z0), p.P(cx + 0.22, cy, z0 + 14), p.P(cx + 0.22, cy + 0.22, z0 + 14)], '#7A4434', outline);
    return;
  }
  // Gable roof along the longer axis.
  const R = Math.min(w, h) * 13 + 6;
  const ov = 0.12;
  if (w >= h) {
    const m = h / 2;
    const a: [number, number, number] = [-ov, m, H + R];
    const bb: [number, number, number] = [w + ov, m, H + R];
    p.poly([p.P(-ov, -ov, H), p.P(w + ov, -ov, H), p.P(...bb), p.P(...a)], shade(s.roof, -0.2), outline);
    p.poly([p.P(w, h, H), p.P(w, 0, H), p.P(w, m, H + R)], shade(s.wall, -0.2), outline);
    p.poly([p.P(-ov, h + ov, H - 2), p.P(w + ov, h + ov, H - 2), p.P(...bb), p.P(...a)], s.roof, outline);
    roofLines(p, s, (t) => [p.P(-ov + t * (w + 2 * ov), h + ov, H - 2), p.P(-ov + t * (w + 2 * ov), m, H + R)], w * 5);
  } else {
    const m = w / 2;
    const a: [number, number, number] = [m, -ov, H + R];
    const bb: [number, number, number] = [m, h + ov, H + R];
    p.poly([p.P(-ov, -ov, H), p.P(-ov, h + ov, H - 2), p.P(...bb), p.P(...a)], shade(s.roof, 0.05), outline);
    p.poly([p.P(w + ov, h + ov, H - 2), p.P(w + ov, -ov, H), p.P(...a), p.P(...bb)], shade(s.roof, -0.18), outline);
    p.poly([p.P(0, h, H), p.P(w, h, H), p.P(m, h, H + R)], shade(s.wall, 0.02), outline);
    roofLines(p, s, (t) => [p.P(w + ov, -ov + t * (h + 2 * ov), H - 1), p.P(m, -ov + t * (h + 2 * ov), H + R)], h * 5);
  }
  // Chimney on houses, a little sign on cafes
  if (b.kind === 'House' || b.kind === 'Bar' || b.kind === 'Bakery') {
    const cx = w * 0.7;
    const cy = h * 0.3;
    const z0 = H + R * 0.4;
    p.poly([p.P(cx, cy + 0.22, z0), p.P(cx + 0.22, cy + 0.22, z0), p.P(cx + 0.22, cy + 0.22, z0 + 16), p.P(cx, cy + 0.22, z0 + 16)], '#9A5A45', outline);
    p.poly([p.P(cx + 0.22, cy + 0.22, z0), p.P(cx + 0.22, cy, z0), p.P(cx + 0.22, cy, z0 + 16), p.P(cx + 0.22, cy + 0.22, z0 + 16)], '#7A4434', outline);
  }
}

function roofLines(p: Painter, s: Style, at: (t: number) => [Pt, Pt], n: number) {
  const g = p.g;
  g.strokeStyle = shade(s.roof, -0.3);
  g.globalAlpha = 0.35;
  g.lineWidth = 0.8;
  for (let i = 1; i < n; i++) {
    const [a, b] = at(i / n);
    g.beginPath();
    g.moveTo(a[0], a[1]);
    g.lineTo(b[0], b[1]);
    g.stroke();
  }
  g.globalAlpha = 1;
}

/** Render a building into day/night/lit sprites. Anchor = the building's north corner. */
export function buildingSprite(b: BuildingInfo, scale: number, snow = false): Sprite {
  const s = styleFor(b);
  if (snow) {
    // Winter: snow lies on the roofs.
    s.roof = toHex(mix(s.roof, '#EEF2F6', 0.72));
  }
  const H = heightOf(b) + (s.roofType === 'civic' ? 62 : s.roofType === 'gable' || s.roofType === 'hip' ? Math.min(b.w, b.h) * 13 + 30 : b.kind === 'Construction' ? 120 : b.kind === 'School' ? 60 : 34);
  const pad = 14;
  const minX = -b.h * HALF_W - pad;
  const maxX = b.w * HALF_W + pad + 30;
  const minY = -H - pad;
  const maxY = (b.w + b.h) * HALF_H + pad + 20;
  const cw = (maxX - minX) * scale;
  const ch = (maxY - minY) * scale;
  const day = makeCanvas(cw, ch);
  const g = day.getContext('2d')!;
  g.scale(scale, scale);
  g.translate(-minX, -minY);
  g.lineJoin = 'round';
  const p = new Painter(g, b.w, b.h);
  paintBuilding(p, b, s);
  const night = nightOf(day);
  let lit: HTMLCanvasElement | null = null;
  if (p.lights.length) {
    lit = makeCanvas(cw, ch);
    const l = lit.getContext('2d')!;
    l.scale(scale, scale);
    l.translate(-minX, -minY);
    l.shadowColor = 'rgba(255,190,90,0.9)';
    l.shadowBlur = 8 * scale;
    for (const pts of p.lights) {
      const ys = pts.map((q) => q[1]);
      const grad = l.createLinearGradient(0, Math.min(...ys), 0, Math.max(...ys));
      grad.addColorStop(0, '#FFE3A3');
      grad.addColorStop(1, '#F4A84E');
      l.beginPath();
      l.moveTo(pts[0][0], pts[0][1]);
      for (let i = 1; i < pts.length; i++) l.lineTo(pts[i][0], pts[i][1]);
      l.closePath();
      l.fillStyle = grad;
      l.fill();
    }
  }
  return { day, night, lit, ox: minX, oy: minY, w: maxX - minX, h: maxY - minY };
}

/** Screen hull of a building (relative to its anchor) for hit testing. */
export function buildingHull(b: BuildingInfo): [number, number][] {
  const H = heightOf(b) + (b.kind === 'TownHall' ? 40 : b.kind === 'House' || b.kind === 'Cafe' || b.kind === 'Bar' || b.kind === 'Bakery' ? Math.min(b.w, b.h) * 13 : 0);
  const P = (x: number, y: number, z: number): [number, number] => {
    const [sx, sy] = iso(x, y);
    return [sx, sy - z];
  };
  return [P(0, b.h, 0), P(b.w, b.h, 0), P(b.w, 0, 0), P(b.w, 0, H), P(0, 0, H), P(0, b.h, H)];
}

// ---------------------------------------------------------------- decor

export type Season = 'Spring' | 'Summer' | 'Autumn' | 'Winter';

const FOLIAGE: Record<Season, string[][]> = {
  Spring: [['#3E6B3A', '#5B8A47', '#86AE5E'], ['#2F5E40', '#4C8255', '#77A86B'], ['#56702F', '#7A9440', '#A3B95C']],
  Summer: [['#2F5A2E', '#467A3B', '#6E9A4E'], ['#28513A', '#3E7448', '#62985E'], ['#4A6428', '#698434', '#90AA4C']],
  Autumn: [['#9A4A23', '#C8692C', '#E49A45'], ['#8E3B2A', '#B9563A', '#DD8A4E'], ['#9C7A22', '#C9A033', '#E6C25A']],
  Winter: [['#6B5A4C', '#7E6B5B', '#EEF2F6'], ['#5E5046', '#726152', '#E8EEF3'], ['#6F6050', '#857261', '#F2F5F8']],
};

export function decorSprite(kind: string, seed: number, scale: number, season: Season = 'Spring'): Sprite {
  const W = 64;
  const Ht = 84;
  const day = makeCanvas(W * scale, Ht * scale);
  const g = day.getContext('2d')!;
  g.scale(scale, scale);
  g.translate(W / 2, Ht - 14);
  const r = (k: number) => hash(seed, k);
  const shadow = (rx: number, ry: number) => {
    g.fillStyle = 'rgba(20,30,20,0.25)';
    g.beginPath();
    g.ellipse(4, 2, rx, ry, 0, 0, Math.PI * 2);
    g.fill();
  };
  const blob = (x: number, y: number, rad: number, col: string) => {
    g.fillStyle = col;
    g.beginPath();
    g.arc(x, y, rad, 0, Math.PI * 2);
    g.fill();
  };
  let lit: HTMLCanvasElement | null = null;
  switch (kind) {
    case 'TreeRound':
    case 'TreeBlossom': {
      const blossom = kind === 'TreeBlossom' && season === 'Spring';
      const base = blossom ? ['#C9748C', '#E79AB0', '#F6C3D2'] : FOLIAGE[season][Math.floor(r(1) * 3)];
      const s = 0.85 + r(2) * 0.4;
      shadow(13 * s, 6 * s);
      g.fillStyle = '#5B4030';
      g.fillRect(-1.8, -14 * s, 3.6, 14 * s);
      if (season === 'Winter') {
        // Bare branches with a dusting of snow.
        g.strokeStyle = '#5B4636';
        g.lineWidth = 1.4;
        for (let i = 0; i < 6; i++) {
          const a = -Math.PI / 2 + (r(10 + i) - 0.5) * 1.8;
          const len = (12 + r(20 + i) * 10) * s;
          g.beginPath();
          g.moveTo(0, -12 * s);
          g.lineTo(Math.cos(a) * len, -12 * s + Math.sin(a) * len);
          g.stroke();
          g.fillStyle = 'rgba(245,248,252,0.9)';
          g.beginPath();
          g.arc(Math.cos(a) * len, -12 * s + Math.sin(a) * len, 1.8, 0, Math.PI * 2);
          g.fill();
        }
        break;
      }
      blob(0, -24 * s, 12 * s, base[0]);
      blob(-6 * s, -21 * s, 8 * s, base[0]);
      blob(5 * s, -27 * s, 9 * s, base[1]);
      blob(-4 * s, -30 * s, 8 * s, base[1]);
      blob(2 * s, -32 * s, 6 * s, base[2]);
      blob(-7 * s, -26 * s, 4 * s, base[2]);
      break;
    }
    case 'TreePine': {
      const s = 0.85 + r(2) * 0.4;
      shadow(9 * s, 4.5 * s);
      g.fillStyle = '#4A3528';
      g.fillRect(-1.5, -8 * s, 3, 8 * s);
      const cols = season === 'Autumn' ? ['#2B4E37', '#355E41', '#44704C'] : ['#24503D', '#2F6449', '#3E7A57'];
      for (let i = 0; i < 3; i++) {
        const y = -8 * s - i * 9 * s;
        const wdt = (12 - i * 3) * s;
        g.fillStyle = cols[i];
        g.beginPath();
        g.moveTo(-wdt, y);
        g.lineTo(wdt, y);
        g.lineTo(0, y - 16 * s);
        g.closePath();
        g.fill();
        if (season === 'Winter') {
          g.fillStyle = 'rgba(244,247,251,0.85)';
          g.beginPath();
          g.moveTo(-wdt * 0.5, y - 7 * s);
          g.lineTo(wdt * 0.5, y - 7 * s);
          g.lineTo(0, y - 16 * s);
          g.closePath();
          g.fill();
        }
        g.fillStyle = 'rgba(0,0,0,0.15)';
        g.beginPath();
        g.moveTo(0, y);
        g.lineTo(wdt, y);
        g.lineTo(0, y - 16 * s);
        g.closePath();
        g.fill();
      }
      break;
    }
    case 'Bush': {
      shadow(8, 4);
      const bc = season === 'Autumn' ? ['#7A5A2A', '#9A6E30', '#B98A3C'] : season === 'Winter' ? ['#5A6152', '#6E7564', '#EEF2F6'] : ['#3F6E3B', '#557F45', '#6E9655'];
      blob(-3, -5, 6, bc[0]);
      blob(3, -6, 6, bc[1]);
      blob(0, -9, 5, bc[2]);
      if (r(3) < 0.5) for (let i = 0; i < 4; i++) blob(-4 + i * 3, -6 - (i % 2) * 3, 1.3, '#F1C6D3');
      break;
    }
    case 'Lamp': {
      g.fillStyle = 'rgba(0,0,0,0.2)';
      g.beginPath();
      g.ellipse(2, 1, 4, 2, 0, 0, Math.PI * 2);
      g.fill();
      g.fillStyle = '#2E3440';
      g.fillRect(-1, -30, 2, 30);
      g.fillRect(-3, -2, 6, 2);
      g.fillStyle = '#3B4252';
      g.fillRect(-4, -36, 8, 6);
      g.fillStyle = '#F5E6B8';
      g.fillRect(-3, -35, 6, 4);
      lit = makeCanvas(W * scale, Ht * scale);
      const l = lit.getContext('2d')!;
      l.scale(scale, scale);
      l.translate(W / 2, Ht - 14);
      l.shadowColor = 'rgba(255,200,110,1)';
      l.shadowBlur = 10 * scale;
      l.fillStyle = '#FFE1A0';
      l.fillRect(-3, -35, 6, 4);
      break;
    }
    case 'Bench': {
      g.fillStyle = 'rgba(0,0,0,0.2)';
      g.beginPath();
      g.ellipse(2, 0, 10, 4, 0, 0, Math.PI * 2);
      g.fill();
      g.fillStyle = '#7B5536';
      g.beginPath();
      g.moveTo(-10, -5);
      g.lineTo(0, -10);
      g.lineTo(10, -5);
      g.lineTo(0, 0);
      g.closePath();
      g.fill();
      g.fillStyle = '#5E412A';
      g.fillRect(-9, -5, 1.5, 5);
      g.fillRect(8, -5, 1.5, 5);
      g.fillStyle = '#8C6340';
      g.beginPath();
      g.moveTo(-10, -5);
      g.lineTo(-10, -11);
      g.lineTo(0, -16);
      g.lineTo(0, -10);
      g.closePath();
      g.fill();
      break;
    }
    case 'Fountain': {
      g.fillStyle = 'rgba(0,0,0,0.2)';
      g.beginPath();
      g.ellipse(2, 2, 24, 12, 0, 0, Math.PI * 2);
      g.fill();
      g.fillStyle = '#B9B2A4';
      g.beginPath();
      g.ellipse(0, -2, 22, 11, 0, 0, Math.PI * 2);
      g.fill();
      g.fillStyle = '#5FA3C0';
      g.beginPath();
      g.ellipse(0, -4, 18, 8.5, 0, 0, Math.PI * 2);
      g.fill();
      g.fillStyle = '#9C9586';
      g.fillRect(-2.5, -20, 5, 16);
      g.fillStyle = '#CFE8F2';
      for (let i = 0; i < 7; i++) {
        const a = (i / 7) * Math.PI;
        g.fillRect(Math.cos(a) * 9 - 0.6, -20 + Math.sin(a) * -3 + Math.abs(Math.cos(a)) * 12, 1.2, 4);
      }
      blob(0, -21, 3, '#E5F3F8');
      break;
    }
    case 'Bin': {
      shadow(4, 2);
      g.fillStyle = '#3F5D4E';
      g.fillRect(-3, -9, 6, 9);
      g.fillStyle = '#2F4A3D';
      g.fillRect(1, -9, 2, 9);
      g.fillStyle = '#56786A';
      g.fillRect(-3.5, -10.5, 7, 2);
      break;
    }
    case 'Mailbox': {
      shadow(4, 2);
      g.fillStyle = '#B5372E';
      g.fillRect(-2.5, -13, 5, 13);
      g.fillStyle = '#8E2A23';
      g.fillRect(0.5, -13, 2, 13);
      g.fillStyle = '#D9544A';
      g.beginPath();
      g.ellipse(0, -13, 2.6, 1.4, 0, 0, Math.PI * 2);
      g.fill();
      g.fillStyle = '#2A2522';
      g.fillRect(-1.6, -10, 3.2, 0.8);
      break;
    }
    case 'Planter': {
      shadow(7, 3);
      g.fillStyle = '#9C8B76';
      g.beginPath();
      g.moveTo(-7, -4);
      g.lineTo(0, -7.5);
      g.lineTo(7, -4);
      g.lineTo(0, -0.5);
      g.closePath();
      g.fill();
      g.fillStyle = '#7E6F5D';
      g.fillRect(-7, -4, 7, 3);
      const fc = season === 'Winter' ? ['#6E7564', '#EEF2F6'] : season === 'Autumn' ? ['#B9563A', '#E49A45'] : ['#E46A7E', '#F2C14E'];
      for (let i = 0; i < 6; i++) blob(-4 + i * 1.6, -7 - (i % 2) * 1.5, 1.5, fc[i % 2]);
      break;
    }
    case 'Hydrant': {
      shadow(3, 1.5);
      g.fillStyle = '#C8473D';
      g.fillRect(-2, -8, 4, 8);
      g.fillRect(-3.2, -6, 6.4, 1.6);
      g.fillStyle = '#9E352D';
      g.beginPath();
      g.arc(0, -8, 2, Math.PI, 0);
      g.fill();
      break;
    }
    case 'Flowers':
    default: {
      const cols = ['#E46A7E', '#F2C14E', '#C77DDB', '#F7F1E3', '#EF8A4C'];
      for (let i = 0; i < 9; i++) blob((r(10 + i) - 0.5) * 22, (r(20 + i) - 0.5) * 10 - 2, 1.6, cols[Math.floor(r(30 + i) * cols.length)]);
    }
  }
  const night = nightOf(day);
  return { day, night, lit, ox: -W / 2, oy: -(Ht - 14), w: W, h: Ht };
}

// ---------------------------------------------------------------- residents

export interface PersonSprites {
  frames: HTMLCanvasElement[]; // idle, step A, step B
  night: HTMLCanvasElement[];
  ox: number;
  oy: number;
  w: number;
  h: number;
}

/** Draw a resident figure into `g` at the origin (feet). Used for sprites and portraits. */
export function drawPerson(g: CanvasRenderingContext2D, look: Look, step: number, big = false) {
  const [skin, hair, style, top, bottom, acc] = look;
  const S = SKIN[skin % SKIN.length];
  const Hc = HAIR[hair % HAIR.length];
  const T = TOPS[top % TOPS.length];
  const B = BOTTOMS[bottom % BOTTOMS.length];
  // legs
  const legSwing = step === 0 ? 0 : step === 1 ? 1.6 : -1.6;
  g.fillStyle = B;
  g.fillRect(-2.6 + legSwing * 0.4, -7, 2.2, 7 - Math.max(0, legSwing) * 0.3);
  g.fillRect(0.4 - legSwing * 0.4, -7, 2.2, 7 - Math.max(0, -legSwing) * 0.3);
  g.fillStyle = '#2A2522';
  g.fillRect(-2.8 + legSwing * 0.4, -1, 2.6, 1.2);
  g.fillRect(0.3 - legSwing * 0.4, -1, 2.6, 1.2);
  // torso
  g.fillStyle = T;
  roundRect(g, -3.6, -14, 7.2, 8, 2);
  g.fillStyle = shade(T, -0.25);
  g.fillRect(1.2, -13, 2.4, 6.5);
  // arms
  g.fillStyle = shade(T, -0.1);
  g.fillRect(-4.6, -13 - legSwing * 0.2, 1.4, 5.5);
  g.fillRect(3.2, -13 + legSwing * 0.2, 1.4, 5.5);
  g.fillStyle = S;
  g.fillRect(-4.6, -7.8 - legSwing * 0.2, 1.4, 1.4);
  g.fillRect(3.2, -7.8 + legSwing * 0.2, 1.4, 1.4);
  if (acc === 3) {
    g.fillStyle = '#C8473D';
    g.fillRect(-3.6, -14.5, 7.2, 1.8);
  }
  // head
  g.fillStyle = S;
  g.beginPath();
  g.arc(0, -17.5, 3.3, 0, Math.PI * 2);
  g.fill();
  // hair
  g.fillStyle = Hc;
  switch (style % 5) {
    case 0:
      g.beginPath();
      g.arc(0, -18.3, 3.5, Math.PI * 1.05, Math.PI * 1.95);
      g.fill();
      break;
    case 1:
      g.beginPath();
      g.arc(0, -18.2, 3.6, Math.PI * 0.95, Math.PI * 2.05);
      g.fill();
      g.fillRect(-3.6, -18.4, 1.6, 5.5);
      g.fillRect(2, -18.4, 1.6, 5.5);
      break;
    case 2:
      g.beginPath();
      g.arc(0, -18.4, 3.5, Math.PI, Math.PI * 2);
      g.fill();
      g.beginPath();
      g.arc(0, -22.2, 1.9, 0, Math.PI * 2);
      g.fill();
      break;
    case 3:
      for (let i = -3; i <= 3; i += 1.5) {
        g.beginPath();
        g.moveTo(i - 1, -19.5);
        g.lineTo(i, -22.6);
        g.lineTo(i + 1, -19.5);
        g.fill();
      }
      g.fillRect(-3.3, -20, 6.6, 1.5);
      break;
    default:
      g.beginPath();
      g.arc(0, -18.6, 3.4, Math.PI * 1.1, Math.PI * 1.9);
      g.fill();
  }
  if (acc === 1) {
    g.fillStyle = '#3E4A61';
    g.fillRect(-4.2, -20.6, 8.4, 1.4);
    g.fillRect(-2.8, -23, 5.6, 2.6);
  } else if (acc === 2) {
    g.strokeStyle = '#1E1E24';
    g.lineWidth = big ? 0.5 : 0.7;
    g.strokeRect(-2.6, -18.2, 2, 1.4);
    g.strokeRect(0.6, -18.2, 2, 1.4);
  }
  // eyes (visible when large)
  if (big) {
    g.fillStyle = '#2A2522';
    g.fillRect(-1.6, -17.8, 0.8, 0.9);
    g.fillRect(0.9, -17.8, 0.8, 0.9);
  }
}

function roundRect(g: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  g.beginPath();
  g.moveTo(x + r, y);
  g.arcTo(x + w, y, x + w, y + h, r);
  g.arcTo(x + w, y + h, x, y + h, r);
  g.arcTo(x, y + h, x, y, r);
  g.arcTo(x, y, x + w, y, r);
  g.closePath();
  g.fill();
}

export function personSprites(look: Look, scale: number): PersonSprites {
  const W = 16;
  const H = 28;
  const frames: HTMLCanvasElement[] = [];
  for (let step = 0; step < 3; step++) {
    const c = makeCanvas(W * scale, H * scale);
    const g = c.getContext('2d')!;
    g.scale(scale, scale);
    g.translate(W / 2, H - 2);
    g.fillStyle = 'rgba(15,20,30,0.28)';
    g.beginPath();
    g.ellipse(0.5, 0, 4.5, 1.8, 0, 0, Math.PI * 2);
    g.fill();
    drawPerson(g, look, step);
    frames.push(c);
  }
  return { frames, night: frames.map((f) => nightOf(f, 'rgba(20,28,55,0.45)')), ox: -W / 2, oy: -(H - 2), w: W, h: H };
}

/** A larger illustrated portrait for inspectors. */
export function paintPortrait(canvas: HTMLCanvasElement, look: Look, mood: number) {
  const g = canvas.getContext('2d')!;
  const w = canvas.width;
  const h = canvas.height;
  g.clearRect(0, 0, w, h);
  const bgTop = mix('#2C3650', '#3E5A57', Math.max(0, Math.min(1, (mood + 1) / 2)));
  const grad = g.createLinearGradient(0, 0, 0, h);
  grad.addColorStop(0, bgTop);
  grad.addColorStop(1, '#1D2435');
  g.fillStyle = grad;
  g.fillRect(0, 0, w, h);
  g.fillStyle = 'rgba(244,184,96,0.16)';
  g.beginPath();
  g.arc(w * 0.72, h * 0.28, w * 0.28, 0, Math.PI * 2);
  g.fill();
  g.save();
  const s = h / 21;
  g.translate(w / 2, h + s * 4.5);
  g.scale(s, s);
  drawPerson(g, look, 0, true);
  g.restore();
}
