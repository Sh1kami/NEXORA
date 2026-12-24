/** Manual sync only. No timer, OAuth prompt, restore, key rotation or pull. */
export type SyncPhase='cloud'|'profile'|'journal';
export type SyncOutcome='complete'|'pending'|'partial'|'unavailable'|'failed';
export type SyncCounts={pending:number;conflicts:number;blocked:number};
export type SyncReport={outcome:SyncOutcome;scope:string|null;cloudAt:number|null;profileAt:number|null;journalAt:number|null;counts:SyncCounts|null;failedAt:SyncPhase|null;reason:'connection'|'identity'|'status'|'operation'|null};
export type SyncDeps={
  cloudStatus:()=>Promise<unknown>;googleStatus:()=>Promise<unknown>;
  sync:()=>Promise<unknown>;backup:()=>Promise<unknown>;journal:()=>Promise<unknown>;
  phase:(phase:SyncPhase)=>void;now:()=>number;
};
const object=(value:unknown):value is Record<string,unknown>=>typeof value==='object'&&value!==null&&!Array.isArray(value);
function count(value:unknown):number|null {
  const result=typeof value==='number'?value:typeof value==='string'&&/^\d+$/.test(value)?Number(value):NaN;
  return Number.isSafeInteger(result)&&result>=0?result:null;
}
export function counts(value:unknown):SyncCounts|null {
  if(!object(value))return null;
  const pending=count(value.pending),conflicts=count(value.conflicts),blocked=count(value.blocked);
  return pending===null||conflicts===null||blocked===null?null:{pending,conflicts,blocked};
}
const clean=(value:SyncCounts)=>value.pending===0&&value.conflicts===0&&value.blocked===0;
type Context={endpoint:string;owner:string|null;connected:boolean;enabled:boolean;staged:boolean;counts:SyncCounts|null};
export function context(value:unknown):Context|null {
  if(!object(value)||typeof value.endpoint!=='string'||!value.endpoint||typeof value.enabled!=='boolean'
    ||typeof value.connected!=='boolean'||typeof value.staged!=='boolean')return null;
  const owner=typeof value.owner==='string'&&/^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i.test(value.owner)?value.owner:null;
  // Compare the actual cloud-profile endpoint, not only a build setting.
  // A configured production endpoint may not be used to back up a QA profile.
  if(value.staged&&(typeof value.profileEndpoint!=='string'||value.profileEndpoint!==value.endpoint))return null;
  if(value.connected&&!owner)return null;
  return {endpoint:value.endpoint,owner,connected:value.connected,enabled:value.enabled,staged:value.staged,counts:counts(value.status)};
}
export const endpointMismatch=(value:unknown)=>object(value)&&value.staged===true
  &&typeof value.endpoint==='string'&&typeof value.profileEndpoint==='string'&&value.endpoint!==value.profileEndpoint;
export const scopeOf=(value:unknown)=>{const c=context(value);return c?.owner?JSON.stringify([c.endpoint,c.owner]):null;};
export const googleConnected=(value:unknown)=>object(value)&&value.connected===true&&value.available===true;
export function confirmedJournal(value:unknown):boolean {
  return object(value)&&value.verified===true&&count(value.revision)!==null&&(value.unchanged===undefined||value.unchanged===true||value.unchanged===false);
}
export async function runManualSync(deps:SyncDeps):Promise<SyncReport>{
  const result:SyncReport={outcome:'failed',scope:null,cloudAt:null,profileAt:null,journalAt:null,counts:null,failedAt:'cloud',reason:null};
  let phase:SyncPhase='cloud';
  function end(outcome:SyncOutcome,reason:SyncReport['reason']=null){
    return {...result,outcome,reason,failedAt:outcome==='complete'||outcome==='pending'?null:phase};
  }
  try{
    deps.phase('cloud');
    const raw=await deps.cloudStatus();
    if(endpointMismatch(raw))return end('failed','identity');
    const initial=context(raw);
    if(!initial?.enabled||!initial.staged||!googleConnected(await deps.googleStatus()))return end('unavailable','connection');
    result.scope=initial.owner?JSON.stringify([initial.endpoint,initial.owner]):null;
    const acknowledged=counts(await deps.sync());
    if(!acknowledged)return end('failed','status');
    result.counts=acknowledged;
    if(!clean(acknowledged))return end('pending');
    // A completed native sync may establish the owner for a previously
    // staged profile. Otherwise owner and endpoint must not change.
    const committed=context(await deps.cloudStatus());
    if(!committed?.connected||!committed.enabled||!committed.staged||!committed.owner||committed.endpoint!==initial.endpoint
      ||(initial.owner!==null&&initial.owner!==committed.owner))return end('failed','identity');
    if(!committed.counts)return end('failed','status');
    result.scope=JSON.stringify([committed.endpoint,committed.owner]);
    result.counts=committed.counts;
    if(!clean(committed.counts))return end('pending');
    result.cloudAt=deps.now();
    const same=async()=>{
      const fresh=context(await deps.cloudStatus());
      if(!fresh?.enabled||!fresh.connected||!fresh.staged||fresh.endpoint!==committed.endpoint||fresh.owner!==committed.owner)
        return 'identity' as const;
      if(!fresh.counts)return 'status' as const;
      result.counts=fresh.counts;
      if(!clean(fresh.counts))return 'pending' as const;
      if(!googleConnected(await deps.googleStatus()))return 'connection' as const;
      return null;
    };
    phase='profile';deps.phase(phase);
    const beforeProfile=await same();
    if(beforeProfile)return end(beforeProfile==='pending'?'pending':'partial',beforeProfile==='pending'?null:beforeProfile);
    const saved=await deps.backup();
    if(!object(saved)||saved.copied!==true)return end('partial','operation');
    result.profileAt=deps.now();
    phase='journal';deps.phase(phase);
    const beforeJournal=await same();
    if(beforeJournal)return end(beforeJournal==='pending'?'pending':'partial',beforeJournal==='pending'?null:beforeJournal);
    const journal=await deps.journal();
    if(!confirmedJournal(journal))return end('partial','operation');
    result.journalAt=deps.now();
    // If edits arrived during upload, only committed data were archived.
    // Never describe the remaining local queue as fully synchronized.
    const final=await same();
    if(final)return end(final==='pending'?'pending':'partial',final==='pending'?null:final);
    return end('complete');
  }catch(cause){
    const text=typeof cause==='string'?cause:cause instanceof Error?cause.message:'';
    const reason=/другим профилем|других профилей|разных профилей|profile already bound/i.test(text)?'identity':/разрешение Google истекло|разрешение Google отсутствует|войдите в Google|Google недоступен|отозвано/i.test(text)?'connection':'operation';
    return end(result.cloudAt!==null?'partial':'failed',reason);
  }
}
