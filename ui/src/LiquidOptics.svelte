<script lang="ts">
  import { onMount } from 'svelte';
  import { glass, type GlassOptions } from '@millkivey/liquid-glass';

  // Keep optical refraction on actual UI surfaces. A viewport-wide optical
  // copy cannot see the desktop through WebView2 and would tint it twice.
  // The native compositor alone supplies the desktop backdrop.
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
        : 'dialog[open].glass,.glass-home .simple-balance,.glass-home .finance-chart'+(high&&!adaptive?',.workspace .glass.card:not(.widget-setting),.workspace .glass.finance-panel':'');
      const desired=new Set(enabled?Array.from(document.querySelectorAll<HTMLElement>(selectors))
        .filter(element=>{const r=element.getBoundingClientRect();return r.width>4&&r.height>4&&r.bottom>0&&r.top<innerHeight;})
        .slice(0,high&&!adaptive?6:3):[]);
      for(const node of attached.keys()){
        if(!desired.has(node)){glass.remove(node);attached.delete(node);}
      }
      const style=getComputedStyle(root);
      const material=style.getPropertyValue('--material').trim()||'46 51 74';
      const blur=Math.max(0,Math.min(18,parseFloat(style.getPropertyValue('--liquid-blur'))||0));
      for(const node of desired){
        const outer=root.classList.contains('child-window');
        const opacity=parseFloat(getComputedStyle(node).getPropertyValue('--widget-opacity'));
        // Optical panes retain their existing geometry/shading. Main cards
        // need the same readable tint hierarchy as CSS cards on the native
        // canvas, particularly when the user chooses low window opacity.
        const canvasAlpha=parseFloat(style.getPropertyValue('--window-alpha'));
        const mainAlpha=Math.min(.82,Math.max(.55,1-(Number.isFinite(canvasAlpha)?canvasAlpha:.85)*.70));
        const alpha=outer?Math.min(1,Math.max(0,Number.isFinite(opacity)?opacity:.73)):node.matches('dialog')?Math.max(.68,mainAlpha):mainAlpha;
        const options:GlassOptions={
          tone:'dark',tint:'rgb('+material+' / '+alpha+')',bezel:compact?18:28,depth:compact?23:40,
          gap:compact?7:15,ior:1.52,blur:blur*.64,saturate:1.3,rainbow:compact?0:.8,
          // A diagonal, low-intensity rim with a much weaker transmitted
          // reflection retains true refraction without bright twin stripes.
          shine:.16,glow:.045,rim:.8,back:.22,side:.14,light:325,
          radius:null,shade:.07,profile:'round',canvas:false,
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
    preferences.observe(root,{attributes:true,attributeFilter:['data-liquid','data-effects','data-glass-adaptive','data-glass-game','data-theme','data-active-app','data-window-maximized','style','class']});
    const content=new MutationObserver(records=>{
      if(records.some(record=>record.type==='attributes'||[...record.addedNodes,...record.removedNodes].some(node=>node instanceof HTMLElement&&!node.matches('lg-layer, .lg-host *'))))schedule();
    });
    content.observe(document.body,{subtree:true,childList:true,attributes:true,attributeFilter:['open','class','hidden']});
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
