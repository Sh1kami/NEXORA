// In-process browser QA for the NEXORA launcher and its cross-origin handshake.
// This does not execute Tauri, launch VEXORA.exe, or use real market data.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {extname, sep} from 'node:path';
import {fileURLToPath} from 'node:url';

const {chromium}=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
const dist=new URL('../ui/dist/',import.meta.url);
const root=fileURLToPath(dist);
const mime={'.html':'text/html','.css':'text/css','.js':'application/javascript','.ttf':'font/ttf','.svg':'image/svg+xml'};
const token='offline-browser-fixture-123456789abcdef0123456789';
const listen=server=>new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
const origin=server=>'http://127.0.0.1:'+server.address().port;
const app=createServer(async(req,res)=>{
  try{
    const relative=new URL(req.url,'http://127.0.0.1').pathname.slice(1)||'index.html';
    const file=fileURLToPath(new URL(relative,dist));
    if(!file.startsWith(root.endsWith(sep)?root:root+sep))return res.writeHead(404).end();
    const bytes=await readFile(file);
    // Mirror the narrow iframe source policy expected in native NEXORA.
    res.writeHead(200,{'Content-Type':mime[extname(file)]??'application/octet-stream',
      'Content-Security-Policy':"frame-src http://127.0.0.1:*; object-src 'none'"}).end(bytes);
  }catch{res.writeHead(404).end();}
});
await listen(app);
const appOrigin=origin(app);
const child=createServer((req,res)=>{
  res.writeHead(200,{'Content-Type':'text/html','Content-Security-Policy':"frame-ancestors "+appOrigin});
  res.end('<!doctype html><html><body><h1>Offline VEXORA fixture</h1><script>'+
    'window.authCount=0;window.fixtureReady=()=>parent.postMessage({type:"vexora:ready",protocol:1},'+JSON.stringify(appOrigin)+');'+
    'addEventListener("message",e=>{if(e.source!==parent||e.origin!=='+JSON.stringify(appOrigin)+')return;'+
    'if(e.data?.type!=="vexora:auth"||e.data.protocol!==1)return;window.authCount++;'+
    'if(e.data.token==='+JSON.stringify(token)+'){document.body.dataset.authenticated="yes";'+
    'parent.postMessage({type:"vexora:authenticated",protocol:1},'+JSON.stringify(appOrigin)+')}});'+
    '</script></body></html>');
});
await listen(child);
let browser;
try{
  browser=await chromium.launch({
    executablePath:process.env.NEXORA_TEST_CHROMIUM||'/usr/bin/chromium',
    headless:true,args:['--no-sandbox'],
  });
  const page=await browser.newPage({viewport:{width:1280,height:800}});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(({token,childOrigin})=>{
    if(window!==window.top)return;
    const workspace={
      server:'Phoenix',nickname:'Fixture',accounts:[],archived:[],capital:'0',available:'0',
      deposits:[],goals:[],stock:[],trades:[],trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},
      farm:[],assets:[],days:[],achievements:[],game:false,advanced:false,templates:[],cloudActive:true,
      lastReconciliation:null, lastAccount:null,
    };
    window.fixture={state:'idle',invalid:false,hold:false,launches:0,stops:0,nativeSerial:0};
    window.__TAURI_INTERNALS__={transformCallback:()=>1,invoke:async(command,args)=>{
      if(command==='bootstrap')return {locale:new URL(location.href).searchParams.get('testLocale')??'ru',server:'Phoenix',cloudActive:true};
      if(command==='workspace')return workspace;
      if(command==='preferences')return {ui_experimental_glass:'0'};
      if(command==='action'&&args.name==='advanced'){workspace.advanced=args.data.enabled;return null;}
      if(command==='get_vexora_status')return {state:window.fixture.state,detail:null};
      if(command==='start_vexora'){
        const id=++window.fixture.nativeSerial;
        window.fixture.launches++;window.fixture.state='starting';
        if(window.fixture.hold)await new Promise(resolve=>setTimeout(resolve,500));
        if(id!==window.fixture.nativeSerial)throw Error('fixture start cancelled');
        window.fixture.state='running';
        return {url:window.fixture.invalid?'https://example.invalid/':childOrigin+'/',token,generation:'fixture-session'};
      }
      if(command==='stop_vexora'){window.fixture.stops++;window.fixture.nativeSerial++;window.fixture.state='idle';return {state:'idle',detail:null};}
      if(command==='update_command'&&args.name==='status')return {current_version:'0.6.0-rc.13'};
      if(command==='update_command'&&args.name==='check')return {status:'up_to_date'};
      if(command==='assistant'&&args.name==='services')return {storage:true,ai:true};
      return null;
    }};
  },{token,childOrigin:origin(child)});
  await page.goto(appOrigin);
  const bottom=page.locator('.bottom-nav');
  await bottom.getByRole('button',{name:'Ещё',exact:true}).click();
  await page.locator('.more-grid').getByRole('button',{name:'VEXORA',exact:true}).click();
  await page.getByRole('button',{name:'Открыть VEXORA'}).click();
  const iframe=page.locator('iframe[title="VEXORA"]');
  await iframe.waitFor({state:'attached'});
  let childFrame=await (await iframe.elementHandle()).contentFrame();
  await childFrame.waitForFunction(()=>typeof window.fixtureReady==='function');
  // Neither fake ready with incorrect Window nor correct Window + foreign
  // origin can solicit a bearer. An unsolicited acknowledgement also fails.
  await page.evaluate(childOrigin=>{
    const target=document.querySelector('iframe[title="VEXORA"]').contentWindow;
    const ready={type:'vexora:ready',protocol:1};
    window.dispatchEvent(new MessageEvent('message',{data:ready,origin:childOrigin,source:window}));
    window.dispatchEvent(new MessageEvent('message',{data:ready,origin:'http://127.0.0.1:1',source:target}));
    window.dispatchEvent(new MessageEvent('message',{data:{type:'vexora:authenticated',protocol:1},origin:childOrigin,source:target}));
  },origin(child));
  await page.waitForTimeout(150);
  assert.equal(await childFrame.evaluate(()=>window.authCount),0);
  assert.equal(await iframe.evaluate(node=>getComputedStyle(node).visibility),'hidden');
  await childFrame.evaluate(()=>window.fixtureReady());
  await page.locator('.module-status').filter({hasText:'Модуль подключён'}).waitFor();
  assert.equal(await childFrame.evaluate(()=>document.body.dataset.authenticated),'yes');
  assert.equal(await childFrame.evaluate(()=>window.authCount),1);
  assert.equal(await iframe.getAttribute('src'),origin(child)+'/');
  assert.equal(await iframe.getAttribute('sandbox'),'allow-scripts allow-same-origin allow-forms allow-downloads');
  assert.equal(await page.evaluate(value=>document.documentElement.outerHTML.includes(value)||
       JSON.stringify({...localStorage,...sessionStorage}).includes(value),token),false);
  // Simple and advanced navigation work without touching the finance fixture.
  await bottom.getByRole('button',{name:'Сегодня',exact:true}).click();
  assert.equal(await iframe.count(),0);
  assert.equal(await page.evaluate(()=>window.fixture.state),'running');
  await page.getByRole('button',{name:'Расширенный',exact:true}).click();
  await page.locator('.sidebar').getByRole('button',{name:'VEXORA',exact:true}).click();
  await iframe.waitFor({state:'attached'});
  childFrame=await (await iframe.elementHandle()).contentFrame();
  await childFrame.waitForFunction(()=>typeof window.fixtureReady==='function');
  await childFrame.evaluate(()=>window.fixtureReady());
  await page.locator('.module-status').filter({hasText:'Модуль подключён'}).waitFor();
  await page.getByRole('button',{name:'Остановить VEXORA'}).click();
  await page.getByRole('button',{name:'Открыть VEXORA'}).waitFor();
  assert.equal(await iframe.count(),0);
  assert.equal(await page.evaluate(()=>window.fixture.stops),1);
  // Cancellation during slow one-file startup cannot expose a late session.
  await page.evaluate(()=>{window.fixture.hold=true;});
  await page.getByRole('button',{name:'Открыть VEXORA'}).click();
  await page.locator('.module-status').filter({hasText:'Запускаем ядро…'}).waitFor();
  await page.getByRole('button',{name:'Остановить VEXORA'}).click();
  await page.getByRole('button',{name:'Открыть VEXORA'}).waitFor();
  await page.waitForTimeout(600);
  assert.equal(await iframe.count(),0);
  await page.evaluate(()=>{window.fixture.hold=false;});
  // Unsafe URL never enters DOM even when it came from a compromised fixture.
  await page.evaluate(()=>window.fixture.invalid=true);
  await page.getByRole('button',{name:'Открыть VEXORA'}).click();
  await page.getByRole('button',{name:'Подключиться заново'}).waitFor();
  assert.equal(await iframe.count(),0);
  await page.getByRole('button',{name:'Остановить VEXORA'}).click();
  await page.getByRole('button',{name:'Открыть VEXORA'}).waitFor();
  // Missing installation is explicit and the rest of NEXORA remains usable.
  await page.locator('.sidebar').getByRole('button',{name:'Сегодня',exact:true}).click();
  await page.evaluate(()=>{window.fixture.state='not_installed';window.fixture.invalid=false;});
  await page.locator('.sidebar').getByRole('button',{name:'VEXORA',exact:true}).click();
  await page.getByRole('button',{name:'Проверить наличие'}).waitFor();
  assert.equal(await iframe.count(),0);
  assert.equal(errors.length,0,errors.join('\n'));
  console.log('PASS VEXORA simple/advanced route, isolated token handshake, forged message and unsafe URL rejection, background reconnect, cancelled startup, stop and unavailable state.');
}finally{
  await browser?.close();
  app.close();child.close();
}
