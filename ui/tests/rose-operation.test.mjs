import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const source=(name)=>readFileSync(new URL('../src/'+name,import.meta.url),'utf8');
const op=source('Operation.svelte'), app=source('App.svelte'), css=source('rose-sunset.css');

test('Shared native dialog retains modality, focus, busy and required quote steps',()=>{
  assert.match(op,/aria-labelledby="operation-dialog-title"/);
  assert.match(op,/<h2 id="operation-dialog-title">\{savedFarm\?summaryText\(locale,savedFarm\.completed\?'complete':'title'\):t\(savedEntry\?\(savedEntry\.type==='income'\?'Доход записан':'Расход записан'\):spec\.title\)\}<\/h2>/);
  assert.match(op,/<small class="operation-context">\{savedFarm\?savedFarm\.server:savedEntry\?savedEntry\.server:workspace\.server\}<\/small>/);
  assert.match(op,/dialog\.showModal\(\)/);
  assert.match(op,/queueMicrotask\(\(\)=>\{/);
  assert.match(op,/opener\?\.isConnected&&!document\.querySelector\('dialog\[open\]'\)/);
  assert.match(op,/if\(entryType&&first instanceof HTMLInputElement&&first\.value==='0'\)first\.select\(\)/);
  assert.match(op,/oncancel=\{\(event\)=>\{event\.preventDefault\(\);dismiss\(\)\}\}/);
  assert.match(op,/function dismiss\(\)\{if\(!busy\)closeDialog\(\);\}/);
  assert.match(op,/if\(busy\|\|savedEntry\|\|savedFarm\)return;/);
  assert.ok(op.indexOf('if(busy||savedEntry||savedFarm)return;')<op.indexOf('busy=true;error='));
  assert.ok(op.indexOf('busy=true;error=')<op.indexOf('await api.action(spec.name,payload)'));
  assert.ok(op.indexOf('if(!savedProduct)await api.action(spec.name,payload);')<op.indexOf('savedEntry={type:submittedType'));
  assert.match(op,/if \(!quoted\) \{quoted=await api\.action\('stock-quote',payload\);return;\}/);
  assert.match(op,/payload\.quotedCost=quoted\.cost/);
  assert.match(op,/if\(spec\.name==='trade-edit' && !impacts\) \{impacts=await api\.action\('trade-impact',payload\);return;\}/);
  assert.match(op,/<button type="submit" class:danger=\{spec\.danger\} class="primary" disabled=\{busy\}>/);
});
test('Workspace styling uses existing page routing and preserves explicit danger appearance',()=>{
  assert.match(app,/<main class="workspace" data-page=\{page\}/);
  assert.match(css,/data-theme="rose-sunset"\] \.workspace\[data-page="settings"\]/);
  assert.match(css,/data-theme="rose-sunset"\] \.workspace\[data-page="profile"\]/);
  assert.match(css,/:root\[data-theme="rose-sunset"\] button\.primary\.danger\s*\{/);
  assert.match(css,/@media \(max-width: 410px\)/);
  assert.doesNotMatch(css,/@keyframes|url\(|animation:/i);
});
