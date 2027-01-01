import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {claimHint,readSeen,helpEntries,getHelp,helpLabels,claimBetaDay,isBetaVersion,betaDue,localDay} from '../src/contextual-help.ts';
const mock=()=>{const m=new Map();return {getItem:k=>m.get(k)??null,setItem:(k,v)=>m.set(k,v)}};
test('all route IDs and all locales',()=>{const source=readFileSync(new URL('../src/routes.ts',import.meta.url),'utf8');const routeIds=[...source.matchAll(/id:\s*'([^']+)'\s*,\s*title:\s*'[^']+'\s*,\s*icon:/g)].map(m=>m[1]);assert.deepEqual([...new Set(routeIds)].sort(),Object.keys(helpEntries).sort());for(const route of routeIds)for(const locale of ['ru','uk','en','kk']){assert.ok(getHelp(route,locale).detail.length>20);assert.equal(helpLabels[locale].length,4);}});
test('once per route; no disabled unknown entry or whole app reset',()=>{const s=mock();assert.equal(claimHint(s,'home'),true);assert.equal(claimHint(s,'home'),false);assert.equal(claimHint(s,'stock'),true);assert.equal(claimHint(s,'unknown'),false);assert.deepEqual(readSeen(s),{home:1,stock:1});});
test('unavailable storage fails quiet',()=>{const s={getItem:()=>null,setItem:()=>{throw Error('denied')}};assert.equal(claimHint(s,'home'),false);});
test('oversized and malformed storage never parsed into untrusted keys',()=>{const s=mock();s.setItem('nexora.context-help.v1','{"__proto__":{"polluted":true},"home":1,"stock":-1}');assert.deepEqual(readSeen(s),{home:1});s.setItem('nexora.context-help.v1','x'.repeat(4097));assert.deepEqual(readSeen(s),{});});
test('beta versions and local day marker',()=>{const s=mock();assert.ok(isBetaVersion('1.0.0-rc.6'));assert.equal(isBetaVersion('1.0.0'),false);assert.equal(isBetaVersion('other'),false);const d=new Date(2026,11,31,23,59);assert.equal(localDay(d),'2026-12-31');assert.ok(betaDue(s,d));assert.ok(claimBetaDay(s,d));assert.equal(claimBetaDay(s,d),false);assert.ok(claimBetaDay(s,new Date(2027,0,1,0,0)));});

test('preserve future revisions through rollback',()=>{const s=mock();s.setItem('nexora.context-help.v1','{"home":2}');assert.equal(claimHint(s,'home'),false);assert.deepEqual(readSeen(s),{home:2});});
