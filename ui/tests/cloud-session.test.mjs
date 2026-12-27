import test from 'node:test';
import assert from 'node:assert/strict';
import {parseSession,parseSessionReason,parseRestoreSyncReason,sessionReasonLabel,restoreSyncLabel} from '../src/cloud-session.ts';
test('cloud states and reason codes fail closed and never display raw error strings',()=>{
  for(const state of ['local','online','offline','signin','unconfirmed'])assert.equal(parseSession({state}),state);
  assert.equal(parseSession({state:'unexpected'}),'unconfirmed');
  for(const value of [null,{},'raw provider response',{reason:'profile:private@example.test'},{reason:'__proto__'},{reason:'constructor'}])assert.equal(parseSessionReason(value),null);
  assert.equal(parseSessionReason({reason:'google_mismatch'}),'google_mismatch');
  assert.equal(parseSessionReason({reason:'profile_key'}),'profile_key');
  assert.notEqual(sessionReasonLabel('ru','google_required'),sessionReasonLabel('ru','profile_key'));
});
test('restore can succeed while initial sync fails, and all four locales explain it',()=>{
  assert.equal(parseRestoreSyncReason({restored:true,syncReason:'cloud_network'}),'cloud_network');
  assert.equal(parseRestoreSyncReason({restored:false,syncReason:'cloud_network'}),null);
  assert.equal(parseRestoreSyncReason({restored:true,syncReason:'private-token'}),null);
  assert.equal(parseRestoreSyncReason({restored:true,syncReason:null}),null);
  const codes=['google_reauth','google_unavailable','google_unconfirmed','cloud_network','cloud_busy','cloud_configuration','google_required','google_mismatch','profile_missing','google_already_linked','profile_key','cloud_unconfirmed'];
  for(const locale of ['ru','uk','en','kk'])for(const reason of codes){
    assert.equal(parseSessionReason({reason}),reason);
    assert.ok(sessionReasonLabel(locale,reason).length>10);
    assert.ok(restoreSyncLabel(locale,reason).includes(sessionReasonLabel(locale,reason)));
  }
});
