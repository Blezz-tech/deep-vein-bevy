import { chromium } from 'playwright';
const base = process.argv[2] || 'http://127.0.0.1:4173/';
const browser = await chromium.launch({headless:true,args:['--no-sandbox','--enable-unsafe-swiftshader','--use-angle=swiftshader','--use-gl=angle']});
const page = await browser.newPage({viewport:{width:1280,height:720}});
const reqs=[];
page.on('response', async r => { if (r.url().includes('engine')) reqs.push(`${r.status()} ${r.url().split('/').pop()} ${(await r.headerValue('content-length'))||'?'}B enc=${(await r.headerValue('content-encoding'))||'identity'}`); });
await page.goto(base,{waitUntil:'domcontentloaded'});
let gone=false;
for(let i=0;i<40;i++){ await page.waitForTimeout(500); gone = await page.evaluate(()=>!document.getElementById('boot')); if(gone) break; }
console.log('boot removed:', gone);
console.log(reqs.join('\n'));
await browser.close();
