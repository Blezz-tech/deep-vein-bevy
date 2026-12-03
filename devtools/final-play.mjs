import { mkdirSync } from 'node:fs';
mkdirSync('shots', { recursive: true });
import { chromium } from 'playwright';
const browser = await chromium.launch({headless:true,args:['--no-sandbox','--enable-unsafe-swiftshader','--use-angle=swiftshader','--use-gl=angle']});
const page = await browser.newPage({viewport:{width:1600,height:900},deviceScaleFactor:1});
page.on('pageerror',e=>console.log('PAGEERROR',e.message));
await page.goto('http://127.0.0.1:8080/?render=0.5',{waitUntil:'networkidle',timeout:120000});
await page.waitForTimeout(6000);
await page.screenshot({path:'shots/final-title.png'});
await page.mouse.click(1600*0.489, 900*0.676);
await page.waitForTimeout(900);
await page.keyboard.press('Digit3');
// shaft
await page.keyboard.press('KeyB'); await page.waitForTimeout(200);
await page.mouse.move(640,420); await page.mouse.down(); await page.mouse.move(700,520,{steps:6}); await page.waitForTimeout(150); await page.mouse.up();
await page.keyboard.press('Escape'); await page.waitForTimeout(1200);
// autodrill on the vein next to the core, then link to core
await page.keyboard.press('Digit1'); await page.waitForTimeout(150);
await page.mouse.click(566,567); await page.waitForTimeout(600);
await page.keyboard.press('Escape');
await page.keyboard.press('Digit1'); await page.waitForTimeout(150);
await page.mouse.click(566,330); await page.waitForTimeout(600);
await page.keyboard.press('Escape');
await page.keyboard.press('KeyC'); await page.waitForTimeout(150);
await page.mouse.move(540,300); await page.mouse.down(); await page.mouse.move(600,600,{steps:4}); await page.mouse.up(); await page.waitForTimeout(400);
await page.mouse.click(790,440); await page.waitForTimeout(500);
// lamp
await page.keyboard.press('Digit3'); await page.mouse.click(858,567); await page.keyboard.press('Escape'); await page.waitForTimeout(300);
// tech
await page.keyboard.press('KeyT'); await page.waitForTimeout(800);
await page.mouse.click(255,345); await page.waitForTimeout(400);
await page.screenshot({path:'shots/final-tech.png'});
await page.keyboard.press('Escape');
await page.waitForTimeout(14000);
await page.screenshot({path:'shots/final-base.png'});
// walker
await page.keyboard.press('KeyG'); await page.waitForTimeout(3000);
await page.keyboard.press('Escape');
await page.waitForTimeout(4000);
await page.screenshot({path:'shots/final-unit.png'});
await browser.close();
