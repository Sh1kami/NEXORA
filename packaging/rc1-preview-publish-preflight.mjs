// No writes. Verify exact signed release source, package proof and unchanged public stable.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
const repo='Sh1kami/NEXORA', base='https://api.github.com/repos/'+repo;
const source=process.env.PREVIEW_SOURCE_SHA, runId=process.env.PREVIEW_RUN_ID;
assert.equal(process.env.PREVIEW_VERSION,'1.0.0-rc.1');assert.match(source??'',/^[0-9a-f]{40}$/);assert.match(runId??'',/^\d+$/);
assert.equal(process.env.GITHUB_SHA,source);assert.equal(process.env.GITHUB_REF,'refs/heads/main');assert.equal(process.env.GITHUB_REPOSITORY,repo);assert.equal(process.env.GITHUB_EVENT_NAME,'workflow_dispatch');
assert.ok(process.env.GH_TOKEN);
const [candidate,nativePath,healthPath]=process.argv.slice(2);assert.ok(candidate&&nativePath&&healthPath);
const sha=path=>createHash('sha256').update(readFileSync(path)).digest('hex');
const parse=path=>JSON.parse(readFileSync(path,'utf8').replace(/^\uFEFF/,''));
async function get(path,allowAbsent=false){
 const r=await fetch(base+path,{redirect:'error',signal:AbortSignal.timeout(20000),headers:{Authorization:'Bearer '+process.env.GH_TOKEN,Accept:'application/vnd.github+json','X-GitHub-Api-Version':'2022-11-28','User-Agent':'NEXORA-RC1-preflight'}});
 if(allowAbsent&&r.status===404)return null;
 assert.ok(r.ok,'Unexpected GitHub response: '+r.status);return r.json();
}
const run=await get('/actions/runs/'+runId);
assert.equal(run.id,Number(runId));assert.equal(run.head_sha,source);assert.equal(run.head_branch,'main');assert.equal(run.path,'.github/workflows/release.yml');assert.equal(run.event,'workflow_dispatch');assert.equal(run.conclusion,'success');assert.ok(Number.isSafeInteger(run.run_attempt)&&run.run_attempt>=1);
const jobs=(await get('/actions/runs/'+runId+'/attempts/'+run.run_attempt+'/jobs?per_page=100')).jobs;
assert.equal(jobs.length,1);assert.equal(jobs[0].name,'build');assert.equal(jobs[0].conclusion,'success');
for(const name of ['Check release configuration','Verify RC1 existing-profile production cloud health','Verify offline release-control contracts','Check interface types','Check identity cosmetics','Test Rust implementation','Verify packaged NEXORA and standalone VEXORA lifecycle on Windows','Verify stable native user workflows on Windows','Sign the update and distribution checksums','Verify production signature and reject a different signing key']){
 const steps=jobs[0].steps.filter(s=>s.name===name);assert.equal(steps.length,1,name);assert.equal(steps[0].conclusion,'success',name);
}
const native=parse(nativePath),health=parse(healthPath);
assert.equal(native.allPassed,true);assert.equal(native.sourceSha,source);assert.equal(native.binarySha256,sha(candidate+'/Nexora.exe'));
assert.equal(health.source_sha,source);assert.equal(health.scope,'existing_profile_preview_only');assert.equal(health.api_version,1);assert.equal(health.initialized,true);assert.equal(health.google_recovery,true);assert.equal(health.owner_routing,true);
assert.equal(health.endpoint_sha256,createHash('sha256').update(readFileSync(new URL('../cloud/endpoint.txt',import.meta.url),'utf8').trim()).digest('hex'));
const current=await get('/git/ref/heads/main');assert.equal(current.object.sha,source);
const stable=await get('/releases/latest');assert.equal(stable.id,481014827);assert.equal(stable.tag_name,'v0.5.3');assert.equal(stable.prerelease,false);assert.equal(stable.draft,false);
assert.equal(await get('/git/ref/tags/v1.0.0-rc.1',true),null,'RC1 tag already exists');
assert.equal(await get('/releases/tags/v1.0.0-rc.1',true),null,'RC1 release already exists');
for(let page=1;page<=10;page++){
 const releases=await get('/releases?per_page=100&page='+page);assert.ok(Array.isArray(releases));assert.ok(!releases.some(r=>r.tag_name==='v1.0.0-rc.1'),'Existing RC1 draft/release');
 if(releases.length<100)break;
 assert.ok(page<10,'Release inventory exceeds safe bounded check');
}
console.log('Exact signed RC1 candidate, native evidence, cloud scope, unchanged stable, and absent preview tag validated.');
