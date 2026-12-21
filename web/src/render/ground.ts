// Pre-rendered ground: grass, roads with sidewalks and crossings, plazas, parks and water.
// Painted once into chunks (day + night) so each frame is a handful of drawImage calls.

import type { WorldStatic } from '../api';
import { shade } from './color';
import { HALF_H, HALF_W, hash, iso } from './iso';
import { makeCanvas } from './sprites';

export const CHUNK = 12;

export interface Chunk {
  day: HTMLCanvasElement;
  night: HTMLCanvasElement;
  x: number; // world-screen px of canvas top-left
  y: number;
  w: number;
  h: number;
}

const T_ROAD = 1;
const T_PLAZA = 2;
const T_PARK = 3;
const T_WATER = 5;

export class Ground {
  chunks: Chunk[] = [];
  constructor(
    private world: WorldStatic,
    private scale: number,
    private season: string = 'Spring',
  ) {
    this.build();
  }

  private grass(n: number): string {
    const p: Record<string, [string, string, string]> = {
      Spring: ['#6E9E55', '#699951', '#74A35A'],
      Summer: ['#6A9A4C', '#64944A', '#72A252'],
      Autumn: ['#8A9450', '#83894A', '#929B58'],
      Winter: ['#DCE4E9', '#D3DCE3', '#E6ECF0'],
    };
    const c = p[this.season] ?? p.Spring;
    return n < 0.33 ? c[0] : n < 0.66 ? c[1] : c[2];
  }

  private parkGrass(n: number): string {
    const p: Record<string, [string, string, string]> = {
      Spring: ['#79AE5E', '#73A859', '#80B463'],
      Summer: ['#74A853', '#6EA24E', '#7BAF59'],
      Autumn: ['#93A05A', '#8C9752', '#9AA862'],
      Winter: ['#E2E9ED', '#D9E1E6', '#EAEFF2'],
    };
    const c = p[this.season] ?? p.Spring;
    return n < 0.33 ? c[0] : n < 0.66 ? c[1] : c[2];
  }

  tile(x: number, y: number): number {
    const w = this.world;
    if (x < 0 || y < 0 || x >= w.width || y >= w.height) return -1;
    return w.tiles.charCodeAt(y * w.width + x) - 48;
  }

  private build() {
    const { width, height } = this.world;
    const lamps = this.world.decor.filter((d) => d[2] === 'Lamp');
    const flowers = new Set(this.world.decor.filter((d) => d[2] === 'Flowers').map((d) => `${d[0]},${d[1]}`));
    for (let cy = 0; cy < height; cy += CHUNK) {
      for (let cx = 0; cx < width; cx += CHUNK) {
        const x1 = Math.min(cx + CHUNK, width);
        const y1 = Math.min(cy + CHUNK, height);
        const minX = iso(cx, y1)[0] - 2;
        const maxX = iso(x1, cy)[0] + 2;
        const minY = iso(cx, cy)[1] - 2;
        const maxY = iso(x1, y1)[1] + 2;
        const w = maxX - minX;
        const h = maxY - minY;
        const day = makeCanvas(w * this.scale, h * this.scale);
        const g = day.getContext('2d')!;
        g.scale(this.scale, this.scale);
        g.translate(-minX, -minY);
        for (let y = cy; y < y1; y++) for (let x = cx; x < x1; x++) this.paintTile(g, x, y, flowers.has(`${x},${y}`));
        // Night: darken, then pool warm lamp light onto the ground.
        const night = makeCanvas(day.width, day.height);
        const n = night.getContext('2d')!;
        n.drawImage(day, 0, 0);
        // Tint only painted ground; the chunk's transparent corners must stay transparent.
        n.globalCompositeOperation = 'source-atop';
        n.fillStyle = 'rgba(12,20,46,0.66)';
        n.fillRect(0, 0, night.width, night.height);
        n.globalCompositeOperation = 'source-over';
        n.scale(this.scale, this.scale);
        n.translate(-minX, -minY);
        n.globalCompositeOperation = 'lighter';
        for (const [lx, ly] of lamps) {
          const [sx, sy] = iso(lx + 0.5, ly + 0.5);
          if (sx < minX - 90 || sx > maxX + 90 || sy < minY - 60 || sy > maxY + 60) continue;
          n.save();
          n.translate(sx, sy);
          n.scale(1, 0.5);
          const grad = n.createRadialGradient(0, 0, 0, 0, 0, 80);
          grad.addColorStop(0, 'rgba(255,190,100,0.42)');
          grad.addColorStop(0.5, 'rgba(255,170,80,0.14)');
          grad.addColorStop(1, 'rgba(255,160,70,0)');
          n.fillStyle = grad;
          n.beginPath();
          n.arc(0, 0, 80, 0, Math.PI * 2);
          n.fill();
          n.restore();
        }
        // Keep light pools only where this chunk has ground, so chunks never bleed into each other.
        n.setTransform(1, 0, 0, 1, 0, 0);
        n.globalCompositeOperation = 'destination-in';
        n.drawImage(day, 0, 0);
        n.globalCompositeOperation = 'source-over';
        this.chunks.push({ day, night, x: minX, y: minY, w, h });
      }
    }
  }

  private diamond(g: CanvasRenderingContext2D, x: number, y: number, fill: string, inset = 0) {
    const [ax, ay] = iso(x + inset, y + inset);
    const [bx, by] = iso(x + 1 - inset, y + inset);
    const [cx, cy] = iso(x + 1 - inset, y + 1 - inset);
    const [dx, dy] = iso(x + inset, y + 1 - inset);
    g.beginPath();
    g.moveTo(ax, ay);
    g.lineTo(bx, by);
    g.lineTo(cx, cy);
    g.lineTo(dx, dy);
    g.closePath();
    g.fillStyle = fill;
    g.fill();
  }

  /** Quad between tile-space points. */
  private quad(g: CanvasRenderingContext2D, pts: [number, number][], fill: string) {
    g.beginPath();
    pts.forEach(([x, y], i) => {
      const [sx, sy] = iso(x, y);
      if (i === 0) g.moveTo(sx, sy);
      else g.lineTo(sx, sy);
    });
    g.closePath();
    g.fillStyle = fill;
    g.fill();
  }

  private paintTile(g: CanvasRenderingContext2D, x: number, y: number, flowers: boolean) {
    const t = this.tile(x, y);
    const n = hash(x, y, 11);
    switch (t) {
      case T_ROAD: {
        this.diamond(g, x, y, n < 0.5 ? '#4B505C' : '#4E5360');
        const road = (dx: number, dy: number) => this.tile(x + dx, y + dy) === T_ROAD;
        const N = road(0, -1);
        const S = road(0, 1);
        const E = road(1, 0);
        const W = road(-1, 0);
        const side = '#A9A398';
        const curb = '#C9C3B6';
        const sw = 0.2;
        // Sidewalks along edges that border non-road tiles.
        if (!N) this.quad(g, [[x, y], [x + 1, y], [x + 1, y + sw], [x, y + sw]], side);
        if (!S) this.quad(g, [[x, y + 1 - sw], [x + 1, y + 1 - sw], [x + 1, y + 1], [x, y + 1]], side);
        if (!W) this.quad(g, [[x, y], [x + sw, y], [x + sw, y + 1], [x, y + 1]], side);
        if (!E) this.quad(g, [[x + 1 - sw, y], [x + 1, y], [x + 1, y + 1], [x + 1 - sw, y + 1]], side);
        if (!N) this.quad(g, [[x, y + sw], [x + 1, y + sw], [x + 1, y + sw + 0.03], [x, y + sw + 0.03]], curb);
        if (!S) this.quad(g, [[x, y + 1 - sw - 0.03], [x + 1, y + 1 - sw - 0.03], [x + 1, y + 1 - sw], [x, y + 1 - sw]], curb);
        if (!W) this.quad(g, [[x + sw, y], [x + sw + 0.03, y], [x + sw + 0.03, y + 1], [x + sw, y + 1]], curb);
        if (!E) this.quad(g, [[x + 1 - sw - 0.03, y], [x + 1 - sw, y], [x + 1 - sw, y + 1], [x + 1 - sw - 0.03, y + 1]], curb);
        // Corner sidewalk squares at intersections keep pavements continuous.
        const corner = (cx: number, cy: number) => this.quad(g, [[cx, cy], [cx + sw, cy], [cx + sw, cy + sw], [cx, cy + sw]], side);
        if (N && W && !road(-1, -1)) corner(x, y);
        if (N && E && !road(1, -1)) corner(x + 1 - sw, y);
        if (S && W && !road(-1, 1)) corner(x, y + 1 - sw);
        if (S && E && !road(1, 1)) corner(x + 1 - sw, y + 1 - sw);
        const ways = +N + +S + +E + +W;
        const dash = 'rgba(236,224,180,0.75)';
        if (ways >= 3) {
          // Zebra crossings on each arm.
          const zebra = 'rgba(235,232,222,0.7)';
          for (let i = 0; i < 4; i++) {
            const o = 0.28 + i * 0.13;
            if (N) this.quad(g, [[x + o, y + 0.02], [x + o + 0.07, y + 0.02], [x + o + 0.07, y + 0.17], [x + o, y + 0.17]], zebra);
            if (W) this.quad(g, [[x + 0.02, y + o], [x + 0.17, y + o], [x + 0.17, y + o + 0.07], [x + 0.02, y + o + 0.07]], zebra);
          }
        } else if (E && W) {
          this.quad(g, [[x + 0.3, y + 0.48], [x + 0.7, y + 0.48], [x + 0.7, y + 0.52], [x + 0.3, y + 0.52]], dash);
        } else if (N && S) {
          this.quad(g, [[x + 0.48, y + 0.3], [x + 0.52, y + 0.3], [x + 0.52, y + 0.7], [x + 0.48, y + 0.7]], dash);
        }
        break;
      }
      case T_PLAZA: {
        this.diamond(g, x, y, (x + y) % 2 ? '#C9BBA2' : '#C2B399');
        for (let i = 1; i < 3; i++) {
          this.quad(g, [[x + i / 3, y], [x + i / 3 + 0.015, y], [x + i / 3 + 0.015, y + 1], [x + i / 3, y + 1]], 'rgba(90,70,50,0.18)');
          this.quad(g, [[x, y + i / 3], [x + 1, y + i / 3], [x + 1, y + i / 3 + 0.015], [x, y + i / 3 + 0.015]], 'rgba(90,70,50,0.18)');
        }
        break;
      }
      case T_PARK: {
        this.diamond(g, x, y, this.parkGrass(n));
        // Gravel paths through the middle row/column of each park block.
        const lx = ((x - 1) % 9 + 9) % 9;
        const ly = ((y - 1) % 9 + 9) % 9;
        if (lx === 3) this.quad(g, [[x + 0.3, y], [x + 0.7, y], [x + 0.7, y + 1], [x + 0.3, y + 1]], '#D7C7A2');
        if (ly === 3) this.quad(g, [[x, y + 0.3], [x + 1, y + 0.3], [x + 1, y + 0.7], [x, y + 0.7]], '#D7C7A2');
        for (let i = 0; i < 4; i++) {
          const [sx, sy] = iso(x + hash(x, y, i), y + hash(y, x, i + 5));
          g.fillStyle = this.season === 'Winter' ? 'rgba(150,165,175,0.5)' : 'rgba(40,80,30,0.35)';
          g.fillRect(sx, sy - 2, 1, 2);
        }
        break;
      }
      case T_WATER: {
        this.diamond(g, x, y, this.season === 'Winter' ? '#A9CBDA' : '#4E93B5');
        const [sx, sy] = iso(x + 0.5, y + 0.5);
        g.fillStyle = 'rgba(220,240,250,0.35)';
        g.fillRect(sx - 8 + n * 6, sy - 2, 10, 1.2);
        g.fillRect(sx - 2 - n * 4, sy + 3, 7, 1);
        break;
      }
      default: {
        // Grass (also under buildings)
        const base = this.grass(n);
        this.diamond(g, x, y, base);
        for (let i = 0; i < 3; i++) {
          const [sx, sy] = iso(x + hash(x, y, i + 20), y + hash(y, x, i + 30));
          g.fillStyle = shade(base, i % 2 ? 0.15 : -0.15);
          g.fillRect(sx, sy - 2, 1, 2);
        }
        if (flowers && this.season !== 'Winter') {
          const cols = ['#E46A7E', '#F2C14E', '#C77DDB', '#F7F1E3'];
          for (let i = 0; i < 10; i++) {
            const [sx, sy] = iso(x + 0.15 + hash(x, y, i + 40) * 0.7, y + 0.15 + hash(y, x, i + 50) * 0.7);
            g.fillStyle = cols[i % cols.length];
            g.beginPath();
            g.arc(sx, sy, 1.4, 0, Math.PI * 2);
            g.fill();
          }
        }
      }
    }
    // Water edge stones
    if (t === T_WATER) {
      for (const [dx, dy] of [[0, -1], [-1, 0], [1, 0], [0, 1]]) {
        if (this.tile(x + dx, y + dy) !== T_WATER) {
          const pts: [number, number][] =
            dy === -1 ? [[x, y], [x + 1, y], [x + 1, y + 0.08], [x, y + 0.08]] :
            dy === 1 ? [[x, y + 0.92], [x + 1, y + 0.92], [x + 1, y + 1], [x, y + 1]] :
            dx === -1 ? [[x, y], [x + 0.08, y], [x + 0.08, y + 1], [x, y + 1]] :
            [[x + 0.92, y], [x + 1, y], [x + 1, y + 1], [x + 0.92, y + 1]];
          this.quad(g, pts, '#B3AC9C');
        }
      }
    }
  }

  /** Lane offset so walkers keep to the pavement rather than the middle of the road. */
  laneOffset(x: number, y: number, side: number): [number, number] {
    const tx = Math.floor(x);
    const ty = Math.floor(y);
    const t = this.tile(tx, ty);
    if (t !== T_ROAD) return [0, 0];
    const along = this.tile(tx + 1, ty) === T_ROAD || this.tile(tx - 1, ty) === T_ROAD;
    const across = this.tile(tx, ty + 1) === T_ROAD || this.tile(tx, ty - 1) === T_ROAD;
    if (along && !across) return [0, side * 0.36];
    if (across && !along) return [side * 0.36, 0];
    return [side * 0.3, side * 0.3];
  }
}

export const halfW = HALF_W;
export const halfH = HALF_H;
