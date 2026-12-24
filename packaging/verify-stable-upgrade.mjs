// Read-only public old-version pinning; no release operations or signing credentials.
// The only executed binaries are exact previously signed recovery and candidate files,
// exclusively on a disposable hosted Windows runner using synthetic local data.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { signedMetadata, keyFor, pinnedAsset, hash, PINS, OLD_TAG_SHA, MAX_FILE } from './verify-rc13-compat.mjs';
const API = 'https://api.github.com/repos/Sh1kami/NEXORA';
const DOWNLOAD = 'https://github.com/Sh1kami/NEXORA/releases/download/';
const hosts = new Set(['api.github.com','github.com','release-assets.githubusercontent.com','objects.githubusercontent.com']);
export const legacyPins = JSON.parse(readFileSync(new URL('./legacy-upgrade-pins.json', import.meta.url)));
const required = ['Nexora.exe','update.exe','update-recovery.exe','update-manifest.json','update-manifest.sig','SHA256SUMS.txt','SHA256SUMS.sig'];
export function validatePins(pins=legacyPins) {
  assert.deepEqual(Object.keys(pins).sort(),['0.5.3','0.6.0-rc.13']);
  for(const [version,p] of Object.entries(pins)) {
    assert.deepEqual(Object.keys(p.assets).sort(), [...required].sort());
    assert.ok(Number.isSafeInteger(p.release_id) && p.release_id>0);
    assert.match(p.ref_sha,/^[0-9a-f]{40}$/);assert.match(p.source_sha,/^[0-9a-f]{40}$/);
    assert.equal(p.schema,version==='0.5.3'?20:21);
    assert.equal(p.prerelease,version!=='0.5.3');
    for(const [id,size,digest] of Object.values(p.assets)) {
      assert.ok(Number.isSafeInteger(id) && id>0 && Number.isSafeInteger(size) && size>0 && size<=MAX_FILE);
      assert.match(digest,/^[0-9a-f]{64}$/);
    }
    assert.equal(p.assets['update.exe'][2],p.assets['update-recovery.exe'][2]);
  }
  assert.equal(pins['0.6.0-rc.13'].ref_sha,OLD_TAG_SHA);
  for(const [name,pin] of Object.entries(PINS))assert.deepEqual(pins['0.6.0-rc.13'].assets[name],pin);
}
export function validateRelease(version,pin,release) {
  assert.equal(release.id,pin.release_id);assert.equal(release.tag_name,'v'+version);
  assert.equal(release.draft,false);assert.equal(release.prerelease,pin.prerelease);
  for(const [name,[id,size,digest]] of Object.entries(pin.assets)) {
    const matches=release.assets.filter(a=>a.name===name);
    assert.equal(matches.length,1,'Missing/duplicate pinned old asset');
    const [asset]=matches;
    assert.equal(asset.id,id);assert.equal(asset.size,size);assert.equal(asset.digest,'sha256:'+digest);
    assert.equal(asset.browser_download_url,DOWNLOAD+'v'+version+'/'+name);
  }
}
async function fetchPublic(uri,limit) {
  let url=new URL(uri);
  for(let redirects=0;redirects<=4;redirects++){
    assert.ok(url.protocol==='https:'&&hosts.has(url.hostname)&&!url.username&&!url.password&&!url.port);
    const res=await fetch(url,{signal:AbortSignal.timeout(120_000),redirect:'manual',credentials:'omit',headers:{'User-Agent':'NEXORA-legacy-upgrade-QA'}});
    if([301,302,303,307,308].includes(res.status)){
      const location=res.headers.get('location');assert.ok(location,'Missing GitHub redirect');
      await res.body?.cancel();url=new URL(location,url);continue;
    }
    assert.ok(res.ok,'Pinned public artifact unavailable');
    const length=Number(res.headers.get('content-length')||0);assert.ok(Number.isFinite(length)&&length<=limit);
    let size=0;const chunks=[];
    for await(const part of res.body){size+=part.length;assert.ok(size<=limit,'Oversized public response');chunks.push(part);}
    return Buffer.concat(chunks,size);
  }
  throw Error('Too many redirects');
}
async function acquire(version,pin,raw,target){
  const ref=JSON.parse(await fetchPublic(API+'/git/ref/tags/v'+version,64*1024));
  assert.equal(ref.ref,'refs/tags/v'+version);assert.equal(ref.object.type,pin.ref_type);assert.equal(ref.object.sha,pin.ref_sha);
  if(pin.ref_type==='tag'){
    const tag=JSON.parse(await fetchPublic(API+'/git/tags/'+pin.ref_sha,64*1024));
    assert.equal(tag.sha,pin.ref_sha);assert.equal(tag.object.type,'commit');assert.equal(tag.object.sha,pin.source_sha);
  }else assert.equal(pin.ref_sha,pin.source_sha);
  validateRelease(version,pin,JSON.parse(await fetchPublic(API+'/releases/tags/v'+version,1024*1024)));
  // Reuse byte-identical updater for recovery only after confirming independently published asset identity.
  const files={};
  for(const [name,asset] of Object.entries(pin.assets)) {
    files[name]=pinnedAsset(name==='update-recovery.exe'?files['update.exe']:await fetchPublic(DOWNLOAD+'v'+version+'/'+name,asset[1]),asset);
  }
  const manifest=signedMetadata(files,raw,version);
  assert.equal(manifest.output_schema,pin.schema,'Prior signed schema differs');
  assert.equal(hash(files['update.exe']),hash(files['update-recovery.exe']));
  mkdirSync(target);
  for(const [name,bytes] of Object.entries(files))writeFileSync(join(target,name),bytes,{flag:'wx'});
}
export function childEnvironment(root){
  // Do not hand the legacy binaries or Python harness any GitHub/OAuth/signing token.
  const env={};
  for(const name of ['SystemRoot','WINDIR','PATH','PATHEXT','SystemDrive','ComSpec','NUMBER_OF_PROCESSORS','PROCESSOR_ARCHITECTURE','GITHUB_ACTIONS','RUNNER_ENVIRONMENT','GITHUB_SHA','RUNNER_TEMP'])if(process.env[name])env[name]=process.env[name];
  for(const name of ['LOCALAPPDATA','APPDATA','USERPROFILE','TEMP','TMP','WEBVIEW2_USER_DATA_FOLDER'])env[name]=root;
  env.PYTHONOPTIMIZE='0';
  return env;
}
async function main(){
  assert.equal(process.platform,'win32');assert.equal(process.env.GITHUB_ACTIONS,'true');assert.equal(process.env.RUNNER_ENVIRONMENT,'github-hosted');
  assert.match(process.env.GITHUB_SHA||'',/^[0-9a-f]{40}$/);
  const [folder,version,report]=process.argv.slice(2);
  assert.ok(folder&&version&&report,'Usage: node verify-stable-upgrade.mjs candidate 0.6.0 report.json');
  assert.match(version,/^\d+\.\d+\.\d+$/,'Stable only');validatePins();
  const raw=Buffer.from(process.env.NEXORA_UPDATE_PUBLIC_KEY??'','base64');keyFor(raw);
  const candidate=resolve(folder);signedMetadata(Object.fromEntries(required.map(name=>[name,readFileSync(join(candidate,name))])),raw,version);
  assert.ok(process.env.RUNNER_TEMP,'Expected isolated hosted runner temp');
  const temp=mkdtempSync(join(resolve(process.env.RUNNER_TEMP),'nexora-stable-upgrade-'));
  try{
    for(const [old,pin] of Object.entries(legacyPins))await acquire(old,pin,raw,join(temp,'published-'+old));
    const profile=join(temp,'isolated-profile');mkdirSync(profile);
    const script=fileURLToPath(new URL('./stable_upgrade_rehearsal.py',import.meta.url));
    const child=spawnSync('python',[script,'--candidate',candidate,'--prior',temp,'--version',version,'--report',resolve(report)],
      {env:childEnvironment(profile),cwd:dirname(script),encoding:'utf8',windowsHide:true,timeout:540_000,maxBuffer:64*1024});
    assert.ifError(child.error);assert.equal(child.status,0,child.stdout||child.stderr||'Legacy updater rehearsal failed');
    console.log(child.stdout.trim());
  }finally{rmSync(temp,{recursive:true,force:true,maxRetries:4,retryDelay:300});}
}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href)await main();
