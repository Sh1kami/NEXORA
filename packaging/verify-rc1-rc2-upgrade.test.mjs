import assert from 'node:assert/strict';
import test from 'node:test';
import {validateRc1Release,pin,validateRc2Manifest} from './verify-rc1-rc2-upgrade.mjs';
import {validateRc14Release,pin as pin14} from './verify-rc14-rc2-upgrade.mjs';
import {validateUpgrade} from './rc2-publish-verified.mjs';
const base='https://github.com/Sh1kami/NEXORA/releases/download/v1.0.0-rc.1/';
const release={id:pin.release_id,tag_name:'v1.0.0-rc.1',prerelease:true,draft:false,
 assets:Object.entries({...pin.assets,'Nexora-Setup.exe':pin.installer}).map(([name,[id,size,digest]])=>({name,id,size,digest:'sha256:'+digest,browser_download_url:base+name}))};
test('exact original RC1 asset inventory and immutable IDs',()=>{
 validateRc1Release(release);
 assert.throws(()=>validateRc1Release({...release,id:1}));
 assert.throws(()=>validateRc1Release({...release,assets:release.assets.slice(1)}));
 assert.throws(()=>validateRc1Release({...release,assets:release.assets.map((a,i)=>i===0?{...a,digest:'sha256:'+'a'.repeat(64)}:a)}));
});
test('exact schema and version compatibility',()=>{
 const manifest={version:'1.0.0-rc.2',output_schema:21,max_input_schema:21,minimum_updater:'0.5.0',minimum_windows_build:17763,obsolete:[]};
 validateRc2Manifest(manifest);
 for(const patch of [{version:'1.0.0-rc.1'},{version:'1.0.0'},{output_schema:22},{max_input_schema:22},{obsolete:['data']}])
  assert.throws(()=>validateRc2Manifest({...manifest,...patch}));
});

test('frozen RC14 inventory and both legacy apply proofs are exact',()=>{
 const old='0.6.0-rc.14',base14='https://github.com/Sh1kami/NEXORA/releases/download/v'+old+'/';
 const r={id:pin14.release_id,tag_name:'v'+old,prerelease:true,draft:false,assets:Object.entries({...pin14.assets,'Nexora-Setup.exe':pin14.installer}).map(([name,[id,size,digest]])=>({name,id,size,digest:'sha256:'+digest,browser_download_url:base14+name}))};
 validateRc14Release(r);assert.throws(()=>validateRc14Release({...r,assets:r.assets.slice(1)}));
 const c='a'.repeat(40),source='b'.repeat(40),candidate={'Nexora.exe':'c'.repeat(64)},proof={source_sha:source,candidate};
 for(const [version,p] of [['1.0.0-rc.1',pin],[old,pin14]]){
 const checks=Object.fromEntries(['oldVersionRecognized','tamperedRejected','tamperedPreserved','candidateVerified','applied','newBinariesExact','dataUnchanged','backupVerified','mediaUnchanged','historyVerified','recoveryRefreshed','journalCleared'].map(n=>[n,true]));
 const legacy={prior_source_sha:p.source_sha,prior_app_sha256:p.assets['Nexora.exe'][2],prior_recovery_sha256:p.assets['update-recovery.exe'][2],input_schema:p.schema,checks};
 const report={schema:1,source_sha:source,controller_sha:c,version:'1.0.0-rc.2',host:'github-hosted-windows',status:'verified',candidate,legacy:{[version]:legacy}};
 validateUpgrade(report,proof,version,p,c);assert.throws(()=>validateUpgrade({...report,controller_sha:source},proof,version,p,c));
 assert.throws(()=>validateUpgrade({...report,legacy:{[version]:{...legacy,checks:{...checks,tamperedPreserved:false}}}},proof,version,p,c));
 }
});
