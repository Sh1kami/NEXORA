import test from 'node:test';
import assert from 'node:assert/strict';
import { generateKeyPairSync,sign } from 'node:crypto';
import { hash,keyFor,pinnedAsset,signedMetadata,MAX_FILE } from './verify-rc13-compat.mjs';
const {publicKey,privateKey}=generateKeyPairSync('ed25519');
const raw=Buffer.from(publicKey.export({format:'jwk'}).x,'base64url');
const keyId=hash(raw);
function fixture(size=5) {
  const files={'Nexora.exe':Buffer.from('hello'),'update.exe':Buffer.from('world')};
  const manifest=Buffer.from(JSON.stringify({format:1,version:'0.6.0',architecture:'windows-x86_64',
    key_id:keyId,files:Object.keys(files).map(path=>({path,sha256:hash(files[path]),size:path==='Nexora.exe'?size:5}))}));
  files['update-manifest.json']=manifest;
  files['update-manifest.sig']=Buffer.from(sign(null,manifest,privateKey).toString('base64')+'\n');
  files['SHA256SUMS.txt']=Buffer.from(Object.entries(files).map(([name,bytes])=>hash(bytes)+'  '+name+'\n').join(''));
  files['SHA256SUMS.sig']=Buffer.from(sign(null,files['SHA256SUMS.txt'],privateKey).toString('base64')+'\n');
  return files;
}
test('pin validates length and digest',()=>{
  const b=Buffer.from('fixture'), p=[42,b.length,hash(b)];
  assert.deepEqual(pinnedAsset(b,p),b);
  assert.throws(()=>pinnedAsset(Buffer.from('tamper!'),p),/digest/);
  assert.throws(()=>pinnedAsset(Buffer.from('short'),p),/length/);
});
test('signed metadata validates and rejects foreign key',()=>{
  assert.equal(signedMetadata(fixture(),raw,'0.6.0',keyId).version,'0.6.0');
  assert.throws(()=>keyFor(raw),/original production/);
  assert.throws(()=>signedMetadata(fixture(),raw,'0.6.1',keyId),/version/);
});
test('tampered binary, manifest, and checksums fail closed',()=>{
  for(const [name,bytes,pattern] of [
    ['Nexora.exe',Buffer.from('xxxxx'),/digest/],
    ['update-manifest.json',Buffer.from('{}'),/signature/],
    ['SHA256SUMS.txt',Buffer.from('altered'),/signature/],
  ]) {
    const data=fixture();data[name]=bytes;
    assert.throws(()=>signedMetadata(data,raw,'0.6.0',keyId),pattern);
  }
});
test('signed legacy size ceiling cannot be bypassed',()=>{
  assert.throws(()=>signedMetadata(fixture(MAX_FILE+1),raw,'0.6.0',keyId),/120 MB/);
});
