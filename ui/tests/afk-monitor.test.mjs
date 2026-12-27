import test from 'node:test';
import assert from 'node:assert/strict';
import {validTarget,isAlert,afkText} from '../src/afk-monitor.ts';
test('manual identity accepts exact nonzero ID or bounded exact name, rejects malformed values',()=>{
 assert.equal(validTarget('42',''),true);
 assert.equal(validTarget('00042','Test Character'),true);
 assert.equal(validTarget('','Test Character'),true);
 assert.equal(validTarget('',''),false);
 assert.equal(validTarget('0','Test'),false);
 assert.equal(validTarget('12x','Test'),false);
 assert.equal(validTarget('42','x'.repeat(65)),false);
 assert.equal(validTarget('42','<script>'),false);
});
test('only bounded classified journal reasons are alerts, localized and manual',()=>{
 for(const reason of ['timeout','disconnected_unknown','sanction','identity_mismatch'])assert.equal(isAlert({at:123,reason}),true);
 for(const reason of ['waiting','uncertain','connected','private raw OCR'])assert.equal(isAlert({at:123,reason}),false);
 assert.equal(isAlert({at:NaN,reason:'timeout'}),false);
 for(const locale of ['ru','uk','en','kk']){
  assert.ok(afkText(locale,'fallback').length>20);assert.ok(afkText(locale,'stopped').length>20);
 }
});
