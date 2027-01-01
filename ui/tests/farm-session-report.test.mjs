import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {summaryText,validateSessionReport,tripTotals,kilometers,joinSessionEntries} from '../src/farm-session-report.ts';
const trip=(id,distance_m,payout)=>({id,distance_m,duration_s:10,fuel_ml:null,payout,cargo:'Cargo',observed_at:1});
const entry=(id)=>({id,date:1,kind:2,amount:'9007199254740993',category:'job',comment:'receipt'});
const report=()=>({server:'Phoenix',session:{id:'a',title:'Дальнобойщик',state:'Finished',active_seconds:20,income:'9007199254740993',expense:3,net:'9007199254740990',hourly:null,trips:[trip('x',1234,'9007199254740993'),trip('y',567,12)]},entries:[entry('1')],offset:0,hasMore:false,resources:{session:'a',localOnly:true,items:[]}});
test('only matching finished session and page can render',()=>{
 assert.ok(validateSessionReport(report(),'Phoenix','a',0));
 for(const mutate of [r=>r.server='Other',r=>r.session.id='b',r=>r.session.state='Running',r=>r.offset=40,r=>r.resources.session='b',r=>r.resources.localOnly=false,r=>r.entries.push(entry('1')),r=>r.entries[0].amount=9007199254740992,r=>r.hasMore=true,r=>r.session.trips[0].distance_m=-1,r=>r.session.net=0,r=>r.session.expense=-1]){
  const r=report();mutate(r);assert.equal(validateSessionReport(r,'Phoenix','a',0),false);
 }
});
test('distance and payout totals are exact and independent of recorded earnings',()=>{
 const rows=report().session.trips;
 assert.deepEqual(tripTotals(rows),{count:2,distance:1801n,payout:9007199254741005n});
 assert.equal(kilometers(1801n,'en'),'1.801 km');
 assert.equal(kilometers(123456n,'uk'),'123,456 km');
 assert.equal(kilometers(2000n,'en'),'2 km');
 assert.deepEqual(tripTotals([]),{count:0,distance:0n,payout:0n});
});
test('paged journal never repeats records and labels are available in four languages',()=>{
 assert.deepEqual(joinSessionEntries([entry('1')],[entry('1'),entry('2'),entry('2')]).map(e=>e.id),['1','2']);
 for(const locale of ['ru','uk','en','kk'])for(const key of ['title','complete','income','distance','noTrips','resources','entries','unavailable'])assert.ok(summaryText(locale,key).length>2);
});
test('finish receipt follows acknowledgement; report read is independently retryable, no polling or second write',()=>{
 const operation=readFileSync(new URL('../src/Operation.svelte',import.meta.url),'utf8');
 const summary=readFileSync(new URL('../src/FarmSessionSummary.svelte',import.meta.url),'utf8');
 assert.ok(operation.indexOf('await api.action(spec.name,payload)')<operation.indexOf('savedFarm={server:submittedServer'));
 assert.match(operation,/if\(busy\|\|savedEntry\|\|savedFarm\)return/);
 assert.match(summary,/api.action<unknown>\('farm-summary',\{id:sessionId,expectedServer:server,offset:from\}\)/);
 assert.match(summary,/activeServer!==server/);
 assert.ok(!summary.includes('setInterval(')&&!summary.includes("'farm-state'"));
 assert.match(summary,/max-block-size:164px;overflow:auto/);
});
