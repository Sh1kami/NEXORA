import {createRequire} from 'node:module';
const {chromium}=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
const browser=await chromium.connectOverCDP('http://127.0.0.1:'+process.argv[2]);
try{
  const page=browser.contexts()[0].pages().find(candidate=>candidate.url().includes('tauri.localhost'));
  if(!page)throw new Error('NEXORA WebView2 unavailable');
  if(process.env.NEXORA_QA_GAME==='true'){
    await page.waitForFunction(async()=>{const workspace=await window.__TAURI_INTERNALS__.invoke('workspace');return workspace.game===true;},{},{timeout:30000});
    console.log('Game detection is active during managed model installation.');
  }
  await page.getByRole('button',{name:'NEXORA AI',exact:true}).click({timeout:30000});
  await page.getByRole('heading',{name:'NEXORA AI',exact:true}).waitFor({timeout:30000});
  await page.getByRole('button',{name:/^(Установить локальный ИИ|Скачать модель)$/}).click({timeout:60000});
  await page.getByRole('button',{name:'Проверить модель',exact:true}).click({timeout:1000000});
  await page.getByText('Модель отвечает',{exact:true}).waitFor({timeout:180000});
  console.log('Managed runtime and model installed by the signed application, CPU answer verified.');
}finally{await browser.close();}
