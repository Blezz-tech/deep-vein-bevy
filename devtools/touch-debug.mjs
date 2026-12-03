import { mkdirSync } from 'node:fs';
mkdirSync('shots', { recursive: true });
// Пошаговая диагностика: что именно происходит с касанием на каждом шаге.
import { chromium, devices } from 'playwright';

const url = process.argv[2] || 'http://127.0.0.1:4173/';
const browser = await chromium.launch({
  headless: true,
  args: ['--no-sandbox', '--enable-unsafe-swiftshader', '--use-angle=swiftshader', '--use-gl=angle'],
});
const ctx = await browser.newContext({
  viewport: { width: 1180, height: 820 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true,
  userAgent: devices['iPad Pro 11'].userAgent,
});
const page = await ctx.newPage();
// Слушаем, доходят ли события до страницы вообще.
await page.addInitScript(() => {
  window.__touchLog = [];
  for (const t of ['touchstart', 'touchmove', 'touchend']) {
    document.addEventListener(t, (e) => {
      const p = e.touches[0] || e.changedTouches[0];
      window.__touchLog.push(`${t} @${Math.round(p.clientX)},${Math.round(p.clientY)} touches=${e.touches.length} prevented=${e.defaultPrevented}`);
    }, true);
  }
});
await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 120000 });
for (let i = 0; i < 90; i++) { await page.waitForTimeout(400); if (await page.evaluate(() => !document.getElementById('boot'))) break; }

const cdp = await ctx.newCDPSession(page);
// Кнопка «Бурить» по центру в CSS-пикселях: vp 1180x820.
const BEFORE = await page.screenshot();
await page.waitForTimeout(50);
const b = await page.evaluate(() => {
  const c = document.getElementById('bevy').getBoundingClientRect();
  return { w: innerWidth, h: innerHeight, rect: [c.x, c.y, c.width, c.height], dpr: devicePixelRatio };
});
console.log('вьюпорт:', JSON.stringify(b));

const tap = async (x, y) => {
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
  await page.waitForTimeout(80);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await page.waitForTimeout(500);
};

await tap(590, 410);  // старт игры
await page.waitForTimeout(800);
await page.screenshot({ path: 'shots/dbg-1-after-start.png' });

// Пробуем нажать «Бурить»: ищем её по координатам CSS (85, 681).
await tap(85, 681);
await page.screenshot({ path: 'shots/dbg-2-after-burit.png' });
const log = await page.evaluate(() => window.__touchLog.slice(0, 12));
console.log('события касаний:\n  ' + log.join('\n  '));
await browser.close();
