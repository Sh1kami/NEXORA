// Real Tauri local fixture action only. No simulated entitlement or game input.
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {randomUUID} from 'node:crypto';
const {chromium}=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
const [,,port,account,mode]=process.argv;
assert.match(port,/^[1-9]\d{0,4}$/);assert.ok(Number(port)<=65535);
assert.equal(account,'release-qa-account');assert.ok(['unlock','recross','widget-zoom-130','widget-zoom-100'].includes(mode));
const browser=await chromium.connectOverCDP('http://127.0.0.1:'+port,{timeout:15000});
try{
 const page=browser.contexts()[0].pages().find(p=>!p.isClosed()&&p.url().startsWith('http://tauri.localhost/')&&!p.url().includes('view='));
 assert.ok(page,'Actual main WebView missing');
 await page.waitForFunction(()=>!!window.__TAURI_INTERNALS__?.invoke);
 const invoke=(name,args={})=>page.evaluate(([n,a])=>window.__TAURI_INTERNALS__.invoke(n,a),[name,args]);
 const balance=async()=>BigInt((await invoke('workspace')).capital);
 const w=await invoke('workspace');assert.equal(w.server,'Phoenix');assert.equal(w.cloudActive,false);assert.equal(w.game,false);
 assert.ok(w.accounts.some(a=>a.id===account));
 const entry=(type,amount)=>invoke('action',{name:'entry',data:{type,account,amount,category:'Offline synthetic QA',requestId:randomUUID()}});
 if(mode.startsWith('widget-zoom-')){
  const zoom=mode==='widget-zoom-130'?1.3:1;
  const prefs=await invoke('preferences');const layout=JSON.parse(prefs.widgets_layout);
  assert.equal(layout.length,2);assert.equal(layout[0].enabled,true);assert.equal(layout[0].passthrough,true);
  assert.equal(layout[1].enabled,true);assert.equal(layout[1].passthrough,false);
  assert.equal(layout[1].zoom,zoom===1.3?1:1.3);layout[1].zoom=zoom;
  // Exact Settings.saveWidgets() path: real local preference then native apply.
  await invoke('action',{name:'preference',data:{key:'widgets_layout',value:JSON.stringify(layout)}});
  await invoke('native',{name:'widgets',data:{show:true}});
  const saved=JSON.parse((await invoke('preferences')).widgets_layout);assert.equal(saved[1].zoom,zoom);
 }
 else if(mode==='unlock'){assert.equal(await balance(),500n);await entry('income',999500);assert.equal(await balance(),1000000n);}
 else{assert.equal(await balance(),1000000n);await entry('expense',1);await entry('income',1);assert.equal(await balance(),1000000n);}
}finally{await browser.close();}
