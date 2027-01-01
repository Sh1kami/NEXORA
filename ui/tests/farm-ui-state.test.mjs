import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {captureUiState,manualIncomeAllowed,farmPrimary,requiresReview,unknownCapture,farmUiText} from '../src/farm-ui-state.ts';
const running={id:'a',state:'Running'},paused={id:'a',state:'Paused'},server='QA';
const status={server,verified:true,activeSession:'a',detailSession:'a',review:false};
test('capture state derives only from current verified native status and actual session',()=>{
 assert.equal(captureUiState(running,false,server,unknownCapture(server)),'off');
 assert.equal(captureUiState(running,true,server,unknownCapture(server)),'unknown');
 assert.equal(captureUiState(running,true,'other',status),'unknown');
 assert.equal(captureUiState(running,true,server,{...status,activeSession:''}),'off');
 assert.equal(captureUiState(running,true,server,{...status,detailSession:''}),'unknown');
 assert.equal(captureUiState(running,true,server,status),'enabled');
 assert.equal(captureUiState(running,true,server,{...status,review:true}),'review');
});
test('state chooses manual, resume, review and confirmation without changing timer',()=>{
 assert.equal(farmPrimary(running,'off'),'income');assert.equal(farmPrimary(paused,'off'),'resume');
 assert.equal(farmPrimary(running,'review'),'journal');assert.equal(farmPrimary(running,'unknown'),'journal');
 assert.equal(farmPrimary(running,'enabled'),'journal');assert.equal(farmPrimary({...running,needsConfirmation:true},'off'),'confirm');
 assert.equal(farmPrimary({...running,state:'Finished'},'off'),'none');
});
test('manual is not promoted during active/potential other capture',()=>{
 assert.equal(manualIncomeAllowed('off',server,unknownCapture(server),false),true);
 assert.equal(manualIncomeAllowed('off',server,unknownCapture(server),true),false);
 assert.equal(manualIncomeAllowed('off',server,{...status,activeSession:'other'},true),false);
 assert.equal(manualIncomeAllowed('off',server,{...status,activeSession:''},true),true);
 for(const mode of ['enabled','review','unknown']) assert.equal(manualIncomeAllowed(mode,server,status,false),false);
});
test('pending, ambiguous and unconfirmed capture evidence is flagged',()=>{
 for(const aggregate of ['pending','partial','review']) assert.equal(requiresReview({aggregate:{state:aggregate}}),true);
 for(const aggregate of ['baseline','recorded','unchanged','already-recorded']) assert.equal(requiresReview({aggregate:{state:aggregate}}),false);
 assert.equal(requiresReview({payout:{recorded:false}}),true);assert.equal(requiresReview({payout:{recorded:true}}),false);
 assert.equal(requiresReview({rows:[{unreadable:true}]}),true);assert.equal(requiresReview({trip:{error:'x'}}),true);
});
test('all four languages and explicit read-only navigation',()=>{
 for(const locale of ['ru','uk','en','kk']) for(const key of ['startAnother','off','enabled','review','unknown','journal','lastTripReport','payoutUnknown','how'])assert.ok(farmUiText(locale,key).length>2);
 const pages=readFileSync(new URL('../src/Pages.svelte',import.meta.url),'utf8');
 const capture=readFileSync(new URL('../src/FarmCapture.svelte',import.meta.url),'utf8');
 assert.ok(pages.includes("api.history(0,'',0,'newest')"));
 assert.ok(pages.includes("{#if allowManual}<button"));
 assert.ok(pages.includes("forms.finishFarm(w,item)"));
 assert.ok(!capture.includes('onCaptureSession'));
 assert.equal((capture.match(/setInterval\(/g)||[]).length,1);
});
