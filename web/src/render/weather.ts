// Screen-space weather effects: rain, storm, snow, fog and drifting cloud shade.
import { makeCanvas } from './sprites';

interface Drop {
  x: number;
  y: number;
  v: number;
  l: number;
}

export class WeatherFx {
  private drops: Drop[] = [];
  private flash = 0;
  private fogPhase = 0;
  private cloudPhase = 0;
  private fogTex: HTMLCanvasElement | null = null;

  active(kind: string): boolean {
    return kind === 'Rain' || kind === 'Storm' || kind === 'Snow' || kind === 'Fog' || kind === 'Overcast';
  }

  private ensure(n: number, w: number, h: number) {
    while (this.drops.length < n) this.drops.push({ x: Math.random() * w, y: Math.random() * h, v: 0.6 + Math.random() * 0.6, l: 0.6 + Math.random() * 0.8 });
    if (this.drops.length > n) this.drops.length = n;
  }

  private fog(): HTMLCanvasElement {
    if (this.fogTex) return this.fogTex;
    const c = makeCanvas(512, 256);
    const g = c.getContext('2d')!;
    for (let i = 0; i < 26; i++) {
      const x = Math.random() * 512;
      const y = Math.random() * 256;
      const r = 40 + Math.random() * 90;
      // Draw each blob at its wrapped positions too, so the tiled texture has no seams.
      for (const ox of [-512, 0, 512]) {
        for (const oy of [-256, 0, 256]) {
          const grad = g.createRadialGradient(x + ox, y + oy, 0, x + ox, y + oy, r);
          grad.addColorStop(0, 'rgba(225,230,236,0.34)');
          grad.addColorStop(1, 'rgba(225,230,236,0)');
          g.fillStyle = grad;
          g.fillRect(x + ox - r, y + oy - r, r * 2, r * 2);
        }
      }
    }
    this.fogTex = c;
    return c;
  }

  /** Draw in screen space (ctx already reset to identity × dpr). */
  draw(g: CanvasRenderingContext2D, w: number, h: number, kind: string, intensity: number, dt: number, night: number, particles: boolean) {
    const t = Math.min(dt, 0.1);
    if (kind === 'Overcast' || kind === 'Rain' || kind === 'Storm') {
      g.fillStyle = `rgba(60,70,90,${kind === 'Overcast' ? 0.12 : 0.22})`;
      g.fillRect(0, 0, w, h);
      // slow cloud shadows
      this.cloudPhase += t * 8;
      g.save();
      g.globalAlpha = 0.08 * (1 - night);
      g.fillStyle = '#10141c';
      for (let i = 0; i < 4; i++) {
        const cx = ((this.cloudPhase * (0.6 + i * 0.2) + i * 420) % (w + 600)) - 300;
        const cy = (h * (0.2 + i * 0.22)) % h;
        g.beginPath();
        g.ellipse(cx, cy, 260, 110, -0.3, 0, Math.PI * 2);
        g.fill();
      }
      g.restore();
    }
    if ((kind === 'Rain' || kind === 'Storm') && particles) {
      const n = Math.floor((w * h) / (kind === 'Storm' ? 2600 : 4200) * (0.5 + intensity * 0.5));
      this.ensure(Math.min(n, 900), w, h);
      g.strokeStyle = night > 0.5 ? 'rgba(170,190,220,0.35)' : 'rgba(205,220,240,0.45)';
      g.lineWidth = 1;
      g.beginPath();
      const speed = kind === 'Storm' ? 1300 : 900;
      for (const d of this.drops) {
        d.y += d.v * speed * t;
        d.x -= d.v * speed * 0.22 * t;
        if (d.y > h) {
          d.y = -10;
          d.x = Math.random() * (w + 200);
        }
        g.moveTo(d.x, d.y);
        g.lineTo(d.x + 3 * d.l, d.y - 14 * d.l);
      }
      g.stroke();
      if (kind === 'Storm') {
        if (this.flash <= 0 && Math.random() < t * 0.15) this.flash = 1;
        if (this.flash > 0) {
          g.fillStyle = `rgba(235,240,255,${this.flash * 0.35})`;
          g.fillRect(0, 0, w, h);
          this.flash -= t * 3;
        }
      }
    } else if (kind === 'Snow') {
      g.fillStyle = 'rgba(235,240,248,0.10)';
      g.fillRect(0, 0, w, h);
      if (particles) {
        this.ensure(Math.min(Math.floor((w * h) / 3800), 700), w, h);
        g.fillStyle = 'rgba(250,252,255,0.85)';
        for (const d of this.drops) {
          d.y += d.v * 55 * t;
          d.x += Math.sin((d.y + d.l * 100) / 40) * 12 * t;
          if (d.y > h) {
            d.y = -4;
            d.x = Math.random() * w;
          }
          g.fillRect(d.x, d.y, 1.2 + d.l, 1.2 + d.l);
        }
      }
    } else if (kind === 'Fog') {
      this.fogPhase += t * 10;
      const tex = this.fog();
      g.save();
      g.globalAlpha = night > 0.5 ? 0.35 : 0.6;
      const off = this.fogPhase % 512;
      for (let x = -off; x < w; x += 512) for (let y = 0; y < h; y += 256) g.drawImage(tex, x, y);
      g.restore();
    } else {
      this.drops.length = 0;
    }
  }
}
