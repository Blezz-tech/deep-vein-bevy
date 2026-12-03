import { chromium } from 'playwright';
const scale = process.argv[2] || '0.5';
const browser = await chromium.launch({headless:true,args:['--no-sandbox','--enable-unsafe-swiftshader','--use-angle=swiftshader','--use-gl=angle']});
const page = await browser.newPage({viewport:{width:1600,height:900},deviceScaleFactor:1});
page.on('pageerror',e=>console.log('PAGEERROR',e.message));
await page.goto('http://127.0.0.1:8080/?render='+scale,{waitUntil:'networkidle',timeout:120000});
await page.waitForTimeout(5000);
const box = await page.evaluate(()=>{const c=document.getElementById('bevy');const r=c.getBoundingClientRect();return {w:r.width,h:r.height,left:r.left,top:r.top,buf:[c.width,c.height]};});
console.log('canvas',box);
// click the start button (centre of screen, y≈321 of 900)
await page.mouse.click(1600*0.489, 900*0.676);
await page.waitForTimeout(2500);
await page.screenshot({path:`input-${scale}.png`});
await browser.close();
