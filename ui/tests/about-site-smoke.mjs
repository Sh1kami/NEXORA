// Build first. Full app entry point, mock Tauri IPC, no external browser or accounts.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {resolve,extname,sep} from 'node:path';
import {fileURLToPath} from 'node:url';
const native=await readFile(new URL('../../src/desktop/mod.rs',import.meta.url),'utf8');
assert.match(native,/"website"\s*=>\s*"https:\/\/sh1kami\.github\.io\/NEXORA\/",/,'native opener uses exact HTTPS allowlist entry');
assert.match(native,/"downloads"\s*=>\s*"https:\/\/sh1kami\.github\.io\/NEXORA\/#download",/);
assert.match(native,/"issues"\s*=>\s*"https:\/\/github\.com\/Sh1kami\/NEXORA\/issues\/new",/);
assert.match(native,/"suggestion"\s*=>\s*"https:\/\/github\.com\/Sh1kami\/NEXORA\/issues\/new\?title=Feature%20request%3A%20",/);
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
const browser=await chromium.launch({...(process.env.NEXORA_CHROMIUM_EXECUTABLE?{executablePath:process.env.NEXORA_CHROMIUM_EXECUTABLE}:{}),
  headless:true,args:['--no-sandbox','--disable-gpu','--disable-dev-shm-usage','--no-zygote']});
try{
  for(const [locale,about,official,simple,more] of [
    ['ru','О программе','Официальный сайт NEXORA','Простой','Ещё'],
    ['uk','Про програму','Офіційний сайт NEXORA','Простий','Ще'],
    ['en','About','Official NEXORA website','Simple','More'],
    ['kk','Бағдарлама туралы','NEXORA ресми сайты','Қарапайым','Қосымша'],
  ]){
    const page=await browser.newPage({viewport:{width:1280,height:900},deviceScaleFactor:1,reducedMotion:'reduce'});
    const errors=[];page.on('pageerror',error=>errors.push(error.message));
    await page.route('**/*',route=>route.request().url().startsWith(origin+'/')||route.request().url().startsWith('data:')?route.continue():route.abort());
    await page.addInitScript(locale=>{
      const staticIdentity={state:'locked',id:'1234',legacy:null,server:'Phoenix'};
      const workspace={server:'Phoenix',nickname:'Fixture About',staticIdentity,accounts:[],archived:[],capital:'0',available:'0',deposits:[],goals:[],stock:[],trades:[],trade:{in_stock:'0',revenue:'0',commission:'0',profit:'0',losses:'0',sales:0,profitable:0},farm:[],assets:[],days:[],achievements:[],game:false,advanced:true,templates:[],cloudActive:true,lastReconciliation:null,lastAccount:null};
      window.fixture={opener:[],fail:false};
      window.__TAURI_INTERNALS__={transformCallback:()=>1,invoke:async(command,args)=>{
        if(command==='bootstrap')return {locale,server:'Phoenix',nickname:workspace.nickname,cloudActive:true};
        if(command==='workspace')return workspace;
        if(command==='preferences')return {ui_experimental_glass:'0',ui_fx_enabled:'0',ui_window_opacity:'100'};
        if(command==='action'&&args?.name==='profile_summary')return {id:'synthetic-profile',createdAt:1};
        if(command==='action'&&args?.name==='static-status')return staticIdentity;
        if(command==='action'&&args?.name==='advanced'){workspace.advanced=args.data.enabled;return null;}
        if(command==='cloud'&&args?.name==='static-identity')return staticIdentity;
        if(command==='cloud'&&args?.name==='shared')return {pending:0};
        if(command==='assistant'&&args?.name==='services')return {storage:true,ai:true};
        if(command==='app_details')return {version:'1.0.0-rc.1',architecture:'x86_64',installed:true};
        if(command==='project_link'){window.fixture.opener.push(args);if(window.fixture.fail)throw Error('synthetic opener unavailable');return null;}
        if(command==='update_command'&&args?.name==='status')return {current_version:'1.0.0-rc.1'};
        if(command==='get_vexora_status')return {state:'idle',detail:null};
        return null;
      }};
    },locale);
    await page.goto(origin+'/');
    await page.locator('.sidebar').getByRole('button',{name:about,exact:true}).click();
    const button=page.getByRole('button',{name:official,exact:true});
    await button.waitFor();
    assert.deepEqual(await page.evaluate(()=>window.fixture.opener),[],'no opener on page entry');
    await button.click();
    assert.deepEqual(await page.evaluate(()=>window.fixture.opener),[{page:'website'}]);
    await page.locator('.mode-switch').getByRole('button',{name:simple,exact:true}).click();
    await page.locator('.bottom-nav').getByRole('button',{name:more,exact:true}).click();
    await page.locator('.more-grid').getByRole('button',{name:about,exact:true}).click();
    await button.waitFor();
    assert.equal(await page.evaluate(()=>window.fixture.opener.length),1,'no opener in simple mode until click');
    await button.click();
    assert.deepEqual(await page.evaluate(()=>window.fixture.opener),[{page:'website'},{page:'website'}]);
    const links={ru:['Скачать NEXORA','GitHub · Поставить звезду','Сообщить об ошибке','Предложить улучшение','GitHub откроется в браузере.'],uk:['Завантажити NEXORA','GitHub · Поставити зірку','Повідомити про помилку','Запропонувати покращення','GitHub відкриється у браузері.'],en:['Download NEXORA','GitHub · Star the project','Report an issue','Suggest an improvement','GitHub opens in your browser.'],kk:['NEXORA жүктеу','GitHub · Жұлдызша қою','Қате туралы хабарлау','Жақсарту ұсыну','GitHub браузерде ашылады.']}[locale];
    await page.getByText(links[4],{exact:false}).waitFor();
    for(const [index,target] of ['downloads','project','issues','suggestion'].entries()){
      await page.getByRole('button',{name:links[index],exact:true}).click();
      assert.deepEqual(await page.evaluate(()=>window.fixture.opener.at(-1)),{page:target},'only fixed allowlist intent; no private data');
    }
    assert.equal(await page.evaluate(()=>window.fixture.opener.length),6,'one manual intent per click');
    await page.evaluate(()=>{window.fixture.fail=true});
    await button.click();
    await page.getByRole('alert').filter({hasText:'synthetic opener unavailable'}).waitFor();
    assert.deepEqual(errors,[]);
    await page.close();
    console.log('PASS',locale,'advanced/simple/manual open/error');
  }
}finally{await browser.close();app.close();}
