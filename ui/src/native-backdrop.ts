import {writable} from 'svelte/store';
import {api} from './api';

export type NativeBackdropStatus={state:'clear'|'active'|'error'}|{state:'fallback';reason:string};
export const nativeBackdropStatus=writable<NativeBackdropStatus|null>(null);
let generation=0;

// Startup and Settings share the latest native outcome. An unsupported
// compositor is an ordinary clear surface, not a falsely enabled effect.
export async function applyNativeBackdrop(strength:number){
  const request=++generation;
  try{
    const status=await api.native<NativeBackdropStatus|null>('backdrop-radius',{strength});
    if(request===generation)nativeBackdropStatus.set(status??null);
    return status;
  }catch(error){
    // An unexpected IPC/native failure is NOT evidence of an unsupported
    // compositor. Distinguish it from an independently verified fallback.
    if(request===generation)nativeBackdropStatus.set({state:'error'});
    throw error;
  }
}
