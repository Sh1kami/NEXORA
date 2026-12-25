// Separate exact RC14→RC2 signed rehearsal. No release operations or signing credentials.
// Existing RC13/RC14/stable pin and controller files remain unchanged.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { signedMetadata, keyFor, pinnedAsset, hash } from './verify-rc13-compat.mjs';
import { childEnvironment } from './verify-stable-upgrade.mjs';
import { VERSION, SIGNED } from './rc2-preview-candidate.mjs';
const REPO='Sh1kami/NEXORA', OLD='0.6.0-rc.14';
export const pin=JSON.parse(readFileSync(new URL('./rc14-rc2-preview-pin.json',import.meta.url)));
const api='https://api.github.com/repos/'+REPO, download='https://github.com/'+REPO+'/releases/download/v'+OLD+'/';
const hosts=new Set(['api.github.com','github.com','release-assets.githubusercontent.com','objects.githubusercontent.com']);
async function publicBytes(uri,limit){let url=new URL(uri);for(let hops=0;hops<=4;hops++){
 assert.ok(url.protocol==='https:'&&hosts.has(url.hostname)&&!url.username&&!url.password&&!url.port);
 const res=await fetch(url,{redirect:'manual',credentials:'omit',signal:AbortSignal.timeout(120000),headers:{'User-Agent':'NEXORA-RC14-to-RC2-QA'}});
 if([301,302,303,307,308].includes(res.status)){const location=res.headers.get('location');assert.ok(location);await res.body?.cancel();url=new URL(location,url);continue;}
 assert.ok(res.ok,'Pinned asset unavailable');const length=Number(res.headers.get('content-length')||0);assert.ok(Number.isFinite(length)&&length<=limit);
 let n=0;const chunks=[];for await(const chunk of res.body){n+=chunk.length;assert.ok(n<=limit);chunks.push(chunk);}return Buffer.concat(chunks,n);
 }throw Error('Too many redirects');}
const json=async uri=>JSON.parse(await publicBytes(uri,1024*1024));
export function validateRc14Release(release){
 assert.equal(release.id,pin.release_id);assert.equal(release.tag_name,'v'+OLD);assert.equal(release.prerelease,true);assert.equal(release.draft,false);
 assert.equal(release.assets.length,8);
 for(const [name,p] of Object.entries({...pin.assets,'Nexora-Setup.exe':pin.installer})){
  const matches=release.assets.filter(a=>a.name===name);assert.equal(matches.length,1);const a=matches[0];assert.equal(a.id,p[0]);assert.equal(a.size,p[1]);
  assert.equal(a.digest,'sha256:'+p[2]);assert.equal(a.browser_download_url,download+name);}
}
export function validateRc2Manifest(manifest){
 assert.equal(manifest.version,VERSION);assert.equal(manifest.output_schema,21);assert.equal(manifest.max_input_schema,21);
 assert.equal(manifest.minimum_updater,'0.5.0');assert.equal(manifest.minimum_windows_build,17763);assert.deepEqual(manifest.obsolete,[]);
}
export function verifyCandidateProof(candidate,proof,source,proofSha){
 assert.match(source,/^[0-9a-f]{40}$/);assert.match(proofSha,/^[0-9a-f]{64}$/);
 assert.equal(proof.schema,1);assert.equal(proof.version,VERSION);assert.equal(proof.source_sha,source);
 assert.equal(proof.unsigned_proof_sha256,proofSha);assert.equal(proof.published,false);
 assert.deepEqual(Object.keys(proof.candidate).sort(),[...SIGNED].sort());
 for(const name of SIGNED)assert.equal(proof.candidate[name],hash(readFileSync(join(candidate,name))));
}
async function main(){
 assert.equal(process.platform,'win32');assert.equal(process.env.GITHUB_ACTIONS,'true');assert.equal(process.env.RUNNER_ENVIRONMENT,'github-hosted');
 assert.equal(process.env.GITHUB_REPOSITORY,REPO);assert.equal(process.env.GITHUB_REF,'refs/heads/main');assert.equal(process.env.GITHUB_EVENT_NAME,'workflow_dispatch');
 assert.equal(process.env.GITHUB_WORKFLOW_REF,REPO+'/.github/workflows/rc2-signed-candidate.yml@refs/heads/main');
 assert.ok(!process.env.NEXORA_UPDATE_SIGNING_KEY&&!process.env.NEXORA_GOOGLE_DESKTOP_SECRET&&!process.env.GH_TOKEN,'Never run candidate or old binaries with credentials');
 const [folder,reportPath,source,proofPath,proofSha]=process.argv.slice(2);assert.ok(folder&&reportPath&&source&&proofPath&&proofSha);
 const candidate=resolve(folder),report=resolve(reportPath),raw=Buffer.from(process.env.NEXORA_UPDATE_PUBLIC_KEY??'','base64');keyFor(raw);
 const proof=JSON.parse(readFileSync(proofPath));verifyCandidateProof(candidate,proof,source,proofSha);
 const names=Object.keys(pin.assets),candidateFiles=Object.fromEntries(names.map(name=>[name,readFileSync(join(candidate,name))]));
 validateRc2Manifest(signedMetadata(candidateFiles,raw,VERSION));assert.equal(hash(candidateFiles['update.exe']),hash(candidateFiles['update-recovery.exe']));
 const tag=await json(api+'/git/ref/tags/v'+OLD);assert.equal(tag.ref,'refs/tags/v'+OLD);assert.equal(tag.object.type,pin.ref_type);assert.equal(tag.object.sha,pin.ref_sha);
 validateRc14Release(await json(api+'/releases/tags/v'+OLD));
 const old={};for(const [name,p] of Object.entries(pin.assets)) old[name]=pinnedAsset(await publicBytes(download+name,p[1]),p);
 assert.equal(signedMetadata(old,raw,OLD).output_schema,21);assert.equal(hash(old['update.exe']),hash(old['update-recovery.exe']));
 assert.ok(process.env.RUNNER_TEMP);const temp=mkdtempSync(join(resolve(process.env.RUNNER_TEMP),'nexora-rc14-rc2-upgrade-'));
 try {
  const prior=join(temp,'published-'+OLD);mkdirSync(prior);for(const [name,bytes] of Object.entries(old))writeFileSync(join(prior,name),bytes,{flag:'wx'});
  const profile=join(temp,'isolated-profile');mkdirSync(profile);
  const script=fileURLToPath(new URL('./rc14_rc2_preview_rehearsal.py',import.meta.url));
  const child=spawnSync('python',[script,candidate,temp,report,source,JSON.stringify(pin)],{cwd:fileURLToPath(new URL('.',import.meta.url)),env:childEnvironment(profile),encoding:'utf8',windowsHide:true,timeout:540000,maxBuffer:65536});
  assert.ifError(child.error);assert.equal(child.status,0,child.stderr||child.stdout||'RC14 rehearsal failed');
  const result=JSON.parse(readFileSync(report));assert.equal(result.source_sha,source);assert.equal(result.version,VERSION);assert.equal(result.status,'verified');
  for(const name of SIGNED)assert.equal(result.candidate[name],proof.candidate[name]);
  console.log('Actual frozen RC14 updater applied signed RC2; DB, media, backups, history, recovery verified.');
 }finally{rmSync(temp,{recursive:true,force:true,maxRetries:4,retryDelay:300});}
}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href)await main();
