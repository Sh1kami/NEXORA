import test from 'node:test';
import assert from 'node:assert/strict';
import { childEnvironment,legacyPins,validatePins,validateRelease } from './verify-stable-upgrade.mjs';
test('pins are complete and tie RC13 to independently frozen verifier',()=>{
  validatePins();
  const changed=structuredClone(legacyPins);changed['0.6.0-rc.13'].assets['update.exe'][2]='a'.repeat(64);
  assert.throws(()=>validatePins(changed));
  assert.throws(()=>validatePins({'0.6.0-rc.13':legacyPins['0.6.0-rc.13']}));
});
function releaseFixture(version,pin){return {id:pin.release_id,tag_name:'v'+version,draft:false,prerelease:pin.prerelease,
  assets:Object.entries(pin.assets).map(([name,[id,size,digest]])=>({name,id,size,digest:'sha256:'+digest,browser_download_url:'https://github.com/Sh1kami/NEXORA/releases/download/v'+version+'/'+name}))};}
test('wrong release/draft, changed digest, duplicate or redirected asset fails closed',()=>{
  for(const [version,pin] of Object.entries(legacyPins)){
    validateRelease(version,pin,releaseFixture(version,pin));
    for(const mutate of [r=>r.id++,r=>r.draft=true,r=>r.prerelease=!r.prerelease,r=>r.assets[0].digest='sha256:'+'0'.repeat(64),r=>r.assets.push(r.assets[0]),r=>r.assets[0].browser_download_url='https://evil.invalid/file']){
      const value=releaseFixture(version,pin);mutate(value);assert.throws(()=>validateRelease(version,pin,value));
    }
  }
});
test('child environment never contains cloud, signing, GitHub or inherited WebView profile secrets',()=>{
  const keys=['GH_TOKEN','GITHUB_TOKEN','NEXORA_UPDATE_SIGNING_KEY','NEXORA_GOOGLE_DESKTOP_SECRET','NEXORA_GOOGLE_CLIENT_ID','NEXORA_CLOUD_ENDPOINT','NEXORA_AI_ENDPOINT','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS','ACTIONS_RUNTIME_TOKEN'];
  const state=Object.fromEntries(keys.map(k=>[k,process.env[k]]));
  try{
    for(const name of keys)process.env[name]='synthetic';
    const result=childEnvironment('disposable-profile');
    for(const name of keys)assert.equal(result[name],undefined);
    assert.equal(result.LOCALAPPDATA,'disposable-profile');assert.equal(result.WEBVIEW2_USER_DATA_FOLDER,'disposable-profile');
  } finally {for(const [key,value] of Object.entries(state))if(value===undefined)delete process.env[key];else process.env[key]=value;}
});
