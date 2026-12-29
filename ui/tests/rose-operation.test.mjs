import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const source=(name)=>readFileSync(new URL('../src/'+name,import.meta.url),'utf8');
const op=source('Operation.svelte'), app=source('App.svelte'), css=source('rose-sunset.css');

test('Shared native dialog retains modality, focus, busy and required quote steps',()=>{
  assert.match(op,/aria-labelledby="operation-dialog-title"/);
  assert.match(op,/<h2 id="operation-dialog-title">\{t\(spec\.title\)\}<\/h2>/);
  assert.match(op,/<small class="operation-context">\{workspace\.server\}<\/small>/);
  assert.match(op,/dialog\.showModal\(\)/);
  assert.match(op,/queueMicrotask\(\(\)=>dialog\.querySelector/);
  assert.match(op,/oncancel=\{\(event\)=>\{if\(busy\) event\.preventDefault\(\)\}\}/);
  assert.match(op,/if\(busy\)return;busy=true/);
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
