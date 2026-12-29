import { useEffect, useState } from 'react';

export const repo = 'https://github.com/Sh1kami/NEXORA';
export const releases = repo + '/releases';
export const asset = (name: string) => import.meta.env.BASE_URL + name;
export const githubReleaseApi = 'https://api.github.com/repos/Sh1kami/NEXORA/releases?per_page=100';
export const cloudStatsUrl = 'https://script.google.com/macros/s/AKfycbwraQO7qSZgKQ3mALYxuSogJxFd8di7mVswyZKH_e9MuaGAmmrALc_19LkA6EcJNvas-Q/exec?stats=1';
export const supportApi = 'https://nexora-ai.nexora-shikami.workers.dev/supporters';

export type Release = {
  tag_name: string; prerelease: boolean; draft: boolean; html_url: string;
  assets: {name: string; browser_download_url: string; download_count?: number; size?:number}[];
};
export type CloudStats = {registered:number;online:number;checked:number;window_seconds:number};
export type SupportEntry = {name:string|null;amount:number|null;status?:string|null;founding?:boolean;anonymous:boolean};
export type SupportProvider = {id:'donatello'|'wayforpay'|'kofi'|'mono-jar';label:string;url:string};
export type Hall = {configured:boolean;providers:SupportProvider[];count:number|null;leaders:SupportEntry[];recent:SupportEntry[]};
export type LoadState = 'loading' | 'ready' | 'unavailable';

const isObject = (x: unknown): x is Record<string,unknown> => typeof x === 'object' && x !== null && !Array.isArray(x);
const isCount = (x: unknown): x is number => typeof x === 'number' && Number.isSafeInteger(x) && x >= 0;
const validTag = /^v\d+\.\d+\.\d+(?:-rc\.\d+)?$/;
function isGithubReleaseUrl(url: unknown): url is string {
  if (typeof url !== 'string') return false;
  try {
    const parsed = new URL(url);
    return parsed.origin === 'https://github.com' &&
      parsed.pathname.startsWith('/Sh1kami/NEXORA/releases/') && !parsed.username && !parsed.password;
  } catch { return false; }
}
function parseRelease(value: unknown): Release|null {
  if (!isObject(value) || typeof value.tag_name !== 'string' || !validTag.test(value.tag_name)
      || value.draft !== false || typeof value.prerelease !== 'boolean' || !isGithubReleaseUrl(value.html_url)
      || !Array.isArray(value.assets)) return null;
  const assets = value.assets.flatMap((file: unknown) => {
    if (!isObject(file) || typeof file.name !== 'string' || !isGithubReleaseUrl(file.browser_download_url)) return [];
    return [{name:file.name,browser_download_url:file.browser_download_url,download_count:isCount(file.download_count)?file.download_count:undefined,size:isCount(file.size)?file.size:undefined}];
  });
  return {tag_name:value.tag_name,prerelease:value.prerelease,draft:false,html_url:value.html_url,assets};
}
function versionNumbers(tag: string) {
  const [core, rc] = tag.slice(1).split('-rc.');
  return [...core.split('.').map(Number),rc === undefined ? Number.MAX_SAFE_INTEGER : Number(rc)];
}
function newestFirst(a: Release,b: Release) {
  const av=versionNumbers(a.tag_name),bv=versionNumbers(b.tag_name);
  for(let i=0;i<4;i++) if(av[i]!==bv[i]) return bv[i]-av[i];
  return 0;
}
export const releaseAsset = (release: Release|undefined, name: string) => release?.assets.find(file=>file.name===name)?.browser_download_url;
export function useReleases() {
  const [data,setData] = useState<Release[]>([]);
  const [state,setState] = useState<LoadState>('loading');
  useEffect(()=>{
    const controller = new AbortController();
    let running=true;
    const timeout=window.setTimeout(()=>controller.abort(),8000);
    fetch(githubReleaseApi,{signal:controller.signal,cache:'no-cache'})
      .then(r=>{if(!r.ok)throw new Error('Unavailable');return r.json()})
      .then((rows:unknown)=>{
        if (!Array.isArray(rows)) throw new Error('Invalid response');
        if(!running)return;
        const valid=rows.map(parseRelease).filter((r):r is Release=>r!==null).sort(newestFirst);
        setData(valid);setState('ready');
      })
      .catch(()=>{if(running)setState('unavailable')})
      .finally(()=>window.clearTimeout(timeout));
    return()=>{running=false;controller.abort();window.clearTimeout(timeout)};
  },[]);
  const counted = data.flatMap(r=>r.assets).filter(file=>['Nexora.exe','Nexora-Setup.exe'].includes(file.name)||/^NEXORA-Portable-.*\.zip$/i.test(file.name));
  const downloads=counted.length && counted.every(file=>isCount(file.download_count))?counted.reduce((sum,file)=>sum+file.download_count!,0):null;
  // Historical pre-1.0 builds are not supported public download channels.
  // They remain in total download metrics, but never expose old binary links.
  const supported=data.filter(r=>versionNumbers(r.tag_name)[0]>=1);
  const stable=supported.find(r=>!r.prerelease);
  const preview=supported.find(r=>r.prerelease&&(!stable||newestFirst(r,stable)<0));
  return {state,stable,preview,downloads};
}

function parseCloud(value: unknown): CloudStats|null {
  if (!isObject(value) || value.ok!==true || !isCount(value.registered) || !isCount(value.online) ||
      !isCount(value.checked) || !isCount(value.window_seconds) || !value.window_seconds || value.online>value.registered) return null;
  return {registered:value.registered,online:value.online,checked:value.checked,window_seconds:value.window_seconds};
}
export function useCloudStats(){
  const [stats,setStats]=useState<CloudStats|null>(null);
  const [state,setState]=useState<LoadState>('loading');
  useEffect(()=>{
    let running=true;
    let controller:AbortController|null=null;
    async function refresh(){
      if(document.hidden)return;
      controller?.abort();controller=new AbortController();
      const request=controller;
      const timer=window.setTimeout(()=>request.abort(),10000);
      try{
        const response=await fetch(cloudStatsUrl,{signal:request.signal,cache:'no-store'});
        if(!response.ok)throw new Error('Unavailable');
        const value=parseCloud(await response.json());
        if(!value)throw new Error('Invalid response');
        if(running&&request===controller){setStats(value);setState('ready')}
      }catch{if(running&&request===controller)setState('unavailable')}
      finally{window.clearTimeout(timer)}
    }
    void refresh();
    const timer=window.setInterval(refresh,60000);
    const visibility=()=>{if(!document.hidden)void refresh()};
    document.addEventListener('visibilitychange',visibility);
    return()=>{running=false;controller?.abort();window.clearInterval(timer);document.removeEventListener('visibilitychange',visibility)};
  },[]);
  return {stats,state};
}

function parseEntry(value: unknown): SupportEntry|null {
  if (!isObject(value))return null;
  const text=(x:unknown)=>typeof x==='string'&&x.trim()?x.trim().slice(0,160):null;
  const anonymous=value.anonymous===true;
  return {name:anonymous?null:text(value.name),amount:isCount(value.amount)?value.amount:null,status:text(value.status),founding:value.founding===true,anonymous};
}
// Only render hosted checkout links whose provider/domain/path matches the
// supported server configuration. Strings, lookalikes, redirects via query
// parameters and arbitrary payment destinations never become active buttons.
export function parseSupportProvider(value:unknown):SupportProvider|null{
  if(!isObject(value)||typeof value.url!=='string'||/[\s\\?#]/u.test(value.url))return null;
  const id=value.id;
  if(id!=='donatello'&&id!=='wayforpay'&&id!=='kofi'&&id!=='mono-jar')return null;
  try{
    const url=new URL(value.url);
    if(url.protocol!=='https:'||url.port||url.username||url.password||url.search||url.hash)return null;
    const reservedDonatello=new Set('main,open,rules,individuals,verification,terms,privacy,about,contacts,login,register,customer-account,faq,blog,api,dashboard,help,support,pricing,fop,en,uk,ru'.split(','));
    const slug=url.pathname.replace(/^\//,'').replace(/\/$/,'').toLowerCase();
    const approved=id==='donatello'
      ?url.hostname==='donatello.to'&&/^\/[A-Za-z0-9_-]{1,80}\/?$/.test(url.pathname)&&!reservedDonatello.has(slug)
      :id==='wayforpay'
      ?url.hostname==='secure.wayforpay.com'&&/^\/donate\/[A-Za-z0-9_-]{1,100}$/.test(url.pathname)
      :id==='kofi'
        ?['ko-fi.com','www.ko-fi.com'].includes(url.hostname)&&/^\/[A-Za-z0-9_-]{1,100}$/.test(url.pathname)
        :url.hostname==='send.monobank.ua'&&/^\/jar\/[A-Za-z0-9]{1,100}$/.test(url.pathname);
    if(!approved)return null;
    const labels={donatello:'Donatello',wayforpay:'WayForPay',kofi:'Ko-fi','mono-jar':'monobank Банка'} as const;
    return {id,label:labels[id],url:url.href};
  }catch{return null;}
}
function parseHall(value:unknown):Hall|null{
  if(!isObject(value)||typeof value.configured!=='boolean'||!Array.isArray(value.providers)||!Array.isArray(value.leaders)||!Array.isArray(value.recent))return null;
  const entries=(rows:unknown[])=>rows.map(parseEntry).filter((entry):entry is SupportEntry=>entry!==null);
  const providers=value.providers.map(parseSupportProvider).filter((provider):provider is SupportProvider=>provider!==null)
    .filter((provider,index,all)=>all.findIndex(item=>item.id===provider.id)===index)
    .sort((left,right)=>['donatello','kofi','wayforpay','mono-jar'].indexOf(left.id)-['donatello','kofi','wayforpay','mono-jar'].indexOf(right.id));
  return {configured:value.configured,providers,count:isCount(value.count)?value.count:null,leaders:entries(value.leaders),recent:entries(value.recent)};
}
export function useSupportHall(period:'all'|'month'){
  const [hall,setHall]=useState<Hall|null>(null);
  const [state,setState]=useState<LoadState>('loading');
  useEffect(()=>{
    let alive=true;
    let controller:AbortController|null=null;
    setHall(null);setState('loading');
    async function refresh(){
      if(document.hidden)return;
      controller?.abort();controller=new AbortController();
      const active=controller;
      const deadline=window.setTimeout(()=>active.abort(),8000);
      try{
        const response=await fetch(supportApi+'?period='+period,{signal:active.signal,cache:'no-store'});
        if(!response.ok)throw new Error('Unavailable');
        const next=parseHall(await response.json());
        if(!next)throw new Error('Invalid response');
        if(alive&&controller===active){setHall(next);setState('ready')}
      }catch{if(alive&&controller===active){setHall(null);setState('unavailable')}}
      finally{window.clearTimeout(deadline)}
    }
    void refresh();
    const timer=window.setInterval(refresh,60000);
    const visibility=()=>{if(!document.hidden)void refresh()};
    document.addEventListener('visibilitychange',visibility);
    return()=>{alive=false;controller?.abort();window.clearInterval(timer);document.removeEventListener('visibilitychange',visibility)};
  },[period]);
  return {hall,state};
}
