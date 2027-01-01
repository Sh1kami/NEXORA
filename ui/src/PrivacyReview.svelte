<script lang="ts">
 import {onMount,tick,untrack} from 'svelte';
 import {Shield,X} from 'lucide-svelte';
 import {api} from './api';
 import type {Locale} from './i18n';
 import {privacyKeys,privacyText,privacyField,parsePrivacy,privacyEqual,reviewMarker,reviewed,markReviewed,type PrivacyOptions} from './privacy-review';
 let {locale,owner,online,safe,request,onBlocking}:{locale:Locale;owner:string|null;online:boolean;safe:boolean;request:number;onBlocking:(value:boolean)=>void}=$props();
 let dialog=$state<HTMLDialogElement>();
 let selection=$state<PrivacyOptions|null>(null),initial:PrivacyOptions|null=null;
 let busy=$state(false),saving=$state(false),failed=$state(false),saved=$state(false),present=$state(false),wake=$state(0);
 let currentOwner:string|null=null,marker='',generation=0,handled=0,opening=false;
 let opener:HTMLElement|null=null;
 let closing=false;
 const seenThisSession=new Set<string>();
 const text=(key:Parameters<typeof privacyText>[1])=>privacyText(locale,key);
 function safeNow(){return safe&&online&&Boolean(owner)&&!document.hidden&&document.hasFocus();}
 function stillCurrent(target:string,token:number){return token===generation&&target===owner&&safeNow()&&dialog?.open===true;}
 function clearDraft(){selection=null;initial=null;failed=false;saved=false;}
 function invalidate(){generation++;opening=false;busy=false;saving=false;clearDraft();marker='';if(dialog?.open){closing=true;dialog.close();}present=false;onBlocking(false);}
 async function load(){
   const target=owner;if(!target||!dialog?.open||!safeNow())return;
   const token=++generation;busy=true;clearDraft();
   try{
     const reply=await api.cloud<{options:unknown}>('privacy-review',{expectedOwner:target});
     if(!stillCurrent(target,token)){if(token===generation&&dialog?.open){clearDraft();failed=true;}return;}
     initial=parsePrivacy(reply.options);
     selection={...initial};
   }catch{if(token===generation&&dialog?.open)failed=true;}
   finally{if(token===generation)busy=false;}
 }
 async function openReview(manual:boolean){
   const target=owner;if(!target||opening||present||closing||!safeNow()||document.querySelector('dialog[open]'))return;
   opening=true;const token=++generation;onBlocking(true);
   let key='';try{key=await reviewMarker(target);}catch{}
   if(token!==generation||target!==owner||!safeNow()||document.querySelector('dialog[open]')){
     if(token===generation){opening=false;onBlocking(false);}return;
   }
   let wasReviewed=false;try{wasReviewed=Boolean(key&&reviewed(localStorage,key));}catch{}
   if(!manual&&(seenThisSession.has(target)||wasReviewed)){opening=false;seenThisSession.add(target);onBlocking(false);return;}
   marker=key;opener=document.activeElement instanceof HTMLElement?document.activeElement:null;
   await tick();
   if(token!==generation||!dialog||!safeNow()||target!==owner||document.querySelector('dialog[open]')){
     if(token===generation){opening=false;onBlocking(false);}return;
   }
   dialog.showModal();seenThisSession.add(target);present=true;opening=false;void load();
 }
 function recordChoice(){if(marker)try{markReviewed(localStorage,marker);}catch{}}
 function later(){if(saving||!dialog?.open)return;recordChoice();closing=true;dialog.close();}
 function afterClose(){const target=owner;generation++;opening=false;busy=false;saving=false;present=false;closing=false;clearDraft();onBlocking(false);wake++;if(target===currentOwner&&document.hasFocus()&&opener?.isConnected)opener.focus({preventScroll:true});opener=null;}
 async function save(){
   if(busy||!selection||!initial||!owner||!safeNow())return;
   const target=owner,token=++generation,choices={...selection},before={...initial};
   busy=true;saving=true;failed=false;saved=false;
   try{
     const reply=await api.cloud<{options:unknown}>('privacy-review',{expectedOwner:target,expectedOptions:before,options:choices});
     if(!stillCurrent(target,token)){if(token===generation&&dialog?.open){clearDraft();failed=true;}return;}
     if(!privacyEqual(parsePrivacy(reply.options,true),choices))throw Error('Unconfirmed');
     initial={...choices};saved=true;recordChoice();
   }catch{if(token===generation&&dialog?.open){clearDraft();failed=true;}}
   finally{if(token===generation){busy=false;saving=false;}}
 }
 onMount(()=>{const otherDialogClosed=(event:Event)=>{if(event.target!==dialog)wake++;};document.addEventListener('close',otherDialogClosed,true);return()=>document.removeEventListener('close',otherDialogClosed,true);});
 $effect(()=>{
   const id=owner,eligible=safe&&online,req=request;void wake;
   untrack(()=>{
      if(id!==currentOwner){invalidate();currentOwner=id;handled=req;}
      if(!safe||!id){if(opening||present)invalidate();return;}
      if(!eligible||opening||present||closing)return;
      if(req!==handled){handled=req;void openReview(true);}
      else if(!seenThisSession.has(id))void openReview(false);
   });
 });
</script>
<dialog class="dialog glass privacy-review" bind:this={dialog} aria-labelledby="privacy-review-title" onclose={afterClose} oncancel={event=>{event.preventDefault();later();}}>
 <header class="dialog-header"><div><h2 id="privacy-review-title"><Shield size={22} aria-hidden="true"/> {text('title')}</h2><p>{text('intro')}</p></div><button class="icon-button" type="button" aria-label={text('later')} disabled={saving} onclick={later}><X size={18}/></button></header>
 <p class="privacy-identity">{text('identity')}</p>
 {#if busy&&!selection}<p role="status" aria-live="polite">{text('load')}</p>{/if}
 {#if failed}<p role="alert">{text('error')}</p><button class="secondary" type="button" disabled={busy||!online} onclick={()=>void load()}>{text('retry')}</button>{/if}
 {#if selection}<div class="privacy-grid" aria-busy={busy}>
  {#each privacyKeys as key (key)}
    <label class="privacy-row"><span>{privacyField(locale,key)}</span><input type="checkbox" role="switch" bind:checked={selection[key]} disabled={busy||!online} onchange={()=>saved=false}/></label>
  {/each}
 </div>{/if}
 {#if saved}<p role="status">{text('saved')}</p>{/if}
 <footer class="dialog-actions"><button type="button" class="secondary" disabled={saving} onclick={later}>{text('later')}</button><button type="button" class="primary" disabled={busy||!online||!selection} onclick={()=>void save()}>{text('save')}</button></footer>
</dialog>
<style>
 .privacy-review{width:min(620px,calc(100vw - 20px));max-height:calc(100dvh - 30px);overflow:auto;box-sizing:border-box}
 .privacy-review h2{display:flex;align-items:center;gap:8px}
 .privacy-identity{border-inline-start:2px solid currentColor;padding-inline-start:10px;font-size:.9rem}
 .privacy-grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:4px 14px}
 .privacy-row{display:flex;justify-content:space-between;align-items:center;gap:12px;padding:8px;min-height:42px;border-bottom:1px solid var(--line, #8883);overflow-wrap:anywhere;cursor:pointer}
 .privacy-row input{flex:none;inline-size:20px;block-size:20px}
 @media(max-width:540px){.privacy-grid{grid-template-columns:1fr}}
</style>
