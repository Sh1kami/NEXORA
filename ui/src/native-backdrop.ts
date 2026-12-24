import {writable} from 'svelte/store';
import {api} from './api';

export type NativeBackdropStatus={state:'clear'|'active'}|{state:'fallback';reason:string};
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
    if(request===generation)nativeBackdropStatus.set(null);
    throw error;
  }
}
