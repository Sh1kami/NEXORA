// Synthetic ephemeral keys only. Never sign any compiled candidate here.
import test from 'node:test';
import assert from 'node:assert/strict';
import {generateKeyPairSync,sign} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {hash,signedMetadata,MAX_FILE} from './verify-rc13-compat.mjs';
const {publicKey,privateKey}=generateKeyPairSync('ed25519');
const raw=Buffer.from(publicKey.export({format:'jwk'}).x,'base64url');
const keyId=hash(raw);
const sig=bytes=>Buffer.from(sign(null,bytes,privateKey).toString('base64')+'\n');
function fixture(version,size=5){
  const files={'Nexora.exe':Buffer.from('hello'),'update.exe':Buffer.from('world')};
  const manifest=Buffer.from(JSON.stringify({format:1,version,minimum_updater:'0.5.0',minimum_windows_build:17763,
    architecture:'windows-x86_64',max_input_schema:21,output_schema:21,key_id:keyId,
    files:Object.keys(files).map(path=>({path,sha256:hash(files[path]),size:path==='Nexora.exe'?size:5})),obsolete:[]}));
  files['update-manifest.json']=manifest;files['update-manifest.sig']=sig(manifest);
  files['SHA256SUMS.txt']=Buffer.from(Object.entries(files).map(([name,bytes])=>hash(bytes)+'  '+name+'\n').join(''));
  files['SHA256SUMS.sig']=sig(files['SHA256SUMS.txt']);return files;
}
test('v1 metadata must contain exact stable SemVer and original two-file/120MB format',()=>{
  const value=signedMetadata(fixture('1.0.0'),raw,'1.0.0',keyId);
  assert.equal(value.version,'1.0.0');assert.equal(value.minimum_updater,'0.5.0');
  assert.equal(value.format,1);assert.equal(value.max_input_schema,21);assert.equal(value.output_schema,21);
  for(const wrong of ['0.6.0','0.6.0-rc.14','1.0.0-rc.1','v1.0.0','1.0.1','1.0.0+build'])
    assert.throws(()=>signedMetadata(fixture(wrong),raw,'1.0.0',keyId),/version differs/);
  assert.throws(()=>signedMetadata(fixture('1.0.0',MAX_FILE+1),raw,'1.0.0',keyId),/120 MB/);
});
test('actual release signer contract remains unchanged across a version-only bump',()=>{
  const source=readFileSync(new URL('./sign-update.mjs',import.meta.url),'utf8');
  assert.match(source,/format:\s*1,/);assert.match(source,/minimum_updater:\s*'0\.5\.0'/);
  assert.match(source,/minimum_windows_build:\s*17763/);assert.match(source,/architecture:\s*'windows-x86_64'/);
  assert.match(source,/max_input_schema:\s*21/);assert.match(source,/output_schema:\s*21/);
  assert.match(source,/bytes\.length > 120_000_000/);
  assert.match(source,/const files = \['Nexora\.exe', 'update\.exe'\]/);
  assert.match(source,/\.version;/);assert.match(source,/obsolete: \[\]/);
});
