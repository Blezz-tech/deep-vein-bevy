import { mkdirSync } from 'node:fs';
mkdirSync('shots', { recursive: true });
import { chromium } from 'playwright';
const browser = await chromium.launch({headless:true,args:['--no-sandbox','--enable-unsafe-swiftshader','--use-angle=swiftshader','--use-gl=angle']});
const page = await browser.newPage({viewport:{width:1600,height:900},deviceScaleFactor:1});
page.on('pageerror',e=>console.log('PAGEERROR',e.message));
await page.goto('http://127.0.0.1:8080/?render=0.45',{waitUntil:'networkidle',timeout:120000});
await page.waitForTimeout(6000);
await page.screenshot({path:'shots/final-1-title.png'});
await page.mouse.click(1600*0.489, 900*0.676);
await page.waitForTimeout(900);
await page.keyboard.press('Digit3');
// mine a shaft
await page.keyboard.press('KeyB'); await page.waitForTimeout(200);
await page.mouse.move(660,470); await page.mouse.down(); await page.mouse.move(760,600,{steps:6}); await page.waitForTimeout(200); await page.mouse.up();
await page.keyboard.press('Escape'); await page.waitForTimeout(1500);
// drill + link
await page.keyboard.press('Digit1'); await page.waitForTimeout(150);
await page.mouse.click(566,450); await page.waitForTimeout(500);
await page.keyboard.press('Escape');
await page.keyboard.press('KeyC'); await page.waitForTimeout(150);
await page.mouse.move(560,440); await page.mouse.down(); await page.mouse.move(600,470,{steps:3}); await page.mouse.up(); await page.waitForTimeout(300);
await page.mouse.click(790,440); await page.waitForTimeout(600);
await page.keyboard.press('KeyT'); await page.waitForTimeout(900);
await page.mouse.click(255,345); await page.waitForTimeout(500);
await page.keyboard.press('Escape');
await page.waitForTimeout(16000);
await page.screenshot({path:'shots/final-2-base.png'});
await browser.close();
