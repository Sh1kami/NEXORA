// Source-only proposal: sign detached metadata, no source checkout or execution.
import assert from 'node:assert/strict';
import { createHash, createPrivateKey, createPublicKey, sign, verify } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync, readdirSync, lstatSync, realpathSync } from 'node:fs';
import { join, resolve, basename } from 'node:path';
import { pathToFileURL } from 'node:url';
const VERSION='1.0.0-rc.3';
const KEY_ID='33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86';
const PROOF='096211131da89d49930dfefaff2ef53283a4962c2269998a637339d2d3c22615';
const NATIVE='3c688e564452036e91cff4fec3d18b2990a27ca7ddb433ec7173e291e58ef980';
const STAGE2='ac729e29e7c8008525d677cb74af11e8f91f29e4';
const TREE='8759b737412f6bc5ca8c8e6974b420d4b2594cd4';
const ARCHIVE='55a3b56475274f139da737e190fb787b12427988e8df079c7adccfeb8e8482f0';
const MARKER='002c27fc85bafdf7b6a8ee3048992cb8e16e46afd85b9b486b1cabd0be5e1157';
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
 assert.equal(p.source_sha,'7ba01cab9efe21fc7dc7d1288a0785d53c51ddcf');
 assert.equal(p.source_tree,'c4cc1868642b58714f6478b0fd4c55e48a771880');
 assert.equal(p.controller_sha,STAGE2);assert.equal(p.controller_tree,TREE);assert.equal(p.test_run,51957642914);assert.equal(p.test_attempt,1);assert.equal(p.native_proof_sha256,NATIVE);
 assert.equal(p.build_run,51927300514);assert.equal(p.source_qa_sha,'0731aa50fd51bef9eb686bdc508ef9b3181cecea');
 for(const k of ['native_qa','ui_and_rust','apps_script_and_worker','browser_regressions','native_test_only_accepted_lease_and_revocation','cloud_desktop_oauth_configured'])assert.equal(p[k],true);
 for(const k of ['signed','published','production_deployed','physical_game','hardware_blur','real_google_authorized_packaged_lifecycle'])assert.equal(p[k],false);
 assert.equal(m.purpose,'RC3_EXACT_STAGE3_SIGN_ONLY');assert.equal(m.sign_approved,true);
 for(const k of ['oauth_build_approved','native_test_approved','rehearsal_approved','publish_approved','production_release_authorized'])assert.equal(m[k],false);
 assert.deepEqual(m.stage2_artifact,{id:17915723285,size:295947754,sha256:ARCHIVE});
 assert.equal(m.unsigned_proof_sha256,PROOF);assert.equal(m.native_proof_sha256,NATIVE);assert.deepEqual(p.approved_build,m.approved_build);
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
 for(const [k,v] of Object.entries({GITHUB_REPOSITORY:'Sh1kami/NEXORA',GITHUB_REPOSITORY_ID:'1493284579',GITHUB_REF:'refs/heads/main',GITHUB_EVENT_NAME:'workflow_dispatch',GITHUB_ACTIONS:'true',RUNNER_ENVIRONMENT:'github-hosted',GITHUB_RUN_ATTEMPT:'1',GITHUB_WORKFLOW_REF:'Sh1kami/NEXORA/.github/workflows/rc3-signed-candidate.yml@refs/heads/main'}))assert.equal(e[k],v);
 for(const k of ['GH_TOKEN','GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN','QA_ARTIFACT_TOKEN','NEXORA_GOOGLE_DESKTOP_SECRET','NEXORA_GOOGLE_CLIENT_ID'])assert.ok(!e[k]);
 assert.match(e.GITHUB_SHA,/^[0-9a-f]{40}$/);assert.equal(e.GITHUB_SHA,e.RC3_APPROVED_CONTROLLER_SHA);assert.notEqual(e.GITHUB_SHA,STAGE2);assert.equal(e.RC3_APPROVED_MARKER_SHA256,MARKER);
 const verifying=process.argv.length===3&&process.argv[2]==='--verify';assert.ok(verifying||process.argv.length===2,'No arbitrary signing paths');assert.equal(Boolean(e.NEXORA_UPDATE_SIGNING_KEY),!verifying);
 const stage=join(e.RUNNER_TEMP,'nexora-rc3-stage3-verified'),out=join(e.RUNNER_TEMP,'nexora-rc3-stage3-signed');ordinary(e.RUNNER_TEMP,true);ordinary(stage,true);
 let marker=read(resolve('packaging'),'rc3-stage3-sign-review.json');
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
 const report={schema:1,version:VERSION,source_sha:proof.source_sha,source_tree:proof.source_tree,build_run:proof.build_run,test_run:proof.test_run,test_attempt:proof.test_attempt,test_controller_sha:proof.controller_sha,test_controller_tree:proof.controller_tree,test_artifact_id:17915723285,test_artifact_sha256:ARCHIVE,native_proof_sha256:NATIVE,vexora_source_run:proof.vexora_source_run,source_qa_sha:proof.source_qa_sha,source_sidecar_proof_sha256:proof.source_sidecar_proof_sha256,unsigned_proof_sha256:PROOF,controller_sha:e.GITHUB_SHA,sign_run:Number(e.GITHUB_RUN_ID),sign_attempt:1,candidate:hashes,published:false,production_deployed:false,real_google:false,physical_game:false,hardware_blur:false};
 assert.ok(Number.isSafeInteger(report.sign_run)&&report.sign_run>0&&String(report.sign_run)===e.GITHUB_RUN_ID);
 const reportBytes=Buffer.from(JSON.stringify(report,null,2)+'\n');
 if(verifying){assert.ok(read(out,'signed-proof.json').equals(reportBytes));console.log('Exact frozen signed proof and detached signatures reverified; no key.');return;}
 writeFileSync(join(out,'signed-proof.json'),reportBytes,{flag:'wx'});
 console.log('RC3 detached Ed25519 metadata signed for exact approved native-tested bytes; not a release.');
}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href)main();

