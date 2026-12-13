<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { CarFront, House, Image, Target } from 'lucide-svelte';
  import { api } from './api';
  let { entity, id, category='' }: {entity:string; id:string; category?:string}=$props();
  let preview=$state<string|null>(null);
  let Icon=$derived(/авто|машин|car|транспорт/i.test(category)?CarFront:/дом|имуществ|жиль/i.test(category)?House:entity==='goal'?Target:Image);
  $effect(()=>{
    const card=id, kind=entity;
    let active=true;
    let sequence=0;
    preview=null;
    const load=()=>{
      const request=++sequence;
      void api.photo('thumb',kind,card).then(value=>{
        if(active&&request===sequence)preview=value;
      }).catch(()=>{});
    };
    load();
    const cleanup=listen('nexora-photo-refresh',load).catch(()=>undefined);
    return ()=>{active=false;void cleanup.then(unlisten=>unlisten?.());};
  });
</script>
<span class="preview-image" class:has-photo={preview!==null} aria-hidden="true">
  {#if preview}<img src={preview} alt="" decoding="async"/>{:else}<Icon size={18}/>{/if}
</span>
