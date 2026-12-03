import { mkdirSync } from 'node:fs';
mkdirSync('shots', { recursive: true });
import { chromium, devices } from 'playwright';
const browser = await chromium.launch({headless:true,args:['--no-sandbox','--enable-unsafe-swiftshader','--use-angle=swiftshader','--use-gl=angle']});
const ctx = await browser.newContext({viewport:{width:1180,height:820},deviceScaleFactor:2,hasTouch:true,isMobile:true,userAgent:devices['iPad Pro 11'].userAgent});
const page = await ctx.newPage();
await page.goto('http://127.0.0.1:4173/?debug=1&touch=1',{waitUntil:'domcontentloaded',timeout:120000});
for(let i=0;i<90;i++){await page.waitForTimeout(400); if(await page.evaluate(()=>!document.getElementById('boot'))) break;}
const cdp = await ctx.newCDPSession(page);
const hold = async (x,y)=>{ await cdp.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x,y}]}); };
const release = async ()=>{ await cdp.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]}); };
await hold(590,410); await page.waitForTimeout(120); await release(); await page.waitForTimeout(1000);
// Держим палец на «2 Опора ЛЭП» (видимые CSS-координаты ~ 425,946/1.3 = 327,728).
await hold(327,728); await page.waitForTimeout(600);
await page.screenshot({path:'shots/probe-hold.png'});
await release(); await page.waitForTimeout(400);
await page.screenshot({path:'shots/probe-after.png'});
await browser.close();
