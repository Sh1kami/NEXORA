/** Manual sync only. No timer, OAuth prompt, restore, key rotation or pull. */
export type SyncPhase='cloud'|'profile'|'journal';
export type SyncOutcome='complete'|'pending'|'partial'|'unavailable'|'failed';
export type SyncCounts={pending:number;conflicts:number;blocked:number};
export type SyncReport={outcome:SyncOutcome;scope:string|null;cloudAt:number|null;profileAt:number|null;journalAt:number|null;counts:SyncCounts|null;failedAt:SyncPhase|null;reason:'connection'|'identity'|'status'|'operation'|'catchup'|null};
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
type PullReceipt={pending:boolean;cursor:number};
function pullReceipt(value:unknown):PullReceipt|null {
  if(!object(value)||typeof value.pull_pending!=='boolean')return null;
  const cursor=count(value.pull_cursor);
  return cursor===null?null:{pending:value.pull_pending,cursor};
}
type Context={endpoint:string;owner:string|null;connected:boolean;enabled:boolean;staged:boolean;counts:SyncCounts|null;pull:PullReceipt|null};
export function context(value:unknown):Context|null {
  if(!object(value)||typeof value.endpoint!=='string'||!value.endpoint||typeof value.enabled!=='boolean'
    ||typeof value.connected!=='boolean'||typeof value.staged!=='boolean')return null;
  const owner=typeof value.owner==='string'&&/^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i.test(value.owner)?value.owner:null;
  // Compare the actual cloud-profile endpoint, not only a build setting.
  // A configured production endpoint may not be used to back up a QA profile.
  if(value.staged&&(typeof value.profileEndpoint!=='string'||value.profileEndpoint!==value.endpoint))return null;
  if(value.connected&&!owner)return null;
  return {endpoint:value.endpoint,owner,connected:value.connected,enabled:value.enabled,staged:value.staged,counts:counts(value.status),pull:pullReceipt(value.status)};
}
export const endpointMismatch=(value:unknown)=>object(value)&&value.staged===true
  &&typeof value.endpoint==='string'&&typeof value.profileEndpoint==='string'&&value.endpoint!==value.profileEndpoint;
export const scopeOf=(value:unknown)=>{const c=context(value);return c?.owner?JSON.stringify([c.endpoint,c.owner]):null;};
export const googleConnected=(value:unknown)=>object(value)&&value.connected===true&&value.available===true;
type JournalReceipt={revision:number;financeRevision:number};
function journalReceipt(value:unknown):JournalReceipt|null {
  if(!object(value)||value.verified!==true||(value.unchanged!==undefined&&typeof value.unchanged!=='boolean'))return null;
  const revision=count(value.revision),financeRevision=count(value.finance_revision);
  return revision===null||financeRevision===null||financeRevision>revision?null:{revision,financeRevision};
}
export function confirmedJournal(value:unknown):boolean {
  return journalReceipt(value)!==null;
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
    const reply=await deps.sync();
    const acknowledged=counts(reply),acknowledgedPull=pullReceipt(reply);
    if(!acknowledged||!acknowledgedPull)return end('failed','status');
    result.counts=acknowledged;
    if(acknowledgedPull.pending)return end('pending','catchup');
    if(!clean(acknowledged))return end('pending');
    // A completed native sync may establish the owner for a previously
    // staged profile. Otherwise owner and endpoint must not change.
    const committed=context(await deps.cloudStatus());
    if(!committed?.connected||!committed.enabled||!committed.staged||!committed.owner||committed.endpoint!==initial.endpoint
      ||(initial.owner!==null&&initial.owner!==committed.owner))return end('failed','identity');
    if(!committed.counts||!committed.pull)return end('failed','status');
    result.scope=JSON.stringify([committed.endpoint,committed.owner]);
    result.counts=committed.counts;
    if(committed.pull.pending||committed.pull.cursor<acknowledgedPull.cursor)return end('pending','catchup');
    if(!clean(committed.counts))return end('pending');
    result.cloudAt=deps.now();
    let observedCursor=committed.pull.cursor;
    const same=async()=>{
      const fresh=context(await deps.cloudStatus());
      if(!fresh?.enabled||!fresh.connected||!fresh.staged||fresh.endpoint!==committed.endpoint||fresh.owner!==committed.owner)
        return 'identity' as const;
      if(!fresh.counts||!fresh.pull)return 'status' as const;
      result.counts=fresh.counts;
      if(fresh.pull.pending||fresh.pull.cursor<observedCursor)return 'catchup' as const;
      observedCursor=fresh.pull.cursor;
      if(!clean(fresh.counts))return 'pending' as const;
      if(!googleConnected(await deps.googleStatus()))return 'connection' as const;
      return null;
    };
    const phaseStop=(reason:NonNullable<Awaited<ReturnType<typeof same>>>)=>
      end(reason==='pending'||reason==='catchup'?'pending':'partial',reason==='pending'?null:reason);
    phase='profile';deps.phase(phase);
    const beforeProfile=await same();
    if(beforeProfile)return phaseStop(beforeProfile);
    const saved=await deps.backup();
    if(!object(saved)||saved.copied!==true)return end('partial','operation');
    result.profileAt=deps.now();
    phase='journal';deps.phase(phase);
    const beforeJournal=await same();
    if(beforeJournal)return phaseStop(beforeJournal);
    const journal=journalReceipt(await deps.journal());
    if(!journal)return end('partial','operation');
    result.journalAt=deps.now();
    // If edits arrived during upload, only committed data were archived.
    // Never describe the remaining local queue or remote replay as complete.
    const final=await same();
    if(final)return phaseStop(final);
    // The journal revision is global and includes advances caused only by
    // other owners. Compare the latest actual own finance batch, not global
    // equality; otherwise unrelated activity would demand pointless resyncs.
    if(journal.financeRevision>observedCursor)return end('pending','catchup');
    return end('complete');
  }catch(cause){
    const text=typeof cause==='string'?cause:cause instanceof Error?cause.message:'';
    const reason=/другим профилем|других профилей|разных профилей|profile already bound/i.test(text)?'identity':/разрешение Google истекло|разрешение Google отсутствует|войдите в Google|Google недоступен|Google не подтвердил|Google отклонил вход|Повторно подключите Google|отозвано/i.test(text)?'connection':'operation';
    return end(result.cloudAt!==null?'partial':'failed',reason);
  }
}
