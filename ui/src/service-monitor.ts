export type ServiceValues={storage:boolean|null;ai:boolean|null};
export type ServiceState='unknown'|'ready'|'error'|'stale';
export type ServiceSnapshot={values:ServiceValues;state:ServiceState;checking:boolean;checkedAt:number|null};
const unknown=():ServiceValues=>({storage:null,ai:null});
export const SERVICE_INTERVAL_MS=120_000;
export const SERVICE_STALE_MS=300_000;
export const emptyServiceSnapshot=():ServiceSnapshot=>({values:unknown(),state:'unknown',checking:false,checkedAt:null});

function sanitize(value:unknown):ServiceValues {
  if(!value||typeof value!=='object')return unknown();
  const reply=value as Record<string,unknown>;
  const bool=(v:unknown):boolean|null=>typeof v==='boolean'?v:null;
  return {storage:bool(reply.storage),ai:bool(reply.ai)};
}

/** Read-only single-flight health monitor. Only current-server, fresh, explicit
 * boolean service responses can color the indicator ready/error. A failed IPC
 * reply is unknown, not evidence that both services are down. */
export function createServiceMonitor({read,onStatus,visible=()=>true,online=()=>true,now=()=>Date.now()}:{
  read:()=>Promise<unknown>;onStatus:(status:ServiceSnapshot)=>void;
  visible?:()=>boolean;online?:()=>boolean;now?:()=>number;
}){
  let server='',epoch=0,activeEpoch=0,lastAttempt=-Infinity,checkedAt:number|null=null;
  let values=unknown(),invalid=true,queued=false,disposed=false,wasOnline=online();
  let inFlight:Promise<void>|null=null;
  function publish(){
    if(disposed)return;
    const fresh=checkedAt!==null&&!invalid&&online()&&now()-checkedAt<SERVICE_STALE_MS;
    const state:ServiceState=!fresh?(checkedAt!==null?'stale':'unknown'):
      values.storage===false||values.ai===false?'error':
      values.storage===true&&values.ai===true?'ready':'unknown';
    onStatus({values:fresh?{...values}:unknown(),state,checking:inFlight!==null,checkedAt});
  }
  function check(force=false):Promise<void>{
    publish();
    if(disposed||!server||!visible()||!online())return Promise.resolve();
    if(inFlight){
      // A click during the same check is satisfied by that response. A server
      // change/reconnection queues one new check, never a parallel probe.
      if(activeEpoch!==epoch)queued=true;
      return inFlight;
    }
    if(!force&&now()-lastAttempt<SERVICE_INTERVAL_MS)return Promise.resolve();
    const requestEpoch=epoch;activeEpoch=requestEpoch;lastAttempt=now();
    inFlight=Promise.resolve().then(read).then(result=>{
      if(disposed||requestEpoch!==epoch)return;
      values=sanitize(result);checkedAt=now();invalid=false;
    }).catch(()=>{
      if(disposed||requestEpoch!==epoch)return;
      values=unknown();checkedAt=now();invalid=false;
    }).finally(()=>{
      inFlight=null;publish();
      if(queued){queued=false;void check(true);}
    });
    publish();
    return inFlight;
  }
  function setServer(next:string){
    if(disposed||next===server)return;
    server=next;epoch++;values=unknown();checkedAt=null;invalid=true;lastAttempt=-Infinity;
    queued=Boolean(inFlight&&next);publish();void check(true);
  }
  function connectionChanged(){
    const connected=online();
    if(connected===wasOnline){void check();return;}
    wasOnline=connected;epoch++;invalid=true;lastAttempt=-Infinity;
    queued=Boolean(inFlight&&connected);publish();
    if(connected)void check(true);
  }
  function dispose(){disposed=true;epoch++;queued=false;}
  return {check,setServer,connectionChanged,dispose};
}
