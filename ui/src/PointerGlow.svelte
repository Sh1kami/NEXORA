<script lang="ts">
  import { onMount } from 'svelte';
  let layer=$state<HTMLDivElement>();
  onMount(()=>{
    const root=document.documentElement;
    const motion=matchMedia('(prefers-reduced-motion: reduce)');
    const fine=matchMedia('(hover: hover) and (pointer: fine)');
    let frame=0,x=0,y=0,last:HTMLElement|null=null;
    const surfaces='.nexora-workspace .workspace :is(button.primary,button.secondary,button.glass,.glass.card,.simple-balance,.simple-card,.finance-panel,.finance-metrics),.nexora-workspace .sidebar nav button,.nexora-workspace .bottom-nav button,.app-tabs button[role="tab"]';
    function enabled(){
      return root.dataset.activeApp!=='vexora'&&root.dataset.effects!=='minimal'&&!motion.matches&&fine.matches&&
        !root.classList.contains('reduce-motion')&&!document.hidden&&root.dataset.glassIdle!=='1'&&
        !(root.dataset.glassAdaptive==='1'&&root.dataset.glassGame==='1');
    }
    function clear(){if(frame)cancelAnimationFrame(frame);frame=0;last=null;if(layer)layer.dataset.lit='false';}
    function render(){
      frame=0;
      if(!layer||!enabled()){clear();return;}
      const target=document.elementFromPoint(x,y)?.closest<HTMLElement>(surfaces);
      if(!target||target.closest('[hidden],dialog')||target.matches(':disabled')){clear();return;}
      const r=target.getBoundingClientRect();
      if(r.width<2||r.height<2){clear();return;}
      if(last!==target){layer.style.borderRadius=getComputedStyle(target).borderRadius;last=target;}
      const boundary=target.closest('.workspace,.sidebar nav,.bottom-nav,.titlebar')?.getBoundingClientRect();
      layer.style.clipPath=boundary?`inset(${Math.max(0,boundary.top-r.top)}px ${Math.max(0,r.right-boundary.right)}px ${Math.max(0,r.bottom-boundary.bottom)}px ${Math.max(0,boundary.left-r.left)}px)`:'none';
      layer.style.transform=`translate3d(${r.left}px,${r.top}px,0)`;
      layer.style.width=`${r.width}px`;layer.style.height=`${r.height}px`;
      layer.style.setProperty('--cursor-x',`${x-r.left}px`);layer.style.setProperty('--cursor-y',`${y-r.top}px`);
      if(layer.dataset.lit!=='true')layer.dataset.lit='true';
    }
    function move(event:PointerEvent){
      if(event.pointerType==='touch'||!enabled()){clear();return;}
      x=event.clientX;y=event.clientY;if(!frame)frame=requestAnimationFrame(render);
    }
    function out(event:PointerEvent){if(!event.relatedTarget||event.relatedTarget instanceof HTMLIFrameElement)clear();}
    const preferences=new MutationObserver(()=>{if(!enabled())clear();});
    preferences.observe(root,{attributes:true,attributeFilter:['data-active-app','data-effects','data-glass-idle','data-glass-game','data-glass-adaptive','class','data-theme']});
    document.addEventListener('pointermove',move,{passive:true});document.addEventListener('scroll',clear,true);
    document.addEventListener('visibilitychange',clear);window.addEventListener('pointerout',out);window.addEventListener('blur',clear);window.addEventListener('resize',clear);
    motion.addEventListener('change',clear);fine.addEventListener('change',clear);
    return ()=>{clear();preferences.disconnect();document.removeEventListener('pointermove',move);document.removeEventListener('scroll',clear,true);document.removeEventListener('visibilitychange',clear);window.removeEventListener('pointerout',out);window.removeEventListener('blur',clear);window.removeEventListener('resize',clear);motion.removeEventListener('change',clear);fine.removeEventListener('change',clear);};
  });
</script>
<div bind:this={layer} class="cursor-glow" aria-hidden="true" data-lit="false"></div>
