import {writable} from 'svelte/store';
import {api} from './api';
import {runManualSync,type SyncPhase,type SyncReport} from './manual-sync';

type Marks={cloudAt:number|null;profileAt:number|null;journalAt:number|null};
type State={busy:boolean;phase:SyncPhase|null;report:SyncReport|null;marks:Readonly<Record<string,Marks>>};
let marks:Record<string,Marks>={};
export const syncBackupState=writable<State>({busy:false,phase:null,report:null,marks});
let flight:Promise<SyncReport>|null=null;
/** A single explicit operation shared by Settings and Profile, even after navigation. */
export function syncAndBackup():Promise<SyncReport>{
  if(flight)return flight;
  syncBackupState.set({busy:true,phase:'cloud',report:null,marks});
  flight=runManualSync({
    cloudStatus:()=>api.cloud('status'),googleStatus:()=>api.googleDrive('status'),
    sync:()=>api.cloud('sync'),backup:()=>api.googleDrive('backup-linked'),
    journal:()=>api.googleDrive('publish-finances'),now:()=>Date.now(),
    phase:phase=>syncBackupState.set({busy:true,phase,report:null,marks}),
  }).then(report=>{
    if(report.scope&&(report.cloudAt||report.profileAt||report.journalAt)){
      const previous=marks[report.scope];
      marks={...marks,[report.scope]:{
        cloudAt:report.cloudAt??previous?.cloudAt??null,
        profileAt:report.profileAt??previous?.profileAt??null,
        journalAt:report.journalAt??previous?.journalAt??null,
      }};
      const keys=Object.keys(marks);
      if(keys.length>8){delete marks[keys[0]];}
    }
    syncBackupState.set({busy:false,phase:null,report,marks});
    return report;
  }).finally(()=>{flight=null;});
  return flight;
}
