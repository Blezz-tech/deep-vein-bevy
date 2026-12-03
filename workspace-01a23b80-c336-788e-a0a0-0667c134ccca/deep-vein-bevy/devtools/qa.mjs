import { chromium } from 'playwright';
const browser = await chromium.launch({headless:true,args:['--no-sandbox','--enable-unsafe-swiftshader','--use-angle=swiftshader','--use-gl=angle']});
const page = await browser.newPage({viewport:{width:1440,height:820},deviceScaleFactor:1});
const errors=[];
page.on('pageerror',e=>errors.push('pageerror: '+e.message));
page.on('console',m=>{ if(m.type()==='error') errors.push('console: '+m.text().slice(0,160)); });
await page.goto('http://127.0.0.1:4173/',{waitUntil:'networkidle',timeout:120000});
await page.waitForTimeout(6000);
await page.mouse.click(1440*0.489, 820*0.676);      // start
await page.waitForTimeout(1200);
const started = await page.screenshot({path:'shots/qa-start.png'});
await page.keyboard.press('Digit3');
await page.keyboard.press('Digit1'); await page.waitForTimeout(200);
await page.mouse.click(500,300); await page.waitForTimeout(600);
await page.keyboard.press('Escape');
await page.keyboard.press('KeyC'); await page.waitForTimeout(200);
await page.mouse.move(470,270); await page.mouse.down(); await page.mouse.move(520,330,{steps:4}); await page.mouse.up();
await page.waitForTimeout(400);
await page.mouse.click(712,406); await page.waitForTimeout(600);
await page.keyboard.press('KeyT'); await page.waitForTimeout(900);
await page.mouse.click(230,312); await page.waitForTimeout(600);   // research
await page.keyboard.press('Escape'); await page.waitForTimeout(1200);
await page.keyboard.press('KeyG'); await page.waitForTimeout(2500);
await page.keyboard.press('Escape');
await page.waitForTimeout(8000);
await page.screenshot({path:'shots/qa-play.png'});
console.log('errors:', errors.length ? errors.join('\n') : 'none');
await browser.close();
