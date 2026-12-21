// End-to-end checks against a running SENTIENT server (real app, real data).
// Usage: node e2e/run.mjs <baseUrl> [chrome|msedge]
import { chromium } from 'playwright-core';

const base = process.argv[2] ?? 'http://127.0.0.1:7878';
const channel = process.argv[3] ?? 'chrome';
const browser = await chromium.launch({ channel, headless: true });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
let failures = 0;
let passed = 0;
async function check(name, fn) {
  try {
    await fn();
    passed++;
    console.log(`  ok   ${name}`);
  } catch (e) {
    failures++;
    console.log(`  FAIL ${name}: ${e.message.split('\n')[0]}`);
  }
}
const assert = (c, msg) => {
  if (!c) throw new Error(msg);
};
const frame = () => page.evaluate(() => window.__frame);
const api = (path, body) => page.evaluate(([p, b]) => fetch(p, { method: b ? 'POST' : 'GET', headers: { 'content-type': 'application/json' }, body: b ? JSON.stringify(b) : undefined }).then((r) => r.json()), [path, body]);

await page.goto(base + '/#/world');
await page.waitForFunction(() => window.__renderer && window.__frame, null, { timeout: 30000 });
await api('/api/control', { action: 'resume' });
await api('/api/control', { action: 'speed', speed: 1 });

console.log('World view');
await check('renders the town on CPU canvases', async () => {
  const rc = await page.evaluate(() => window.__renderCheck);
  assert(rc && rc.ok, `render self-check failed: ${JSON.stringify(rc)}`);
  const painted = await page.evaluate(() => {
    const c = document.querySelector('.world canvas');
    const g = c.getContext('2d', { willReadFrequently: true });
    const d = g.getImageData(c.width / 2 - 50, c.height / 2 - 50, 100, 100).data;
    const colours = new Set();
    for (let i = 0; i < d.length; i += 40) colours.add(`${d[i] >> 4},${d[i + 1] >> 4},${d[i + 2] >> 4}`);
    return colours.size;
  });
  assert(painted > 8, `centre of the map looks blank (${painted} colours)`);
});
await check('space pauses and resumes', async () => {
  await page.keyboard.press(' ');
  await page.waitForFunction(() => window.__frame.paused === true, null, { timeout: 5000 });
  const t1 = (await frame()).tick;
  await page.waitForTimeout(1200);
  assert((await frame()).tick === t1, 'clock advanced while paused');
  await page.keyboard.press(' ');
  await page.waitForFunction(() => window.__frame.paused === false, null, { timeout: 5000 });
});
await check('number keys change speed', async () => {
  await page.keyboard.press('3');
  await page.waitForFunction(() => window.__frame.speed === 2, null, { timeout: 5000 });
  await page.keyboard.press('2');
  await page.waitForFunction(() => window.__frame.speed === 1, null, { timeout: 5000 });
});
await check('wheel zooms and drag pans the camera', async () => {
  const before = await page.evaluate(() => ({ ...window.__renderer.cam }));
  await page.mouse.move(700, 450);
  await page.mouse.wheel(0, -400);
  await page.waitForTimeout(200);
  const zoomed = await page.evaluate(() => ({ ...window.__renderer.cam }));
  assert(zoomed.zoom > before.zoom, 'zoom did not increase');
  await page.mouse.move(700, 450);
  await page.mouse.down();
  await page.mouse.move(500, 380, { steps: 5 });
  await page.mouse.up();
  const panned = await page.evaluate(() => ({ ...window.__renderer.cam }));
  assert(Math.abs(panned.x - zoomed.x) > 10, 'drag did not pan');
});
const someone = (await frame()).c.find((c) => !(c[4] & 2))?.[0] ?? (await frame()).c[0][0];
await check('selecting a resident opens the inspector', async () => {
  await page.goto(base + `/#/world/c${someone}`);
  await page.waitForSelector('.drawer .name', { timeout: 10000 });
  const name = await page.textContent('.drawer .name');
  assert(name && name.length > 3, 'no name in inspector');
});
await check('decision explanations are visible', async () => {
  await page.click('.drawer [role=tab]:has-text("Mind")');
  await page.waitForSelector('.drawer .decision .factor', { timeout: 10000 });
});
await check('asking a resident answers offline from their state', async () => {
  await page.click('.drawer [role=tab]:has-text("Life story")');
  await page.click('.drawer .chip:has-text("How is work?")');
  await page.waitForSelector('.drawer .decision p', { timeout: 10000 });
  const t = await page.textContent('.drawer .decision p');
  assert(t && t.length > 10, 'empty answer');
});
await check('H hides the interface for cinematic viewing', async () => {
  await page.keyboard.press('Escape');
  await page.keyboard.press('h');
  await page.waitForSelector('.app.cinematic', { timeout: 3000 });
  await page.keyboard.press('h');
});

console.log('Other views');
await check('residents directory searches', async () => {
  await page.goto(base + '/#/residents');
  await page.waitForSelector('.directory li button', { timeout: 10000 });
  const all = await page.locator('.directory li button').count();
  const first = (await page.textContent('.directory li button span span')).split(' ')[0];
  await page.fill('input[type=search]', first);
  await page.waitForTimeout(300);
  const filtered = await page.locator('.directory li button').count();
  assert(filtered >= 1 && filtered <= all, `search returned ${filtered} of ${all}`);
});
await check('unknown resident shows a clear error', async () => {
  await page.goto(base + '/#/residents/999999');
  await page.waitForSelector('.error', { timeout: 10000 });
});
await check('society graph is interactive', async () => {
  await page.goto(base + '/#/society');
  await page.waitForTimeout(3000);
  const box = await page.locator('.graph-wrap canvas').boundingBox();
  let opened = false;
  for (let dx = -60; dx <= 60 && !opened; dx += 12) {
    for (let dy = -60; dy <= 60 && !opened; dy += 12) {
      await page.mouse.click(box.x + box.width / 2 + dx, box.y + box.height / 2 + dy);
      opened = (await page.locator('.graph-card').count()) > 0;
    }
  }
  assert(opened, 'clicking around the centre never selected a person');
});
await check('economy shows indicators and businesses', async () => {
  await page.goto(base + '/#/economy');
  await page.waitForSelector('.kpi .v', { timeout: 10000 });
  assert((await page.locator('table.data tbody tr').count()) > 3, 'business table empty');
});
await check('chronicle prints an edition and searches history', async () => {
  await page.goto(base + '/#/chronicle');
  await page.waitForSelector('.masthead .title', { timeout: 10000 });
  await page.click('[role=tab]:has-text("Search the archive")');
  await page.waitForSelector('.timeline li', { timeout: 10000 });
});
await check('saving from the laboratory records a snapshot', async () => {
  const before = (await api('/api/snapshots')).length;
  await page.goto(base + '/#/lab');
  await page.fill('input[aria-label="Save label"]', 'e2e save');
  await page.click('button:has-text("Save now")');
  await page.waitForSelector('.notice:has-text("Saved")', { timeout: 10000 });
  const after = (await api('/api/snapshots')).length;
  assert(after >= Math.min(before + 1, 12 + 10), 'snapshot count did not grow');
});
await check('no uncaught page errors', async () => {
  assert(errors.length === 0, errors.join(' | '));
});

console.log(`\n${passed} passed, ${failures} failed`);
await browser.close();
process.exit(failures ? 1 : 0);
