// Build first. Chromium + synthetic Tauri IPC and synthetic audio; no real device,
// external model download, game, Google or model server is contacted.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile,mkdir} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {resolve,extname,sep,join} from 'node:path';
import {tmpdir} from 'node:os';
import {fileURLToPath} from 'node:url';
const root=resolve(fileURLToPath(new URL('../dist/',import.meta.url)));
const {chromium}=createRequire(new URL('../package.json',import.meta.url))('playwright-core');
const mime={'.html':'text/html','.css':'text/css','.js':'application/javascript','.ttf':'font/ttf','.woff2':'font/woff2','.svg':'image/svg+xml','.png':'image/png'};
const app=createServer(async(req,res)=>{
  try{
    const path=new URL(req.url,'http://127.0.0.1').pathname;
    const file=resolve(root,'.'+(path==='/'?'/index.html':path));
    if(!file.startsWith(root+sep))return res.writeHead(404).end();
    res.writeHead(200,{'Content-Type':mime[extname(file)]??'application/octet-stream'}).end(await readFile(file));
  }catch{res.writeHead(404).end();}
});
await new Promise(resolve=>app.listen(0,'127.0.0.1',resolve));
const origin='http://127.0.0.1:'+app.address().port;
const out=process.env.NEXORA_AI_QA_OUTPUT??join(tmpdir(),'nexora-ai-layout-smoke');
await mkdir(out,{recursive:true});
const raw='Что делать если мне госняка фэйт по 12-й ука? Хотя я просто рубил деревья';
const suggestion='Что делать если меня госник кафает по 12-й ука? Хотя я просто рубил деревья';
const names={ru:'Обновить список микрофонов',uk:'Оновити список мікрофонів',en:'Refresh microphone list',kk:'Микрофондар тізімін жаңарту'};
const browser=await chromium.launch({...(process.env.NEXORA_CHROMIUM_EXECUTABLE?{executablePath:process.env.NEXORA_CHROMIUM_EXECUTABLE}:{}),
  headless:true,args:['--no-sandbox','--disable-gpu','--disable-dev-shm-usage','--no-zygote','--use-fake-device-for-media-stream','--use-fake-ui-for-media-stream']});
try{
  for(const scenario of [
    {locale:'ru',width:1280,mode:'ready',devices:'ready',voice:true},
    {locale:'uk',width:1280,mode:'unavailable',devices:'hidden'},
    {locale:'en',width:700,mode:'failed',devices:'empty'},
    {locale:'kk',width:520,mode:'ready',devices:'failed'},
  ]){
    const page=await browser.newPage({viewport:{width:scenario.width,height:1000},deviceScaleFactor:1,reducedMotion:'reduce'});
    const errors=[];page.on('pageerror',error=>errors.push(error.message));
    await page.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
    await page.addInitScript(({scenario,raw,suggestion})=>{
      const staticIdentity={state:'locked',id:'1234',legacy:null,server:'Phoenix'};
      const workspace={server:'Phoenix',nickname:'Fixture AI',staticIdentity,accounts:[],archived:[],capital:'0',available:'0',deposits:[],goals:[],stock:[],trades:[],trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},farm:[],assets:[],days:[],achievements:[],game:false,advanced:true,templates:[],cloudActive:true,lastReconciliation:null,lastAccount:null};
      window.fixture={captureCalls:0,askCalls:0,deviceMode:scenario.devices,allowSetup:false,allowQuota:false,allowDevices:false};
      const f=window.fixture;f.online=true;
      Object.defineProperty(navigator,'onLine',{configurable:true,get:()=>f.online});
      const media=navigator.mediaDevices;
      const getUserMedia=media.getUserMedia.bind(media);
      media.getUserMedia=(...args)=>{f.captureCalls++;return getUserMedia(...args)};
      media.enumerateDevices=async()=>{
        while(!f.allowDevices)await new Promise(r=>setTimeout(r,20));
        if(f.deviceMode==='failed')throw Error('synthetic failure');
        if(f.deviceMode==='empty')return [];
        if(f.deviceMode==='hidden')return [{kind:'audioinput',deviceId:'',label:''}];
        return [{kind:'audioinput',deviceId:'default',label:'Default'}, {kind:'audioinput',deviceId:'mock-1',label:'Fixture USB microphone'}];
      };
      const setup={ram:32,vram:8,threads:16,running:scenario.mode==='ready',cloud:scenario.mode==='ready',cloudAuthenticated:true,recommended:'qwen2.5:1.5b',saved:null,freeGiB:64,cpuOnly:false,lowGame:true,allowGame:true,managedBackend:true,backends:{'qwen2.5:1.5b':'CPU'},models:[{id:'qwen2.5:1.5b',gb:1,min:4,installed:scenario.mode==='ready'},{id:'qwen2.5:7b',gb:5,min:8,installed:false}]};
      window.__TAURI_INTERNALS__={transformCallback:()=>1,invoke:async(command,args)=>{
        if(command==='bootstrap')return {locale:scenario.locale,server:'Phoenix',nickname:workspace.nickname,cloudActive:true};
        if(command==='workspace')return workspace;
        if(command==='preferences')return {ui_experimental_glass:'0',ui_fx_enabled:'0',ui_window_opacity:'100'};
        if(command==='action'&&args?.name==='profile_summary')return {id:'synthetic-profile',createdAt:1};
        if(command==='action'&&args?.name==='static-status')return staticIdentity;
        if(command==='cloud'&&args?.name==='session'){f.sessionCalls=(f.sessionCalls??0)+1;return {state:f.session??'online'};}
        if(command==='cloud'&&args?.name==='static-identity')return staticIdentity;
        if(command==='cloud'&&args?.name==='shared')return {pending:0};
        if(command==='assistant'&&args?.name==='services')return {storage:true,ai:true};
        if(command==='assistant'&&args?.name==='history')return [{question:'Historical question',result:{answer:'Historical answer',sources:[]}}, ...(f.askCalls?[{question:suggestion,result:{answer:'Synthetic answer',sources:[]}}]:[])];
        if(command==='assistant'&&args?.name==='setup'){
          while(!f.allowSetup)await new Promise(r=>setTimeout(r,20));
          if(scenario.mode==='failed')throw Error('synthetic setup failure');
          return setup;
        }
        if(command==='assistant'&&args?.name==='quota'){
          while(!f.allowQuota)await new Promise(r=>setTimeout(r,20));
          return {limit:100,remaining:80,reserved:0,used:20,cost:1,resetsAt:'2026-12-26T00:00:00Z',available:true};
        }
        if(command==='assistant'&&args?.name==='ask'){f.askCalls++;f.lastProvider=args.data.provider;return {answer:'Synthetic answer',sources:[]};}
        if(command==='speech'&&args?.name==='status')return {installed:true};
        if(command==='speech'&&args?.name==='transcribe'){assertNotUsed();return {text:raw,suggestion};}
        if(command==='update_command'&&args?.name==='status')return {current_version:'1.0.0-rc.1'};
        if(command==='get_vexora_status')return {state:'idle',detail:null};
        return null;
      }};
      function assertNotUsed(){f.transcribed=true;}
    },{scenario,raw,suggestion});
    await page.goto(origin+'/');
    await page.locator('.sidebar').getByRole('button',{name:'NEXORA AI',exact:true}).click();
    const local=page.getByTestId('ai-local-setup'),quota=page.getByTestId('ai-quota-setup'),device=page.getByTestId('voice-device-row');
    await local.waitFor();await device.waitFor();
    const dims=async()=>page.evaluate(()=>{
      const pick=selector=>{const el=document.querySelector(selector),r=el.getBoundingClientRect();return {x:Math.round(r.x),y:Math.round(r.y),width:Math.round(r.width),height:Math.round(r.height),bottom:Math.round(r.bottom)}};
      return {local:pick('[data-testid=ai-local-setup]'),quota:pick('[data-testid=ai-quota-setup]'),form:pick('form.glass.card'),device:pick('[data-testid=voice-device-row]')};
    });
    await page.getByText('Historical question',{exact:true}).count();
    assert.equal(await page.locator('section.legal-article').count(),0,'opening AI must not render a persisted answer');
    assert.equal(await page.locator('textarea').inputValue(),'','opening AI starts with an empty composer');
    assert.equal(await page.evaluate(()=>window.fixture.askCalls),0);
    const initial=await dims();
    assert.ok(initial.local.height>350);
    if(scenario.width>765){assert.equal(initial.local.height,initial.quota.height);assert.equal(initial.local.bottom,initial.quota.bottom);}
    assert.equal(await page.evaluate(()=>window.fixture.captureCalls),0);
    assert.ok(await device.locator('select').isDisabled());
    if(scenario.locale==='ru')await page.screenshot({path:join(out,'ai-initial-loading.png')});
    // Slow setup and device enumeration resolve independently; release quota later.
    await page.waitForTimeout(300);
    await page.evaluate(()=>{window.fixture.allowSetup=true;window.fixture.allowDevices=true});
    await local.locator('.ai-setup-body[aria-busy=false]').waitFor();
    await page.evaluate(()=>{window.fixture.allowQuota=true});
    await quota.locator('.ai-setup-body[aria-busy=false]').waitFor();
    await page.waitForFunction(()=>document.querySelector('[data-testid=voice-device-row] option')?.textContent&&!document.querySelector('[data-testid=voice-device-row] button')?.disabled);
    const loaded=await dims();
    assert.deepEqual(loaded.local,initial.local,'local card remains anchored');
    assert.deepEqual(loaded.quota,initial.quota,'quota card remains anchored');
    assert.equal(loaded.form.y,initial.form.y,'composer does not jump');
    assert.equal(loaded.device.height,initial.device.height,'microphone row is reserved');
    assert.equal(await page.evaluate(()=>window.fixture.captureCalls),0,'no implicit microphone permission/capture');
    assert.equal(await device.getByRole('button',{name:names[scenario.locale]}).count(),1);
    if(scenario.devices==='empty')assert.ok(await device.locator('select').isDisabled());
    if(scenario.mode==='failed')assert.ok(await local.getByRole('button',{name:'Refresh status'}).count());
    if(scenario.mode==='ready')assert.ok(await local.locator('option').count());
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    if(scenario.locale==='ru'){
      await device.locator('select').selectOption('mock-1');
      assert.equal(await page.evaluate(()=>localStorage.getItem('nexora-microphone')),'mock-1');
      await device.locator('select').selectOption('');
      await page.screenshot({path:join(out,'ai-ready.png')});
      // Actual browser media path uses a generated fake audio source.
      await page.getByRole('button',{name:'Голосовой ввод',exact:true}).click();
      await page.getByRole('button',{name:'Остановить',exact:true}).waitFor();
      await page.waitForTimeout(500);
      await page.getByRole('button',{name:'Остановить',exact:true}).click();
      await page.locator('textarea').waitFor();
      await page.waitForFunction(raw=>document.querySelector('textarea').value===raw,raw);
      assert.equal(await page.evaluate(()=>window.fixture.askCalls),0,'transcript not sent automatically');
      assert.ok(await page.getByText(suggestion,{exact:true}).count());
      await page.getByRole('button',{name:'Применить исправление'}).click();
      assert.equal(await page.locator('textarea').inputValue(),suggestion);
      assert.equal(await page.evaluate(()=>window.fixture.askCalls),0);
      await page.getByRole('button',{name:'Задать вопрос',exact:true}).click();
      await page.locator('section.legal-article').getByText('Synthetic answer').waitFor();
      assert.equal(await page.evaluate(()=>window.fixture.askCalls),1);
      assert.equal(await page.evaluate(()=>window.fixture.captureCalls),1);
      await page.getByRole('button',{name:'Облако',exact:true}).click();
      await page.locator('textarea').fill('Synthetic cloud question');
      assert.ok(await page.getByRole('button',{name:'Задать вопрос',exact:true}).isDisabled(),'cloud still requires consent');
      await page.locator('.ai-consent input').check();
      await page.getByRole('button',{name:'Задать вопрос',exact:true}).click();
      await page.waitForFunction(()=>window.fixture.askCalls===2);
      assert.equal(await page.evaluate(()=>window.fixture.lastProvider),'cloud');
      await page.getByRole('button',{name:'Локально',exact:true}).click();
      assert.equal(await page.locator('section.legal-article').count(),0,'provider change must not render historical answers');
      await page.evaluate(()=>{window.fixture.deviceMode='empty';navigator.mediaDevices.dispatchEvent(new Event('devicechange'))});
      await page.waitForFunction(()=>document.querySelector('[data-testid=voice-device-row] select').disabled);
      assert.equal((await dims()).device.height,loaded.device.height,'hotplug does not resize selector row');
      await page.evaluate(()=>{window.fixture.online=false;window.dispatchEvent(new Event('offline'))});
      await page.waitForFunction(()=>document.querySelector('.sidebar-profile')?.textContent.includes('Офлайн · нет связи'));
      assert.ok(await page.getByRole('button',{name:'Облако',exact:true}).isDisabled());
      await page.evaluate(()=>{window.fixture.online=true;window.fixture.session='signin';window.dispatchEvent(new Event('online'))});
      await page.waitForFunction(()=>document.querySelector('.sidebar-profile')?.textContent.includes('Офлайн · войдите снова'));
      assert.ok(await page.getByRole('button',{name:'Облако',exact:true}).isDisabled());
      assert.notEqual(await page.locator('.sidebar-profile .server-dot').getAttribute('data-state'),'ready');
      await page.evaluate(()=>{window.fixture.session='online';window.dispatchEvent(new Event('online'))});
      await page.waitForFunction(()=>document.querySelector('.sidebar-profile .server-dot')?.dataset.state==='ready');
      assert.ok(await page.getByRole('button',{name:'Облако',exact:true}).isEnabled());
      assert.equal(await page.evaluate(()=>window.fixture.askCalls),2,'reconnection never replays a request');
    }
    assert.deepEqual(errors,[]);
    await page.close();
    console.log('PASS',scenario.locale,scenario.mode,scenario.devices,scenario.width);
  }
}finally{await browser.close();app.close();}
