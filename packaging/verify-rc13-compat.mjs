// Pre-publication release gate: verify candidate using the original published RC13 updater.
// No install, update, recovery, profile, credentials, signing key, or release writes.
import assert from 'node:assert/strict';
import { createHash, createPublicKey, verify } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export const MAX_FILE = 120_000_000;
export const OLD_VERSION = '0.6.0-rc.13';
const TAG = 'v' + OLD_VERSION;
export const OLD_TAG_SHA = 'cf810de4ae5108a7288396476a0f456b3e7f781e';
const RELEASE_ID = 496350215;
export const KEY_ID = '33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86';
const REPO = 'Sh1kami/NEXORA';
export const PINS = Object.freeze({
  'update.exe': [935527342,15322624,'107a3a2f7c6e96c1e7b0df02ccc69544aaba93615200436effd533a1ec30edf1'],
  'update-manifest.json': [935526978,607,'cc2fef09f97e1821bddbf4f68bde661fd58b8f1acf1ce94dfc27c9aeacd961bc'],
  'update-manifest.sig': [935527040,89,'a457e0bc6bd8892079eae8323e07666a2279add3169d2febdf2fd08a89df9ff5'],
  'SHA256SUMS.txt': [935526902,496,'eb1cf735017ac0c04cfc9527cf9ad4ba925435e9bea376b49a1189ac0dde8701'],
  'SHA256SUMS.sig': [935526810,89,'10d3387d54d6b5db94077d456739b2441415b4bea7b4188724824741a77e1b87'],
});
const API = 'https://api.github.com/repos/' + REPO;
const DOWNLOAD = 'https://github.com/' + REPO + '/releases/download/' + TAG + '/';
const hosts = new Set(['api.github.com','github.com','release-assets.githubusercontent.com','objects.githubusercontent.com']);
export const hash = bytes => createHash('sha256').update(bytes).digest('hex');

async function fetchPublic(url, limit) {
  // Requests use no authentication: production key is public and solely for verification.
  assert.ok(hosts.has(new URL(url).hostname) && new URL(url).protocol === 'https:');
  const result = await fetch(url, { signal: AbortSignal.timeout(60_000),
    headers: { 'User-Agent': 'NEXORA-RC13-compatibility-QA', Accept: '*/*' },
    credentials: 'omit' });
  const destination = new URL(result.url);
  assert.ok(result.ok && destination.protocol === 'https:' && hosts.has(destination.hostname), 'Unexpected GitHub response');
  const length = Number(result.headers.get('content-length') || 0);
  assert.ok(Number.isFinite(length) && length <= limit, 'GitHub asset exceeds pinned size');
  const chunks = [];
  let total=0;
  for await(const chunk of result.body) {
    total += chunk.length;
    assert.ok(total<=limit, 'Oversized GitHub response');
    chunks.push(chunk);
  }
  return Buffer.concat(chunks,total);
}

export function pinnedAsset(bytes, pin) {
  assert.equal(bytes.length,pin[1],'Pinned release asset length differs');
  assert.equal(hash(bytes),pin[2],'Pinned release asset digest differs');
  return bytes;
}

export function keyFor(raw, expected=KEY_ID) {
  assert.equal(raw.length,32,'Expected production Ed25519 key');
  assert.equal(hash(raw),expected,'Expected original production signing key');
  return createPublicKey({ key:{kty:'OKP',crv:'Ed25519',x:raw.toString('base64url')},format:'jwk'});
}

export function signedMetadata(files,raw,version,expectedKey=KEY_ID) {
  const key=keyFor(raw,expectedKey);
  const manifest=files['update-manifest.json'];
  const sums=files['SHA256SUMS.txt'];
  for(const [payload,signature] of [[manifest,files['update-manifest.sig']],[sums,files['SHA256SUMS.sig']]]) {
    const encoded=signature.toString().trim();
    assert.match(encoded,/^[A-Za-z0-9+/]{86}==$/,'Invalid Ed25519 signature encoding');
    const sig=Buffer.from(encoded,'base64');
    assert.equal(sig.length,64);
    assert.ok(verify(null,payload,key,sig),'Production Ed25519 signature verification failed');
  }
  const parsed=JSON.parse(manifest);
  assert.equal(parsed.version,version,'Signed manifest version differs');
  assert.equal(parsed.key_id,expectedKey,'Signed manifest key id differs');
  assert.equal(parsed.format,1);
  assert.equal(parsed.architecture,'windows-x86_64');
  assert.deepEqual(parsed.files.map(x=>x.path).sort(),['Nexora.exe','update.exe']);
  const hashes=new Map();
  for(const line of sums.toString().trimEnd().split('\n')) {
    const match=/^([a-f0-9]{64})  ([A-Za-z0-9_.-]+)$/.exec(line);
    assert.ok(match && !hashes.has(match[2]),'Invalid checksum list');
    hashes.set(match[2],match[1]);
  }
  for(const file of parsed.files) {
    assert.ok(Number.isSafeInteger(file.size) && file.size>0 && file.size<=MAX_FILE,'Legacy 120 MB limit exceeded');
    assert.match(file.sha256,/^[a-f0-9]{64}$/);
    assert.equal(hashes.get(file.path),file.sha256,'Manifest and checksum disagree');
    if(files[file.path]) {
      assert.equal(files[file.path].length,file.size,'Signed binary size mismatch');
      assert.equal(hash(files[file.path]),file.sha256,'Signed binary digest mismatch');
    }
  }
  assert.equal(hashes.get('update-manifest.json'),hash(manifest));
  assert.equal(hashes.get('update-manifest.sig'),hash(files['update-manifest.sig']));
  return parsed;
}

async function main() {
  assert.equal(process.platform,'win32','Compatibility gate requires hosted Windows');
  assert.equal(process.env.GITHUB_ACTIONS,'true','Compatibility gate is CI-only');
  const [directory,version,reportFile]=process.argv.slice(2);
  assert.ok(directory && version && reportFile,'Usage: node verify-rc13-compat.mjs dist <version> <report.json>');
  assert.match(version,/^\d+\.\d+\.\d+(?:-rc\.\d+)?$/);
  assert.notEqual(version,OLD_VERSION,'Do not test original version against itself');
  const folder=resolve(directory), report=resolve(reportFile);
  const raw=Buffer.from(process.env.NEXORA_UPDATE_PUBLIC_KEY ?? '', 'base64');
  keyFor(raw);
  const candidate=Object.fromEntries([...Object.keys(PINS),'Nexora.exe'].map(name=>[name,readFileSync(join(folder,name))]));
  const manifest=signedMetadata(candidate,raw,version);

  const ref=JSON.parse(await fetchPublic(API+'/git/ref/tags/'+TAG,64*1024));
  assert.equal(ref.ref,'refs/tags/'+TAG);
  assert.equal(ref.object.type,'commit');
  assert.equal(ref.object.sha,OLD_TAG_SHA,'RC13 tag no longer resolves to pinned source');
  const release=JSON.parse(await fetchPublic(API+'/releases/tags/'+TAG,1024*1024));
  assert.equal(release.id,RELEASE_ID);
  assert.equal(release.tag_name,TAG);
  assert.equal(release.draft,false);
  assert.equal(release.prerelease,true);
  const old={};
  for(const [name,pin] of Object.entries(PINS)) {
    const matches=release.assets.filter(item=>item.name===name);
    assert.equal(matches.length,1,'Missing/duplicate RC13 asset');
    const [asset]=matches;
    assert.equal(asset.id,pin[0]);assert.equal(asset.size,pin[1]);
    assert.equal(asset.digest,'sha256:'+pin[2]);
    assert.equal(asset.browser_download_url,DOWNLOAD+name);
    old[name]=pinnedAsset(await fetchPublic(DOWNLOAD+name,pin[1]),pin);
  }
  signedMetadata(old,raw,OLD_VERSION);

  const isolated=mkdtempSync(join(tmpdir(),'nexora-rc13-verify-'));
  try {
    const exe=join(isolated,'update.exe');
    writeFileSync(exe,old['update.exe'],{flag:'wx'});
    const profile=join(isolated,'profile');mkdirSync(profile);
    // Do not expose CI, repo or app credentials to the published executable.
    // Verification-only CLI reads the given candidate directory and exits.
    const childEnv={LOCALAPPDATA:profile,APPDATA:profile,USERPROFILE:profile,TEMP:isolated,TMP:isolated};
    for(const k of ['SystemRoot','WINDIR','PATH']) if(process.env[k])childEnv[k]=process.env[k];
    const child=spawnSync(exe,['--verify-package','--package',folder],{
      cwd:isolated,encoding:'utf8',timeout:60_000,windowsHide:true,env:childEnv,maxBuffer:64*1024});
    assert.ifError(child.error);
    assert.equal(child.status,0,'Original RC13 updater rejected candidate: '+child.stdout);
    const result=JSON.parse(child.stdout);
    assert.equal(result.status,'verified');
    assert.equal(result.version,version);
    mkdirSync(dirname(report),{recursive:true});
    writeFileSync(report,JSON.stringify({status:'verified',version,old_version:OLD_VERSION,
      old_tag_sha:OLD_TAG_SHA,old_updater_sha256:PINS['update.exe'][2],key_id:KEY_ID,
      candidate_manifest_sha256:hash(candidate['update-manifest.json']),max_file_bytes:MAX_FILE,
      candidate_files:manifest.files.map(({path,size,sha256})=>({path,size,sha256}))},null,2)+'\n',{flag:'wx'});
  } finally { rmSync(isolated,{recursive:true,force:true}); }
  console.log('Original pinned RC13 updater verified the signed candidate '+version+' within its unchanged size limit.');
}

if (import.meta.url===pathToFileURL(process.argv[1]||'').href) await main();
