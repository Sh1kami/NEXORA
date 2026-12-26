<script lang="ts">
  import { MoreHorizontal } from 'lucide-svelte';
  import type { Snippet } from 'svelte';
  import type { Locale } from './i18n';
  import {friendly} from './friendly-actions';
  let {label,children,locale='ru'}:{label:string;children:Snippet;locale?:Locale}=$props();
  const uid=$props.id();
  const menuId=uid+'-row-actions';
  let trigger:HTMLButtonElement;
  let menu:HTMLDivElement;
  let expanded=$state(false);
  function toggle(){
    if(menu.matches(':popover-open')){menu.hidePopover();return;}
    menu.showPopover();
    const anchor=trigger.getBoundingClientRect(),bounds=menu.getBoundingClientRect();
    const left=Math.max(8,Math.min(anchor.right-bounds.width,window.innerWidth-bounds.width-8));
    const top=anchor.bottom+bounds.height+8<=window.innerHeight?anchor.bottom+4:Math.max(8,anchor.top-bounds.height-4);
    menu.style.left=`${left}px`;menu.style.top=`${top}px`;
  }
</script>
<button type="button" class="row-menu-trigger" title={label} aria-label={friendly(locale,'moreActions')+' · '+label} aria-controls={menuId} aria-expanded={expanded} bind:this={trigger} onclick={toggle}><MoreHorizontal size={17} aria-hidden="true"/><span>{friendly(locale,'moreActions')}</span></button>
<div id={menuId} class="menu-items row-menu-popover" role="presentation" popover="auto" bind:this={menu} ontoggle={()=>expanded=menu.matches(':popover-open')} onclick={(event)=>{if((event.target as Element).closest('button'))menu.hidePopover();}}>
  {@render children()}
</div>

<style>
  .row-menu-trigger{display:inline-flex;align-items:center;justify-content:center;gap:5px;min-width:35px;min-height:35px;padding:6px 9px;flex:none;border-radius:9px;font-size:.82rem;background:color-mix(in srgb,var(--accent) 11%,transparent)}
  .row-menu-trigger :global(svg){flex:none}
  .row-menu-popover{position:fixed;inset:auto;margin:0;overflow:auto;max-height:calc(100vh - 16px);max-width:calc(100vw - 16px);background:var(--field-popover-fill,rgb(var(--canvas,19 23 34)));border-color:var(--line);color:var(--text);scrollbar-width:none}
  .row-menu-popover:not(:popover-open){display:none}
</style>
