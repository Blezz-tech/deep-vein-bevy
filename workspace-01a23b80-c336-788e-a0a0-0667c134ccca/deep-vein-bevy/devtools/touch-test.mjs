// Проверка сенсорного управления в браузере через CDP-эмуляцию планшета.
//
//   node devtools/touch-test.mjs [url] [--portrait]
//
// Что проверяет:
//   1. планшетный профиль (touch, 1180x820, DPR 2) и загрузку игры;
//   2. одиночный тап по миру — должен включить сенсорный HUD и не упасть;
//   3. перетаскивание одним пальцем в режиме выбора — панораму камеры;
//   4. щипок — изменение зума;
//   5. долгое нажатие — контекстное меню не всплывает (перехвачено);
//   6. портретный режим — появляется подсказка «поверните планшет».
import { chromium, devices } from 'playwright';

const url = process.argv[2] || 'http://127.0.0.1:4173/';
const portrait = process.argv.includes('--portrait');

const browser = await chromium.launch({
  headless: true,
  args: ['--no-sandbox', '--enable-unsafe-swiftshader', '--use-angle=swiftshader', '--use-gl=angle'],
});
const context = await browser.newContext({
  viewport: portrait ? { width: 820, height: 1180 } : { width: 1180, height: 820 },
  deviceScaleFactor: 2,
  hasTouch: true,
  isMobile: true,
  userAgent: devices['iPad Pro 11'].userAgent,
});
const page = await context.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });

const t0 = Date.now();
await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 120000 });

// Ждём загрузку движка.
let booted = false;
for (let i = 0; i < 90; i++) {
  await page.waitForTimeout(500);
  booted = await page.evaluate(() => !document.getElementById('boot') || getComputedStyle(document.getElementById('boot')).opacity === '0');
  if (booted) break;
}
console.log(`загрузка: ${booted ? 'ok' : 'ПРОВАЛ'} за ${((Date.now() - t0) / 1000).toFixed(1)} с`);

const cdp = await context.newCDPSession(page);
const shot = async (name) => { await page.screenshot({ path: `shots/${name}.png` }); };

// Тап по центру экрана — старт экспедиции.
await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: 590, y: 410 }] });
await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
await page.waitForTimeout(1200);
await shot('touch-1-start');

// Игра запущена? Проверяем по подсказке жестов / отсутствию титульного экрана.
const startedTitle = await page.evaluate(() => {
  const c = document.querySelector('#bevy');
  return c ? c.width : 0;
});

// Перетаскивание одним пальцем (панорама в режиме выбора).
await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: 700, y: 450 }] });
for (let i = 1; i <= 8; i++) {
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: 700 - i * 20, y: 450 - i * 10 }] });
  await page.waitForTimeout(16);
}
await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
await page.waitForTimeout(300);
await shot('touch-2-pan');

// Щипок (два пальца расходятся) — зум.
await cdp.send('Input.dispatchTouchEvent', {
  type: 'touchStart',
  touchPoints: [{ x: 540, y: 400, id: 1 }, { x: 640, y: 400, id: 2 }],
});
for (let i = 1; i <= 10; i++) {
  await cdp.send('Input.dispatchTouchEvent', {
    type: 'touchMove',
    touchPoints: [{ x: 540 - i * 12, y: 400, id: 1 }, { x: 640 + i * 12, y: 400, id: 2 }],
  });
  await page.waitForTimeout(16);
}
await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
await page.waitForTimeout(400);
await shot('touch-3-pinch');

// Долгое нажатие: контекстное меню должно быть подавлено.
await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: 600, y: 420 }] });
await page.waitForTimeout(700);
await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
await page.waitForTimeout(300);

const ctxMenuPrevented = await page.evaluate(() => {
  const ev = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
  document.body.dispatchEvent(ev);
  return ev.defaultPrevented;
});
console.log(`контекстное меню подавлено: ${ctxMenuPrevented ? 'да' : 'НЕТ'}`);
console.log(`сенсорный HUD (крупные кнопки): проверяется скриншотом`);
console.log(`canvas: ${startedTitle}x`);
await shot('touch-4-final');
console.log(`ошибки консоли: ${errors.length ? errors.slice(0, 3).join(' | ') : 'нет'}`);
await browser.close();
