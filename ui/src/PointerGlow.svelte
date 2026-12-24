<script lang="ts">
  import { onMount } from 'svelte';
  let layer=$state<HTMLDivElement>();
  let wave=$state<HTMLDivElement>();
  let ring=$state<HTMLDivElement>();
  onMount(()=>{
    const root=document.documentElement;
    const motion=matchMedia('(prefers-reduced-motion: reduce)');
    const fine=matchMedia('(hover: hover) and (pointer: fine)');
    const forced=matchMedia('(forced-colors: active)');
    let frame=0,x=0,y=0,last:HTMLElement|null=null;
    let waveAnimation:Animation|undefined;
    const surfaces='.nexora-workspace .workspace :is(button.primary,button.secondary,button.glass,.glass.card,.simple-balance,.simple-card,.finance-panel,.finance-metrics),.nexora-workspace .sidebar nav button,.nexora-workspace .bottom-nav button,.app-tabs button[role="tab"]';
    const clickTargets='.nexora-workspace .workspace button,.nexora-workspace .sidebar nav button,.nexora-workspace .bottom-nav button,.app-tabs button[role="tab"]';
    function effectsEnabled(){
      return root.dataset.fx==='on'&&root.dataset.effects!=='minimal'&&!motion.matches&&!forced.matches&&
        !root.classList.contains('reduce-motion')&&!document.hidden&&root.dataset.glassIdle!=='1'&&
        !(root.dataset.glassAdaptive==='1'&&root.dataset.glassGame==='1');
    }
    const enabled=()=>effectsEnabled()&&root.dataset.activeApp!=='vexora'&&fine.matches;
    function clear(){if(frame)cancelAnimationFrame(frame);frame=0;last=null;if(layer)layer.dataset.lit='false';}
    function clearWave(){const active=waveAnimation;waveAnimation=undefined;active?.cancel();if(wave)wave.dataset.active='false';}
    function clearAll(){clear();clearWave();}
    function place(target:HTMLElement,element:HTMLElement,r:DOMRect){
      const boundary=target.closest('.workspace,.sidebar nav,.bottom-nav,.titlebar')?.getBoundingClientRect();
      element.style.clipPath=boundary?`inset(${Math.max(0,boundary.top-r.top)}px ${Math.max(0,r.right-boundary.right)}px ${Math.max(0,r.bottom-boundary.bottom)}px ${Math.max(0,boundary.left-r.left)}px)`:'none';
      element.style.transform=`translate3d(${r.left}px,${r.top}px,0)`;
      element.style.width=`${r.width}px`;element.style.height=`${r.height}px`;
    }
    function render(){
      frame=0;
      if(!layer||!enabled()){clear();return;}
      const target=document.elementFromPoint(x,y)?.closest<HTMLElement>(surfaces);
      if(!target||target.closest('[hidden],dialog')||target.matches(':disabled')){clear();return;}
      const r=target.getBoundingClientRect();
      if(r.width<2||r.height<2){clear();return;}
      if(last!==target){layer.style.borderRadius=getComputedStyle(target).borderRadius;last=target;}
      place(target,layer,r);
      layer.style.setProperty('--cursor-x',`${x-r.left}px`);layer.style.setProperty('--cursor-y',`${y-r.top}px`);
      if(layer.dataset.lit!=='true')layer.dataset.lit='true';
    }
    function move(event:PointerEvent){
      if(event.pointerType==='touch'||!enabled()){clear();return;}
      x=event.clientX;y=event.clientY;if(!frame)frame=requestAnimationFrame(render);
    }
    function press(event:PointerEvent){
      if(!effectsEnabled()||!wave||!ring||event.button!==0||!event.isPrimary)return;
      const target=event.target instanceof Element?event.target.closest<HTMLButtonElement>(clickTargets):null;
      if(!target||target.disabled||target.closest('[hidden],dialog')||target.classList.contains('chart-keyboard'))return;
      const chrome=Boolean(target.closest('.app-tabs'));
      if(root.dataset.activeApp==='vexora'&&!chrome)return;
      const r=target.getBoundingClientRect();if(r.width<2||r.height<2)return;
      const px=Math.max(0,Math.min(r.width,event.clientX-r.left));const py=Math.max(0,Math.min(r.height,event.clientY-r.top));
      const diameter=Math.min(2000,Math.max(44,2*Math.hypot(Math.max(px,r.width-px),Math.max(py,r.height-py))+12));
      clearWave();place(target,wave,r);wave.style.borderRadius=getComputedStyle(target).borderRadius;
      wave.dataset.chrome=String(chrome);wave.dataset.accent=target.matches('.app-tab-vexora')?'market':'theme';wave.dataset.active='true';
      Object.assign(ring.style,{left:`${px}px`,top:`${py}px`,width:`${diameter}px`,height:`${diameter}px`});
      // A single compositor-only water ring; no per-click DOM nodes or timers.
      const animation=ring.animate([
        {transform:'translate(-50%,-50%) scale(.08)',opacity:.15},
        {transform:'translate(-50%,-50%) scale(.38)',opacity:.72,offset:.32},
        {transform:'translate(-50%,-50%) scale(1)',opacity:0},
      ],{duration:560,easing:'cubic-bezier(.18,.70,.28,1)'});
      waveAnimation=animation;
      void animation.finished.then(()=>{if(waveAnimation===animation){waveAnimation=undefined;if(wave)wave.dataset.active='false';}}).catch(()=>{});
    }
    function out(event:PointerEvent){if(!event.relatedTarget||event.relatedTarget instanceof HTMLIFrameElement)clear();}
    const preferences=new MutationObserver(records=>{
      if(!effectsEnabled()||records.some(record=>record.attributeName==='data-active-app'))clearAll();
      else if(!enabled())clear();
    });
    preferences.observe(root,{attributes:true,attributeFilter:['data-fx','data-active-app','data-effects','data-glass-idle','data-glass-game','data-glass-adaptive','class','data-theme']});
    document.addEventListener('pointermove',move,{passive:true});document.addEventListener('pointerdown',press,{passive:true});document.addEventListener('scroll',clearAll,true);
    document.addEventListener('visibilitychange',clearAll);window.addEventListener('pointerout',out);window.addEventListener('blur',clearAll);window.addEventListener('resize',clearAll);
    motion.addEventListener('change',clearAll);fine.addEventListener('change',clearAll);forced.addEventListener('change',clearAll);
    return ()=>{clearAll();preferences.disconnect();document.removeEventListener('pointermove',move);document.removeEventListener('pointerdown',press);document.removeEventListener('scroll',clearAll,true);document.removeEventListener('visibilitychange',clearAll);window.removeEventListener('pointerout',out);window.removeEventListener('blur',clearAll);window.removeEventListener('resize',clearAll);motion.removeEventListener('change',clearAll);fine.removeEventListener('change',clearAll);forced.removeEventListener('change',clearAll);};
  });
</script>
<div bind:this={layer} class="cursor-glow" aria-hidden="true" data-lit="false"></div>
<div bind:this={wave} class="fx-wave" aria-hidden="true" data-active="false"><div bind:this={ring} class="fx-wave-ring"></div></div>
