// End-to-end checks against a running SENTIENT server (real app, real data).
// Usage: node e2e/run.mjs <baseUrl> [chrome|msedge]
import { chromium } from 'playwright-core';

const base = process.argv[2] ?? 'http://127.0.0.1:7878';
const channel = process.argv[3] ?? 'chrome';
const browser = await chromium.launch({ channel, headless: true });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
// The first-run welcome guide is covered by its own check; skip it elsewhere.
await page.addInitScript(() => localStorage.setItem('sentient.guide', 'seen'));
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
// Offline guarantee: record any request that would leave this computer.
const external = [];
const local = (u) => /^(https?|wss?):\/\/(127\.0\.0\.1|localhost|\[::1\])(:\d+)?\//.test(u) || /^(data|blob|about):/.test(u);
page.on('request', (r) => {
  if (!local(r.url())) external.push(r.url());
});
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
await check('the Mind tab shows plans, values and what they know', async () => {
  await page.click('.drawer [role=tab]:has-text("Mind")');
  await page.waitForSelector('.drawer h3:has-text("What they know")', { timeout: 10000 });
  await page.waitForSelector('.drawer h3:has-text("What matters to them")', { timeout: 10000 });
});
await check('the life story is written in chapters from the records', async () => {
  await page.click('.drawer [role=tab]:has-text("Life story")');
  await page.waitForSelector('.drawer .chapter h3', { timeout: 10000 });
  const t = await page.textContent('.drawer .chapter p');
  assert(t && t.length > 20, 'empty chapter');
});
await check('Happening now lists news with a way to see it', async () => {
  await page.click('.happening button:has-text("Happening now")');
  await page.waitForSelector('.happening-list', { timeout: 5000 });
  await page.click('.happening button:has-text("Hide news")');
});
await check('settings hold sound (off by default) and keyboard help', async () => {
  await page.click('button.gear');
  await page.waitForSelector('.popover h2:has-text("Settings")', { timeout: 5000 });
  const on = await page.isChecked('.popover input[type=checkbox] >> nth=0');
  assert(!on, 'sound should be off by default');
  await page.click('.popover button[aria-label="Close settings"]');
});
await check('spectator mode runs an automatic camera and exits with Escape', async () => {
  await page.keyboard.press('Escape');
  await page.keyboard.press('v');
  await page.waitForSelector('.spectator .spec-clock', { timeout: 5000 });
  await page.waitForFunction(() => document.body.classList.contains('spectating'), null, { timeout: 3000 });
  await page.waitForTimeout(1500);
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => !document.querySelector('.spectator'), null, { timeout: 5000 });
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
  await page.waitForTimeout(3500);
  // Find drawn people (filled dots) from the canvas pixels instead of guessing where they are.
  const dots = await page.evaluate(() => {
    const c = document.querySelector('.graph-wrap canvas');
    const g = c.getContext('2d');
    const { width: W, height: H } = c;
    const px = g.getImageData(0, 0, W, H).data;
    const bright = (x, y) => {
      const i = (y * W + x) * 4;
      return px[i] + px[i + 1] + px[i + 2] > 330;
    };
    const k = Math.max(2, Math.round(W / c.clientWidth) * 2);
    const out = [];
    for (let y = k; y < H - k && out.length < 40; y += 6) {
      for (let x = k; x < W - k && out.length < 40; x += 6) {
        if (bright(x, y) && bright(x - k, y) && bright(x + k, y) && bright(x, y - k) && bright(x, y + k)) out.push([x / (W / c.clientWidth), y / (H / c.clientHeight)]);
      }
    }
    return out;
  });
  assert(dots.length > 0, 'no people drawn in the graph');
  const box = await page.locator('.graph-wrap canvas').boundingBox();
  let opened = false;
  for (const [x, y] of dots) {
    await page.mouse.click(box.x + x, box.y + y);
    if ((await page.locator('.graph-card').count()) > 0) {
      opened = true;
      break;
    }
  }
  assert(opened, `clicking ${dots.length} drawn people never selected one`);
});
await check('society shows clubs, rumours and the talk of the town', async () => {
  await page.waitForSelector('h2:has-text("Clubs")', { timeout: 10000 });
  await page.waitForSelector('h2:has-text("Rumours")', { timeout: 10000 });
});
await check('economy shows indicators and businesses', async () => {
  await page.goto(base + '/#/economy');
  await page.waitForSelector('.kpi .v', { timeout: 10000 });
  assert((await page.locator('table.data tbody tr').count()) > 3, 'business table empty');
});
await check('chronicle prints an edition and searches history', async () => {
  await page.goto(base + '/#/chronicle');
  await page.waitForSelector('.masthead .title', { timeout: 10000 });
  const cite = page.locator('.cite button.link').first();
  if (await cite.count()) {
    await cite.click();
    await page.waitForSelector('.cite .record', { timeout: 10000 });
  }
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
await check('the laboratory lists the scenario library', async () => {
  await page.waitForSelector('h2:has-text("Scenario library")', { timeout: 10000 });
  await page.waitForFunction(() => document.querySelectorAll('button').length && [...document.querySelectorAll('button')].filter((b) => b.textContent === 'Create and open').length >= 6, null, { timeout: 10000 });
});
await check('the welcome guide appears on first run, once', async () => {
  const fresh = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  fresh.on('pageerror', (e) => errors.push(String(e)));
  await fresh.goto(base + '/');
  await fresh.waitForSelector('.guide', { timeout: 10000 });
  await fresh.click('.guide button:has-text("Start watching")');
  await fresh.reload();
  await fresh.waitForSelector('.topbar', { timeout: 10000 });
  await fresh.waitForTimeout(800);
  assert((await fresh.locator('.guide').count()) === 0, 'guide shown again');
  await fresh.close();
});
await check('a world exports to a file and imports back as a new world', async () => {
  const r = await page.evaluate(async () => {
    const before = (await (await fetch('/api/frame')).json()).world;
    const bytes = await (await fetch('/api/export')).arrayBuffer();
    const imp = await (await fetch('/api/import?name=e2e-roundtrip', { method: 'POST', headers: { 'content-type': 'application/octet-stream' }, body: bytes })).json();
    const worlds = await (await fetch('/api/worlds')).json();
    // Go back to the world we started in.
    await fetch(`/api/worlds/${before}/open`, { method: 'POST' });
    return { size: bytes.byteLength, imp, names: worlds.map((w) => w.name), before };
  });
  assert(r.size > 1000, `export was only ${r.size} bytes`);
  assert(!r.imp.error, `import failed: ${r.imp.error}`);
  assert(r.names.some((n) => n.startsWith('e2e-roundtrip')), 'imported world not listed');
});
await check('a timeline branches from a snapshot and the original is untouched', async () => {
  const r = await page.evaluate(async () => {
    const start = await (await fetch('/api/frame')).json();
    const snaps = await (await fetch('/api/snapshots')).json();
    const b = await (await fetch('/api/branch', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ snapshot: snaps[0].id, label: 'e2e branch' }) })).json();
    const now = await (await fetch('/api/frame')).json();
    await fetch(`/api/worlds/${start.world}/open`, { method: 'POST' });
    const back = await (await fetch('/api/frame')).json();
    return { b, branchWorld: now.world, start: start.world, back: back.world };
  });
  assert(!r.b.error, `branch failed: ${r.b.error}`);
  assert(r.branchWorld !== r.start, 'branching did not open a new timeline');
  assert(r.back === r.start, 'could not return to the original world');
});
await check('the app makes no requests outside this computer', async () => {
  assert(external.length === 0, `external requests: ${external.slice(0, 3).join(', ')}`);
});
await check('settings show the running version', async () => {
  await page.goto(base + '/#/world');
  await page.click('button.gear');
  const health = await api('/api/health');
  await page.waitForSelector(`.popover p:has-text("SENTIENT ${health.version}")`, { timeout: 5000 });
  await page.click('.popover button[aria-label="Close settings"]');
});
await check('no uncaught page errors', async () => {
  assert(errors.length === 0, errors.join(' | '));
});

console.log(`\n${passed} passed, ${failures} failed`);
await browser.close();
process.exit(failures ? 1 : 0);
