import { createRequire } from 'node:module';
import { spawn } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { resolve } from 'node:path';
import assert from 'node:assert/strict';
const {chromium}=createRequire(new URL('../ui/package.json',import.meta.url))('playwright-core');
const root=resolve(import.meta.dirname,'..');
const output=resolve(root,process.env.NEXORA_WEBSITE_CAPTURE_DIR??'target/website-shots');mkdirSync(output,{recursive:true});
const server=spawn(process.execPath,[resolve(root,'website/node_modules/vite/bin/vite.js'),'preview','--host','127.0.0.1','--port','4187','--strictPort'],{cwd:resolve(root,'website'),windowsHide:true,stdio:'ignore'});
const address='http://127.0.0.1:4187/NEXORA/';
let browser;
try{
  for(let attempt=0;attempt<50;attempt++){try{if((await fetch(address)).ok)break;}catch{}await new Promise(resolve=>setTimeout(resolve,200));}
  browser=await chromium.launch({executablePath:process.env.EDGE_PATH??'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',headless:true,args:['--disable-background-networking']});
  for(const [width,height] of [[1440,900],[1024,768],[768,1024],[390,844]]){
    const page=await browser.newPage({viewport:{width,height}});
    const errors=[];page.on('pageerror',error=>errors.push(error.message));
    await page.goto(address);await page.locator('.hero h1').waitFor();
    assert.deepEqual(await page.locator('.app-frame img').evaluate(async img=>{await img.decode();return [img.naturalWidth,img.naturalHeight];}),[2560,1600]);
    await page.waitForFunction(()=>document.querySelector('.app-frame.lg-host .lg-view')&&Array.from(document.querySelectorAll('feDisplacementMap')).some(node=>Number(node.getAttribute('scale'))!==0));
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1),true);
    await page.screenshot({path:resolve(output,`hero-${width}.png`)});
    await page.locator('#demo').scrollIntoViewIfNeeded();await page.getByRole('tab',{name:'Фарм'}).click();
    await page.locator('#demo-panel img[src$="farm.webp"]').waitFor();
    assert.deepEqual(await page.locator('#demo-panel img').evaluate(async img=>{await img.decode();return [img.naturalWidth,img.naturalHeight];}),[2560,1600]);
    await page.screenshot({path:resolve(output,`demo-${width}.png`)});
    await page.locator('#supporters').scrollIntoViewIfNeeded();await page.getByRole('button',{name:'EN',exact:true}).click();
    await page.getByRole('heading',{name:'Every step counts.',exact:true}).waitFor();
    await page.getByText('Payments are not enabled yet.',{exact:true}).waitFor();
    await page.screenshot({path:resolve(output,`supporters-${width}.png`)});
    assert.deepEqual(errors,[]);await page.close();
  }
}finally{await browser?.close();server.kill();}
