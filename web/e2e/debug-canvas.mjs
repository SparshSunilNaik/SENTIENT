import { chromium } from 'playwright-core';
const base = process.argv[2];
const browser = await chromium.launch({ channel: process.argv[3] ?? 'msedge', headless: true });
const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
page.on('pageerror', (e) => console.log('pageerror', String(e)));
await page.goto(base + '/#/world');
await page.waitForTimeout(3000);
const info = await page.evaluate(() => {
  const r = window.__renderer;
  const sum = (c) => { const t = document.createElement('canvas'); t.width = 64; t.height = 64; const g = t.getContext('2d'); g.drawImage(c, 0, 0, 64, 64); const d = g.getImageData(0, 0, 64, 64).data; let s = 0; for (let i = 3; i < d.length; i += 4) s += d[i]; return s; };
  const ch = r.ground.chunks;
  const b = r.buildings;
  return {
    gpu: (() => { const c = document.createElement('canvas'); const gl = c.getContext('webgl'); if (!gl) return 'no webgl'; const e = gl.getExtension('WEBGL_debug_renderer_info'); return e ? gl.getParameter(e.UNMASKED_RENDERER_WEBGL) : 'webgl'; })(),
    chunks: ch.length, chunkDay: ch.slice(0, 4).map((c) => [c.day.width, c.day.height, sum(c.day)]), chunkNight: ch.slice(0, 4).map((c) => sum(c.night)),
    bDay: b.slice(0, 4).map((x) => [x.sprite.day.width, x.sprite.day.height, sum(x.sprite.day)]), bNight: b.slice(0, 4).map((x) => sum(x.sprite.night)),
    frameDaylight: window.__frame?.daylight, quality: r.quality, dpr: devicePixelRatio,
  };
});
console.log(JSON.stringify(info));
await browser.close();
