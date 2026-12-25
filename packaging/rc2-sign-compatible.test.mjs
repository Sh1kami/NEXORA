import assert from 'node:assert/strict';
import test from 'node:test';
import {mkdtempSync,mkdirSync,writeFileSync,readFileSync,copyFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {generateKeyPairSync,createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {writeSigned,EXES,SIGNED} from './rc2-preview-candidate.mjs';
test('exact existing signing wire format: byte-identical under the same ephemeral key',()=>{
 const root=mkdtempSync(join(tmpdir(),'rc2-signer-contract-'));
 try{
  const p=join(root,'packaging');mkdirSync(p);mkdirSync(join(root,'ui'));
  writeFileSync(join(root,'ui/package.json'),JSON.stringify({version:'1.0.0-rc.2'}));
  copyFileSync(fileURLToPath(new URL('./sign-update.mjs',import.meta.url)),join(p,'sign-update.mjs'));
  const old=join(root,'dist');mkdirSync(old);const files={};
  for(const name of EXES){const b=Buffer.from('MZ synthetic '+(name==='update-recovery.exe'?'update.exe':name));files[name]=b;writeFileSync(join(old,name),b)}
  const key=generateKeyPairSync('ed25519');const raw=key.publicKey.export({type:'spki',format:'der'}).slice(-32);
  const env={};for(const name of ['PATH','SystemRoot','WINDIR','TEMP','TMP'])if(process.env[name])env[name]=process.env[name];
  env.NEXORA_UPDATE_PUBLIC_KEY=raw.toString('base64');env.NEXORA_UPDATE_SIGNING_KEY=key.privateKey.export({format:'pem',type:'pkcs8'});
  for(const args of [['packaging/sign-update.mjs'],['packaging/sign-update.mjs','dist','--checksums']]){
   if(args.length>1)for(const n of ['update-manifest.json','update-manifest.sig'])copyFileSync(join(old,'update-package',n),join(old,n));
   const result=spawnSync(process.execPath,args,{cwd:root,env,encoding:'utf8'});assert.equal(result.status,0,result.stderr);
  }
  const next=join(root,'new');writeSigned(files,next,key.privateKey,raw,{expectedKeyId:createHash('sha256').update(raw).digest('hex')});
  for(const name of SIGNED)assert.deepEqual(readFileSync(join(old,name)),readFileSync(join(next,name)),name);
 }finally{rmSync(root,{recursive:true,force:true})}
});
