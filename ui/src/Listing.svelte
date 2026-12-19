<script lang="ts">
  import { Copy, Download, X } from 'lucide-svelte';
  import { api, message } from './api';
  import { type Locale } from './i18n';
  import { uiText } from './ui-text';
  let { card,title,nickname,onClose,locale }: {card:string;title:string;nickname:string;onClose:()=>void;locale:Locale}=$props();
  const ui=(text:string)=>uiText(locale,text);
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
      status=ui(png?'Карточка сохранена':'Текст скопирован');
    }catch(cause){error=message(cause)}finally{busy=false}
  }
</script>
<dialog class="dialog glass" bind:this={dialog} onclose={onClose}>
  <header class="dialog-header"><h2>{ui("Объявление")}</h2><button class="icon-button" aria-label={ui("Закрыть")} onclick={()=>dialog.close()}><X size={20}/></button></header>
  <div class="form-grid">
    <label class="form-field full-span">{ui("Товар")}<input bind:value={name} maxlength="128"/></label>
    <label class="form-field">{ui("Цена, $")}<input bind:value={price} inputmode="numeric"/></label>
    <label class="form-field">{ui("Игровой никнейм")}<input bind:value={nick} maxlength="64"/></label>
    <label class="form-field">Static ID<input bind:value={staticId} maxlength="32"/></label>
    <label class="check"><input type="checkbox" bind:checked={compact}/> {ui("Короткий текст")}</label>
    <label class="form-field full-span">{ui("Описание")}<textarea bind:value={note} maxlength="512"></textarea></label>
  </div>
  <pre class="quote">{preview}</pre>
  {#if error}<p class="notice error" role="alert">{error}</p>{/if}
  {#if status}<p class="notice" role="status">{status}</p>{/if}
  <footer class="dialog-actions"><button class="secondary" disabled={busy} onclick={()=>generate(true)}><Download size={16}/> PNG</button>
    <button class="primary" disabled={busy} onclick={()=>generate(false)}><Copy size={16}/> {ui("Скопировать текст")}</button></footer>
</dialog>
