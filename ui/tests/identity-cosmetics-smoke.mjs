// Run after npm run build with IdentityCosmeticsEditor mounted in ProfileCenter.
// Uses only synthetic Tauri IPC and local assets; no real accounts or services.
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
const out=process.env.NEXORA_COSMETIC_QA_OUTPUT??join(tmpdir(),'nexora-identity-cosmetics-smoke');
await mkdir(out,{recursive:true});
let browser;
try{
  browser=await chromium.launch({...(process.env.NEXORA_CHROMIUM_EXECUTABLE?{executablePath:process.env.NEXORA_CHROMIUM_EXECUTABLE}:{}),
    headless:true,args:['--no-sandbox','--disable-gpu','--disable-dev-shm-usage','--no-zygote']});
  const page=await browser.newPage({viewport:{width:1280,height:920},deviceScaleFactor:1,reducedMotion:'no-preference'});
  const errors=[];page.on('pageerror',error=>errors.push(error.message));
  await page.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
  await page.addInitScript(()=>{
    const workspace={server:'Phoenix',nickname:'Aurora Preview',accounts:[],archived:[],capital:'0',available:'0',deposits:[],goals:[],stock:[],trades:[],trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},farm:[],assets:[],days:[],achievements:[],game:false,advanced:true,templates:[],cloudActive:true,lastReconciliation:null,lastAccount:null};
    const forged={gradient:'ember',glow:'bright',shimmer:'subtle',font:'display'};
    window.__fixture={entitled:true,style:null,saves:[],supportRequests:0};
    const player=(nickname,cosmetics,index)=>({nickname,cosmetics,server:'Phoenix',stats:{capital:String(500000-index*50000)},goals:[],last_work:null,last_sync:null});
    window.__TAURI_INTERNALS__={transformCallback:()=>1,invoke:async(command,args)=>{
      if(command==='bootstrap')return {locale:'ru',server:'Phoenix',nickname:workspace.nickname,cloudActive:true};
      if(command==='cloud'&&args?.name==='session')return {state:'online'};
      if(command==='workspace')return workspace;
      if(command==='preferences')return {ui_experimental_glass:'0',ui_fx_enabled:'1',ui_window_opacity:'100'};
      if(command==='action'&&args?.name==='profile_summary')return {id:'synthetic-profile',createdAt:1};
      if(command==='action'&&args?.name==='advanced'){workspace.advanced=args.data.enabled;return null;}
      if(command==='cloud'&&args?.name==='identity-style'){
        const fixture=window.__fixture;
        if(Object.hasOwn(args.data??{},'style')){
          fixture.saves.push(structuredClone(args.data));
          if(fixture.entitled)fixture.style=structuredClone(args.data.style);
        }
        return {entitled:fixture.entitled,style:fixture.entitled?fixture.style:null};
      }
      if(command==='cloud'&&args?.name==='directory')return {players:[
        player('Aurora Preview',window.__fixture.entitled?{owner:true,style:window.__fixture.style}:null,0),
        player('Plain User',{owner:false,supporter:'fake-owner',style:forged},1),
        player('Violet Supporter',{supporter:'legendary',style:{gradient:'violet',glow:'soft',shimmer:'none',font:'display'}},2)
      ],more:false};
      if(command==='cloud'&&args?.name==='public-static')return null;
      if(command==='cloud'&&args?.name==='shared')return {pending:0};
      if(command==='get_vexora_status')return {state:'idle',detail:null};
      if(command==='assistant'&&args?.name==='supporters'){window.__fixture.supportRequests++;return null;}
      if(command==='assistant'&&args?.name==='services')return {storage:true,ai:true};
      if(command==='update_command'&&args?.name==='status')return {current_version:'0.6.0-rc.14'};
      if(command==='update_command'&&args?.name==='check')return {status:'up_to_date'};
      return null;
    }};
  });
  const selectProfile=async()=>{await page.locator('.window-profile').click();await page.getByTestId('identity-style-editor').waitFor();};
  await page.goto(origin+'/');
  const sidebar=page.locator('.sidebar');
  await sidebar.getByRole('button',{name:'О программе',exact:true}).click();
  assert.equal(await sidebar.getByRole('button',{name:'Поддержать проект',exact:true}).count(),0);
  await page.getByRole('button',{name:'Сообщить об ошибке',exact:true}).waitFor();
  await page.getByRole('button',{name:'Простой',exact:true}).click();
  await page.locator('.bottom-nav').getByRole('button',{name:'Ещё',exact:true}).click();
  await page.locator('.more-grid').waitFor();
  assert.equal(await page.getByRole('button',{name:/Поддержать проект|Поддержка проекта/}).count(),0);
  await page.locator('.more-grid').getByRole('button',{name:'О программе',exact:true}).click();
  await page.getByRole('button',{name:'Сообщить об ошибке',exact:true}).waitFor();
  await page.getByRole('button',{name:'Расширенный',exact:true}).click();
  await selectProfile();
  const editor=page.getByTestId('identity-style-editor');
  await editor.getByRole('button',{name:'Аврора',exact:false}).click();
  await editor.getByRole('button',{name:'Яркое',exact:true}).click();
  await editor.getByRole('button',{name:'Плавно',exact:true}).click();
  await editor.getByRole('button',{name:'Noto Sans',exact:false}).click();
  const identity=editor.locator('.preview-name .identity');
  assert.equal(await identity.getAttribute('data-gradient'),'aurora');
  assert.equal(await identity.getAttribute('data-glow'),'bright');
  assert.equal(await identity.getAttribute('data-shimmer'),'subtle');
  assert.equal(await identity.getAttribute('data-font'),'noto');
  const text=identity.locator('.identity-text');
  // Explicitly exercise the shared FX contract independently of the app's
  // accessibility preference hydration; no animation if the switch is off.
  await page.evaluate(()=>{const html=document.documentElement;html.dataset.fx='on';html.dataset.effects='full';html.classList.remove('reduce-motion');html.dataset.glassIdle='0';html.dataset.glassAdaptive='0';});
  assert.notEqual(await text.evaluate(el=>getComputedStyle(el).animationName),'none');
  assert.notEqual(await text.evaluate(el=>getComputedStyle(el).textShadow),'none');
  await page.emulateMedia({reducedMotion:'reduce'});
  assert.equal(await text.evaluate(el=>getComputedStyle(el).animationName),'none');
  await page.emulateMedia({reducedMotion:'no-preference'});
  await page.evaluate(()=>document.documentElement.dataset.fx='off');
  assert.equal(await text.evaluate(el=>getComputedStyle(el).animationName),'none');
  assert.equal(await text.evaluate(el=>getComputedStyle(el).textShadow),'none');
  assert.notEqual(await text.evaluate(el=>getComputedStyle(el).backgroundImage),'none');
  await page.evaluate(()=>document.documentElement.dataset.fx='on');
  await editor.scrollIntoViewIfNeeded();
  await page.screenshot({path:join(out,'editor-desktop.png')});
  await editor.getByRole('button',{name:'Сохранить оформление',exact:true}).click();
  await editor.getByText('Оформление сохранено',{exact:true}).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__fixture.saves),[{style:{gradient:'aurora',glow:'bright',shimmer:'subtle',font:'noto'}}]);
  await page.getByRole('button',{name:'Игроки',exact:true}).click();
  const own=page.locator('.player-card').filter({hasText:'Aurora Preview'});
  await own.waitFor();
  assert.equal(await own.locator('.identity').getAttribute('data-gradient'),'aurora');
  assert.equal(await own.locator('.owner-badge').count(),1);
  assert.equal(await page.locator('.player-card').filter({hasText:'Plain User'}).locator('.identity').getAttribute('data-gradient'),'none');
  assert.equal(await page.locator('.player-card').filter({hasText:'Plain User'}).locator('.identity-badge').count(),0);
  await page.screenshot({path:join(out,'directory.png')});
  await selectProfile();
  assert.equal(await editor.locator('.identity').getAttribute('data-gradient'),'aurora');
  await page.setViewportSize({width:430,height:850});
  await editor.scrollIntoViewIfNeeded();
  assert.equal(await editor.evaluate(el=>el.scrollWidth<=el.clientWidth+1),true);
  await editor.screenshot({path:join(out,'editor-narrow.png')});
  await editor.getByRole('button',{name:'Сбросить',exact:true}).click();
  await page.evaluate(()=>window.__fixture.entitled=false);
  await editor.getByRole('button',{name:'Сохранить оформление',exact:true}).click();
  await editor.waitFor({state:'detached'});
  assert.deepEqual(await page.evaluate(()=>window.__fixture.saves.at(-1)),{style:null});
  // Reopen after revocation; the authenticated false reply cannot revive UI.
  await page.setViewportSize({width:1280,height:920});
  await page.getByRole('button',{name:'Игроки',exact:true}).click();
  await own.waitFor();
  assert.equal(await own.locator('.identity').getAttribute('data-gradient'),'none');
  await page.locator('.window-profile').click();
  await page.waitForTimeout(200);
  assert.equal(await editor.count(),0);
  assert.equal(await page.evaluate(()=>window.__fixture.supportRequests),0);
  assert.deepEqual(errors,[]);
  console.log('Stable navigation without donations, genuine help, owner cosmetic editor/save, directory, reduced motion, master FX, responsive and revocation smoke passed. Synthetic screenshots:',out);
}finally{await browser?.close();await new Promise(resolve=>app.close(resolve));}
