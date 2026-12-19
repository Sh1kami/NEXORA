<script lang="ts">
  import { MoreHorizontal } from 'lucide-svelte';
  import type { Snippet } from 'svelte';
  let {label,children}:{label:string;children:Snippet}=$props();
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
<button type="button" class="row-menu-trigger" aria-label={label} aria-expanded={expanded} bind:this={trigger} onclick={toggle}><MoreHorizontal size={20}/></button>
<div class="menu-items row-menu-popover" role="presentation" popover="auto" bind:this={menu} ontoggle={()=>expanded=menu.matches(':popover-open')} onclick={(event)=>{if((event.target as Element).closest('button'))menu.hidePopover();}}>
  {@render children()}
</div>

<style>
  .row-menu-trigger{display:grid;place-items:center;width:35px;height:35px;flex:none;border-radius:9px;background:color-mix(in srgb,var(--accent) 11%,transparent)}
  .row-menu-popover{position:fixed;inset:auto;margin:0;overflow:auto;max-height:calc(100vh - 16px);max-width:calc(100vw - 16px);background:rgb(var(--canvas,19 23 34));border-color:var(--line);color:var(--text);scrollbar-width:none}
  .row-menu-popover:not(:popover-open){display:none}
</style>
