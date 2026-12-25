// RC1-only, exact frozen public updater rehearsal; no stable gate or release operations.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { signedMetadata, keyFor, pinnedAsset, hash } from './verify-rc13-compat.mjs';
import { childEnvironment } from './verify-stable-upgrade.mjs';
const REPO='Sh1kami/NEXORA', OLD='0.6.0-rc.14', VERSION='1.0.0-rc.1';
const OLD_SHA='dbdb8b05974204604f5c7c100f29d003678fe990';
export const pin={release_id:496537263,ref_type:'commit',ref_sha:OLD_SHA,source_sha:OLD_SHA,schema:21,prerelease:true,assets:{
'Nexora.exe':[936402434,80015872,'def8ea47e6c47ca3cf04947ddb86be93ec10ff6ba9a419ca32042ddb19b35873'],
'SHA256SUMS.sig':[936402772,89,'cd73725d99ffe86ab2588e604f5af50f67ddbef465167198e59f7b594d6de198'],
'SHA256SUMS.txt':[936402851,496,'373503aa20a88c4b2bf556d1b9160f51386a76f9437135e0fbbd86f18ab2a8fa'],
'update-manifest.json':[936402916,606,'d135e8c8cea47b3f7e9955a4577d7a773966fd4c7d5eb7cebe2867dd330b1cb5'],
'update-manifest.sig':[936402963,89,'d32ee982053e9f2afa30ea8489421f3d8c332d4bbbd15ff39921feaa7911fa69'],
'update-recovery.exe':[936403036,15390208,'91df9279d3a5d12c225110e210937ceece63fc00d0e7096dce6cc272354d8cdc'],
'update.exe':[936403166,15390208,'91df9279d3a5d12c225110e210937ceece63fc00d0e7096dce6cc272354d8cdc']}};
const api='https://api.github.com/repos/'+REPO, download='https://github.com/'+REPO+'/releases/download/v'+OLD+'/';
const hosts=new Set(['api.github.com','github.com','release-assets.githubusercontent.com','objects.githubusercontent.com']);
async function publicBytes(uri,limit){let url=new URL(uri); for(let hops=0;hops<=4;hops++){
 assert.ok(url.protocol==='https:'&&hosts.has(url.hostname)&&!url.username&&!url.password&&!url.port);
 const res=await fetch(url,{redirect:'manual',credentials:'omit',signal:AbortSignal.timeout(120000),headers:{'User-Agent':'NEXORA-RC14-preview-upgrade-QA'}});
 if([301,302,303,307,308].includes(res.status)){const location=res.headers.get('location');assert.ok(location);await res.body?.cancel();url=new URL(location,url);continue;}
 assert.ok(res.ok,'Pinned asset unavailable');const length=Number(res.headers.get('content-length')||0);assert.ok(Number.isFinite(length)&&length<=limit);
 let n=0;const chunks=[];for await(const chunk of res.body){n+=chunk.length;assert.ok(n<=limit);chunks.push(chunk);}return Buffer.concat(chunks,n);
 }throw Error('Too many redirects');}
const json=async uri=>JSON.parse(await publicBytes(uri,1024*1024));
export function validateRc14Release(release){
 assert.equal(release.id,pin.release_id);assert.equal(release.tag_name,'v'+OLD);assert.equal(release.prerelease,true);assert.equal(release.draft,false);
 for(const [name,p] of Object.entries(pin.assets)){const matches=release.assets.filter(a=>a.name===name);assert.equal(matches.length,1);const a=matches[0];assert.equal(a.id,p[0]);assert.equal(a.size,p[1]);assert.equal(a.digest,'sha256:'+p[2]);assert.equal(a.browser_download_url,download+name);}
}
export function validateRc1Manifest(manifest){
 assert.equal(manifest.version,VERSION);assert.equal(manifest.output_schema,21);assert.equal(manifest.max_input_schema,21);assert.equal(manifest.minimum_updater,'0.5.0');assert.equal(manifest.minimum_windows_build,17763);assert.deepEqual(manifest.obsolete,[]);
}
async function main(){
 assert.equal(process.platform,'win32');assert.equal(process.env.GITHUB_ACTIONS,'true');assert.equal(process.env.RUNNER_ENVIRONMENT,'github-hosted');
 assert.equal(process.env.GITHUB_REPOSITORY,REPO);assert.equal(process.env.GITHUB_REF,'refs/heads/main');assert.equal(process.env.GITHUB_EVENT_NAME,'workflow_dispatch');
 assert.equal(process.env.GITHUB_WORKFLOW_REF,REPO+'/.github/workflows/publish-verified-preview.yml@refs/heads/main');
 const [folder,version,reportPath,source]=process.argv.slice(2);assert.ok(folder&&reportPath);assert.equal(version,VERSION);assert.match(source||'',/^[0-9a-f]{40}$/);assert.equal(process.env.GITHUB_SHA,source);
 const candidate=resolve(folder),report=resolve(reportPath);const raw=Buffer.from(process.env.NEXORA_UPDATE_PUBLIC_KEY??'','base64');keyFor(raw);
 const names=Object.keys(pin.assets), candidateFiles=Object.fromEntries(names.map(name=>[name,readFileSync(join(candidate,name))]));
 validateRc1Manifest(signedMetadata(candidateFiles,raw,VERSION));assert.equal(hash(candidateFiles['update.exe']),hash(candidateFiles['update-recovery.exe']));
 const tag=await json(api+'/git/ref/tags/v'+OLD);assert.equal(tag.ref,'refs/tags/v'+OLD);assert.equal(tag.object.type,'commit');assert.equal(tag.object.sha,OLD_SHA);
 validateRc14Release(await json(api+'/releases/tags/v'+OLD));
 const old={};for(const [name,p] of Object.entries(pin.assets)) old[name]=pinnedAsset(await publicBytes(download+name,p[1]),p);
 assert.equal(signedMetadata(old,raw,OLD).output_schema,21);assert.equal(hash(old['update.exe']),hash(old['update-recovery.exe']));
 assert.ok(process.env.RUNNER_TEMP);const temp=mkdtempSync(join(resolve(process.env.RUNNER_TEMP),'nexora-rc14-preview-upgrade-'));
 try {
   const prior=join(temp,'published-'+OLD);mkdirSync(prior);for(const [name,bytes] of Object.entries(old))writeFileSync(join(prior,name),bytes,{flag:'wx'});
   const profile=join(temp,'isolated-profile');mkdirSync(profile);
   const script=fileURLToPath(new URL('./rc14_preview_rehearsal.py',import.meta.url));
   const child=spawnSync('python',[script,candidate,temp,report,source,JSON.stringify(pin)],{cwd:fileURLToPath(new URL('.',import.meta.url)),env:childEnvironment(profile),encoding:'utf8',windowsHide:true,timeout:540000,maxBuffer:65536});
   assert.ifError(child.error);assert.equal(child.status,0,child.stderr||child.stdout||'RC14 rehearsal failed');
   const proof=JSON.parse(readFileSync(report));assert.equal(proof.source_sha,source);assert.equal(proof.version,VERSION);assert.equal(proof.status,'verified');
   for(const name of [...names,'Nexora-Setup.exe'])assert.equal(proof.candidate[name],hash(readFileSync(join(candidate,name))));
   console.log('Actual frozen RC14 updater applied signed RC1; DB, media, backup and recovery verified.');
 }finally{rmSync(temp,{recursive:true,force:true,maxRetries:4,retryDelay:300});}
}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href)await main();
