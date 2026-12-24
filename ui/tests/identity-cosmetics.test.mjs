import assert from 'node:assert/strict';
import test from 'node:test';
import { defaultIdentityStyle, parseIdentityStyle, publicIdentityStyle, parseIdentityStyleState,
  stylePayload, sameIdentityStyle, knownSupportRank } from '../src/identity-cosmetics.ts';

const valid={gradient:'aurora',glow:'bright',shimmer:'subtle',font:'noto'};
test('style is exactly four allowlisted independent presets, no CSS or arbitrary fonts',()=>{
  assert.deepEqual(parseIdentityStyle(valid),valid);
  for (const bad of [
    {...valid,gradient:'linear-gradient(red,blue)'},
    {...valid,font:'https://invalid.example/font.woff2'},
    {...valid,shimmer:'infinite'},
    {...valid,glow:'0 0 20px red'},
    {...valid,owner:true},
    {gradient:'aurora',glow:'bright',font:'noto'},
    [],
  ]) {
    assert.equal(parseIdentityStyle(bad),null);
    assert.throws(()=>stylePayload(bad));
  }
  assert.equal(stylePayload(defaultIdentityStyle()),null);
  assert.deepEqual(stylePayload(valid),valid);
});
test('public rendering requires verified owner or known supporter metadata',()=>{
  assert.equal(knownSupportRank('fake-owner'),null);
  assert.equal(publicIdentityStyle({style:valid}),null);
  assert.equal(publicIdentityStyle({owner:false,supporter:'fake-owner',style:valid}),null);
  assert.deepEqual(publicIdentityStyle({supporter:'silver',style:valid}),valid);
  assert.deepEqual(publicIdentityStyle({owner:true,style:valid}),valid);
  assert.equal(publicIdentityStyle({owner:true,style:{...valid,font:'url(invalid)'}}),null);
});
test('fresh authenticated entitlement is necessary and revocation clears old appearance',()=>{
  assert.equal(parseIdentityStyleState({style:valid}),null);
  assert.equal(parseIdentityStyleState({entitled:'true',style:valid}),null);
  assert.equal(parseIdentityStyleState({entitled:true}),null);
  assert.equal(parseIdentityStyleState({entitled:true,style:{...valid,gradient:'bad'}}),null);
  assert.deepEqual(parseIdentityStyleState({entitled:false,style:valid}),{entitled:false,style:null});
  assert.deepEqual(parseIdentityStyleState({entitled:true,style:null}),{entitled:true,style:null});
  assert.deepEqual(parseIdentityStyleState({entitled:true,style:valid}),{entitled:true,style:valid});
  assert.ok(sameIdentityStyle(defaultIdentityStyle(),null));
  assert.ok(!sameIdentityStyle(valid,null));
});
