import { mkdirSync } from 'node:fs';
mkdirSync('shots', { recursive: true });
// Игровой прогон жестами: включить бурение, назначить забой, вернуться в
// выбор, отдать приказ долгим нажатием. Проверяет, что тач доходит до модели,
// а не только до интерфейса.
//
//   node devtools/touch-play.mjs [url]
import { chromium, devices } from 'playwright';

const url = process.argv[2] || 'http://127.0.0.1:4173/';
const browser = await chromium.launch({
  headless: true,
  args: ['--no-sandbox', '--enable-unsafe-swiftshader', '--use-angle=swiftshader', '--use-gl=angle'],
});
const context = await browser.newContext({
  viewport: { width: 1180, height: 820 },
  deviceScaleFactor: 2,
  hasTouch: true,
  isMobile: true,
  userAgent: devices['iPad Pro 11'].userAgent,
});
const page = await context.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 120000 });
for (let i = 0; i < 90; i++) {
  await page.waitForTimeout(400);
  if (await page.evaluate(() => !document.getElementById('boot'))) break;
}

const cdp = await context.newCDPSession(page);
// CDP ждёт координаты в CSS-пикселях, а скриншоты выходят в физических,
// поэтому все точки задаём долями вьюпорта и переводим в CSS.
const vp = page.viewportSize();
const P = (fx, fy) => ({ x: Math.round(vp.width * fx), y: Math.round(vp.height * fy) });
const tap = async (fx, fy) => {
  const { x, y } = P(fx, fy);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
  await page.waitForTimeout(60);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await page.waitForTimeout(350);
};
const drag = async (fx0, fy0, fx1, fy1, steps = 14) => {
  const a = P(fx0, fy0), b = P(fx1, fy1);
  const x0 = a.x, y0 = a.y, x1 = b.x, y1 = b.y;
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: x0, y: y0 }] });
  for (let i = 1; i <= steps; i++) {
    await cdp.send('Input.dispatchTouchEvent', {
      type: 'touchMove',
      touchPoints: [{ x: x0 + ((x1 - x0) * i) / steps, y: y0 + ((y1 - y0) * i) / steps }],
    });
    await page.waitForTimeout(20);
  }
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await page.waitForTimeout(400);
};

// Старт экспедиции.
await tap(0.5, 0.5);
await page.waitForTimeout(900);

// Кнопка «Бурить» в нижней панели.
await tap(0.072, 0.860);   // «Бурить» (CSS 85,705)
await page.screenshot({ path: 'shots/touchp-1-mode.png' });

// Проводим пальцем по освещённой породе справа от Ядра.
await drag(0.135, 0.245, 0.245, 0.345);  // по тёмной породе слева (светлый пол не бурится)
await page.screenshot({ path: 'shots/touchp-2-mined.png' });

// Возврат в режим выбора: долгое нажатие по пустому месту.
const lp = P(0.62, 0.72);
await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: lp.x, y: lp.y }] });
await page.waitForTimeout(700);
await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
await page.waitForTimeout(300);

// Постройка: пункт «1 Автобур» в ленте, затем тап по породе у Ядра.
await tap(0.530, 0.860);   // «2 Опора ЛЭП» (CSS 625,705)
await page.waitForTimeout(200);
await page.screenshot({ path: 'shots/touchp-3-buildmode.png' });
await tap(0.585, 0.520);  // тап по освещённому полу справа от Ядра
await page.waitForTimeout(500);
await page.screenshot({ path: 'shots/touchp-4-placed.png' });

// Панорама двумя пальцами и щипок — камера не должна «залипнуть».
await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: 500, y: 300, id: 1 }, { x: 620, y: 300, id: 2 }] });
for (let i = 1; i <= 10; i++) {
  await cdp.send('Input.dispatchTouchEvent', {
    type: 'touchMove',
    touchPoints: [{ x: 500 - i * 8, y: 300 + i * 6, id: 1 }, { x: 620 - i * 8, y: 300 + i * 6, id: 2 }],
  });
  await page.waitForTimeout(18);
}
await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
await page.waitForTimeout(400);
await page.screenshot({ path: 'shots/touchp-5-twofinger.png' });

console.log(`ошибки консоли: ${errors.length ? errors.slice(0, 3).join(' | ') : 'нет'}`);
await browser.close();
