import { chromium } from 'playwright-core';
const browser = await chromium.launch({ channel: process.argv[3] ?? 'chrome', headless: true });
const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
await page.goto(process.argv[2] + '/#/world');
await page.waitForFunction(() => window.__renderer && window.__frame, null, { timeout: 60000 });
await page.waitForTimeout(4000);
const r = await page.evaluate(async () => {
  const rr = window.__renderer;
  const b0 = rr.staticBuilds;
  const t0 = performance.now();
  let frames = 0; let total = 0;
  const orig = rr.draw.bind(rr);
  rr.draw = (n, d) => { const t = performance.now(); orig(n, d); total += performance.now() - t; frames++; };
  await new Promise((res) => setTimeout(res, 5000));
  rr.draw = orig;
  return { frames, avg: total / frames, rebuilds: rr.staticBuilds - b0, secs: (performance.now() - t0) / 1000, visible: rr.stats.visible };
});
console.log(JSON.stringify(r));
await browser.close();
