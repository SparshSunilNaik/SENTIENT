// Capture the README showcase from a real, running SENTIENT server.
// Usage: node e2e/showcase.mjs <baseUrl> <outDir> [chrome|msedge] [--only=section,section]
// Sections: data, citizen, society, pages, school, evening, night, rain, seasons, snow, spectator, banner, construction
//
// Use an isolated world (never your own towns): the script changes speed, runs time forward
// and creates a "Growing Settlement" scenario world for the building-site shot. It never
// forces art: seasons, weather and time of day are whatever the simulation reaches.
// Besides screenshots it saves the recorded data the README quotes (data/*.json).
import { mkdirSync, writeFileSync } from 'node:fs';
import { chromium } from 'playwright-core';

const [base, out, channel = 'msedge'] = process.argv.slice(2).filter((a) => !a.startsWith('--'));
const only = (process.argv.find((a) => a.startsWith('--only=')) ?? '').slice(7).split(',').filter(Boolean);
const want = (k) => !only.length || only.includes(k);
mkdirSync(`${out}/data`, { recursive: true });
const browser = await chromium.launch({ channel, headless: true });
const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
await page.addInitScript(() => localStorage.setItem('sentient.guide', 'seen'));
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));

const api = (path, body) =>
  page.evaluate(
    ([p, b]) => fetch(p, { method: b ? 'POST' : 'GET', headers: { 'content-type': 'application/json' }, body: b ? JSON.stringify(b) : undefined }).then((r) => r.json()),
    [path, body],
  );
const save = (name, v) => writeFileSync(`${out}/data/${name}.json`, JSON.stringify(v, null, 2));
const shot = async (name, wait = 1500) => {
  await page.waitForTimeout(wait);
  await page.screenshot({ path: `${out}/${name}.png` });
  console.log('shot', name);
};
const control = (b) => api('/api/control', b);
const frame = () => api('/api/frame');
/** Run the simulation until pred(frame) holds (checked every 250 ms), then pause. */
async function runUntil(pred, speed, timeoutMs) {
  await control({ action: 'speed', speed });
  await control({ action: 'resume' });
  const t0 = Date.now();
  let f = await frame();
  while (!pred(f) && Date.now() - t0 < timeoutMs) {
    await page.waitForTimeout(250);
    f = await frame();
  }
  await control({ action: 'pause' });
  f = await frame();
  console.log(`  reached ${f.clock.season} day ${f.clock.dayOfSeason}, ${f.clock.hour}:${String(f.clock.minute).padStart(2, '0')}, ${f.weather.kind} (${pred(f) ? 'ok' : 'timed out'})`);
  return pred(f);
}
const hour = (f) => f.clock.hour + f.clock.minute / 60;
/** Reach a season quickly, then slow down to land inside an hour window. */
async function runToSeason(season, fromDay, h0, h1) {
  const there = await runUntil((f) => f.clock.season === season && f.clock.dayOfSeason >= fromDay, 5, 150000);
  return there && (await runUntil((f) => f.clock.season === season && hour(f) >= h0 && hour(f) < h1, 3, 60000));
}
async function world(hash = '') {
  await page.goto(`${base}/#/world${hash}`);
  await page.waitForFunction(() => window.__renderer && window.__frame, null, { timeout: 60000 });
}
async function view(x, y, zoom) {
  await page.evaluate(([x, y, z]) => window.__renderer.centerOnTile(x, y, z, 0.0001), [x, y, zoom]);
}

await world();
await control({ action: 'pause' });
if ((await api('/api/frame')).world !== 'showcase' && (await api('/api/worlds')).some((x) => x.name === 'showcase')) {
  await api('/api/worlds/showcase/open', {});
  await world();
  await control({ action: 'pause' });
}
const w = await api('/api/world');

// ---- Pick a resident with a full recorded life, and keep the records the README quotes.
let who = null;
let index = [];
if (want('data') || want('citizen')) {
const people = (await api('/api/citizens')).filter((c) => c.active && c.age >= 30 && c.age <= 70);
let best = null;
for (const c of people) {
  const d = await api(`/api/citizen/${c.id}`);
  const kids = (d.family?.children ?? []).length;
  const score =
    kids * 3 + (d.family?.partner ? 2 : 0) + (d.jobHistory?.length ?? 0) + (d.clubs?.length ?? 0) * 2 + (d.ambitions ?? []).filter((a) => a.status === 'Achieved').length * 2 + (d.beliefs?.length ? 1 : 0) + (d.owner ? 2 : 0);
  if (!best || score > best.score) best = { id: c.id, score };
}
who = best.id;
save('citizen', await api(`/api/citizen/${who}`));
save('life', await api(`/api/citizen/${who}/life`));
save('community', await api('/api/community'));
save('summary', await api('/api/summary'));
const ev = {};
for (const k of ['Birth', 'Death', 'Inheritance', 'Graduation', 'HomePurchase', 'Promotion', 'BusinessOpened', 'BusinessClosed', 'ClubFounded', 'RumourConfirmed', 'RumourDisproved', 'Reconciled', 'Romance', 'Rivalry', 'ConstructionFinished', 'AmbitionAchieved', 'AmbitionFailed', 'Evicted']) {
  ev[k] = await api(`/api/events?kind=${k}&limit=4&min=0`);
}
save('events', ev);
index = await api('/api/chronicle?limit=400');
save('chronicle-index', index);
console.log(`resident ${who}, ${index.length} editions, town ${w.town}`);
}

// ---- Midday in spring: the town, a resident, their mind, family and life.
if (want('citizen')) {
await runUntil((f) => hour(f) >= 12.25 && hour(f) < 13, 3, 30000);
await world();
await page.evaluate(() => window.__renderer.home());
await shot('city-day', 2500);
await world(`/c${who}`);
await page.waitForSelector('.drawer .name', { timeout: 15000 });
await shot('citizen-inspector', 2500);
await page.goto(`${base}/#/residents/${who}`);
await page.waitForSelector('[role=tab]:has-text("Mind")');
await page.click('[role=tab]:has-text("Mind")');
await page.waitForSelector('.decision');
await shot('mind-decisions');
await page.evaluate(() => [...document.querySelectorAll('h3')].find((h) => h.textContent === 'Plans and ambitions')?.scrollIntoView());
await shot('mind-values');
await page.evaluate(() => [...document.querySelectorAll('h3')].find((h) => h.textContent === 'What they know')?.scrollIntoView());
await shot('mind-beliefs');
await page.evaluate(() => window.scrollTo(0, 0));
await page.click('[role=tab]:has-text("People")');
await page.waitForSelector('.tree');
await shot('family-tree');
await page.click('[role=tab]:has-text("Life story")');
await page.waitForSelector('.chapter h3');
await page.evaluate(() => document.querySelector('.chapter')?.scrollIntoView());
await shot('life-story');
}

// ---- Society, rumours, economy, the Sentinel and the Laboratory.
if (want('society')) {
await page.goto(`${base}/#/society`);
await page.waitForTimeout(1500);
// Close friends, partners, family and rivals: the other ties turned off with the page's own filters.
for (const k of ['Acquaintance', 'Friend']) await page.locator('.chips button', { hasText: new RegExp(`^${k} [0-9]`) }).click();
await shot('society-graph', 4500);
const community = await api('/api/community');
const story = [...community.rumours.filter((r) => r.resolved != null), ...community.stories].sort((a, b) => (b.hops ?? b.reach) - (a.hops ?? a.reach))[0];
if (story) {
  save('spread', await api(`/api/spread?key=${story.key}`));
  await page.goto(`${base}/#/society/spread-k${story.key}`);
  await page.waitForSelector('.spread-hop', { timeout: 15000 });
  await page.waitForTimeout(1200);
  await page.evaluate(() => document.querySelector('#spread-anchor')?.scrollIntoView({ behavior: 'instant', block: 'start' }));
  await shot('rumour-spread', 1200);
}
}
if (want('pages')) {
if (!index.length) index = await api('/api/chronicle?limit=400');
await page.goto(`${base}/#/economy`);
await shot('economy', 2500);
await page.goto(`${base}/#/chronicle`);
await page.waitForSelector('.masthead .title');
await shot('sentinel', 2000);
// An edition with notices (births, deaths) and a profile or weekly round-up, for the inner pages.
for (const e of index.slice(0, 60)) {
  const ed = await api(`/api/chronicle/${e.day}`);
  if (ed.notices?.length && (ed.profile || ed.weekly)) {
    save('edition', ed);
    await page.goto(`${base}/#/chronicle/${e.day}`);
    await page.waitForSelector('.notices', { timeout: 15000 });
    await page.evaluate(() => document.querySelector('.notices')?.scrollIntoView({ behavior: 'instant', block: 'center' }));
    await shot('sentinel-notices', 1500);
    break;
  }
}
await page.goto(`${base}/#/lab`);
await page.waitForSelector('h2:has-text("Mode")');
await shot('laboratory', 2000);
await page.evaluate(() => [...document.querySelectorAll('h2')].find((h) => h.textContent === 'Scenario library')?.scrollIntoView());
await shot('scenarios', 1500);
await page.evaluate(() => [...document.querySelectorAll('h2')].find((h) => h.textContent === 'Saves and timelines')?.scrollIntoView());
await shot('timelines', 1500);
}

// ---- The school, then evening and night.
const school = w.buildings.find((b) => b.kind === 'School');
await world();
if (school && want('school')) {
  await view(school.x + school.w / 2, school.y + school.h / 2, 1.9);
  await shot('school', 2500);
}
const hall = w.buildings.find((b) => b.kind === 'TownHall');
const clearSky = (f) => f.weather.kind === 'Clear' || f.weather.kind === 'Overcast';
if (want('evening')) {
  // A clear evening: look at the weather each day just before dusk, at most for a season.
  for (let i = 0; i < 14; i++) {
    await runUntil((f) => hour(f) >= 18.5 && hour(f) < 19.5, 4, 30000);
    if (clearSky(await frame())) break;
    await runUntil((f) => hour(f) >= 3 && hour(f) < 6, 5, 30000);
  }
  await runUntil((f) => hour(f) >= 19.75 && hour(f) < 20.4, 2, 30000);
  await world();
  await page.evaluate(() => window.__renderer.home());
  await shot('city-evening', 3000);
}
if (want('night')) {
  await runUntil((f) => hour(f) >= 21.5 && hour(f) < 22.5, 3, 30000);
  await world();
  await view(hall.x + hall.w / 2 + 3, hall.y + hall.h / 2 + 3, 1.7);
  await shot('city-night', 3000);
}

// ---- Natural rain while people are out (umbrellas appear only on moving residents).
const rainy = want('rain') && (await runUntil((f) => (f.weather.kind === 'Rain' || f.weather.kind === 'Storm') && hour(f) >= 7.5 && hour(f) < 19, 4, 240000));
if (rainy) {
  await world();
  const t = await page.evaluate(() => {
    const f = window.__frame;
    const out = f.c.filter((c) => c[4] & 1);
    return out.length ? [out[0][1], out[0][2]] : null;
  });
  await control({ action: 'speed', speed: 0 });
  await control({ action: 'resume' });
  if (t) await view(t[0], t[1], 2.4);
  await shot('rain-umbrellas', 2500);
  await control({ action: 'pause' });
}

// ---- Autumn and winter, reached by running the calendar forward.
if (want('seasons') && (await runToSeason('Autumn', 4, 11, 14))) {
  await world();
  await page.evaluate(() => window.__renderer.home());
  await shot('autumn', 3500);
}
if ((want('seasons') || want('snow')) && (await runToSeason('Winter', 3, 11, 14))) {
  await world();
  await page.evaluate(() => window.__renderer.home());
  if (want('seasons')) await shot('winter', 3500);
  // Snow falls on its own in winter; wait for a snowy daytime if one comes.
  const snowing = (f) => f.weather.kind === 'Snow' && f.clock.season === 'Winter';
  if (want('snow') && (await runUntil(snowing, 4, 60000)) && (await runUntil((f) => snowing(f) && hour(f) >= 9 && hour(f) < 16, 3, 60000))) {
    await world();
    await view(hall.x + hall.w / 2, hall.y + hall.h / 2 + 2, 1.6);
    await shot('winter-snow', 3500);
  }
}

// ---- Spectator mode during the day.
if (want('spectator')) {
await runUntil((f) => hour(f) >= 10 && hour(f) < 15, 5, 60000);
await world();
await control({ action: 'speed', speed: 1 });
await control({ action: 'resume' });
await page.keyboard.press('v');
await page.waitForSelector('.spectator .spec-caption', { timeout: 30000 });
await shot('spectator', 6000);
// A short sequence of frames for an animated preview.
mkdirSync(`${out}/frames`, { recursive: true });
for (let i = 0; i < 40; i++) {
  await page.screenshot({ path: `${out}/frames/f${String(i).padStart(3, '0')}.png`, clip: { x: 160, y: 90, width: 1280, height: 720 } });
  await page.waitForTimeout(110);
}
await page.keyboard.press('Escape');
await control({ action: 'pause' });
}

// ---- Banner source: the whole town through the evening with the interface hidden (H).
if (want('banner')) {
  for (const [name, h0, h1] of [['banner-dusk', 18.6, 19.1], ['banner-evening', 19.6, 20.1], ['banner-night', 21.5, 22.2]]) {
    for (let i = 0; i < 10; i++) {
      await runUntil((f) => hour(f) >= h0 - 1 && hour(f) < h0 - 0.5, 4, 40000);
      if (clearSky(await frame())) break;
      await runUntil((f) => hour(f) >= 3 && hour(f) < 6, 5, 40000);
    }
    await runUntil((f) => hour(f) >= h0 && hour(f) < h1, 2, 40000);
    await world();
    await page.evaluate(() => window.__renderer.home());
    await page.keyboard.press('h');
    await page.waitForSelector('.app.cinematic', { timeout: 5000 });
    await shot(name, 3500);
    await page.keyboard.press('h');
  }
}

// ---- A building site, in a Growing Settlement scenario world.
if (want('construction')) {
const grown = await api('/api/scenarios/growing', { name: 'showcase-growing' });
console.log('scenario', JSON.stringify(grown));
await world();
const site = await (async () => {
  for (let i = 0; i < 40; i++) {
    const s = (await api('/api/world')).buildings.find((b) => b.kind === 'Construction');
    if (s) return s;
    await control({ action: 'speed', speed: 5 });
    await control({ action: 'resume' });
    await page.waitForTimeout(1500);
    await control({ action: 'pause' });
  }
  return null;
})();
if (site) {
  await runUntil((f) => hour(f) >= 10 && hour(f) < 16, 3, 30000);
  await world();
  await view(site.x + site.w / 2, site.y + site.h / 2, 2.0);
  await shot('construction', 3000);
  save('construction', site);
}
}
console.log('errors', JSON.stringify(errors));
await browser.close();
