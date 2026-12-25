// Trusted main controller only. No candidate execution, no signing/OAuth secrets.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { lstatSync, readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { VERSION, SIGNED } from './rc2-preview-candidate.mjs';
import { pin as rc1, validateRc1Release, verifyCandidateProof } from './verify-rc1-rc2-upgrade.mjs';
import { pin as rc14, validateRc14Release } from './verify-rc14-rc2-upgrade.mjs';
const REPO='Sh1kami/NEXORA', TAG='v'+VERSION, BASE='https://api.github.com/repos/'+REPO;
const CHECKS=['oldVersionRecognized','tamperedRejected','tamperedPreserved','candidateVerified','applied','newBinariesExact','dataUnchanged','backupVerified','mediaUnchanged','historyVerified','recoveryRefreshed','journalCleared'];
const names=(a,b)=>assert.deepEqual([...a].sort(),[...b].sort());
const hash=b=>createHash('sha256').update(b).digest('hex');
const json=p=>JSON.parse(readFileSync(p,'utf8'));
export function validateUpgrade(report,proof,old,pin,controller){
 assert.equal(report.schema,1);assert.equal(report.source_sha,proof.source_sha);assert.equal(report.controller_sha,controller);
 assert.equal(report.version,VERSION);assert.equal(report.host,'github-hosted-windows');assert.equal(report.status,'verified');
 assert.deepEqual(report.candidate,proof.candidate);names(Object.keys(report.legacy),[old]);
 const legacy=report.legacy[old];assert.equal(legacy.prior_source_sha,pin.source_sha);assert.equal(legacy.prior_app_sha256,pin.assets['Nexora.exe'][2]);
 assert.equal(legacy.prior_recovery_sha256,pin.assets['update-recovery.exe'][2]);assert.equal(legacy.input_schema,pin.schema);
 assert.deepEqual(legacy.checks,Object.fromEntries(CHECKS.map(n=>[n,true])));
}
async function main(){
 assert.equal(process.env.GITHUB_ACTIONS,'true');assert.equal(process.env.RUNNER_ENVIRONMENT,'github-hosted');assert.equal(process.env.GITHUB_REPOSITORY,REPO);
 assert.equal(process.env.GITHUB_REF,'refs/heads/main');assert.equal(process.env.GITHUB_EVENT_NAME,'workflow_dispatch');
 assert.equal(process.env.GITHUB_WORKFLOW_REF,REPO+'/.github/workflows/rc2-signed-candidate.yml@refs/heads/main');
 assert.ok(!process.env.NEXORA_UPDATE_SIGNING_KEY&&!process.env.NEXORA_GOOGLE_DESKTOP_SECRET);
 const plan=JSON.parse(process.env.PLAN_JSON??'{}'),review=json(new URL('./rc2-reviewed-inputs.json',import.meta.url)),qa=json(new URL('./rc2-source-bundle-pin.json',import.meta.url));
 assert.equal(review.production_release_authorized,true);assert.equal(plan.controller_sha,process.env.GITHUB_SHA);assert.match(plan.controller_sha,/^[0-9a-f]{40}$/);
 assert.equal(plan.source,review.candidate_source);assert.equal(plan.qa.source,qa.source_qa_sha);assert.equal(plan.qa.run,qa.run_id);
 const [dir,proofFile,rc1File,rc14File]=process.argv.slice(2).map(p=>resolve(p));const proof=json(proofFile);
 verifyCandidateProof(dir,proof,plan.source,plan.approved_unsigned_proof_sha256);assert.equal(proof.controller_sha,plan.controller_sha);assert.equal(String(proof.build_run),String(plan.build.run));assert.equal(String(proof.vexora_source_run),String(qa.run_id));assert.equal(proof.source_qa_sha,qa.source_qa_sha);
 validateUpgrade(json(rc1File),proof,'1.0.0-rc.1',rc1,plan.controller_sha);validateUpgrade(json(rc14File),proof,'0.6.0-rc.14',rc14,plan.controller_sha);
 names(readdirSync(dir),SIGNED);const bytes={};for(const n of SIGNED){const path=join(dir,n),st=lstatSync(path);assert.ok(st.isFile()&&!st.isSymbolicLink()&&st.size>0&&st.size<=250_000_000);bytes[n]=readFileSync(path);assert.equal(hash(bytes[n]),proof.candidate[n]);}
 const token=process.env.GH_TOKEN;assert.ok(token,'Approved GitHub publish token missing');
 async function api(url,method='GET',body,content='application/json',notFound=false){
  const u=new URL(url);assert.ok((u.origin==='https://api.github.com'&&u.pathname.startsWith('/repos/'+REPO+'/'))||(u.origin==='https://uploads.github.com'&&/^\/repos\/Sh1kami\/NEXORA\/releases\/\d+\/assets$/.test(u.pathname)));
  const response=await fetch(u,{method,body,redirect:'error',headers:{Authorization:'Bearer '+token,Accept:'application/vnd.github+json','Content-Type':content,'X-GitHub-Api-Version':'2022-11-28','User-Agent':'NEXORA-RC2-reviewed-preview'},signal:AbortSignal.timeout(180000)});
  if(notFound&&response.status===404)return null;
  if(!response.ok)throw Error(method+' '+u.pathname+' HTTP '+response.status);
  return response.json();
 }
 const sameTag=async(old,pin,validator)=>{const tag=await api(BASE+'/git/ref/tags/v'+old);assert.equal(tag.object.type,pin.ref_type);assert.equal(tag.object.sha,pin.ref_sha);validator(await api(BASE+'/releases/tags/v'+old));};
 const stable=await api(BASE+'/releases/latest');assert.equal(stable.tag_name,'v0.5.3');assert.equal(stable.id,481014827);assert.equal(stable.draft,false);assert.equal(stable.prerelease,false);
 await sameTag('1.0.0-rc.1',rc1,validateRc1Release);await sameTag('0.6.0-rc.14',rc14,validateRc14Release);
 const branch=await api(BASE+'/git/ref/heads/'+review.candidate_branch);assert.equal(branch.object.type,'commit');assert.equal(branch.object.sha,plan.source);
 const source=await api(BASE+'/git/commits/'+plan.source);assert.equal(source.tree.sha,review.candidate_tree);
 const trusted=await api(BASE+'/git/ref/heads/main');assert.equal(trusted.object.sha,plan.controller_sha,'Trusted controller moved before publication');
 let tag=await api(BASE+'/git/ref/tags/'+TAG,'GET',undefined,undefined,true);
 if(!tag){tag=await api(BASE+'/git/refs','POST',JSON.stringify({ref:'refs/tags/'+TAG,sha:plan.source}));}
 assert.equal(tag.ref,'refs/tags/'+TAG);assert.equal(tag.object.type,'commit');assert.equal(tag.object.sha,plan.source);
 let release=await api(BASE+'/releases/tags/'+TAG,'GET',undefined,undefined,true);
 // GitHub can omit drafts from tag lookup. Find only the exact own prerelease draft if present.
 if(!release){const all=await api(BASE+'/releases?per_page=100');const matches=all.filter(x=>x.tag_name===TAG);assert.ok(matches.length<=1);release=matches[0];}
 if(!release){release=await api(BASE+'/releases','POST',JSON.stringify({tag_name:TAG,target_commitish:plan.source,name:'NEXORA 1.0.0-rc.2 · Windows x64',draft:true,prerelease:true,make_latest:'false',body:'### Предварительная версия 1.0.0-rc.2\n\n- Улучшения интерфейса, панели AI, синхронизации и визуальных эффектов.\n- Обновлённый модуль VEXORA и безопасная локальная проверка доступа. Доступ через облако остаётся закрытым до отдельной авторизации сервера; не выдаём тестовый доступ за реальный Google-вход.\n- Обновление проверено на предыдущих RC1 и RC14 в изолированной Windows-среде.\n\nЭто предрелиз для проверки, не стабильная версия.'}));}
 assert.equal(release.tag_name,TAG);assert.equal(release.prerelease,true);assert.ok(Number.isSafeInteger(release.id));
 const upload=new URL(release.upload_url.split('{')[0]);assert.equal(upload.origin,'https://uploads.github.com');assert.equal(upload.pathname,`/repos/${REPO}/releases/${release.id}/assets`);
 assert.ok(release.assets.every(a=>SIGNED.includes(a.name)));assert.equal(new Set(release.assets.map(a=>a.name)).size,release.assets.length);
 for(const n of SIGNED){let item=release.assets.find(a=>a.name===n);if(!item){assert.equal(release.draft,true,'Published release missing asset');upload.searchParams.set('name',n);if(n==='Nexora-Setup.exe'||n==='Nexora.exe')upload.searchParams.set('label',n==='Nexora.exe'?'NEXORA · Windows x64 · Portable':'NEXORA · Windows x64 · Setup');else upload.searchParams.delete('label');item=await api(upload.href,'POST',bytes[n],'application/octet-stream');}assert.equal(item.name,n);assert.equal(item.size,bytes[n].length);assert.equal(item.digest,'sha256:'+proof.candidate[n]);}
 release=await api(BASE+'/releases/'+release.id);names(release.assets.map(a=>a.name),SIGNED);
 for(const a of release.assets){assert.equal(a.size,bytes[a.name].length);assert.equal(a.digest,'sha256:'+proof.candidate[a.name]);}
 if(release.draft){const before=await api(BASE+'/releases/latest');assert.equal(before.id,stable.id);release=await api(BASE+'/releases/'+release.id,'PATCH',JSON.stringify({draft:false,prerelease:true,make_latest:'false'}));}
 assert.equal(release.draft,false);assert.equal(release.prerelease,true);assert.equal(release.tag_name,TAG);
 const after=await api(BASE+'/releases/latest');assert.equal(after.id,stable.id);assert.equal(after.tag_name,stable.tag_name);
 await sameTag('1.0.0-rc.1',rc1,validateRc1Release);await sameTag('0.6.0-rc.14',rc14,validateRc14Release);
 const feed=await api(BASE+'/releases?per_page=30');const listed=feed.filter(r=>r.id===release.id);assert.equal(listed.length,1);assert.equal(listed[0].prerelease,true);assert.equal(listed[0].draft,false);names(listed[0].assets.map(a=>a.name),SIGNED);
 console.log('Verified RC2 updater preview: '+release.html_url+'; stable and both frozen legacy releases unchanged.');
}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href)await main();
