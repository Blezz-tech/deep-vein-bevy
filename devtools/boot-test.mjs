import { mkdirSync } from 'node:fs';
mkdirSync('shots', { recursive: true });
import { chromium } from 'playwright';
const url = process.argv[2] || 'http://127.0.0.1:4173/';
const browser = await chromium.launch({headless:true,args:['--no-sandbox','--enable-unsafe-swiftshader','--use-angle=swiftshader','--use-gl=angle']});
const page = await browser.newPage({viewport:{width:1280,height:720},deviceScaleFactor:1});
const logs=[];
page.on('console',m=>logs.push(m.type()+': '+m.text().slice(0,200)));
page.on('pageerror',e=>logs.push('PAGEERROR: '+e.message.slice(0,200)));
const t0=Date.now();
await page.goto(url,{waitUntil:'domcontentloaded',timeout:120000});
// ждём, пока исчезнет boot-заглушка
let gone=false;
for (let i=0;i<60;i++){
  await page.waitForTimeout(1000);
  gone = await page.evaluate(()=>!document.getElementById('boot'));
  if (gone) break;
}
const err = await page.evaluate(()=>{const e=document.getElementById('error');return e&&e.style.display==='block'?e.textContent:null;});
console.log('boot removed:', gone, 'in', ((Date.now()-t0)/1000).toFixed(1)+'s');
console.log('error text:', err || 'none');
await page.screenshot({path:'shots/boot-test.png'});
console.log('--- console ---');
console.log(logs.slice(0,8).join('\n'));
await browser.close();
