// Measure renderer cost in a real browser: average CPU ms per frame and frames drawn per second.
// Usage: node e2e/perf.mjs <baseUrl> [channel] [label]
import { chromium } from 'playwright-core';
const base = process.argv[2];
const channel = process.argv[3] ?? 'chrome';
const label = process.argv[4] ?? '';
const browser = await chromium.launch({ channel, headless: true });
const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
// The first-run welcome guide is covered by its own check; skip it elsewhere.
await page.addInitScript(() => localStorage.setItem('sentient.guide', 'seen'));
await page.goto(base + '/#/world');
await page.waitForFunction(() => window.__renderer && window.__frame, null, { timeout: 60000 });
await page.evaluate(() => fetch('/api/control', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ action: 'resume' }) }));
await page.evaluate(() => fetch('/api/control', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ action: 'speed', speed: 1 }) }));
await page.waitForTimeout(4000); // warm-up: sprite generation happens once at load
const sample = async (name) => {
  // Instrument draw(): wrap to time each call precisely.
  const r = await page.evaluate(async () => {
    const rr = window.__renderer;
    const orig = rr.draw.bind(rr);
    const times = [];
    rr.draw = (now, dt) => { const t = performance.now(); orig(now, dt); times.push(performance.now() - t); };
    await new Promise((res) => setTimeout(res, 6000));
    rr.draw = orig;
    times.sort((a, b) => a - b);
    const avg = times.reduce((a, b) => a + b, 0) / Math.max(1, times.length);
    return { frames: times.length, fps: times.length / 6, avgMs: avg, p95Ms: times[Math.floor(times.length * 0.95)] ?? 0, visible: rr.stats.visible, zoom: rr.cam.zoom };
  });
  console.log(JSON.stringify({ label, view: name, ...r }));
};
await sample('whole-town');
await page.mouse.move(800, 450);
for (let i = 0; i < 4; i++) { await page.mouse.wheel(0, -300); await page.waitForTimeout(60); }
await page.waitForTimeout(800);
await sample('close-up');
await browser.close();
