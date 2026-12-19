<script lang="ts">
  import { Image, ImagePlus, Maximize2, Minimize2, Trash2, X } from 'lucide-svelte';
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { api, message } from './api';
  import { type Locale } from './i18n';
  import { uiText } from './ui-text';
  let { entity,id,title,locale }: {entity:string;id:string;title:string;locale:Locale}=$props();
  const ui=(text:string)=>uiText(locale,text);
  let preview=$state<string|null>(null);
  let full=$state<string|null>(null);
  let enlarged=$state(false);
  let error=$state('');
  let busy=$state(false);
  let modal:HTMLDialogElement;
  let chooser:HTMLInputElement;
  onMount(()=>{
    let active=true;
    const load=()=>void api.photo('thumb',entity,id).then(value=>{if(active)preview=value}).catch(()=>{});
    load();
    const handle=listen('nexora-photo-refresh',load).catch(()=>undefined);
    return ()=>{active=false;void handle.then(unlisten=>unlisten?.());};
  });
  function show(){
    full=null;error='';enlarged=false;modal.showModal();
    void api.photo('full',entity,id).then(value=>{if(modal?.open)full=value}).catch(cause=>error=message(cause));
  }
  async function update(name:string,bytes?:string){
    error='';busy=true;
    try {
      const updated=await api.photo(name,entity,id,bytes);
      preview=updated;
      full=updated?await api.photo('full',entity,id):null;
    } catch(cause){error=message(cause)} finally{busy=false}
  }
  function upload(file:File|undefined){
    if(!file)return;
    if(file.size>16*1024*1024){error='Выберите изображение до 16 МБ.';return;}
    const reader=new FileReader();
    reader.onload=()=>void update('put',String(reader.result).split(',')[1]);
    reader.readAsDataURL(file);
  }
</script>
<button type="button" class="thumb" aria-label={(ui("Фото ·")+" ")+title} title={(ui("Фото ·")+" ")+title} onclick={show}>
  {#if preview}<img src={preview} alt={title}/>{:else}<Image size={20}/>{/if}
</button>
<dialog bind:this={modal} class="dialog glass photo-dialog" class:photo-enlarged={enlarged} onpaste={(event)=>{if(event.clipboardData?.files.length)upload(event.clipboardData.files[0]);else void update('paste')}}>
  <header class="dialog-header"><h2>{ui("Фото ·")} {title}</h2><button class="icon-button" aria-label={ui("Закрыть")} onclick={()=>modal.close()}><X size={19}/></button></header>
  <label class="photo-drop" ondragover={(e)=>e.preventDefault()} ondrop={(e)=>{e.preventDefault();upload(e.dataTransfer?.files[0])}}>
    <input type="file" accept="image/png,image/jpeg,image/webp" bind:this={chooser} onchange={()=>upload(chooser.files?.[0])}/>
    {#if full||preview}<img src={full??preview??''} alt={title}/>{:else}<ImagePlus size={26}/><span>{ui("Выберите фото или перетащите сюда")}</span>{/if}
  </label>
  <p class="muted">{ui("PNG, JPEG или WebP · до 16 МБ")}</p>
  {#if error}<p class="notice error" role="alert">{error}</p>{/if}
  <footer class="dialog-actions">
    {#if preview}<button class="secondary" onclick={()=>enlarged=!enlarged}>
      {#if enlarged}<Minimize2 size={16}/> {ui("Уменьшить")}{:else}<Maximize2 size={16}/> {ui("Крупнее")}{/if}</button>{/if}
    <button class="secondary" disabled={busy} onclick={()=>update('paste')}>{ui("Вставить из буфера")}</button>
    {#if preview}<button class="secondary" disabled={busy} onclick={()=>update('remove')}><Trash2 size={16}/> {ui("Удалить")}</button>{/if}
  </footer>
</dialog>
