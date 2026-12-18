<script lang="ts">
  import { onMount } from 'svelte';
  import { glass, type GlassOptions } from '@millkivey/liquid-glass';

  // Limit optical layers to prominent, visible surfaces. The native compositor
  // supplies the desktop backdrop separately.
  onMount(()=>{
    const root=document.documentElement;
    const attached=new Map<HTMLElement,string>();
    let frame=0;
    const reduced=matchMedia('(prefers-reduced-motion: reduce)');
    function refresh(){
      frame=0;
      const enabled=root.dataset.liquid==='on'&&root.dataset.effects!=='minimal'&&!document.hidden;
      const high=root.dataset.effects==='high';
      const adaptive=root.dataset.glassAdaptive==='1'&&root.dataset.glassGame==='1';
      const compact=adaptive||!high;
      const selectors=root.classList.contains('child-window')
        ? '.overlay:not(.widget-content-only)'
        : '.glass-home .simple-balance,.glass-home .sidebar,.glass-home .bottom-nav,dialog[open].glass'+(high&&!adaptive?',.glass-home .finance-chart':'');
      const desired=new Set(enabled?Array.from(document.querySelectorAll<HTMLElement>(selectors))
        .filter(element=>{const r=element.getBoundingClientRect();return r.width>4&&r.height>4&&r.bottom>0&&r.top<innerHeight;})
        .slice(0,high&&!adaptive?5:3):[]);
      for(const node of attached.keys()){
        if(!desired.has(node)){glass.remove(node);attached.delete(node);}
      }
      const style=getComputedStyle(root);
      const material=style.getPropertyValue('--material').trim()||'46 51 74';
      const blur=Math.max(0,Math.min(12,parseFloat(style.getPropertyValue('--liquid-blur'))||0));
      for(const node of desired){
        const outer=root.classList.contains('child-window');
        const opacity=parseFloat(getComputedStyle(node).getPropertyValue('--widget-opacity'));
        const alpha=outer?Math.min(1,Math.max(0,Number.isFinite(opacity)?opacity:.73)):.42;
        const options:GlassOptions={
          tone:'dark',tint:'rgb('+material+' / '+alpha+')',bezel:compact?13:20,depth:compact?15:28,
          gap:compact?5:12,blur:blur*.28,saturate:1.3,rainbow:compact?0:.6,shine:.36,glow:.09,
          shade:.1,profile:'soft',canvas:false,
        };
        const signature=JSON.stringify(options);
        if(attached.get(node)===signature)continue;
        try{
          glass(node,options);
          attached.set(node,signature);
        }catch(error){console.warn('Liquid Glass unavailable for this surface',error);glass.remove(node);}
      }
    }
    function schedule(){if(!frame)frame=requestAnimationFrame(refresh);}
    const preferences=new MutationObserver(schedule);
    preferences.observe(root,{attributes:true,attributeFilter:['data-liquid','data-effects','data-glass-adaptive','data-glass-game','data-theme','style','class']});
    const content=new MutationObserver(records=>{
      if(records.some(record=>record.type==='attributes'||[...record.addedNodes,...record.removedNodes].some(node=>node instanceof HTMLElement&&!node.matches('lg-layer, .lg-host *'))))schedule();
    });
    content.observe(document.body,{subtree:true,childList:true,attributes:true,attributeFilter:['open','class']});
    document.addEventListener('visibilitychange',schedule);
    document.addEventListener('scroll',schedule,true);
    reduced.addEventListener('change',schedule);
    schedule();
    return ()=>{
      if(frame)cancelAnimationFrame(frame);
      preferences.disconnect();content.disconnect();
      document.removeEventListener('visibilitychange',schedule);
      document.removeEventListener('scroll',schedule,true);
      reduced.removeEventListener('change',schedule);
      for(const node of attached.keys())glass.remove(node);
    };
  });
</script>
