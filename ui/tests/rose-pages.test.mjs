import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const source=(name)=>readFileSync(new URL('../src/'+name,import.meta.url),'utf8');
const p=source('Pages.svelte'), css=source('rose-sunset.css');
test('Goals and inventory cards retain exact real values and existing Photo/actions',()=>{
  assert.match(p,/class:main-goal=\{goal\.main&&!goal\.archived\}/);
  assert.match(p,/progress\(w\.available,goal\.price\)/);
  assert.match(p,/<Photo \{locale\} entity="goal" id=\{goal\.id\} title=\{goal\.name\}\/>/);
  assert.match(p,/open\(forms\.purchaseGoal\(w,goal\)\)/);
  assert.match(p,/class:compact-stock=\{products\.length<=12\}/);
  assert.match(p,/<Photo \{locale\} entity="trade" id=\{item\.id\} title=\{item\.name\}\/>/);
  assert.match(p,/disabled=\{item\.units<=0\} onclick=\{\(\)=>open\(forms\.stock\(w,true,item\)\)\}/);
  assert.match(css,/workspace\[data-page="stock"\] \.stock-gallery\.compact-stock/);
});
test('Farm, finance and ranked directory keep original state and privacy',()=>{
  assert.match(p,/run\('farm-state',\{id:item\.id,state:item\.state==='Running'\?1:0\}\)/);
  assert.match(p,/duration\(item\.active_seconds\)/);
  assert.match(p,/<Chart days=\{days\?\?w\.days\} metric=\{metrics\} \{locale\} interactive\/>/);
  assert.match(p,/rows\.slice\(0,50\)/);
  assert.match(p,/class:rank-featured=\{page==='rankings'&&directoryPage\+index<3&&Boolean\(player\.stats\[rank\]\)\}/);
  assert.match(p,/\{#if page==='rankings'&&player\.stats\[rank\]\}/);
  assert.match(p,/\{#if !w\.cloudActive\}\{@render empty\(Target,t\('cloudRequired'\)/);
  assert.doesNotMatch(css,/@keyframes|url\(|animation:/i);
});

test('Narrow dense stock and resale rows reserve a readable title track; actions wrap independently',()=>{
  assert.match(css,/grid-template-columns: 72px minmax\(0,1fr\) minmax\(0,max-content\)/);
  assert.match(css,/grid-template-columns: 56px minmax\(0,1fr\)/);
  assert.match(css,/grid-column: 2\/-1;\r?\n    width: 100%;\r?\n    justify-content: flex-start;/);
  assert.match(css,/stock-gallery:not\(\.compact-stock\),\.workspace\[data-page="trade"\] \.stock-gallery/);
});
