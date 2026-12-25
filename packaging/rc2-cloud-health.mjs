// Independent, read-only RC2 existing-profile health controller. Never deploys.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
export function validateHealth(data){
 assert.equal(data.ok,true);assert.equal(data.version,1);assert.equal(data.initialized,true);
 assert.equal(data.google_recovery,true);assert.equal(data.owner_routing,true);
 assert.notEqual(data.character_v2,true,"QA-only character cloud capability must not be enabled in this release scope");
 return {api_version:1,initialized:true,google_recovery:true,owner_routing:true,
  static_locking:data.static_locking===true,google_required:data.google_required===true,
  ai_profile_grants:data.ai_profile_grants===true,character_v2:false};
}
async function main(){
 assert.equal(process.env.GITHUB_ACTIONS,'true');assert.equal(process.env.RUNNER_ENVIRONMENT,'github-hosted');
 assert.equal(process.env.GITHUB_REPOSITORY,'Sh1kami/NEXORA');assert.equal(process.env.GITHUB_REF,'refs/heads/main');
 assert.equal(process.env.GITHUB_EVENT_NAME,'workflow_dispatch');
 assert.equal(process.env.GITHUB_WORKFLOW_REF,'Sh1kami/NEXORA/.github/workflows/rc2-signed-candidate.yml@refs/heads/main');
 assert.ok(!process.env.NEXORA_UPDATE_SIGNING_KEY&&!process.env.NEXORA_GOOGLE_DESKTOP_SECRET&&!process.env.GH_TOKEN);
 const [source,candidateEndpoint,report]=process.argv.slice(2);assert.match(source??'',/^[0-9a-f]{40}$/);assert.ok(candidateEndpoint&&report);
 const configured=process.env.NEXORA_CLOUD_ENDPOINT?.trim();
 const tracked=readFileSync(new URL('../cloud/endpoint.txt',import.meta.url),'utf8').trim();
 const requested=readFileSync(candidateEndpoint,'utf8').trim();
 assert.ok(configured&&configured===tracked&&requested===tracked,'Candidate and trusted production endpoint must match');
 let url=new URL(configured);
 assert.ok(url.protocol==='https:'&&url.hostname==='script.google.com'&&/^\/macros\/s\/[A-Za-z0-9_-]+\/exec$/.test(url.pathname)&&!url.search&&!url.hash&&!url.username&&!url.password&&!url.port);
 let response;
 for(let hop=0;hop<=3;hop++){
  assert.ok(url.protocol==='https:'&&['script.google.com','script.googleusercontent.com'].includes(url.hostname)&&!url.username&&!url.password&&!url.port);
  response=await fetch(url,{method:'GET',redirect:'manual',credentials:'omit',signal:AbortSignal.timeout(20000),headers:{Accept:'application/json'}});
  if([301,302,303,307,308].includes(response.status)){assert.ok(hop<3);const loc=response.headers.get('location');assert.ok(loc);await response.body?.cancel();url=new URL(loc,url);continue;}
  assert.ok(response.ok,'Public cloud health unavailable');break;
 }
 assert.ok(response?.ok);
 let total=0;const chunks=[];for await(const chunk of response.body){total+=chunk.length;assert.ok(total<=64*1024);chunks.push(chunk);}
 const flags=validateHealth(JSON.parse(Buffer.concat(chunks,total)));
 writeFileSync(report,JSON.stringify({source_sha:source,controller_sha:process.env.GITHUB_SHA,
  endpoint_sha256:createHash('sha256').update(configured).digest('hex'),...flags,scope:'existing_profile_preview_only'},null,2)+'\n',{flag:'wx'});
 console.log('Read-only production health and endpoint identity verified; no profile or deployment writes.');
}
if(import.meta.url===pathToFileURL(process.argv[1]||'').href)await main();
