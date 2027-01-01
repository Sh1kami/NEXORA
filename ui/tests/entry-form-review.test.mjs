import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import ts from 'typescript';

const helper=readFileSync(new URL('../src/entry-form.ts',import.meta.url),'utf8');
const {outputText,diagnostics}=ts.transpileModule(helper,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS},reportDiagnostics:true});
assert.equal(diagnostics.length,0);
const mod={exports:{}};
new Function('module','exports',outputText)(mod,mod.exports);
const {parseEntryAmount}=mod.exports;
const samples=[['','positive'],[' ','positive'],['0','positive'],['-0','positive'],['+000','positive'],['-1','positive'],['2 000',2000n],['2\u202f000',2000n],['2\u00a0000',2000n],['+00010',10n],['1',1n],['9007199254740993',9007199254740993n],['9223372036854775807',9223372036854775807n],['9223372036854775808','integer'],['9999999999999999999999999','integer'],['12.5','integer'],['1,000','integer'],['1\t2','integer'],['1e3','integer'],['abc','integer'],['+','integer'],['-','integer'],['0000000000000000000000000001',1n]];
for(const [raw,want] of samples)test('exact integer amount: '+JSON.stringify(raw),()=>{
  const got=parseEntryAmount(raw);
  if(typeof want==='bigint'){assert.equal(got.error,null);assert.equal(got.amount,want);}
  else assert.equal(got.error,want);
});
const s=readFileSync(new URL('../src/Operation.svelte',import.meta.url),'utf8');
const app=readFileSync(new URL('../src/App.svelte',import.meta.url),'utf8');
test('requestId and busy/receipt guard precede payload dispatch',()=>assert.ok(s.indexOf('if(busy||savedEntry)return;')<s.indexOf('const payload:Payload={requestId:id,...spec.values,...values}')));
test('only acknowledged action creates receipt',()=>assert.ok(s.indexOf('if(!savedProduct)await api.action(spec.name,payload);')<s.indexOf('savedEntry={type:submittedType')));
test('error remains inline and associated with amount field',()=>{assert.ok(s.includes('catch(cause){error=(savedProduct?'));assert.ok(s.includes("aria-describedby={isEntryAmount(field)&&amountIssue!==null?'entry-amount-error':undefined}"));});
test('history uses existing route and close restores opener',()=>{assert.ok(s.includes('closeDialog(false,onHistory)'));assert.ok(s.includes('opener?.isConnected'));assert.ok(app.includes("onHistory={()=>go('history')}"));});
