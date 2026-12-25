import assert from 'node:assert/strict';
import test from 'node:test';
import { createHash, generateKeyPairSync, verify } from 'node:crypto';
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { VERSION, RAW, SIGNED, EXES, verifyUnsigned, writeSigned } from './rc2-preview-candidate.mjs';
const hash=b=>createHash('sha256').update(b).digest('hex');
const source='a'.repeat(40), run='12345', sourceRun='777';
test('proof binding, detached Ed25519, immutable eight canonical public assets',()=>{
 const root=mkdtempSync(join(tmpdir(),'rc2-preview-proof-'));
 try {
 const d=join(root,'unsigned'),out=join(root,'signed');mkdirSync(d);
 for(const name of RAW)writeFileSync(join(d,name),Buffer.from('MZ '+(name==='update-recovery.exe'?'update.exe':name)));
 const files=Object.fromEntries(RAW.map(name=>{const b=readFileSync(join(d,name));return [name,{size:b.length,sha256:hash(b)}]}));
 const proof={schema:1,version:VERSION,source_sha:source,build_run:run,vexora_source_run:sourceRun,source_qa_sha:'c'.repeat(40),vexora_source_proof_sha256:'d'.repeat(64),
 evidence_sha256:Object.fromEntries(['native','entitlement_denial','native_lease_test','installer','cloud','test_attestation'].map(name=>[name,'e'.repeat(64)])),cloud_desktop_oauth_configured:true,
   vexora_source:'ef1ce3a6f2b80ae143b82ca0564634da61b2a807',vexora_tree:'1d61be6198355a778ebc47c190ca5e6be2fb8ec7',
   vexora_dependency_lock_sha256:'b61d2585fd56094b60176d8fac85fbff552847edd9591964071146d0c8f6805c',
   vexora_sha256:'b'.repeat(64),vexora_size:512,native_source_sha:source,native_binary_sha256:files['Nexora.exe'].sha256,files,
   checks:{unsigned_build:true,ui_and_rust:true,native_user:true,packaged_native_local_denial:true,native_test_only_accepted_lease_and_revocation:true,browser_regressions:true,real_google_authorized_packaged_lifecycle:false,auth_server_deployed:false,installer_install_uninstall:true,portable_zip_exact:true,production_cloud_health:true,no_release_publication:true}};
 const input=p=>{const proofBytes=Buffer.from(JSON.stringify(p));return {candidateSource:source,buildRun:run,sourceRun,expectedProofSha:hash(proofBytes),proofBytes};};
 const bytes=verifyUnsigned(d,proof,input(proof));
 assert.throws(()=>verifyUnsigned(d,{...proof,cloud_desktop_oauth_configured:false},input({...proof,cloud_desktop_oauth_configured:false})));
 assert.throws(()=>verifyUnsigned(d,proof,{...input(proof),expectedProofSha:'0'.repeat(64)}));
 assert.throws(()=>verifyUnsigned(d,proof,{...input(proof),buildRun:'999'}));
 const key=generateKeyPairSync('ed25519');const raw=key.publicKey.export({type:'spki',format:'der'}).subarray(-32);
 assert.throws(()=>writeSigned(bytes,join(root,'foreign'),generateKeyPairSync('ed25519').privateKey,raw,{expectedKeyId:hash(raw)}));
 const result=writeSigned(bytes,out,key.privateKey,raw,{expectedKeyId:hash(raw)});
 assert.deepEqual(readdirSync(out).sort(),[...SIGNED].sort());
 for(const name of EXES)assert.equal(result[name],files[name].sha256);
 const manifest=readFileSync(join(out,'update-manifest.json'));assert.equal(JSON.parse(manifest).version,VERSION);
 assert.equal(JSON.parse(manifest).output_schema,21);
 assert.ok(verify(null,manifest,key.publicKey,Buffer.from(readFileSync(join(out,'update-manifest.sig'),'utf8').trim(),'base64')));
 const sums=readFileSync(join(out,'SHA256SUMS.txt'));assert.ok(verify(null,sums,key.publicKey,Buffer.from(readFileSync(join(out,'SHA256SUMS.sig'),'utf8').trim(),'base64')));
 writeFileSync(join(d,'Nexora.exe'),'MZ wrong');assert.throws(()=>verifyUnsigned(d,proof,input(proof)));
 }finally{rmSync(root,{recursive:true,force:true});}
});
