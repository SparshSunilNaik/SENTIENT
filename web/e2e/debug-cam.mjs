import { chromium } from 'playwright-core';
const base = process.argv[2];
const browser = await chromium.launch({ channel: process.argv[3] ?? 'msedge', headless: true });
const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
page.on('console', (m) => console.log('console', m.type(), m.text()));
await page.goto(base + '/#/world');
for (let i = 0; i < 6; i++) {
  await page.waitForTimeout(700);
  const st = await page.evaluate(() => { const r = window.__renderer; return r ? { cam: r.cam, w: r.cssW, h: r.cssH, world: !!r.world, ww: r.world?.width, wh: r.world?.height, target: r.camTarget, follow: r.follow } : null; });
  console.log(JSON.stringify(st));
}
await browser.close();
