// Source-only proposal: sign detached metadata, no source checkout or execution.
import assert from 'node:assert/strict';
import { createHash, createPrivateKey, createPublicKey, sign, verify } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync, readdirSync, lstatSync, realpathSync } from 'node:fs';
import { join, resolve, basename } from 'node:path';
import { pathToFileURL } from 'node:url';
const VERSION='1.0.0-rc.4';
const KEY_ID='33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86';
const PROOF='911cc3952f6d541401dbf866cb0ac9ffe5271526cb579c5e31b6e069e9c5e16d';
const NATIVE='a17ce183ae11acebc15d61411bed9df417b7a60dacc93ecc3330f3ab7d50da50';
const STAGE2='62351307b4a55af0539fccf6c58d949dadda1b77';
const TREE='45a23b8d642dd07511731beccd1a5a16a512f3b0';
const ARCHIVE='7a5c77bdd6d1311d26d3f1117174d54db969cfa84d6526d91593d31151666b51';
const MARKER='dce4410ab5593c2a315d1dcd937a8f0fb30d3b3d17caded7035de1d1e00746d8';
const EXES=['Nexora.exe','update.exe','update-recovery.exe','Nexora-Setup.exe'];
const RAW=[...EXES,'NEXORA-Portable-'+VERSION+'.zip'];
const SIGNED=[...EXES,'update-manifest.json','update-manifest.sig','SHA256SUMS.txt','SHA256SUMS.sig'];
const sha=b=>createHash('sha256').update(b).digest('hex');
const names=(a,b)=>assert.deepEqual([...a].sort(),[...b].sort());
function ordinary(path,dir=false){
 const st=lstatSync(path);assert.ok(!st.isSymbolicLink()&&(dir?st.isDirectory():st.isFile()));
 assert.equal(realpathSync(path).toLowerCase(),resolve(path).toLowerCase());return st;
}
const read=(d,n)=>{const p=join(d,n),s=ordinary(p);assert.ok(s.size>0&&s.size<=250_000_000);const bytes=readFileSync(p);assert.equal(bytes.length,s.size);return bytes};
export function verifyProof(proofBytes,markerBytes){
 assert.equal(sha(proofBytes),PROOF);assert.equal(sha(markerBytes),MARKER);
 const p=JSON.parse(proofBytes),m=JSON.parse(markerBytes);
 assert.equal(p.schema,1);assert.equal(p.version,VERSION);
 assert.equal(p.source_sha,'47fa0a85dbcc084f2f77162e9a85317a3235899a');
 assert.equal(p.source_tree,'5e1b278842cf6cd5ec3161647c888adf52afefbe');
 assert.equal(p.controller_sha,STAGE2);assert.equal(p.controller_tree,TREE);assert.equal(p.test_run,52043963969);assert.equal(p.test_attempt,1);assert.equal(p.native_proof_sha256,NATIVE);
 assert.equal(p.build_run,52033211291);assert.deepEqual(p.source_check,m.source_check);assert.equal(p.source_check.report_sha256,'cf651ae2010b67794286662f03f4792d09938c23ba7bc024d905d1d1518c5741');
 for(const k of ['native_qa','ui_and_rust','apps_script_and_worker','browser_regressions','native_test_only_accepted_lease_and_revocation','cloud_desktop_oauth_configured'])assert.equal(p[k],true);
 for(const k of ['signed','published','production_deployed','physical_game','hardware_blur','real_google_authorized_packaged_lifecycle'])assert.equal(p[k],false);
 assert.equal(m.purpose,'RC4_EXACT_STAGE3_SIGN_ONLY');assert.equal(m.sign_approved,true);
 for(const k of ['oauth_build_approved','native_test_approved','rehearsal_approved','publish_approved','production_release_authorized'])assert.equal(m[k],false);
 assert.deepEqual(m.stage2_artifact,{id:17950505211,size:295261912,sha256:ARCHIVE});
 assert.equal(m.stage2_marker_sha256,'c83d75c38f9964d912275ae1db8287935203135e7ed72c4b7769e127943e1baa');assert.equal(m.unsigned_proof_sha256,PROOF);assert.equal(m.native_proof_sha256,NATIVE);assert.deepEqual(p.approved_build,m.approved_build);
 names(Object.keys(p.candidate),RAW);
 return p;
}
export function verifyFiles(directory,p){
 ordinary(directory,true);names(readdirSync(directory),RAW);
 const files={};
 for(const n of RAW){const b=read(directory,n),v=p.candidate[n];assert.equal(b.length,v.size);assert.equal(sha(b),v.sha256);assert.equal(v.sha256,p.approved_build.files[n]);assert.equal(v.size,p.approved_build.file_sizes[n]);files[n]=b;}
 for(const n of EXES)assert.equal(files[n].subarray(0,2).toString(),'MZ');
 assert.ok(files['update.exe'].equals(files['update-recovery.exe']));return files;
}
export function writeSigned(files,output,privateKey,raw,{expectedKeyId=KEY_ID}={}){
 assert.equal(privateKey.asymmetricKeyType,'ed25519');assert.equal(raw.length,32);assert.equal(sha(raw),expectedKeyId);
 const publicKey=createPublicKey(privateKey);assert.deepEqual(publicKey.export({type:'spki',format:'der'}).subarray(-32),raw);
 mkdirSync(output,{recursive:false});
 const write=(name,bytes)=>writeFileSync(join(output,name),bytes,{flag:'wx'});
 const signature=bytes=>{const sig=sign(null,bytes,privateKey);assert.ok(verify(null,bytes,publicKey,sig));return Buffer.from(sig.toString('base64')+'\n')};
 for(const n of EXES)write(n,files[n]);
 const manifest=Buffer.from(JSON.stringify({format:1,version:VERSION,minimum_updater:'0.5.0',minimum_windows_build:17763,architecture:'windows-x86_64',max_input_schema:21,output_schema:21,key_id:expectedKeyId,files:['Nexora.exe','update.exe'].map(path=>({path,size:files[path].length,sha256:sha(files[path])})),obsolete:[]},null,2)+'\n');
 write('update-manifest.json',manifest);write('update-manifest.sig',signature(manifest));
 const sums=Buffer.from([...EXES,'update-manifest.json','update-manifest.sig'].map(n=>sha(read(output,n))+'  '+n+'\n').join(''));
 write('SHA256SUMS.txt',sums);write('SHA256SUMS.sig',signature(sums));names(readdirSync(output),SIGNED);
 for(const n of EXES)assert.equal(sha(read(output,n)),sha(files[n]));
 return Object.fromEntries(SIGNED.map(n=>[n,sha(read(output,n))]));
}
function main(){
 assert.equal(process.platform,'win32');const e=process.env;
 for(const [k,v] of Object.entries({GITHUB_REPOSITORY:'Sh1kami/NEXORA',GITHUB_REPOSITORY_ID:'1493284579',GITHUB_REF:'refs/heads/main',GITHUB_EVENT_NAME:'workflow_dispatch',GITHUB_ACTIONS:'true',RUNNER_ENVIRONMENT:'github-hosted',GITHUB_RUN_ATTEMPT:'1',GITHUB_WORKFLOW_REF:'Sh1kami/NEXORA/.github/workflows/rc4-signed-candidate.yml@refs/heads/main'}))assert.equal(e[k],v);
 for(const k of ['GH_TOKEN','GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN','QA_ARTIFACT_TOKEN','NEXORA_GOOGLE_DESKTOP_SECRET','NEXORA_GOOGLE_CLIENT_ID'])assert.ok(!e[k]);
 assert.match(e.GITHUB_SHA,/^[0-9a-f]{40}$/);assert.equal(e.GITHUB_SHA,e.RC4_APPROVED_CONTROLLER_SHA);assert.equal(e.GITHUB_SHA,e.GITHUB_WORKFLOW_SHA);assert.notEqual(e.GITHUB_SHA,STAGE2);assert.equal(e.RC4_APPROVED_MARKER_SHA256,MARKER);
 const verifying=process.argv.length===3&&process.argv[2]==='--verify';assert.ok(verifying||process.argv.length===2,'No arbitrary signing paths');assert.equal(Boolean(e.NEXORA_UPDATE_SIGNING_KEY),!verifying);
 const stage=join(e.RUNNER_TEMP,'nexora-rc4-stage3-verified'),out=join(e.RUNNER_TEMP,'nexora-rc4-stage3-signed');ordinary(e.RUNNER_TEMP,true);ordinary(stage,true);
 let marker=read(resolve('packaging'),'rc4-stage3-sign-review.json');
 if(sha(marker)!==MARKER){const normalized=Buffer.from(marker.toString('utf8').replace(/\r\n/g,'\n'));assert.ok(marker.equals(Buffer.from(normalized.toString('utf8').replace(/\n/g,'\r\n'))));marker=normalized;}
 const proof=verifyProof(read(stage,'unsigned-proof.json'),marker);
 const files=verifyFiles(join(stage,'unsigned'),proof);
 const raw=Buffer.from(e.NEXORA_UPDATE_PUBLIC_KEY??'','base64');assert.equal(raw.length,32);assert.equal(sha(raw),KEY_ID);
 let hashes;
 if(verifying){
  ordinary(out,true);names(readdirSync(out),['signed','signed-proof.json']);
  const folder=join(out,'signed');ordinary(folder,true);names(readdirSync(folder),SIGNED);
  const signedBytes=Object.fromEntries(SIGNED.map(n=>[n,read(folder,n)]));
  for(const n of EXES)assert.ok(signedBytes[n].equals(files[n]));
  const publicKey=createPublicKey({key:Buffer.concat([Buffer.from('302a300506032b6570032100','hex'),raw]),format:'der',type:'spki'});
  for(const n of ['update-manifest','SHA256SUMS']){
   const payload=n==='update-manifest'?n+'.json':n+'.txt',sig=signedBytes[n+'.sig'];
   assert.match(sig.toString('ascii'),/^[A-Za-z0-9+\/]{86}==\n$/);
   assert.ok(verify(null,signedBytes[payload],publicKey,Buffer.from(sig.toString('ascii').trim(),'base64')));
  }
  const expectedManifest=Buffer.from(JSON.stringify({format:1,version:VERSION,minimum_updater:'0.5.0',minimum_windows_build:17763,architecture:'windows-x86_64',max_input_schema:21,output_schema:21,key_id:KEY_ID,files:['Nexora.exe','update.exe'].map(path=>({path,size:files[path].length,sha256:sha(files[path])})),obsolete:[]},null,2)+'\n');
  assert.ok(signedBytes['update-manifest.json'].equals(expectedManifest));
  const expectedSums=Buffer.from([...EXES,'update-manifest.json','update-manifest.sig'].map(n=>sha(signedBytes[n])+'  '+n+'\n').join(''));
  assert.ok(signedBytes['SHA256SUMS.txt'].equals(expectedSums));
  hashes=Object.fromEntries(SIGNED.map(n=>[n,sha(signedBytes[n])]));
 }else{
  const privateKey=createPrivateKey(e.NEXORA_UPDATE_SIGNING_KEY??'');mkdirSync(out,{recursive:false});hashes=writeSigned(files,join(out,'signed'),privateKey,raw);
 }
 const report={schema:1,version:VERSION,source_sha:proof.source_sha,source_tree:proof.source_tree,build_run:proof.build_run,test_run:proof.test_run,test_attempt:proof.test_attempt,test_controller_sha:proof.controller_sha,test_controller_tree:proof.controller_tree,test_artifact_id:17950505211,test_artifact_sha256:ARCHIVE,native_proof_sha256:NATIVE,vexora_source_run:proof.vexora_source_run,source_check:proof.source_check,source_sidecar_proof_sha256:proof.source_sidecar_proof_sha256,unsigned_proof_sha256:PROOF,controller_sha:e.GITHUB_SHA,sign_run:Number(e.GITHUB_RUN_ID),sign_attempt:1,candidate:hashes,published:false,production_deployed:false,real_google:false,physical_game:false,hardware_blur:false};
 assert.ok(Number.isSafeInteger(report.sign_run)&&report.sign_run>0&&String(report.sign_run)===e.GITHUB_RUN_ID);
 const reportBytes=Buffer.from(JSON.stringify(report,null,2)+'\n');
 if(verifying){assert.ok(read(out,'signed-proof.json').equals(reportBytes));console.log('Exact frozen signed proof and detached signatures reverified; no key.');return;}
 writeFileSync(join(out,'signed-proof.json'),reportBytes,{flag:'wx'});
 console.log('RC4 detached Ed25519 metadata signed for exact approved native-tested bytes; not a release.');
}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href)main();

