// RC2-only detached metadata signing, with no subprocess or candidate-source import.
// Run on a fresh protected controller runner after independently authenticating the
// unsigned build and test artifact/run. Do not place candidate code on this runner.
import assert from 'node:assert/strict';
import { createHash, createPrivateKey, createPublicKey, sign, verify } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync, readdirSync, lstatSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export const VERSION='1.0.0-rc.2';
export const KEY_ID='33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86';
export const EXES=['Nexora.exe','update.exe','update-recovery.exe','Nexora-Setup.exe'];
export const PORTABLE='NEXORA-Portable-'+VERSION+'.zip';
export const RAW=[...EXES,PORTABLE];
export const SIGNED=[...EXES,'update-manifest.json','update-manifest.sig','SHA256SUMS.txt','SHA256SUMS.sig'];
const VEXORA_SOURCE='ef1ce3a6f2b80ae143b82ca0564634da61b2a807';
const VEXORA_TREE='1d61be6198355a778ebc47c190ca5e6be2fb8ec7';
const VEXORA_LOCK='b61d2585fd56094b60176d8fac85fbff552847edd9591964071146d0c8f6805c';
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const hex=(value,n)=>assert.match(value??'',new RegExp('^[0-9a-f]{'+n+'}$'));
const read=(directory,name)=>{const p=join(directory,name),stat=lstatSync(p);
 assert.ok(stat.isFile()&&!stat.isSymbolicLink()&&stat.size>0,'Unsafe or empty candidate file '+name);
 const limit=name==='Nexora-Setup.exe'||name===PORTABLE?250_000_000:120_000_000;
 assert.ok(stat.size<=limit,'Candidate file exceeds bound '+name);
 const data=readFileSync(p);assert.equal(data.length,stat.size);return data;};
const sameNames=(actual,want)=>assert.deepEqual([...actual].sort(),[...want].sort());
export function verifyUnsigned(directory,proof,{candidateSource,buildRun,sourceRun,expectedProofSha,proofBytes}){
 hex(candidateSource,40);assert.match(String(buildRun),/^\d+$/);assert.match(String(sourceRun),/^\d+$/);
 hex(expectedProofSha,64);assert.equal(sha(proofBytes),expectedProofSha,'Unsigned proof digest not independently approved');
 assert.equal(proof.schema,1);assert.equal(proof.version,VERSION);
 assert.equal(proof.source_sha,candidateSource);assert.equal(String(proof.build_run),String(buildRun));
 assert.equal(String(proof.vexora_source_run),String(sourceRun));
 hex(proof.source_qa_sha,40);hex(proof.vexora_source_proof_sha256,64);
 sameNames(Object.keys(proof.evidence_sha256),['native','entitlement_denial','native_lease_test','installer','cloud','test_attestation']);
 Object.values(proof.evidence_sha256).forEach(value=>hex(value,64));
 assert.equal(proof.cloud_desktop_oauth_configured,true,'QA-only build must never be signed for distribution');
 assert.equal(proof.vexora_source,VEXORA_SOURCE);assert.equal(proof.vexora_tree,VEXORA_TREE);
 assert.equal(proof.vexora_dependency_lock_sha256,VEXORA_LOCK);hex(proof.vexora_sha256,64);
 assert.ok(Number.isSafeInteger(proof.vexora_size)&&proof.vexora_size>100&&proof.vexora_size<=80_000_000);
 assert.deepEqual(proof.checks,{unsigned_build:true,ui_and_rust:true,native_user:true,packaged_native_local_denial:true,native_test_only_accepted_lease_and_revocation:true,browser_regressions:true,real_google_authorized_packaged_lifecycle:false,auth_server_deployed:false,
   installer_install_uninstall:true,portable_zip_exact:true,production_cloud_health:true,no_release_publication:true});
 assert.equal(proof.native_source_sha,candidateSource);hex(proof.native_binary_sha256,64);
 sameNames(Object.keys(proof.files),RAW);sameNames(readdirSync(directory),RAW);
 const files={};
 for(const name of RAW){const b=read(directory,name),p=proof.files[name];assert.equal(b.length,p.size);hex(p.sha256,64);
   assert.equal(sha(b),p.sha256,'Unsigned package digest differs '+name);files[name]=b;}
 assert.equal(sha(files['Nexora.exe']),proof.native_binary_sha256,'Native smoke evidence does not match executable');
 assert.equal(sha(files['update.exe']),sha(files['update-recovery.exe']),'Recovery updater differs');
 for(const name of EXES)assert.equal(files[name].subarray(0,2).toString(),'MZ','Expected PE executable');
 return files;
}
export function writeSigned(files,output,privateKey,raw,{expectedKeyId=KEY_ID}={}){
 assert.equal(privateKey.asymmetricKeyType,'ed25519');assert.equal(raw.length,32);assert.equal(sha(raw),expectedKeyId);
 const publicKey=createPublicKey(privateKey);
 assert.deepEqual(publicKey.export({type:'spki',format:'der'}).subarray(-32),raw,'Signing key mismatch');
 mkdirSync(output,{recursive:false});
 const write=(name,bytes)=>writeFileSync(join(output,name),bytes,{flag:'wx'});
 const signature=bytes=>{const sig=sign(null,bytes,privateKey);assert.ok(verify(null,bytes,publicKey,sig));return Buffer.from(sig.toString('base64')+'\n');};
 for(const name of EXES)write(name,files[name]);
 const manifest=Buffer.from(JSON.stringify({format:1,version:VERSION,minimum_updater:'0.5.0',
  minimum_windows_build:17763,architecture:'windows-x86_64',max_input_schema:21,output_schema:21,key_id:expectedKeyId,
  files:['Nexora.exe','update.exe'].map(path=>({path,size:files[path].length,sha256:sha(files[path])})),obsolete:[]},null,2)+'\n');
 write('update-manifest.json',manifest);write('update-manifest.sig',signature(manifest));
 const sums=Buffer.from([...EXES,'update-manifest.json','update-manifest.sig'].map(name=>sha(read(output,name))+'  '+name+'\n').join(''));
 write('SHA256SUMS.txt',sums);write('SHA256SUMS.sig',signature(sums));
 sameNames(readdirSync(output),SIGNED);
 for(const name of EXES)assert.equal(sha(read(output,name)),sha(files[name]),'Signed stage mutated original binary');
 return Object.fromEntries(SIGNED.map(name=>[name,sha(read(output,name))]));
}
function main(){
 assert.equal(process.env.GITHUB_REPOSITORY,'Sh1kami/NEXORA');
 assert.equal(process.env.GITHUB_REF,'refs/heads/main');
 assert.equal(process.env.GITHUB_ACTIONS,'true');assert.equal(process.env.RUNNER_ENVIRONMENT,'github-hosted');
 assert.equal(process.env.GITHUB_EVENT_NAME,'workflow_dispatch');
 assert.equal(process.env.GITHUB_WORKFLOW_REF,'Sh1kami/NEXORA/.github/workflows/rc2-signed-candidate.yml@refs/heads/main');
 const [unsigned,proofPath,output,source,buildRun,sourceRun,proofSha,report]=process.argv.slice(2);
 assert.ok(report&&proofSha&&sourceRun&&buildRun&&source&&output&&proofPath&&unsigned,'Explicit approved provenance required');
 const proofBytes=readFileSync(proofPath);assert.ok(proofBytes.length<=256_000);
 const proof=JSON.parse(proofBytes.toString().replace(/^\uFEFF/,''));
 const files=verifyUnsigned(resolve(unsigned),proof,{candidateSource:source,buildRun,sourceRun,expectedProofSha:proofSha,proofBytes});
 const privateKey=createPrivateKey(process.env.NEXORA_UPDATE_SIGNING_KEY??'');
 const raw=Buffer.from(process.env.NEXORA_UPDATE_PUBLIC_KEY??'','base64');
 const hashes=writeSigned(files,resolve(output),privateKey,raw);
 writeFileSync(report,JSON.stringify({schema:1,version:VERSION,source_sha:source,build_run:buildRun,
   vexora_source_run:sourceRun,source_qa_sha:proof.source_qa_sha,vexora_source_proof_sha256:proof.vexora_source_proof_sha256,unsigned_proof_sha256:proofSha,controller_sha:process.env.GITHUB_SHA,
   candidate:hashes,published:false},null,2)+'\n',{flag:'wx'});
 console.log('RC2 detached Ed25519 metadata signed for reviewed exact tested files; no release publication.');
}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href)main();
