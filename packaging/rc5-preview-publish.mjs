// Exact RC5 preview-only controller. No signing, executable launch, or stable publication.
import assert from 'node:assert/strict';
import {createHash,createPublicKey,verify} from 'node:crypto';
import {createReadStream,lstatSync,readFileSync,readdirSync,realpathSync,writeFileSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
const REPO='Sh1kami/NEXORA',TAG='v1.0.0-rc.5',VERSION='1.0.0-rc.5',KEY='33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86';
const PARENT='28f2cd9f49d1d63ce8d3f04994fe4ee284639030';
const MARKER_SHA='c5707b12ee22a306e73caa6adfd3ea92a4a4e2322eddc198e9e1e6137fa680d2',PIN_SHA='8ee918757202b796be36577c21589b536a50a437ece619823720d09b2c3369ff';
const BASE='https://api.github.com/repos/'+REPO;
const EXES=['Nexora.exe','update.exe','update-recovery.exe','Nexora-Setup.exe'];
const SIGNED=[...EXES,'update-manifest.json','update-manifest.sig','SHA256SUMS.txt','SHA256SUMS.sig'];
const RELEASE_NAME='NEXORA 1.0.0-rc.5 · Windows x64';
const RELEASE_BODY="### Предварительная версия 1.0.0-rc.5\n\n- Исправления состояния входа Google и восстановления профиля после локального сброса.\n- Улучшения интерфейса и диагностики.\n- Проверены установка, перезапуск после сброса, сохранность данных, подписанное обновление и восстановление с RC4, RC3, RC2, RC1 и RC14 в изолированной Windows-среде.\n\nЭто предрелиз для тестирования, не стабильная версия. Реальный Google-вход, работа поверх физической игры и аппаратное размытие на пользовательском ПК требуют дополнительной проверки.";
const hash=b=>createHash('sha256').update(b).digest('hex');
const names=(actual,want)=>assert.deepEqual([...actual].sort(),[...want].sort());
const j=b=>JSON.parse(b.toString('utf8').replace(/^\uFEFF/,''));
function ordinary(path,dir=false){const st=lstatSync(path);assert.ok(!st.isSymbolicLink()&&(dir?st.isDirectory():st.isFile()));assert.equal(realpathSync(path).toLowerCase(),resolve(path).toLowerCase());return st;}
function bounded(path,max){const st=ordinary(path);assert.ok(st.size>0&&st.size<=max);const b=readFileSync(path);assert.equal(b.length,st.size);return b;}
function reviewed(path,expected){let b=bounded(path,1000000);if(hash(b)!==expected){const n=Buffer.from(b.toString('utf8').replace(/\r\n/g,'\n'));assert.ok(b.equals(Buffer.from(n.toString('utf8').replace(/\n/g,'\r\n'))));b=n;}assert.equal(hash(b),expected);return j(b);}
export function validateMarker(m,p){
 assert.equal(m.schema,1);assert.equal(m.purpose,'RC5_EXACT_PREVIEW_PUBLICATION_ONLY');assert.equal(m.candidate_version,VERSION);assert.equal(m.candidate_tag,TAG);
 assert.equal(m.candidate_source,p.candidate_source_sha);assert.equal(m.candidate_tree,p.candidate_source_tree);assert.equal(m.environment,'rc3-publication');assert.equal(m.pins_sha256,PIN_SHA);assert.equal(m.publish_approved,true);
 for(const k of ['stable_release_authorized','production_release_authorized','sign_approved','oauth_build_approved','rehearsal_approved','native_test_approved'])assert.equal(m[k],false);
 assert.deepEqual(m.stage4,p.stage4);assert.deepEqual(m.stage3,p.stage3);assert.deepEqual(m.stage2,p.stage2);assert.deepEqual(m.signed_candidate,p.signed_candidate);
 assert.equal(p.candidate_source_sha,'6699a99e25f2aacb98e293d3efe3298ba28c7ed4');assert.equal(p.candidate_source_tree,'72fe591ac4178f3b4308270cb3d1be96ab87e1d1');
}
export function verifyFiles(files,proof,rehearsal,p,publicRaw){
 names(Object.keys(files),SIGNED);names(Object.keys(p.signed_candidate),SIGNED);
 assert.equal(hash(proof),p.stage3.signed_proof_sha256);assert.equal(hash(rehearsal),p.stage4.proof_sha256);assert.deepEqual(j(proof),p.signed_proof);assert.deepEqual(j(rehearsal),p.rehearsal_proof);
 for(const n of SIGNED){assert.equal(hash(files[n]),p.signed_candidate[n]);assert.equal(files[n].length,p.signed_asset_sizes[n]);}
 for(const n of EXES){assert.equal(hash(files[n]),p.stage1.files[n]);assert.equal(files[n].length,p.stage1.file_sizes[n]);assert.equal(files[n].subarray(0,2).toString(),'MZ');}
 assert.ok(files['update.exe'].equals(files['update-recovery.exe']));
 const report=j(rehearsal);assert.equal(report.reset_native_qa,true);assert.equal(j(proof).reset_native_qa,true);
 assert.deepEqual(report.candidate,p.signed_candidate);assert.equal(report.status,'verified');assert.equal(report.host,'github-hosted-windows');assert.equal(report.controller_sha,PARENT);
 for(const k of ['published','production_deployed','real_google','physical_game','hardware_blur'])assert.equal(report[k],false);
 const apply=['oldVersionRecognized','tamperedRejected','tamperedPreserved','candidateVerified','applied','newBinariesExact','dataUnchanged','backupVerified','mediaUnchanged','historyVerified','recoveryRefreshed','journalCleared'];
 const rollback=['restoredOldBinaries','preservedReceipt','preservedDbMedia','rollbackHistory','journalCleared','secondRecoveryIdempotent'];
 names(Object.keys(report.legacy),Object.keys(p.priors));
 for(const [old,pin] of Object.entries(p.priors)){
  const x=report.legacy[old];for(const branch of [x.apply,x.rollback]){assert.equal(branch.prior_source_sha,pin.source_sha);assert.equal(branch.prior_app_sha256,pin.assets['Nexora.exe'][2]);assert.equal(branch.prior_recovery_sha256,pin.assets['update-recovery.exe'][2]);}
  assert.equal(x.apply.input_schema,21);assert.deepEqual(x.apply.checks,Object.fromEntries(apply.map(k=>[k,true])));assert.deepEqual(x.rollback.checks,Object.fromEntries(rollback.map(k=>[k,true])));
 }
 assert.equal(publicRaw.length,32);assert.equal(hash(publicRaw),KEY);const key=createPublicKey({key:{kty:'OKP',crv:'Ed25519',x:publicRaw.toString('base64url')},format:'jwk'});
 for(const [payload,sig] of [['update-manifest.json','update-manifest.sig'],['SHA256SUMS.txt','SHA256SUMS.sig']]){
  assert.match(files[sig].toString('ascii'),/^[A-Za-z0-9+/]{86}==\n$/);assert.ok(verify(null,files[payload],key,Buffer.from(files[sig].toString().trim(),'base64')));
 }
 assert.deepEqual(j(files['update-manifest.json']),{format:1,version:VERSION,minimum_updater:'0.5.0',minimum_windows_build:17763,architecture:'windows-x86_64',max_input_schema:21,output_schema:21,key_id:KEY,files:['Nexora.exe','update.exe'].map(path=>({path,size:files[path].length,sha256:hash(files[path])})),obsolete:[]});
 assert.equal(files['SHA256SUMS.txt'].toString(),[...EXES,'update-manifest.json','update-manifest.sig'].map(n=>hash(files[n])+'  '+n+'\n').join(''));
 return true;
}
async function exactArchive(path,size,digest){const st=ordinary(path);assert.equal(st.size,size);const h=createHash('sha256');let n=0;for await(const c of createReadStream(path)){n+=c.length;assert.ok(n<=size);h.update(c);}assert.equal(n,size);assert.equal(h.digest('hex'),digest);assert.equal(ordinary(path).size,size);}
export function validatePrior(tag,release,pin,version,stable=false){
 const t='v'+version,assets=stable?pin.assets:{...pin.assets,'Nexora-Setup.exe':pin.installer};
 assert.equal(tag.ref,'refs/tags/'+t);assert.equal(tag.object.type,pin.ref_type);assert.equal(tag.object.sha,pin.ref_sha);
 assert.equal(release.id,pin.release_id);assert.equal(release.tag_name,t);assert.equal(release.draft,false);assert.equal(release.prerelease,!stable);
 names(release.assets.map(a=>a.name),Object.keys(assets));for(const a of release.assets){const [id,size,digest]=assets[a.name];assert.equal(a.id,id);assert.equal(a.size,size);assert.equal(a.digest,'sha256:'+digest);assert.equal(a.browser_download_url,'https://github.com/'+REPO+'/releases/download/'+t+'/'+a.name);}
}
export function parseVersion(tag){if(typeof tag!=='string'||tag.length>80)return null;const m=/^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/.exec(tag);if(!m)return null;const pre=m[4]?.split('.')??[],nums=m.slice(1,4).map(BigInt);if(nums.some(n=>n>18446744073709551615n)||pre.some(x=>/^\d+$/.test(x)&&x.length>1&&x[0]==='0'))return null;return {nums,pre};}
export function cmp(a,b){for(let i=0;i<3;i++)if(a.nums[i]!==b.nums[i])return a.nums[i]>b.nums[i]?1:-1;if(!a.pre.length||!b.pre.length)return a.pre.length===b.pre.length?0:a.pre.length?-1:1;for(let i=0;i<Math.min(a.pre.length,b.pre.length);i++){const x=a.pre[i],y=b.pre[i];if(x===y)continue;const nx=/^\d+$/.test(x),ny=/^\d+$/.test(y);if(nx&&ny)return BigInt(x)>BigInt(y)?1:-1;if(nx!==ny)return nx?-1:1;return x>y?1:-1;}return Math.sign(a.pre.length-b.pre.length);}
export function highestPreview(feed,current){const c=parseVersion(current);let selected=null;for(const r of feed){if(r.draft||r.prerelease!==true)continue;const v=parseVersion(r.tag_name);if(!v||!v.pre.length||cmp(v,c)<=0)continue;if(!selected||cmp(v,selected.v)>0)selected={r,v};}return selected?.r??null;}
export function assertNoCompetingPreview(feed,tag,id){const target=parseVersion(tag);for(const r of feed){if(r.draft||r.prerelease!==true)continue;const v=parseVersion(r.tag_name);if(v&&v.pre.length&&cmp(v,target)>=0)assert.equal(r.id,id,'Competing preview at same or greater precedence');}}
export function validateAsset(item,n,p,files){assert.equal(item.name,n);assert.ok(Number.isSafeInteger(item.id)&&item.id>0);assert.equal(item.state,'uploaded');assert.equal(item.size,files[n].length);assert.equal(item.digest,'sha256:'+p.signed_candidate[n]);}
export function validateDraft(release,id,expectedNames,p,files){assert.equal(release.id,id);assert.equal(release.tag_name,TAG);assert.equal(release.name,RELEASE_NAME);assert.equal(release.draft,true);assert.equal(release.prerelease,true);names(release.assets.map(a=>a.name),expectedNames);for(const a of release.assets)validateAsset(a,a.name,p,files);}
export function createApi(token,mode,fetcher=fetch){
 assert.ok(token&&['preflight','publish'].includes(mode));let createdId=null,tagCreated=false,releaseCreated=false,patched=false;
 async function request(path,{method='GET',body,content='application/json',notFound=false}={}){
  const url=new URL(path.startsWith('https://')?path:BASE+path);
  assert.ok(!url.username&&!url.password&&!url.port&&url.protocol==='https:');
  if(method==='GET'){
   assert.equal(url.origin,'https://api.github.com');assert.ok(url.pathname.startsWith('/repos/'+REPO+'/'));
   const tail=url.pathname.slice(('/repos/'+REPO).length);
   assert.ok(['/releases/latest','/releases','/git/ref/heads/main','/git/commits/6699a99e25f2aacb98e293d3efe3298ba28c7ed4','/environments/rc3-publication','/environments/rc3-publication/deployment-branch-policies'].includes(tail)||/^\/(?:releases\/tags|git\/ref\/tags)\/v(?:0\.5\.3|0\.6\.0-rc\.14|1\.0\.0-rc\.[12345])$/.test(tail)||createdId&&tail==='/releases/'+createdId);
   if(tail==='/releases'){assert.ok([...url.searchParams.keys()].every(k=>['per_page','page'].includes(k)));}else assert.equal(url.search,'');
  }else{
   assert.equal(mode,'publish');assert.ok(!patched);
   if(method==='POST'&&url.origin==='https://api.github.com'&&url.pathname==='/repos/'+REPO+'/git/refs'){assert.equal(tagCreated,false);assert.equal(url.search,'');assert.deepEqual(JSON.parse(body),{ref:'refs/tags/'+TAG,sha:'6699a99e25f2aacb98e293d3efe3298ba28c7ed4'});}
   else if(method==='POST'&&url.origin==='https://api.github.com'&&url.pathname==='/repos/'+REPO+'/releases'){assert.ok(tagCreated&&!releaseCreated);assert.equal(url.search,'');assert.deepEqual(JSON.parse(body),{tag_name:TAG,target_commitish:'6699a99e25f2aacb98e293d3efe3298ba28c7ed4',name:RELEASE_NAME,draft:true,prerelease:true,make_latest:'false',body:RELEASE_BODY});}
   else if(method==='POST'&&url.origin==='https://uploads.github.com'&&createdId&&url.pathname==='/repos/'+REPO+'/releases/'+createdId+'/assets'){assert.equal(content,'application/octet-stream');assert.ok(SIGNED.includes(url.searchParams.get('name')));assert.ok([...url.searchParams.keys()].every(k=>['name','label'].includes(k)));assert.ok(Buffer.isBuffer(body));}
   else if(method==='PATCH'&&url.origin==='https://api.github.com'&&createdId&&url.pathname==='/repos/'+REPO+'/releases/'+createdId){assert.equal(url.search,'');assert.deepEqual(JSON.parse(body),{draft:false,prerelease:true,make_latest:'false'});}
   else assert.fail('Unapproved remote operation');
  }
  const response=await fetcher(url,{method,body,redirect:'error',headers:{Authorization:'Bearer '+token,Accept:'application/vnd.github+json','Content-Type':content,'X-GitHub-Api-Version':'2022-11-28','User-Agent':'NEXORA-RC5-reviewed-preview'},signal:AbortSignal.timeout(180000)});
  if(notFound&&method==='GET'&&response.status===404)return null;if(!response.ok)throw Error(method+' '+url.pathname+' HTTP '+response.status);
  const result=await response.json();
  if(method==='POST'&&url.origin==='https://api.github.com'&&url.pathname.endsWith('/git/refs'))tagCreated=true;
  if(method==='POST'&&url.origin==='https://api.github.com'&&url.pathname.endsWith('/releases')){assert.ok(Number.isSafeInteger(result.id)&&result.id>0);createdId=result.id;releaseCreated=true;}
  if(method==='PATCH')patched=true;
  return result;
 }
 return request;
}
export function validateEnvironment(env,policies){
 assert.equal(env.name,'rc3-publication');assert.equal(env.can_admins_bypass,false,'Publication administrator bypass must be disabled');assert.equal(env.id,32218036031,'Exact pre-existing publication environment differs');
 const rules=env.protection_rules.filter(r=>r.type==='required_reviewers');assert.equal(rules.length,1,'Publication must require owner review');
 assert.equal(rules[0].reviewers.length,1);assert.equal(rules[0].reviewers[0].type,'User');assert.equal(rules[0].reviewers[0].reviewer.login,'Sh1kami');
 assert.equal(env.deployment_branch_policy.custom_branch_policies,true);assert.equal(env.deployment_branch_policy.protected_branches,false);
 assert.equal(policies.total_count,1);assert.equal(policies.branch_policies.length,1);assert.equal(policies.branch_policies[0].name,'main');assert.equal(policies.branch_policies[0].type,'branch');
}
async function environment(api){validateEnvironment(await api('/environments/rc3-publication'),await api('/environments/rc3-publication/deployment-branch-policies'));}
async function unchanged(api,p,head,checkMain=true){
 if(checkMain){const main=await api('/git/ref/heads/main');assert.equal(main.ref,'refs/heads/main');assert.equal(main.object.type,'commit');assert.equal(main.object.sha,head);}
 const src=await api('/git/commits/'+p.candidate_source_sha);assert.equal(src.sha,p.candidate_source_sha);assert.equal(src.tree.sha,p.candidate_source_tree);
 const stable=await api('/releases/latest');validatePrior(await api('/git/ref/tags/v0.5.3'),stable,p.prior_stable,'0.5.3',true);
 for(const [v,pin] of Object.entries(p.priors))validatePrior(await api('/git/ref/tags/v'+v),await api('/releases/tags/v'+v),pin,v);
}
async function allMatching(api){const matches=[];for(let page=1;page<=20;page++){const rows=await api('/releases?per_page=100&page='+page);assert.ok(Array.isArray(rows)&&rows.length<=100);matches.push(...rows.filter(r=>r.tag_name===TAG));if(rows.length<100)return matches;}assert.fail('Cannot prove no matching draft in bounded release history');}
export async function preflight(api,p,head){
 await environment(api);await unchanged(api,p,head);
 assert.equal(await api('/git/ref/tags/'+TAG,{notFound:true}),null,'Target tag already exists; stop, no overwrite');
 assert.equal(await api('/releases/tags/'+TAG,{notFound:true}),null,'Target release already exists');
 assert.equal((await allMatching(api)).length,0,'Target draft exists; separate approval required');
 const feed=await api('/releases?per_page=30');assert.equal(highestPreview(feed,'v0.5.3')?.id,p.priors['1.0.0-rc.4'].release_id,'Prior preview feed moved');assert.equal(highestPreview(feed,'v1.0.0-rc.4'),null,'Higher preview already present');assertNoCompetingPreview(feed,'v1.0.0-rc.4',p.priors['1.0.0-rc.4'].release_id);
}
export async function publishExact(api,p,head,files){
 await preflight(api,p,head);
 // From this point a failure may leave a tag or draft. Never delete, overwrite, or retry automatically.
 const tag=await api('/git/refs',{method:'POST',body:JSON.stringify({ref:'refs/tags/'+TAG,sha:p.candidate_source_sha})});assert.equal(tag.ref,'refs/tags/'+TAG);assert.equal(tag.object.type,'commit');assert.equal(tag.object.sha,p.candidate_source_sha);
 const draft=await api('/releases',{method:'POST',body:JSON.stringify({tag_name:TAG,target_commitish:p.candidate_source_sha,name:RELEASE_NAME,draft:true,prerelease:true,make_latest:'false',body:RELEASE_BODY})});
 const id=draft.id;assert.ok(Number.isSafeInteger(id)&&id>0);validateDraft(draft,id,[],p,files);
 const upload=new URL(draft.upload_url.split('{')[0]);assert.equal(upload.origin,'https://uploads.github.com');assert.equal(upload.pathname,'/repos/'+REPO+'/releases/'+id+'/assets');assert.equal(upload.search,'');
 const ids={};
 for(const n of SIGNED){upload.searchParams.set('name',n);if(n==='Nexora-Setup.exe'||n==='Nexora.exe')upload.searchParams.set('label',n==='Nexora.exe'?'NEXORA · Windows x64 · Portable':'NEXORA · Windows x64 · Setup');else upload.searchParams.delete('label');const item=await api(upload.href,{method:'POST',body:files[n],content:'application/octet-stream'});validateAsset(item,n,p,files);ids[n]=item.id;}
 assert.equal(new Set(Object.values(ids)).size,SIGNED.length);
 const exact=await api('/releases/'+id);validateDraft(exact,id,SIGNED,p,files);for(const a of exact.assets)assert.equal(a.id,ids[a.name]);
 await environment(api);await unchanged(api,p,head);
 const t=await api('/git/ref/tags/'+TAG);assert.equal(t.object.type,'commit');assert.equal(t.object.sha,p.candidate_source_sha);
 const only=await allMatching(api);assert.equal(only.length,1);assert.equal(only[0].id,id);assert.equal(only[0].draft,true);
 const before=await api('/releases?per_page=30');assert.equal(highestPreview(before,'v1.0.0-rc.4'),null,'Higher preview appeared during upload');assertNoCompetingPreview(before,'v1.0.0-rc.4',p.priors['1.0.0-rc.4'].release_id);
 const published=await api('/releases/'+id,{method:'PATCH',body:JSON.stringify({draft:false,prerelease:true,make_latest:'false'})});
 assert.equal(published.id,id);assert.equal(published.tag_name,TAG);assert.equal(published.draft,false);assert.equal(published.prerelease,true);
 const verified=await api('/releases/tags/'+TAG);assert.equal(verified.id,id);assert.equal(verified.draft,false);assert.equal(verified.prerelease,true);names(verified.assets.map(a=>a.name),SIGNED);for(const a of verified.assets){validateAsset(a,a.name,p,files);assert.equal(a.id,ids[a.name]);}
 const finalTag=await api('/git/ref/tags/'+TAG);assert.equal(finalTag.object.type,'commit');assert.equal(finalTag.object.sha,p.candidate_source_sha);
 await unchanged(api,p,head,false);
 const feed=await api('/releases?per_page=30');const visible=feed.filter(r=>r.id===id);assert.equal(visible.length,1);assert.equal(visible[0].draft,false);assert.equal(visible[0].prerelease,true);names(visible[0].assets.map(a=>a.name),SIGNED);for(const a of visible[0].assets){validateAsset(a,a.name,p,files);assert.equal(a.id,ids[a.name]);}
 assertNoCompetingPreview(feed,TAG,id);
 for(const current of ['v1.0.0-rc.4','v1.0.0-rc.3','v1.0.0-rc.2','v1.0.0-rc.1','v0.6.0-rc.14'])assert.equal(highestPreview(feed,current)?.id,id,'Preview updater feed does not select RC5');
 assert.equal(verified.html_url,'https://github.com/'+REPO+'/releases/tag/'+TAG);
 return {release_id:id,url:verified.html_url,tag:TAG,source:p.candidate_source_sha,assets:Object.fromEntries(verified.assets.map(a=>[a.name,{id:a.id,size:a.size,sha256:p.signed_candidate[a.name]}])),stable_id:p.prior_stable.release_id,prior_ids:Object.fromEntries(Object.entries(p.priors).map(([v,x])=>[v,x.release_id])),preview_feed_verified:true};
}
const INACTIVE=false;
async function main(){
 assert.equal(INACTIVE,false,'Inactive publication proposal');
 const e=process.env,mode=process.argv[2];assert.equal(process.argv.length,3);assert.ok(['verify','preflight','publish'].includes(mode));assert.equal(process.platform,'win32');
 for(const [k,v] of Object.entries({GITHUB_REPOSITORY:REPO,GITHUB_REPOSITORY_ID:'1493284579',GITHUB_REF:'refs/heads/main',GITHUB_EVENT_NAME:'workflow_dispatch',GITHUB_ACTIONS:'true',RUNNER_ENVIRONMENT:'github-hosted',GITHUB_RUN_ATTEMPT:'1',GITHUB_WORKFLOW_REF:REPO+'/.github/workflows/rc5-preview-publication.yml@refs/heads/main'}))assert.equal(e[k],v);
 assert.ok(['preflight','publish'].includes(e.GITHUB_JOB));if(mode!=='verify')assert.equal(e.GITHUB_JOB,mode);
 for(const k of ['NEXORA_UPDATE_SIGNING_KEY','NEXORA_GOOGLE_CLIENT_ID','NEXORA_GOOGLE_DESKTOP_SECRET','GITHUB_TOKEN','ACTIONS_RUNTIME_TOKEN','ACTIONS_ID_TOKEN_REQUEST_TOKEN','QA_ARTIFACT_TOKEN'])assert.ok(!e[k]);
 assert.equal(Boolean(e.GH_TOKEN),mode!=='verify');assert.match(e.GITHUB_SHA,/^[0-9a-f]{40}$/);assert.equal(e.GITHUB_SHA,e.RC5_APPROVED_CONTROLLER_SHA);assert.equal(e.GITHUB_WORKFLOW_SHA,e.GITHUB_SHA);assert.notEqual(e.GITHUB_SHA,PARENT);assert.equal(e.RC5_APPROVED_MARKER_SHA256,MARKER_SHA);
 const p=reviewed(resolve('packaging/rc5-preview-publication-pins.json'),PIN_SHA),m=reviewed(resolve('packaging/rc5-preview-publication-review.json'),MARKER_SHA);validateMarker(m,p);
 const folder=join(e.RUNNER_TEMP,'nexora-rc5-stage5');ordinary(e.RUNNER_TEMP,true);ordinary(folder,true);names(readdirSync(folder),['stage3.zip','stage4.zip','signed','signed-proof.json','rc5-signed-upgrade-rehearsal.json']);
 await exactArchive(join(folder,'stage3.zip'),p.stage3.sign_artifact_size,p.stage3.sign_artifact_sha256);await exactArchive(join(folder,'stage4.zip'),p.stage4.size,p.stage4.sha256);
 const dir=join(folder,'signed');ordinary(dir,true);names(readdirSync(dir),SIGNED);
 const files=Object.fromEntries(SIGNED.map(n=>[n,bounded(join(dir,n),250000000)]));
 verifyFiles(files,bounded(join(folder,'signed-proof.json'),1000000),bounded(join(folder,'rc5-signed-upgrade-rehearsal.json'),1000000),p,Buffer.from(e.NEXORA_UPDATE_PUBLIC_KEY??'','base64'));
 if(mode==='verify'){console.log('Exact signed stage3 bytes and actual stage4 proof verified; no token or writes.');return;}
 const api=createApi(e.GH_TOKEN,mode);
 if(mode==='preflight'){await preflight(api,p,e.GITHUB_SHA);console.log('Read-only publication preflight succeeded; no changes.');return;}
 const receipt=await publishExact(api,p,e.GITHUB_SHA,files);
 const report={schema:1,version:VERSION,reset_native_qa:true,controller_sha:e.GITHUB_SHA,marker_sha256:MARKER_SHA,pins_sha256:PIN_SHA,stage3:p.stage3,stage4:p.stage4,stage2:p.stage2,publication:receipt,prerelease:true,published:true,stable_changed:false,production_deployed:false,real_google:false,physical_game:false,hardware_blur:false};
 writeFileSync(join(folder,'preview-publication-proof.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});console.log('Verified exact RC5 prerelease: '+receipt.url+'; stable and five predecessor releases unchanged.');
}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href)await main();

