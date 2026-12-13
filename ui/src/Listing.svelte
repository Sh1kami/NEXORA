<script lang="ts">
  import { Copy, Download, X } from 'lucide-svelte';
  import { api, message } from './api';
  let { card,title,nickname,onClose }: {card:string;title:string;nickname:string;onClose:()=>void}=$props();
  import { onMount } from 'svelte';
  let dialog:HTMLDialogElement;
  let name=$state('');
  let nick=$state('');
  let price=$state('');
  let staticId=$state('');
  let note=$state('');
  let compact=$state(false);
  let busy=$state(false);
  let status=$state('');
  let error=$state('');
  onMount(()=>{name=title;nick=nickname;dialog.showModal()});
  let preview=$derived((compact?'Продам '+name+' · $'+price:'Продам '+name+'\nЦена $'+price)
    + (nick||staticId?'\n'+[nick,staticId?'Static ID '+staticId:''].filter(Boolean).join(' · '):'')+(note?'\n'+note:''));
  async function generate(png:boolean){
    busy=true;error='';
    try{
      const content=await api.storage<string>(png?'listing-png':'listing-text',{card,title:name,price,nickname:nick,static_id:staticId,note,compact});
      if(!png)await navigator.clipboard.writeText(content);
      status=png?'Карточка сохранена':'Текст скопирован';
    }catch(cause){error=message(cause)}finally{busy=false}
  }
</script>
<dialog class="dialog glass" bind:this={dialog} onclose={onClose}>
  <header class="dialog-header"><h2>Объявление</h2><button class="icon-button" aria-label="Закрыть" onclick={()=>dialog.close()}><X size={20}/></button></header>
  <div class="form-grid">
    <label class="form-field full-span">Товар<input bind:value={name} maxlength="128"/></label>
    <label class="form-field">Цена, $<input bind:value={price} inputmode="numeric"/></label>
    <label class="form-field">Игровой никнейм<input bind:value={nick} maxlength="64"/></label>
    <label class="form-field">Static ID<input bind:value={staticId} maxlength="32"/></label>
    <label class="check"><input type="checkbox" bind:checked={compact}/> Короткий текст</label>
    <label class="form-field full-span">Описание<textarea bind:value={note} maxlength="512"></textarea></label>
  </div>
  <pre class="quote">{preview}</pre>
  {#if error}<p class="notice error" role="alert">{error}</p>{/if}
  {#if status}<p class="notice" role="status">{status}</p>{/if}
  <footer class="dialog-actions"><button class="secondary" disabled={busy} onclick={()=>generate(true)}><Download size={16}/> PNG</button>
    <button class="primary" disabled={busy} onclick={()=>generate(false)}><Copy size={16}/> Скопировать текст</button></footer>
</dialog>
