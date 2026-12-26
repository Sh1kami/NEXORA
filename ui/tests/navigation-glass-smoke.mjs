// Real built NEXORA UI, synthetic Tauri transport only. No live account,
// game, financial journal, clipboard or network mutation.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile,mkdir} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {resolve,extname,sep,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {tmpdir} from 'node:os';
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
const out=process.env.NEXORA_NAV_QA_OUTPUT??join(tmpdir(),'nexora-navigation-glass');
await mkdir(out,{recursive:true});
async function fixture(page,locale='ru',activeFarm=false,advanced=false,variant={}){
  await page.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
  await page.addInitScript(({locale,activeFarm,advanced,variant})=>{
    const now=Math.floor(Date.now()/1000);
    const work={id:'farm-1',title:'Таксист',state:'Running',active_seconds:3660,account:'cash',income:'2400',expense:'400',net:'2000',hourly:'1967',comment:'',trips:[],needsConfirmation:false};
    const rows=[{id:'operation-demo',date:now,kind:3,amount:'400',debit:'Наличные',credit:null,debit_id:'cash',credit_id:null,category:'Заправка',comment:'Тестовый расход',version:1}];
    const workspace={server:'Phoenix',nickname:'Демо · QA',accounts:[
      {id:'cash',name:'Наличные',balance:'12000',available:true},
      {id:'bank',name:'Банк',balance:'18000',available:true},
      {id:'deposit',name:'Резерв',balance:'50000',available:false}
    ],capital:'80000',available:'30000',archived:[],deposits:[],goals:[],stock:[],trades:[],
      trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},
      farm:activeFarm?[work]:[],assets:[{asset:{id:'asset-1',title:'Автомобиль QA',category:'Транспорт',value:'10000'},rentals:[
        {id:'rent-1',renter:'Игрок QA',static_id:'1234',rate:'200',period_days:1,due:now+86400,ended:null,paid:'0',costs:'0'}]}],
      days:[{unix_day:Math.floor(now/86400),capital:'80000',available:'30000',income:'400',expense:'100',interest:'0',realized_trade:'0'}],
      achievements:[],game:false,advanced,templates:[],cloudActive:true,lastReconciliation:null,lastAccount:'cash',favoriteFarm:'Таксист',farmWidget:false,farmCaptureReady:false};
    const prefs={ui_experimental_glass:'1',ui_effects:'balanced',ui_window_opacity:'65',ui_fx_enabled:'1',ui_star_dismissed:'1',ui_reduced_motion:'0',ui_theme:'graphite'};
    Object.assign(workspace,variant.workspace??{});Object.assign(prefs,variant.prefs??{});
    const callbacks=new Map(),listeners=new Map();let next=1;
    const state=window.fixture={workspace,prefs,actions:[],native:[],rows,clipboard:null};
    Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:async value=>{state.clipboard=value;}}});
    state.emit=(event,payload)=>{for(const [id,entry] of listeners)if(entry.event===event)callbacks.get(entry.handler)?.({event,id,payload});};
    window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener(event,id){listeners.delete(id)}};
    window.__TAURI_INTERNALS__={transformCallback:fn=>{const id=next++;callbacks.set(id,fn);return id;},invoke:async(command,args)=>{
      if(command==='plugin:event|listen'){const id=next++;listeners.set(id,args);return id;}
      if(command==='plugin:event|unlisten'){listeners.delete(args.eventId);return null;}
      if(command==='bootstrap')return {locale,server:workspace.server,nickname:workspace.nickname,cloudActive:true,cloudPromptDismissed:true};
      if(command==='workspace')return structuredClone(workspace);
      if(command==='preferences')return {...prefs};
      if(command==='history')return structuredClone(rows);
      if(command==='action'){
        const {name,data}=args;state.actions.push({name,data:structuredClone(data)});
        if(name==='advanced'){workspace.advanced=data.enabled;return null;}
        if(name==='preference'){prefs[data.key]=data.value;return null;}
        if(name==='analytics')return {days:workspace.days,categories:[]};
        if(name==='entry'){
          const delta=Number(String(data.amount).replace(/\s/g,''))*(data.type==='expense'?-1:1);
          const posting=workspace.accounts.find(a=>a.id===(data.unified?'bank':data.account));
          posting.balance=String(Number(posting.balance)+delta);
          workspace.available=String(Number(workspace.available)+delta);workspace.capital=String(Number(workspace.capital)+delta);
          return null;
        }
        if(name==='stock-buy'){
          workspace.stock.push({id:'stock-1',name:data.title,units:Number(data.units),cost:String(Number(String(data.amount).replace(/\s/g,''))*Number(data.units))});return 'stock-1';
        }
        if(name==='farm-state'){
          const session=workspace.farm.find(item=>item.id===data.id);
          if(session){session.state=data.state===1?'Paused':data.state===0?'Running':'Finished';}
          return null;
        }
        if(name==='rental-payments')return [];
        return null;
      }
      if(command==='native'){state.native.push({name:args.name,data:structuredClone(args.data)});return null;}
      if(command==='farm_capture'){
        if(args.name==='resources-index')return [];
        if(args.name==='status')return {ready:false,session:null,activeJob:null,config:{slots:[],interval:3,maxDelta:1000000,delivery:false,reportRegion:null},capability:{mode:'manual',balance:false,report:null},status:null};
        return null;
      }
      if(command==='cloud'&&args.name==='session'&&variant.session)return {state:variant.session};
      if(command==='cloud'&&args.name==='directory')return {players:[{nickname:'Игрок QA',server:'Phoenix',static_id:'3795',stats:{achievements:'2'},goals:[],cosmetics:null}],more:false};
      if(command==='cloud'&&args.name==='status')return {available:false,enabled:false,connected:false,staged:false,status:{pending:0,conflicts:0},conflicts:[],stockRejections:[]};
      if(command==='google_drive'&&args.name==='status')return {available:false,connected:false};
      if(command==='get_vexora_status')return {state:'idle',detail:null};
      if(command==='legal'){
        if(args.name==='catalog')return {titles:[],snapshots:[]};
        if(args.name==='refresh-status')return {checked:0,unavailable:0,archiveStale:true};
        return [];
      }
      if(command==='assistant'&&args.name==='history')return [];
      if(command==='assistant'&&args.name==='setup')return {ram:32,vram:7,threads:16,running:false,cloud:false,cloudAuthenticated:false,recommended:null,saved:null,freeGiB:100,cpuOnly:false,lowGame:false,allowGame:false,managedBackend:false,backends:{},models:[]};
      if(command==='speech'&&args.name==='status')return {installed:false};
      if(command==='assistant'&&args.name==='services')return {storage:true,ai:true};
      if(command==='update_command'&&args.name==='status')return {current_version:'0.6.0'};
      if(command==='update_command'&&args.name==='check')return {status:'up_to_date'};
      return null;
    }};
  },{locale,activeFarm,advanced,variant});
}
async function screenshot(page,name){
  await page.screenshot({path:join(out,name+'.png'),animations:'disabled',omitBackground:false});
}
async function noOverflow(page){
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1),true);
  assert.equal(await page.locator('.workspace').evaluate(el=>el.scrollWidth<=el.clientWidth+1),true);
}
const button=(scope,name)=>scope.getByRole('button',{name,exact:true});
const dialog=page=>page.locator('dialog[open]');
async function cancel(page){await dialog(page).getByRole('button',{name:'Отмена',exact:true}).click();await dialog(page).waitFor({state:'hidden'});}

let browser;
try{
  browser=await chromium.launch({executablePath:process.env.NEXORA_CHROMIUM_EXECUTABLE,headless:true,args:['--no-sandbox','--disable-dev-shm-usage']});
  const errors=[];
  const page=await browser.newPage({viewport:{width:1280,height:850},deviceScaleFactor:1.25});page.setDefaultTimeout(10000);
  page.on('pageerror',e=>errors.push(e.message));
  await fixture(page,'ru',false,false);await page.goto(origin+'/');await page.locator('.simple-dashboard').waitFor();
  const baseline=process.env.NEXORA_BASELINE==='1';
  const nav=page.locator('.bottom-nav');
  const alpha=async(selector,name)=>{
    const box=await page.locator(selector).boundingBox();
    const target=selector==='.sidebar'?{x:box.x+box.width/2,y:box.y+8}:{x:box.x+box.width/5,y:box.y+box.height/2};
    const png=await page.screenshot({path:join(out,name+'.png'),omitBackground:true,animations:'disabled'});
    const result=await page.evaluate(async({box,target,selector,bytes})=>{
      const image=new Image();image.src='data:image/png;base64,'+bytes;await image.decode();
      const c=document.createElement('canvas');c.width=image.width;c.height=image.height;
      const g=c.getContext('2d');g.drawImage(image,0,0);
      const at=(x,y)=>Array.from(g.getImageData(Math.round(x*devicePixelRatio),Math.round(y*devicePixelRatio),1,1).data);
      const surface=document.querySelector(selector);
      return {pixel:at(target.x,target.y),canvas:selector==='.sidebar'?at(box.x+box.width+5,target.y):at(box.x+box.width/2,box.y-6),optics:surface.matches('.lg-host')||!!surface.querySelector('.lg-pane'),filter:getComputedStyle(surface).backdropFilter};
    },{box,target,selector,bytes:png.toString('base64')});
    console.log(name,result);
    if(!baseline){assert.equal(result.optics,false);assert.equal(result.filter,'none');assert.ok(result.pixel[3]<224,JSON.stringify(result));}
  };
  await page.waitForTimeout(500);
  await alpha('.bottom-nav','simple-balanced');
  if(!baseline){
    const pill=await nav.evaluate(e=>({radius:getComputedStyle(e,'::before').borderRadius,duration:getComputedStyle(e,'::before').transitionDuration,background:getComputedStyle(e,'::before').backgroundImage}));
    assert.equal(pill.radius,'999px');assert.equal(pill.duration,'0.28s');assert.match(pill.background,/gradient/);
    await nav.getByRole('button',{name:'Цели',exact:true}).click();
    await page.waitForTimeout(350);
    const alignment=await nav.evaluate(e=>{
      const target=e.querySelector('button.active').getBoundingClientRect(),bounds=e.getBoundingClientRect(),p=getComputedStyle(e,'::before'),matrix=new DOMMatrixReadOnly(p.transform);
      return Math.abs(target.left-(bounds.left+parseFloat(p.left)+matrix.m41+e.clientLeft));
    });
    assert.ok(alignment<=2, 'moving capsule aligned with clicked tab: '+alignment);
    await page.evaluate(()=>document.documentElement.dataset.effects='minimal');
    assert.equal(await nav.evaluate(e=>getComputedStyle(e,'::before').transitionDuration),'0s');
    await page.evaluate(()=>document.documentElement.dataset.effects='balanced');
    await nav.getByRole('button',{name:'Сегодня',exact:true}).click();await page.locator('.simple-dashboard').waitFor();
    await page.locator('.simple-server').click();await page.locator('#settings-server').waitFor();
    assert.equal(await page.locator('#settings-server').evaluate(e=>document.activeElement===e),true);
    assert.equal(await page.evaluate(()=>window.fixture.actions.some(a=>a.name==='server')),false);
  }
  await page.getByRole('button',{name:'Расширенный',exact:true}).click();await page.locator('.sidebar').waitFor();
  for(const mode of ['balanced','minimal','high']){
    await page.evaluate(mode=>document.documentElement.dataset.effects=mode,mode);await page.waitForTimeout(250);
    await alpha('.sidebar','advanced-'+mode);
  }
  const sidebar=page.locator('.sidebar');
  for(const name of ['История','Расходы','Имущество','Цели','Перекуп','Склад','Фарм','Аренда','Баланс','Доходы','Аналитика','Достижения','Игроки','Рейтинги','Настройки','Правовой центр','NEXORA AI','Мой профиль','Виджеты','О программе']){
    const route=sidebar.getByRole('button',{name,exact:true});
    if(!await route.count())continue;
    await route.click();await page.waitForTimeout(250);await noOverflow(page);
    const bounds=await page.locator('.workspace-content .page-enter').evaluateAll(nodes=>nodes.flatMap(node=>Array.from(node.children).filter(el=>el.getBoundingClientRect().height>0).map(el=>({cls:el.className,top:el.getBoundingClientRect().top,bottom:el.getBoundingClientRect().bottom}))));
    console.log(name,JSON.stringify(bounds));
    if(name==='Имущество'){
      const gap=await page.locator('.page-enter>.page-actions').evaluate(el=>el.getBoundingClientRect().top-el.previousElementSibling.getBoundingClientRect().bottom);
      console.log('property gap',gap);if(!baseline)assert.ok(gap>=10);await screenshot(page,'property');
    }
    if(name==='Расходы'){
      const summary=page.locator('details.disclosure.card summary').first();await summary.waitFor();
      const pad=await summary.evaluate(el=>el.getBoundingClientRect().left-el.parentElement.getBoundingClientRect().left);
      console.log('disclosure pad',pad);if(!baseline)assert.ok(pad>=12);
      await summary.focus();await page.keyboard.press('Enter');assert.equal(await summary.evaluate(e=>e.parentElement.open),true);await screenshot(page,'expenses');
    }
    if(name==='Игроки'){
      const player=page.getByRole('button',{name:/Игрок QA/}).first();await player.waitFor();
      await player.click();const dlg=page.locator('dialog[open]');await dlg.waitFor();
      const gap=await dlg.locator('.dialog-header').evaluate(e=>e.nextElementSibling.getBoundingClientRect().top-e.getBoundingClientRect().bottom);
      console.log('player dialog gap',gap);if(!baseline)assert.ok(gap>=12);
      await screenshot(page,'player-dialog');await dlg.getByRole('button',{name:'Закрыть',exact:true}).click();
    }
    if(name==='История'){
      const field=page.locator('.toolbar input').first(),select=page.locator('.toolbar select').first();
      for(const control of [field,select]){
        await control.waitFor();await control.focus();
        const style=await control.evaluate(e=>({fill:getComputedStyle(e).backgroundImage,wrapper:getComputedStyle(e.parentElement).backgroundImage,focused:document.activeElement===e,color:getComputedStyle(e).color}));
        console.log('field style',style);if(!baseline)assert.ok(style.focused&&(style.fill.includes('gradient')||style.wrapper.includes('gradient')));
      }
      // Project the actual transparent pixels over a worst-case white desktop,
      // without modifying or hiding any live layer. The foreground is the
      // control's computed text color, not an assumed palette.
      const png=await page.screenshot({path:join(out,'history-fields.png'),omitBackground:true,animations:'disabled'});
      for(const control of [field,select]){
        const box=await control.boundingBox();
        const contrast=await control.evaluate(async(e,{box,bytes})=>{
          const image=new Image();image.src='data:image/png;base64,'+bytes;await image.decode();
          const canvas=document.createElement('canvas');canvas.width=image.width;canvas.height=image.height;
          const ctx=canvas.getContext('2d');ctx.drawImage(image,0,0);
          const px=Array.from(ctx.getImageData(Math.round((box.x+box.width*.65)*devicePixelRatio),Math.round((box.y+7)*devicePixelRatio),1,1).data);
          const a=px[3]/255,background=px.slice(0,3).map(v=>v*a+255*(1-a));
          const text=getComputedStyle(e).color.match(/[0-9.]+/g).slice(0,3).map(Number);
          const luminance=values=>values.map(v=>{const x=v/255;return x<=.04045?x/12.92:((x+.055)/1.055)**2.4;}).reduce((sum,v,i)=>sum+v*[.2126,.7152,.0722][i],0);
          const l=[luminance(text),luminance(background)].sort((a,b)=>a-b);
          return {pixel:px,contrast:(l[1]+.05)/(l[0]+.05)};
        },{box,bytes:png.toString('base64')});
        console.log('field white backdrop contrast',contrast);if(!baseline){assert.ok(contrast.pixel[3]<255);assert.ok(contrast.contrast>=4.5);}
      }
      if(await page.evaluate(()=>CSS.supports('appearance','base-select'))){
        await select.click();await page.waitForTimeout(150);
        const picker=await select.evaluate(e=>({open:e.matches(':open'),fill:getComputedStyle(e,'::picker(select)').backgroundImage}));
        console.log('CSS select picker',picker);if(!baseline){assert.equal(picker.open,true);assert.match(picker.fill,/gradient/);}
        await screenshot(page,'history-select-picker');await page.keyboard.press('Escape');
      }

      const trigger=page.locator('.row-menu-trigger').first();await trigger.waitFor();
      await trigger.focus();await page.keyboard.press('Enter');const menu=page.locator('.row-menu-popover:popover-open');await menu.waitFor();
      const fill=await menu.evaluate(e=>getComputedStyle(e).backgroundImage);
      if(!baseline)assert.match(fill,/gradient/);
      await screenshot(page,'history-menu');await page.keyboard.press('Escape');await menu.waitFor({state:'hidden'});
    }
  }
  await page.getByRole('button',{name:'Простой',exact:true}).click();
  await page.locator('.bottom-nav').getByRole('button',{name:'Ещё',exact:true}).click();
  await page.getByRole('button',{name:'Имущество',exact:true}).click();await page.locator('.page-enter>.page-actions').waitFor();
  const simpleGap=await page.locator('.page-enter>.page-actions').evaluate(el=>el.getBoundingClientRect().top-el.previousElementSibling.getBoundingClientRect().bottom);
  console.log('simple property gap',simpleGap);if(!baseline)assert.ok(simpleGap>=10);
  await screenshot(page,'simple-property');
  await page.setViewportSize({width:680,height:650});await page.waitForTimeout(150);await noOverflow(page);await screenshot(page,'compact');
  // Expanded, localized sidebar status and inset glass must stay inside the
  // real WebView layout, not be made invisible to hide overflow.
  for(const variant of [
    {locale:'ru',width:1280,height:850,opacity:'65',effects:'balanced',session:'signin',nickname:'Демо · тестовый профиль',status:'Офлайн · войдите снова',theme:'graphite'},
    {locale:'uk',width:920,height:650,opacity:'65',effects:'balanced',session:'unconfirmed',nickname:'ДужеДовгийТестовийПрофіль123',status:'Офлайн · вхід не підтверджено',theme:'violet',liquid:'0'},
    {locale:'en',width:1024,height:700,opacity:'15',effects:'high',session:'unconfirmed',nickname:'LongTestNicknameWithoutSpaces',status:'Offline · sign-in unconfirmed',theme:'ocean'},
    {locale:'kk',width:940,height:650,opacity:'15',effects:'minimal',session:'signin',nickname:'ҰзынСынақПайдаланушы',status:'Офлайн · қайта кіріңіз',theme:'ember'},
  ]){
    const sample=await browser.newPage({viewport:{width:variant.width,height:variant.height},deviceScaleFactor:1.25});
    sample.setDefaultTimeout(10000);sample.on('pageerror',e=>errors.push(e.message));
    await fixture(sample,variant.locale,false,true,{session:variant.session,workspace:{nickname:variant.nickname},prefs:{ui_window_opacity:variant.opacity,ui_effects:variant.effects,ui_theme:variant.theme,ui_experimental_glass:variant.liquid??'1'}});
    await sample.goto(origin+'/');await sample.locator('.sidebar-profile').waitFor();await sample.waitForFunction(status=>document.querySelector('.sidebar-profile small')?.textContent.includes(status),variant.status);
    await sample.waitForTimeout(300);
    const pixels=await sample.screenshot({path:join(out,'sidebar-tint-'+variant.locale+'.png'),omitBackground:true,animations:'disabled'});
    const result=await sample.evaluate(async({bytes,status})=>{
      const image=new Image();image.src='data:image/png;base64,'+bytes;await image.decode();
      const canvas=document.createElement('canvas');canvas.width=image.width;canvas.height=image.height;const g=canvas.getContext('2d');g.drawImage(image,0,0);
      const at=(x,y)=>Array.from(g.getImageData(Math.round(x*devicePixelRatio),Math.round(y*devicePixelRatio),1,1).data);
      const sidebar=document.querySelector('.sidebar'),profile=document.querySelector('.sidebar-profile'),small=profile.querySelector('small'),active=sidebar.querySelector('nav button.active');
      const sr=sidebar.getBoundingClientRect(),pr=profile.getBoundingClientRect(),st=small.getBoundingClientRect(),ar=active.getBoundingClientRect();
      const range=document.createRange();range.selectNodeContents(small);
      const rects=Array.from(range.getClientRects()).map(r=>({left:r.left,right:r.right,top:r.top,bottom:r.bottom}));
      const rail=at(sr.left+sr.width/2,sr.top+9),background=at(sr.right+5,sr.top+9),inset=at(pr.right-7,pr.top+pr.height/2),activePixel=at(ar.right-10,ar.top+ar.height/2);
      const card=document.querySelector('.finance-panel,.workspace .glass.card'),cr=card?.getBoundingClientRect();
      const cardPixel=cr?at(cr.left+12,cr.top+12):null;
      const cv=document.createElement('canvas');cv.width=cv.height=1;const ctx=cv.getContext('2d');ctx.fillStyle=getComputedStyle(small).color;ctx.fillRect(0,0,1,1);const fg=Array.from(ctx.getImageData(0,0,1,1).data).slice(0,3);
      const white=p=>p.slice(0,3).map(v=>v*p[3]/255+255*(1-p[3]/255));
      const lum=rgb=>rgb.map(v=>{const x=v/255;return x<=.04045?x/12.92:((x+.055)/1.055)**2.4}).reduce((v,c,i)=>v+c*[.2126,.7152,.0722][i],0);
      const contrast=(a,b)=>{const l=[lum(a),lum(b)].sort((a,b)=>a-b);return(l[1]+.05)/(l[0]+.05)};
      const contained=rects.every(r=>r.left>=pr.left-1&&r.right<=pr.right+1&&r.top>=pr.top-1&&r.bottom<=pr.bottom+1);
      return {status:small.textContent,contained,overflow:small.scrollWidth-small.clientWidth,title:profile.title,rail,background,inset,activePixel,cardPixel,contrast:contrast(fg,white(inset)),railDarkness:lum(white(background))-lum(white(rail)),insetDarkness:lum(white(rail))-lum(white(inset)),filter:getComputedStyle(sidebar).backdropFilter,optics:sidebar.matches('.lg-host')||!!sidebar.querySelector('.lg-pane'),sidebarOverflow:sidebar.scrollWidth-sidebar.clientWidth,smallWidth:st.width};
    },{bytes:pixels.toString('base64'),status:variant.status});
    console.log('sidebar-localized',variant.locale,JSON.stringify(result));
    if(!baseline){
      assert.ok(result.status.includes(variant.status));assert.ok(result.contained,JSON.stringify(result));assert.ok(result.overflow<=1);assert.ok(result.sidebarOverflow<=1);assert.ok(result.title.includes(variant.nickname)&&result.title.includes(variant.status));assert.ok(result.rail[3]>=result.background[3]+14);assert.ok(result.rail[3]<255);assert.ok(result.inset[3]>result.rail[3]);assert.ok(result.railDarkness>.065);assert.ok(result.contrast>=4.5,JSON.stringify(result));assert.equal(result.filter,'none');assert.equal(result.optics,false);
      await noOverflow(sample);
      if(variant.locale==='ru'){
        const collapse=sample.locator('.collapse-sidebar');await collapse.click();await sample.locator('.sidebar-profile').waitFor({state:'hidden'});await collapse.click();await sample.locator('.sidebar-profile').waitFor();
        assert.ok((await sample.locator('.sidebar-profile small').textContent()).includes(variant.status));
        await sample.locator('.sidebar-profile').click();await sample.locator('.workspace .card').first().waitFor();
        await sample.setViewportSize({width:680,height:650});await sample.locator('.sidebar-profile').waitFor({state:'hidden'});await noOverflow(sample);
      }
    }
    await sample.close();
  }
  // Low-opacity simple mode retains a distinct bottom rail with the real
  // dashboard and the overlay-free native navigation fallback.
  const simpleLow=await browser.newPage({viewport:{width:800,height:680},deviceScaleFactor:1.25});simpleLow.setDefaultTimeout(10000);
  simpleLow.on('pageerror',e=>errors.push(e.message));await fixture(simpleLow,'en',false,false,{session:'offline',prefs:{ui_window_opacity:'15',ui_effects:'balanced',ui_theme:'forest',ui_experimental_glass:'0'}});
  await simpleLow.goto(origin+'/');await simpleLow.locator('.bottom-nav').waitFor();await simpleLow.waitForTimeout(250);
  const simplePng=await simpleLow.screenshot({path:join(out,'simple-low-opacity.png'),omitBackground:true,animations:'disabled'});
  const simpleRail=await simpleLow.evaluate(async bytes=>{const im=new Image();im.src='data:image/png;base64,'+bytes;await im.decode();const c=document.createElement('canvas');c.width=im.width;c.height=im.height;const g=c.getContext('2d');g.drawImage(im,0,0);const n=document.querySelector('.bottom-nav'),b=n.getBoundingClientRect();const at=(x,y)=>Array.from(g.getImageData(Math.round(x*devicePixelRatio),Math.round(y*devicePixelRatio),1,1).data);return {rail:at(b.x+b.width/2,b.y+5),canvas:at(b.x+b.width/2,b.y-5),filter:getComputedStyle(n).backdropFilter,optics:n.matches('.lg-host')||!!n.querySelector('.lg-pane')};},simplePng.toString('base64'));
  console.log('simple-low-opacity',simpleRail);if(!baseline){assert.ok(simpleRail.rail[3]>=simpleRail.canvas[3]+14&&simpleRail.rail[3]<255);assert.equal(simpleRail.filter,'none');assert.equal(simpleRail.optics,false);await noOverflow(simpleLow);}
  await simpleLow.close();
  // Minimum native dimensions, minimum window opacity and reduced effects:
  // contrast from actual transparent pixels composited over a white desktop.
  for(const advanced of [true,false]){
    const narrow=await browser.newPage({viewport:{width:600,height:450},deviceScaleFactor:1.25});narrow.setDefaultTimeout(10000);
    narrow.on('pageerror',e=>errors.push(e.message));
    await fixture(narrow,'ru',false,advanced,{prefs:{ui_window_opacity:'15',ui_effects:'minimal'}});
    await narrow.goto(origin+'/');
    if(advanced)await narrow.locator('.sidebar').getByRole('button',{name:'История',exact:true}).click();
    else{await narrow.locator('.bottom-nav').getByRole('button',{name:'Ещё',exact:true}).click();await narrow.getByRole('button',{name:'История',exact:true}).click();}
    await narrow.waitForTimeout(300);
    for(const control of [narrow.locator('.toolbar input').first(),narrow.locator('.toolbar select').first()]){
      await control.scrollIntoViewIfNeeded();
      const box=await control.boundingBox(),png=await narrow.screenshot({omitBackground:true,animations:'disabled'});
      const result=await control.evaluate(async(e,{box,bytes})=>{
        const im=new Image();im.src='data:image/png;base64,'+bytes;await im.decode();
        const c=document.createElement('canvas');c.width=im.width;c.height=im.height;const ctx=c.getContext('2d');ctx.drawImage(im,0,0);
        const pixel=Array.from(ctx.getImageData(Math.round((box.x+box.width*.65)*devicePixelRatio),Math.round((box.y+7)*devicePixelRatio),1,1).data);
        const a=pixel[3]/255,bg=pixel.slice(0,3).map(v=>v*a+255*(1-a)),rgb=s=>s.match(/[0-9.]+/g).slice(0,3).map(Number);
        const lum=values=>values.map(v=>{const x=v/255;return x<=.04045?x/12.92:((x+.055)/1.055)**2.4;}).reduce((sum,v,i)=>sum+v*[.2126,.7152,.0722][i],0);
        const contrast=fg=>{const l=[lum(fg),lum(bg)].sort((a,b)=>a-b);return(l[1]+.05)/(l[0]+.05)};
        return {tag:e.tagName,pixel,text:contrast(rgb(getComputedStyle(e).color)),placeholder:e instanceof HTMLInputElement?contrast(rgb(getComputedStyle(e,'::placeholder').color)):null};
      },{box,bytes:png.toString('base64')});
      console.log('minimum native field contrast',advanced,result);
      if(!baseline){assert.ok(result.pixel[3]<255);assert.ok(result.text>=4.5,JSON.stringify(result));if(result.placeholder!==null)assert.ok(result.placeholder>=4.5,JSON.stringify(result));}
    }
    await noOverflow(narrow);await narrow.close();
  }
  console.log('page errors',errors);if(!baseline)assert.deepEqual(errors,[]);
  console.log('PASS navigation, field menu, property and disclosure geometry; screenshots:',out);
}finally{await browser?.close();app.close();}
