<script lang="ts">
  import { onMount } from 'svelte';
  let map=$state('');
  onMount(()=>{
    const canvas=document.createElement('canvas');
    const size=96;
    canvas.width=size;canvas.height=size;
    const ctx=canvas.getContext('2d');
    if(!ctx)return;
    const image=ctx.createImageData(size,size);
    for(let y=0;y<size;y++){
      for(let x=0;x<size;x++){
        const px=x/(size-1)*2-1,py=y/(size-1)*2-1;
        const ox=Math.max(Math.abs(px)-.78,0),oy=Math.max(Math.abs(py)-.78,0);
        const length=Math.hypot(ox,oy)||1;
        const ridge=Math.min(1,length/.22)**1.8;
        const index=(y*size+x)*4;
        image.data[index]=128+Math.sign(px)*ox/length*ridge*100;
        image.data[index+1]=128+Math.sign(py)*oy/length*ridge*100;
        image.data[index+3]=255;
      }
    }
    ctx.putImageData(image,0,0);
    map=canvas.toDataURL();
    let frame=0;
    let lastPaint=0;
    let target:HTMLElement|null=null;
    const root=document.documentElement;
    const reduced=matchMedia('(prefers-reduced-motion: reduce)');
    function reset(){
      if(frame){cancelAnimationFrame(frame);frame=0;}
      target?.style.removeProperty('--glass-x');
      target?.style.removeProperty('--glass-y');
      target=null;
    }
    const move=(event:PointerEvent)=>{
      const adaptive=root.dataset.glassAdaptive==='1'&&root.dataset.glassGame==='1';
      if(document.hidden||!document.hasFocus()||adaptive||root.dataset.liquid!=='on'||root.dataset.effects!=='high'||root.classList.contains('reduce-motion')||reduced.matches)return;
      const panel=event.target instanceof Element?event.target.closest<HTMLElement>('.simple-balance,.finance-chart,.updater-window'):null;
      if(!panel){if(target)reset();return;}
      if(target!==panel)reset();
      target=panel;
      if(frame||event.timeStamp-lastPaint<32)return;
      frame=requestAnimationFrame((stamp)=>{
        frame=0;
        lastPaint=stamp;
        const bounds=panel.getBoundingClientRect();
        if(!bounds.width||!bounds.height)return;
        panel.style.setProperty('--glass-x',Math.round(50*(event.clientX-bounds.left)/bounds.width)*2+'%');
        panel.style.setProperty('--glass-y',Math.round(50*(event.clientY-bounds.top)/bounds.height)*2+'%');
      });
    };
    document.addEventListener('pointermove',move,{passive:true});
    document.addEventListener('visibilitychange',reset);
    window.addEventListener('blur',reset);
    return ()=>{document.removeEventListener('pointermove',move);document.removeEventListener('visibilitychange',reset);window.removeEventListener('blur',reset);reset();};
  });
</script>
{#if map}
  <svg class="liquid-definitions" aria-hidden="true" width="0" height="0">
    <defs><filter id="nexora-refraction" x="-16%" y="-16%" width="132%" height="132%" color-interpolation-filters="sRGB">
      <feImage href={map} x="0" y="0" width="100%" height="100%" preserveAspectRatio="none" result="normal"/>
      <feDisplacementMap in="SourceGraphic" in2="normal" scale="22" xChannelSelector="R" yChannelSelector="G"/>
    </filter></defs>
  </svg>
{/if}
