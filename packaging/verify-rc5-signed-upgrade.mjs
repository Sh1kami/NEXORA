// RC5-only rehearsal proposal. No release writes, signing, OAuth or generic
// candidate approval. A separately committed/approved marker is absent today.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { createReadStream, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, isAbsolute, join, relative, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const INACTIVE=false;
const REPO='Sh1kami/NEXORA', VERSION='1.0.0-rc.5';
const MARKER='packaging/rc5-approved-signed-rehearsal.json';
const PIN_PATH='packaging/rc5-signed-rehearsal-pins.json';
const APPROVED_MARKER_SHA='1d88c3da7fbffc28bba3917e2532c4885b86a2d0840f95c28fc9b7b6c84d2f2f';
const PIN_SHA='4928af1a6937c7fc634c88b11a1bc4043fffad35491eba1c132b5d2b5910e093';
const MAX_SIGNED_ARCHIVE=300_000_000;
const SOURCE_FIELDS=["candidate_source_sha", "candidate_source_tree", "source_check", "vexora_source_run", "vexora_source_proof_sha256", "vexora_sha256", "vexora_size", "stage2_controller", "stage2_tree", "stage2_run", "stage2_job", "stage2_workflow", "stage2_attempt", "stage2_artifact_id", "stage2_artifact_size", "stage2_artifact_sha256", "stage2_unsigned_proof_sha256", "stage2_native_proof_sha256"];
const priorVersions=['0.6.0-rc.14','1.0.0-rc.1','1.0.0-rc.2','1.0.0-rc.3','1.0.0-rc.4'];
const signed=['Nexora.exe','update.exe','update-recovery.exe','Nexora-Setup.exe','update-manifest.json','update-manifest.sig','SHA256SUMS.txt','SHA256SUMS.sig'];
const exeNames=signed.slice(0,4);
const sha=b=>createHash('sha256').update(b).digest('hex');
const hexdigest=(v,n)=>{assert.equal(typeof v,'string');assert.match(v,new RegExp('^[0-9a-f]{'+n+'}$'));};
const canonicalRun=v=>{const n=Number(v);assert.ok(Number.isSafeInteger(n)&&n>0&&(typeof v==='number'||(typeof v==='string'&&String(n)===v)),'Noncanonical run ID');return n;};
const keys=(o,expected)=>assert.deepEqual(Object.keys(o).sort(),[...expected].sort());
const git=(...args)=>{const r=spawnSync('git',args,{cwd:root,encoding:'buffer',timeout:20000,maxBuffer:2_000_000});assert.ifError(r.error);assert.equal(r.status,0,'Trusted Git lookup failed');return r.stdout;};
const bounded=(p,max)=>{const st=lstatSync(p);assert.ok(st.isFile()&&!st.isSymbolicLink()&&st.size>0&&st.size<=max,'Unsafe or oversized file');const data=readFileSync(p);assert.equal(data.length,st.size);return data;};
const parse=b=>JSON.parse(b.toString('utf8').replace(/^\uFEFF/,''));
function exactCanonical(path,expected){const filename=join(root,path),raw=git('show','HEAD:'+path),working=bounded(filename,2_000_000);
 assert.ok(raw.length&&raw.indexOf(13)<0,'Expected canonical LF source');
 assert.equal(sha(raw),expected.sha256,'Canonical helper hash mismatch');
 if(expected.blob)assert.equal(git('rev-parse','HEAD:'+path).toString().trim(),expected.blob,'Canonical Git blob mismatch');
 assert.ok(working.equals(raw)||working.equals(Buffer.from(raw.toString('utf8').replace(/\n/g,'\r\n'))),'Modified or mixed checkout bytes');
 return {filename,raw,working};}
function materializeAll(items){for(const x of items)if(!x.working.equals(x.raw))writeFileSync(x.filename,x.raw);
 for(const x of items)assert.deepEqual(readFileSync(x.filename),x.raw);}
export function validateMarker(m,pins){
 keys(m,['schema','phase','approved','reset_native_qa',...SOURCE_FIELDS,'build_run','test_run','sign_run','sign_attempt','sign_job_id','sign_artifact_id','sign_artifact_name','sign_artifact_size','sign_artifact_sha256','sign_steps','signer_controller_sha','signer_controller_tree','sign_workflow_id','unsigned_proof_sha256','signed_proof_sha256','publish_authorized','production_release_authorized','sign_approved','oauth_build_approved']);
 assert.equal(m.schema,1);assert.equal(m.reset_native_qa,true);assert.equal(pins.reset_native_qa,true);assert.equal(m.phase,'signed-updater-rehearsal');assert.equal(m.approved,true);assert.equal(m.publish_authorized,false);assert.equal(m.production_release_authorized,false);assert.equal(m.sign_approved,false);assert.equal(m.oauth_build_approved,false);
 for(const k of SOURCE_FIELDS)assert.deepEqual(m[k],pins[k]);
 for(const [k,v] of Object.entries(pins.actual_signer))assert.deepEqual(m[k],v);
 for(const k of ['build_run','test_run','sign_run','sign_job_id','sign_artifact_id','sign_artifact_size'])assert.ok(Number.isSafeInteger(m[k])&&m[k]>0);
 assert.ok(m.sign_artifact_size<=MAX_SIGNED_ARCHIVE);
 assert.equal(m.sign_artifact_name,'nexora-rc5-signed-candidate-not-a-release');
 assert.equal(new Set([m.build_run,m.test_run,m.sign_run,pins.source_check.run,pins.vexora_source_run]).size,5);assert.equal(m.sign_attempt,1);assert.equal(m.build_run,pins.stage1.run);assert.equal(m.test_run,pins.stage2_run);assert.equal(m.unsigned_proof_sha256,pins.stage2_unsigned_proof_sha256);hexdigest(m.signer_controller_tree,40);assert.ok(Number.isSafeInteger(m.sign_workflow_id)&&m.sign_workflow_id>0);
 for(const k of ['sign_artifact_sha256','unsigned_proof_sha256','signed_proof_sha256'])hexdigest(m[k],64);
 hexdigest(m.signer_controller_sha,40);assert.notEqual(m.unsigned_proof_sha256,pins.source_check.report_sha256);
 assert.notEqual(m.signed_proof_sha256,m.unsigned_proof_sha256);
 assert.ok(Array.isArray(m.sign_steps)&&m.sign_steps.length>=3&&m.sign_steps.length<=100);
 for(const step of m.sign_steps){keys(step,['name','number']);assert.equal(typeof step.name,'string');assert.ok(step.name.length>0&&step.name.length<=300&&Number.isSafeInteger(step.number)&&step.number>0);}
 assert.equal(new Set(m.sign_steps.map(x=>x.name)).size,m.sign_steps.length);
 assert.ok(m.sign_steps.every((x,i)=>i===0||x.number>m.sign_steps[i-1].number));
 // The full ordered step set is owner-reviewed from the actual future signer,
 // not fabricated in this proposal. Require its safety-critical steps as well.
 for(const name of ['Authenticate independently approved successful exact QA artifact','Reverify exact frozen unsigned bytes without credentials','Sign detached metadata only for exact approved bytes','Verify frozen signed bytes and signatures without signing key'])assert.ok(m.sign_steps.some(step=>step.name===name));
}
export function validateSignedArtifactMetadata(marker,pins,metadata){
 // Authenticated exact-attempt records must be obtained by the separate
 // trusted caller; this function does not acquire credentials or network access.
 keys(metadata,['run','jobs','artifact']);
 const {run,jobs,artifact}=metadata;const repoId=pins.repository_id;
 assert.ok(Number.isSafeInteger(repoId)&&repoId===1493284579);
 assert.equal(run.id,marker.sign_run);assert.equal(run.run_attempt,marker.sign_attempt);
 assert.equal(run.head_sha,marker.signer_controller_sha);assert.equal(run.head_branch,'main');
 assert.equal(run.event,'workflow_dispatch');assert.equal(run.workflow_id,marker.sign_workflow_id);assert.equal(run.path,'.github/workflows/rc5-signed-candidate.yml');
 assert.equal(run.status,'completed');assert.equal(run.conclusion,'success');
 assert.equal(run.repository?.id,repoId);assert.equal(run.head_repository?.id,repoId);
 assert.ok(Array.isArray(jobs)&&jobs.length===1&&new Set(jobs.map(j=>j.id)).size===jobs.length);
 const selection=jobs.filter(j=>j.name==='sign'||j.id===marker.sign_job_id);
 assert.equal(selection.length,1);const job=selection[0];
 for(const j of jobs){assert.equal(j.run_id,marker.sign_run);assert.equal(j.run_attempt,marker.sign_attempt);assert.equal(j.head_sha,marker.signer_controller_sha);assert.equal(j.head_branch,'main');assert.equal(j.status,'completed');if(j!==job)assert.equal(j.conclusion,'skipped');}
 assert.equal(job.id,marker.sign_job_id);assert.equal(job.name,'sign');assert.equal(job.conclusion,'success');
 assert.ok(Array.isArray(job.steps)&&job.steps.length===marker.sign_steps.length&&job.steps.every(s=>s.status==='completed'&&s.conclusion==='success'));
 assert.deepEqual(job.steps.map(({name,number})=>({name,number})),marker.sign_steps);
 const wr=artifact.workflow_run;
 assert.equal(artifact.id,marker.sign_artifact_id);assert.equal(artifact.name,marker.sign_artifact_name);
 assert.equal(artifact.size_in_bytes,marker.sign_artifact_size);assert.equal(artifact.digest,'sha256:'+marker.sign_artifact_sha256);
 assert.equal(artifact.expired,false);assert.equal(wr.id,marker.sign_run);assert.equal(wr.head_sha,marker.signer_controller_sha);
 assert.equal(wr.head_branch,'main');assert.equal(wr.repository_id,repoId);assert.equal(wr.head_repository_id,repoId);
 return true;
}
export function validateCandidate(marker,pins,unsignedBytes,signedBytes,files){
 assert.equal(sha(unsignedBytes),marker.unsigned_proof_sha256,'Approved unsigned proof mismatch');
 assert.equal(sha(signedBytes),marker.signed_proof_sha256,'Approved signed proof mismatch');
 const u=parse(unsignedBytes),s=parse(signedBytes);
 keys(u,["schema","version","source_sha","source_tree","controller_sha","controller_tree","test_run","test_attempt","source_check","approved_build","build_run","build_attestation_sha256","source_sidecar_proof_sha256","vexora_source_run","vexora_sha256","candidate","native_proof_sha256","evidence_sha256","ui_and_rust","apps_script_and_worker","browser_regressions","native_test_only_accepted_lease_and_revocation","native_qa","reset_native_qa","cloud_desktop_oauth_configured","real_google_authorized_packaged_lifecycle","signed","published","production_deployed","physical_game","hardware_blur"]);keys(s,["schema","version","source_sha","source_tree","build_run","test_run","test_attempt","test_controller_sha","test_controller_tree","test_artifact_id","test_artifact_sha256","native_proof_sha256","vexora_source_run","source_check","source_sidecar_proof_sha256","unsigned_proof_sha256","controller_sha","sign_run","sign_attempt","candidate","reset_native_qa","published","production_deployed","real_google","physical_game","hardware_blur"]);
 assert.equal(u.version,VERSION);assert.equal(u.schema,1);assert.equal(u.source_sha,pins.candidate_source_sha);assert.equal(u.source_tree,pins.candidate_source_tree);
 assert.equal(u.build_run,pins.stage1.run);assert.equal(u.test_run,pins.stage2_run);assert.equal(u.test_attempt,1);
 assert.equal(u.controller_sha,pins.stage2_controller);assert.equal(u.controller_tree,pins.stage2_tree);
 assert.deepEqual(u.approved_build,pins.stage1);assert.deepEqual(u.candidate,pins.protected_candidate);
 assert.equal(u.native_proof_sha256,pins.stage2_native_proof_sha256);assert.deepEqual(u.source_check,pins.source_check);assert.equal(u.vexora_source_run,pins.vexora_source_run);assert.equal(u.source_sidecar_proof_sha256,pins.vexora_source_proof_sha256);assert.equal(u.vexora_sha256,pins.vexora_sha256);
 for(const k of ['native_qa','reset_native_qa','ui_and_rust','apps_script_and_worker','browser_regressions','native_test_only_accepted_lease_and_revocation','cloud_desktop_oauth_configured'])assert.equal(u[k],true);
 for(const k of ['signed','published','production_deployed','physical_game','hardware_blur','real_google_authorized_packaged_lifecycle'])assert.equal(u[k],false);
 keys(s,['schema','version','source_sha','source_tree','build_run','test_run','test_attempt','test_controller_sha','test_controller_tree','test_artifact_id','test_artifact_sha256','native_proof_sha256','vexora_source_run','source_check','source_sidecar_proof_sha256','unsigned_proof_sha256','controller_sha','sign_run','sign_attempt','candidate','reset_native_qa','published','production_deployed','real_google','physical_game','hardware_blur']);
 assert.equal(s.schema,1);assert.equal(s.reset_native_qa,true);assert.equal(s.version,VERSION);assert.equal(s.source_sha,pins.candidate_source_sha);assert.equal(s.source_tree,pins.candidate_source_tree);
 assert.equal(s.build_run,pins.stage1.run);assert.equal(s.test_run,pins.stage2_run);assert.equal(s.test_attempt,1);
 assert.equal(s.test_controller_sha,pins.stage2_controller);assert.equal(s.test_controller_tree,pins.stage2_tree);assert.equal(s.test_artifact_id,pins.stage2_artifact_id);assert.equal(s.test_artifact_sha256,pins.stage2_artifact_sha256);assert.equal(s.native_proof_sha256,pins.stage2_native_proof_sha256);
 assert.deepEqual(s.source_check,pins.source_check);assert.equal(s.vexora_source_run,pins.vexora_source_run);assert.equal(s.source_sidecar_proof_sha256,pins.vexora_source_proof_sha256);
 assert.equal(s.unsigned_proof_sha256,pins.stage2_unsigned_proof_sha256);assert.equal(s.controller_sha,marker.signer_controller_sha);assert.equal(s.sign_run,marker.sign_run);assert.equal(s.sign_attempt,1);
 for(const k of ['published','production_deployed','real_google','physical_game','hardware_blur'])assert.equal(s[k],false);
 keys(s.candidate,signed);keys(files,signed);assert.deepEqual(s.candidate,pins.signed_candidate);
 for(const n of signed){hexdigest(s.candidate[n],64);assert.equal(sha(files[n]),s.candidate[n]);}
 for(const n of exeNames){assert.equal(u.candidate[n].sha256,s.candidate[n]);assert.equal(u.candidate[n].size,files[n].length);assert.equal(files[n].subarray(0,2).toString(),'MZ');}
 assert.equal(s.candidate['update.exe'],s.candidate['update-recovery.exe']);return s;
}
export function validateManifest(m,version){
 assert.equal(m.version,version);assert.equal(m.minimum_updater,'0.5.0');assert.equal(m.minimum_windows_build,17763);
 assert.equal(m.max_input_schema,21);assert.equal(m.output_schema,21);assert.deepEqual(m.obsolete,[]);
}
export function validatePriorRelease(version,pin,release){
 const names={...pin.assets,'Nexora-Setup.exe':pin.installer};
 assert.equal(release.id,pin.release_id);assert.equal(release.tag_name,'v'+version);assert.equal(release.draft,false);assert.equal(release.prerelease,true);
 assert.equal(release.assets.length,8);
 for(const [name,p] of Object.entries(names)){const list=release.assets.filter(a=>a.name===name);assert.equal(list.length,1);
 const a=list[0];assert.equal(a.id,p[0]);assert.equal(a.size,p[1]);assert.equal(a.digest,'sha256:'+p[2]);
 assert.equal(a.browser_download_url,'https://github.com/'+REPO+'/releases/download/v'+version+'/'+name);}
}
function under(path,base){const rel=relative(base,path);return !!rel&&rel!=='..'&&!rel.startsWith('..'+(process.platform==='win32'?'\\':'/'))&&!isAbsolute(rel);}
const pathKey=p=>process.platform==='win32'?p.toLowerCase():p;
function exactExisting(path,runner,kind){
 assert.ok(isAbsolute(path),'Absolute disposable runner path required');
 const wanted=resolve(path);assert.ok(under(wanted,runner),'Path outside disposable runner');
 let current=wanted;
 while(pathKey(current)!==pathKey(runner)){
  assert.ok(under(current,runner),'Unexpected runner path ancestry');
  const st=lstatSync(current);assert.ok(!st.isSymbolicLink(),'Symbolic link/junction rejected');
  if(current!==wanted)assert.ok(st.isDirectory(),'Invalid parent directory');
  else assert.ok(kind==='dir'?st.isDirectory():st.isFile(),'Wrong input file type');
  assert.equal(pathKey(realpathSync(current)),pathKey(current),'Aliased runner path rejected');
  current=dirname(current);
 }
 return wanted;
}
export function scopedInputs(runnerPath,folder,unsignedProof,signedProof,archive,metadata,reportPath){
 assert.ok(isAbsolute(runnerPath));const runner=resolve(runnerPath);
 assert.ok(lstatSync(runner).isDirectory()&&!lstatSync(runner).isSymbolicLink());
 assert.equal(pathKey(realpathSync(runner)),pathKey(runner),'Aliased runner root');
 const candidate=exactExisting(folder,runner,'dir');
 const u=exactExisting(unsignedProof,runner,'file'),sp=exactExisting(signedProof,runner,'file');
 const zip=exactExisting(archive,runner,'file'),meta=exactExisting(metadata,runner,'file');
 assert.equal(basename(candidate),'signed');assert.equal(basename(u),'unsigned-proof.json');assert.equal(basename(sp),'signed-proof.json');
 assert.equal(basename(zip),'signed-artifact.zip');assert.equal(basename(meta),'signed-artifact-metadata.json');
 assert.ok(isAbsolute(reportPath));const report=resolve(reportPath);assert.equal(basename(report),'rc5-signed-upgrade-rehearsal.json');
 assert.ok(under(report,runner)&&!under(report,candidate));
 assert.ok([u,sp,zip,meta].every(p=>!under(p,candidate)));
 assert.equal(new Set([u,sp,zip,meta,report].map(pathKey)).size,5);
 if(pathKey(dirname(report))!==pathKey(runner))exactExisting(dirname(report),runner,'dir');
 assert.throws(()=>lstatSync(report),{code:'ENOENT'},'Fresh report path required');
 return {runner,candidate,unsignedProof:u,signedProof:sp,archive:zip,metadata:meta,report};
}
export async function exactArchiveDigest(path,expectedBytes,expectedSHA){
 assert.ok(Number.isSafeInteger(expectedBytes)&&0<expectedBytes&&expectedBytes<=MAX_SIGNED_ARCHIVE);
 hexdigest(expectedSHA,64);const st=lstatSync(path);
 assert.ok(st.isFile()&&!st.isSymbolicLink()&&st.size===expectedBytes,'Exact signed archive size differs');
 let n=0;const h=createHash('sha256');for await(const chunk of createReadStream(path)){n+=chunk.length;assert.ok(n<=expectedBytes);h.update(chunk);}
 assert.equal(n,expectedBytes);assert.equal(h.digest('hex'),expectedSHA,'Exact signed archive bytes differ');
 assert.equal(lstatSync(path).size,expectedBytes);return true;
}
function cleanEnvironment(profile){
 const env={};for(const n of ['SystemRoot','WINDIR','PATH','PATHEXT','SystemDrive','ComSpec','NUMBER_OF_PROCESSORS','PROCESSOR_ARCHITECTURE','GITHUB_ACTIONS','RUNNER_ENVIRONMENT','GITHUB_SHA','GITHUB_WORKFLOW_SHA','GITHUB_REPOSITORY','GITHUB_REF','GITHUB_EVENT_NAME','GITHUB_WORKFLOW_REF','GITHUB_REPOSITORY_ID','GITHUB_RUN_ATTEMPT','RC5_APPROVED_CONTROLLER_SHA','RC5_APPROVED_MARKER_SHA256','RUNNER_TEMP'])if(process.env[n])env[n]=process.env[n];
 for(const n of ['LOCALAPPDATA','APPDATA','USERPROFILE','TEMP','TMP','WEBVIEW2_USER_DATA_FOLDER'])env[n]=profile;
 env.PYTHONOPTIMIZE='0';env.PYTHONDONTWRITEBYTECODE='1';return env;}
async function main(){
 assert.equal(INACTIVE,false,'Inactive review-only proposal');
 assert.equal(process.platform,'win32');assert.equal(process.env.GITHUB_ACTIONS,'true');assert.equal(process.env.RUNNER_ENVIRONMENT,'github-hosted');
 assert.equal(process.env.GITHUB_REPOSITORY,REPO);assert.equal(process.env.GITHUB_REF,'refs/heads/main');assert.equal(process.env.GITHUB_EVENT_NAME,'workflow_dispatch');
 assert.equal(process.env.GITHUB_WORKFLOW_REF,REPO+'/.github/workflows/rc5-signed-rehearsal.yml@refs/heads/main');
 for(const n of ['NEXORA_UPDATE_SIGNING_KEY','NEXORA_GOOGLE_CLIENT_ID','NEXORA_GOOGLE_DESKTOP_SECRET','GH_TOKEN','GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN','QA_ARTIFACT_TOKEN'])assert.ok(!process.env[n],'Credentials must be removed before executing old or candidate files');
 const controller=git('rev-parse','HEAD').toString().trim();hexdigest(controller,40);assert.equal(controller,process.env.GITHUB_SHA);assert.equal(controller,process.env.GITHUB_WORKFLOW_SHA);assert.equal(controller,process.env.RC5_APPROVED_CONTROLLER_SHA);assert.equal(process.env.GITHUB_REPOSITORY_ID,'1493284579');assert.equal(process.env.GITHUB_RUN_ATTEMPT,'1');
 const argv=process.argv.slice(2);assert.equal(argv.length,7,'candidate folder, unsigned proof, signed proof, exact signed archive ZIP, authenticated metadata, report, independently approved marker SHA');
 const [folder,unsignedProof,signedProof,archive,metadata,reportPath,markerSha]=argv;hexdigest(markerSha,64);
 const markerFile=exactCanonical(MARKER,{sha256:markerSha});const marker=parse(markerFile.raw);
 const pinObject=exactCanonical(PIN_PATH,{sha256:PIN_SHA}),pinHash=PIN_SHA;const pins=parse(pinObject.raw);
 assert.equal(pins.candidate_version,VERSION);keys(pins.priors,priorVersions);
 validateMarker(marker,pins);assert.equal(markerSha,process.env.RC5_APPROVED_MARKER_SHA256);assert.equal(markerSha,APPROVED_MARKER_SHA);
 assert.deepEqual(git('rev-list','--parents','-n','1','HEAD').toString().trim().split(' '),[controller,marker.signer_controller_sha]);
 assert.deepEqual(git('rev-list','--parents','-n','1',marker.signer_controller_sha).toString().trim().split(' '),[marker.signer_controller_sha,pins.stage2_controller]);
 assert.equal(git('rev-parse',marker.signer_controller_sha+'^{tree}').toString().trim(),marker.signer_controller_tree);
 assert.equal(git('rev-parse',pins.stage2_controller+'^{tree}').toString().trim(),pins.stage2_tree);
 const expectedDelta=['.github/workflows/rc5-signed-rehearsal.yml','packaging/rc5-approved-signed-rehearsal.json','packaging/rc5-stage4-fetch.py','packaging/verify-rc5-signed-upgrade.mjs','packaging/rc5_signed_upgrade_rehearsal.py','packaging/rc5-signed-rehearsal-pins.json'].map(p=>'A\t'+p).sort();
 assert.deepEqual(git('diff','--name-status',marker.signer_controller_sha,controller).toString().trim().split(/\r?\n/).sort(),expectedDelta);
 assert.equal(sha(git('show',marker.signer_controller_sha+':packaging/rc5-stage3-sign-review.json')),'c3a84cfd18388a44024977caee948fe523becf2c85b41f6a4334cfef1d4f8bcc');
 assert.equal(sha(git('show',marker.signer_controller_sha+':packaging/rc5-stage3-unsigned-proof-pin.json')),pins.stage2_unsigned_proof_sha256);

 const helpers=Object.entries(pins.trusted_helpers).map(([p,h])=>exactCanonical(p,h));
 // Both helpers and their working bytes are validated before materializing.
 materializeAll(helpers);
 const {signedMetadata,keyFor,pinnedAsset}=await import('./verify-rc13-compat.mjs');
 const raw=Buffer.from(process.env.NEXORA_UPDATE_PUBLIC_KEY??'','base64');keyFor(raw,pins.key_id);
 const scope=scopedInputs(process.env.RUNNER_TEMP,folder,unsignedProof,signedProof,archive,metadata,reportPath);
 const {runner,candidate,report}=scope;
 validateSignedArtifactMetadata(marker,pins,parse(bounded(scope.metadata,1_000_000)));
 await exactArchiveDigest(scope.archive,marker.sign_artifact_size,marker.sign_artifact_sha256);
 keys(Object.fromEntries(readdirSync(candidate).map(n=>[n,true])),signed);
 const files=Object.fromEntries(signed.map(n=>[n,bounded(join(candidate,n),n==='Nexora-Setup.exe'?250000000:120000000)]));
 const proof=validateCandidate(marker,pins,bounded(scope.unsignedProof,256000),bounded(scope.signedProof,256000),files);
 validateManifest(signedMetadata(files,raw,VERSION,pins.key_id),VERSION);
 // Complete signed checksum inventory includes all four exes, manifest and sig.
 const sumNames=[...exeNames,'update-manifest.json','update-manifest.sig'];
 const sums=files['SHA256SUMS.txt'].toString().trimEnd().split('\n');
 assert.equal(sums.length,sumNames.length);for(let i=0;i<sums.length;i++)assert.equal(sums[i],sha(files[sumNames[i]])+'  '+sumNames[i]);
 const temp=mkdtempSync(join(runner,'nexora-rc5-signed-upgrade-'));
 try{
  const priorRoot=exactExisting(join(dirname(scope.archive),'priors'),runner,'dir');keys(Object.fromEntries(readdirSync(priorRoot).map(n=>[n,true])),priorVersions);
  for(const old of priorVersions){
   const pin=pins.priors[old];assert.equal(pin.schema,21);assert.equal(pin.prerelease,true);
   const local=exactExisting(join(priorRoot,old),runner,'dir');keys(Object.fromEntries(readdirSync(local).map(n=>[n,true])),['tag.json','release.json','assets']);
   const tag=parse(bounded(exactExisting(join(local,'tag.json'),runner,'file'),65536));assert.equal(tag.ref,'refs/tags/v'+old);assert.equal(tag.object.type,pin.ref_type);assert.equal(tag.object.sha,pin.ref_sha);assert.equal(pin.source_sha,pin.ref_sha);
   validatePriorRelease(old,pin,parse(bounded(exactExisting(join(local,'release.json'),runner,'file'),1048576)));
   const prior=join(temp,'published-'+old);mkdirSync(prior);const oldFiles={};
   const assets=exactExisting(join(local,'assets'),runner,'dir');keys(Object.fromEntries(readdirSync(assets).map(n=>[n,true])),Object.keys(pin.assets));
   for(const [n,p] of Object.entries(pin.assets)){oldFiles[n]=pinnedAsset(bounded(exactExisting(join(assets,n),runner,'file'),p[1]),p);writeFileSync(join(prior,n),oldFiles[n],{flag:'wx'});}
   assert.equal(sha(oldFiles['update.exe']),sha(oldFiles['update-recovery.exe']));
   assert.equal(signedMetadata(oldFiles,raw,old,pins.key_id).output_schema,21);
   const oldSums=oldFiles['SHA256SUMS.txt'].toString().trimEnd().split('\n');assert.equal(oldSums.length,6);
   for(const n of sumNames){const digest=n==='Nexora-Setup.exe'?pin.installer[2]:sha(oldFiles[n]);assert.equal(oldSums.filter(x=>x===digest+'  '+n).length,1);}
  }
  const profile=join(temp,'isolated-profile');mkdirSync(profile);
  const inner=join(temp,'inner.json'),script=join(root,'packaging/rc5_signed_upgrade_rehearsal.py');
  const child=spawnSync('python',[script,candidate,temp,inner,JSON.stringify(pins),JSON.stringify(proof.candidate),markerSha,pinHash,marker.signed_proof_sha256,scope.archive,scope.signedProof,marker.sign_artifact_sha256,String(marker.sign_artifact_size)],{cwd:root,env:cleanEnvironment(profile),encoding:'utf8',windowsHide:true,timeout:1800000,maxBuffer:65536});
  assert.ifError(child.error);assert.equal(child.status,0,child.stderr||child.stdout||'Actual signed rehearsal failed');
  const result=parse(bounded(inner,200000));assert.equal(result.status,'verified');assert.equal(result.reset_native_qa,true);assert.equal(result.version,VERSION);assert.equal(result.source_sha,pins.candidate_source_sha);
  assert.equal(result.controller_sha,controller);assert.equal(result.marker_sha256,markerSha);assert.equal(result.pin_sha256,pinHash);assert.equal(result.signed_proof_sha256,marker.signed_proof_sha256);assert.equal(result.signed_archive_sha256,marker.sign_artifact_sha256);assert.equal(result.signed_archive_bytes,marker.sign_artifact_size);
  assert.deepEqual(result.candidate,proof.candidate);keys(result.legacy,priorVersions);
  const checks=['oldVersionRecognized','tamperedRejected','tamperedPreserved','candidateVerified','applied','newBinariesExact','dataUnchanged','backupVerified','mediaUnchanged','historyVerified','recoveryRefreshed','journalCleared'];
  const rollbackChecks=['restoredOldBinaries','preservedReceipt','preservedDbMedia','rollbackHistory','journalCleared','secondRecoveryIdempotent'];
  for(const old of priorVersions){const r=result.legacy[old];keys(r.apply.checks,checks);keys(r.rollback.checks,rollbackChecks);for(const v of [...Object.values(r.apply.checks),...Object.values(r.rollback.checks)])assert.equal(v,true);}
  for(const n of signed)assert.equal(sha(bounded(join(candidate,n),n==='Nexora-Setup.exe'?250000000:120000000)),proof.candidate[n]);
  for(const x of helpers)assert.deepEqual(readFileSync(x.filename),x.raw);
  writeFileSync(report,JSON.stringify({...result,build_run:marker.build_run,test_run:marker.test_run,sign_run:marker.sign_run,sign_attempt:marker.sign_attempt,sign_job_id:marker.sign_job_id,sign_artifact_id:marker.sign_artifact_id,sign_artifact_name:marker.sign_artifact_name,sign_artifact_size:marker.sign_artifact_size,sign_artifact_sha256:marker.sign_artifact_sha256,source_check:pins.source_check,unsigned_proof_sha256:marker.unsigned_proof_sha256,stage2_native_proof_sha256:pins.stage2_native_proof_sha256,stage2_artifact_id:pins.stage2_artifact_id,stage2_artifact_sha256:pins.stage2_artifact_sha256,signer_controller_sha:marker.signer_controller_sha,signer_controller_tree:marker.signer_controller_tree,published:false,production_deployed:false,real_google:false,physical_game:false,hardware_blur:false},null,2)+'\n',{flag:'wx'});
 }finally{rmSync(temp,{recursive:true,force:true,maxRetries:4,retryDelay:300});}
}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href)await main();
