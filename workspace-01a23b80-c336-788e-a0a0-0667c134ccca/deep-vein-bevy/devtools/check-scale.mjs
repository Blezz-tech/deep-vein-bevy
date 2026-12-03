import { chromium } from 'playwright';
const s = process.argv[2] || '0.45';
const browser = await chromium.launch({headless:true,args:['--no-sandbox','--enable-unsafe-swiftshader','--use-angle=swiftshader','--use-gl=angle']});
const page = await browser.newPage({viewport:{width:1600,height:900},deviceScaleFactor:1});
page.on('pageerror',e=>console.log('PAGEERROR',e.message));
await page.goto('http://127.0.0.1:8080/?render='+s,{waitUntil:'networkidle',timeout:120000});
await page.waitForTimeout(6000);
await page.screenshot({path:`scale-${s}.png`});
await browser.close();
