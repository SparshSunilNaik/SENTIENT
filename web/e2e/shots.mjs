// Capture screenshots of the real running application.
// Usage: node e2e/shots.mjs <baseUrl> <outDir> [channel]
import { chromium } from 'playwright-core';
import fs from 'node:fs';

const base = process.argv[2] ?? 'http://127.0.0.1:7878';
const out = process.argv[3] ?? 'shots';
const channel = process.argv[4] ?? 'chrome';
fs.mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ channel, headless: true });
const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
// The first-run welcome guide is covered by its own check; skip it elsewhere.
await page.addInitScript(() => localStorage.setItem('sentient.guide', 'seen'));
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
const api = (path, body) => page.evaluate(([p, b]) => fetch(p, { method: b ? 'POST' : 'GET', headers: { 'content-type': 'application/json' }, body: b ? JSON.stringify(b) : undefined }).then((r) => r.json()), [path, body]);

await page.goto(base + '/#/world');
await page.waitForFunction(() => window.__renderer && window.__frame, null, { timeout: 30000 });
await page.waitForTimeout(2500);
const stamp = async (name) => { await page.screenshot({ path: `${out}/${name}.png` }); console.log('shot', name); };
await stamp('world-overview');
const fps = await page.evaluate(() => window.__renderer.stats);
console.log('render stats', JSON.stringify(fps));
// Zoom into the town centre
await page.mouse.move(800, 470);
for (let i = 0; i < 4; i++) { await page.mouse.wheel(0, -300); await page.waitForTimeout(80); }
await page.waitForTimeout(1200);
await stamp('world-closeup');
// Select a visible resident if any
const pick = await page.evaluate(() => {
  const r = window.__renderer; const now = performance.now();
  for (const [id] of window.__frame ? r['feed'].tracks : []) { const p = r.personScreen(id, now); if (p) return id; }
  return null;
});
if (pick != null) {
  await page.goto(base + `/#/world/c${pick}`);
  await page.waitForTimeout(2500);
  await stamp('world-inspector');
}
for (const v of ['residents', 'society', 'economy', 'chronicle', 'lab']) {
  await page.goto(base + '/#/' + v);
  await page.waitForTimeout(v === 'society' ? 3500 : 1800);
  await stamp(v);
}
if (process.argv.includes('--atmosphere')) {
  // Night: run the clock forward to late evening, then pause and photograph.
  await page.goto(base + '/#/world');
  await page.waitForTimeout(1500);
  await api('/api/control', { action: 'speed', speed: 4 });
  await page.waitForFunction(() => window.__frame && window.__frame.clock.hour >= 21, null, { timeout: 120000 });
  await api('/api/control', { action: 'pause' });
  await page.waitForTimeout(1500);
  await stamp('world-night');
  await page.mouse.move(800, 470);
  for (let i = 0; i < 3; i++) { await page.mouse.wheel(0, -300); await page.waitForTimeout(80); }
  await page.waitForTimeout(1000);
  await stamp('world-night-closeup');
  // Rain (God Mode weather, then released back to nature).
  await api('/api/mode', { mode: 'God' });
  await api('/api/intervene', { type: 'set_weather', weather: 'Rain' });
  await api('/api/control', { action: 'speed', speed: 3 });
  await api('/api/control', { action: 'resume' });
  await page.waitForFunction(() => window.__frame && window.__frame.clock.hour >= 8 && window.__frame.clock.hour < 12, null, { timeout: 120000 });
  await api('/api/control', { action: 'speed', speed: 1 });
  await page.waitForTimeout(2500);
  await stamp('world-rain');
  await api('/api/intervene', { type: 'set_weather', weather: null });
  await api('/api/mode', { mode: 'Observer' });
  const st = await page.evaluate(() => window.__renderer.stats);
  console.log('render stats while moving', JSON.stringify(st));
}
if (process.argv.includes('--extra')) {
  // v0.9.5 features: life story, community, seasons, a building site and spectator mode.
  const someone = await page.evaluate(() => fetch('/api/citizens').then((r) => r.json()).then((cs) => {
    const withKids = cs.find((c) => c.active && c.age > 35 && c.age < 70);
    return (withKids ?? cs[0]).id;
  }));
  await page.goto(base + `/#/residents/${someone}`);
  await page.waitForSelector('[role=tab]:has-text("Life story")', { timeout: 10000 });
  await page.click('[role=tab]:has-text("Life story")');
  await page.waitForSelector('.chapter h3', { timeout: 10000 });
  await page.waitForTimeout(800);
  await stamp('life-story');
  await page.click('[role=tab]:has-text("Mind")');
  await page.waitForTimeout(800);
  await stamp('mind');
  await page.goto(base + '/#/society');
  await page.waitForSelector('h2:has-text("Clubs")', { timeout: 10000 });
  await page.evaluate(() => document.querySelector('h2:has-text("Clubs")') ?? 0);
  await page.evaluate(() => [...document.querySelectorAll('h2')].find((h) => h.textContent === 'Talk of the town')?.scrollIntoView());
  await page.waitForTimeout(800);
  await stamp('community');
  await page.goto(base + '/#/world');
  await page.waitForFunction(() => window.__renderer && window.__frame);
  await api('/api/control', { action: 'pause' });
  await page.evaluate(() => { const r = window.__renderer; r.forceDaylight = 1; r.forceSeason = 'Winter'; r.home(); });
  await page.waitForTimeout(2500);
  await stamp('world-winter');
  await page.evaluate(() => { const r = window.__renderer; r.forceSeason = 'Autumn'; });
  await page.waitForTimeout(2500);
  await stamp('world-autumn');
  const site = await page.evaluate(() => window.__renderer.worldInfo.buildings.find((b) => b.kind === 'Construction' || b.kind === 'School'));
  if (site) {
    await page.evaluate((b) => { const r = window.__renderer; r.forceSeason = null; r.centerOnTile(b.x + b.w / 2, b.y + b.h / 2, 2.1); }, site);
    await page.waitForTimeout(2500);
    await stamp(site.kind === 'School' ? 'world-school' : 'world-construction');
  }
  await page.evaluate(() => { const r = window.__renderer; r.forceDaylight = null; r.forceSeason = null; });
  await api('/api/control', { action: 'speed', speed: 2 });
  await api('/api/control', { action: 'resume' });
  await page.keyboard.press('v');
  await page.waitForSelector('.spectator .spec-clock', { timeout: 5000 });
  await page.waitForTimeout(5000);
  await stamp('spectator');
  await page.keyboard.press('Escape');
  await api('/api/control', { action: 'speed', speed: 1 });
}
await page.goto(base + '/#/world');
await page.waitForTimeout(1500);
console.log('errors', JSON.stringify(errors));
await browser.close();
