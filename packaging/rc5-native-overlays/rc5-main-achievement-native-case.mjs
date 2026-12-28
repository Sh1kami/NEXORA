// Real Tauri local fixture action only. No simulated entitlement or game input.
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {randomUUID} from 'node:crypto';
import path from 'node:path';
const {chromium}=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
const [,,port,account,mode]=process.argv;
assert.match(port,/^[1-9]\d{0,4}$/);assert.ok(Number(port)<=65535);
assert.equal(account,'release-qa-account');assert.ok(['unlock','recross','widget-zoom-130','widget-zoom-100'].includes(mode));
// The local CDP fixture is reachable only after the Python wrapper's protected
// hosted binding and disposable fixture checks. Reject accidental direct runs.
function assertHostedFixture(kind,version,container){
 const env=process.env;
 assert.equal(process.platform,'win32');
 for(const [key,value] of Object.entries({
  GITHUB_REPOSITORY:'Sh1kami/NEXORA',GITHUB_REPOSITORY_ID:'1493284579',
  GITHUB_REF:'refs/heads/main',GITHUB_ACTIONS:'true',RUNNER_ENVIRONMENT:'github-hosted',
  GITHUB_WORKFLOW_REF:'Sh1kami/NEXORA/.github/workflows/rc5-protected-native-test.yml@refs/heads/main',
  GITHUB_EVENT_NAME:'workflow_dispatch',GITHUB_RUN_ATTEMPT:'1',
 }))assert.equal(env[key],value);
 assert.match(env.GITHUB_SHA??'',/^[0-9a-f]{40}$/);
 assert.equal(env.GITHUB_SHA,env.GITHUB_WORKFLOW_SHA);
 assert.equal(env.GITHUB_SHA,env.RC5_APPROVED_CONTROLLER_SHA);
 assert.equal(env.RC5_NATIVE_FIXTURE_KIND,kind);
 assert.equal(env.RC5_NATIVE_FIXTURE_VERSION,version);
 const fixture=env.RC5_NATIVE_FIXTURE_ROOT;
 assert.ok(path.isAbsolute(fixture??'')&&path.isAbsolute(container??''));
 const below=(root,item)=>{const rel=path.relative(root,item);return rel!==''&&!path.isAbsolute(rel)&&rel!=='..'&&!rel.startsWith('..'+path.sep);};
 assert.ok(below(container,fixture),'Synthetic fixture must be below the disposable CI container');
 for(const key of ['LOCALAPPDATA','APPDATA','USERPROFILE','TEMP','TMP']){
  assert.ok(path.isAbsolute(env[key]??'')&&below(fixture,env[key]),'Non-isolated synthetic fixture path');
 }
 for(const key of ['HTTP_PROXY','HTTPS_PROXY','ALL_PROXY'])assert.equal(env[key],'http://127.0.0.1:1');
 assert.equal(env.NO_PROXY,'localhost,127.0.0.1');
 for(const key of ['NEXORA_GOOGLE_CLIENT_ID','NEXORA_GOOGLE_DESKTOP_SECRET','NEXORA_UPDATE_SIGNING_KEY','GH_TOKEN','GITHUB_TOKEN','QA_ARTIFACT_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN'])assert.ok(!env[key],'Unexpected credential in synthetic fixture');
}
const expectedVersion=process.env.RC5_NATIVE_FIXTURE_VERSION;
assert.ok(['1.0.0-rc.4','1.0.0-rc.5'].includes(expectedVersion));
const kind=mode.startsWith('widget-zoom-')?'widget-pair':'achievement';
if(kind==='achievement')assert.equal(expectedVersion,'1.0.0-rc.5');
assertHostedFixture(kind,expectedVersion,process.env.RUNNER_TEMP);
const browser=await chromium.connectOverCDP('http://127.0.0.1:'+port,{timeout:15000});
try{
 const page=browser.contexts()[0].pages().find(p=>!p.isClosed()&&p.url().startsWith('http://tauri.localhost/')&&!p.url().includes('view='));
 assert.ok(page,'Actual main WebView missing');
 await page.waitForFunction(()=>!!window.__TAURI_INTERNALS__?.invoke);
 const invoke=(name,args={})=>page.evaluate(([n,a])=>window.__TAURI_INTERNALS__.invoke(n,a),[name,args]);
 const app=await invoke('app_details');
 assert.equal(app.version,expectedVersion);
 assert.equal(app.revision,expectedVersion==='1.0.0-rc.4'?'47fa0a85dbcc':'6699a99e25f2');
 assert.equal(app.architecture,'x86_64');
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
