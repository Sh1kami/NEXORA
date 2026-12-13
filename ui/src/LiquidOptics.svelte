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
    let target:HTMLElement|null=null;
    const move=(event:PointerEvent)=>{
      const root=document.documentElement;
      if(root.dataset.liquid!=='on'||root.dataset.effects==='minimal'||root.classList.contains('reduce-motion')||matchMedia('(prefers-reduced-motion: reduce)').matches)return;
      const panel=event.target instanceof Element?event.target.closest<HTMLElement>('.liquid-surface,.glass-home .glass,.glass-toggle'):null;
      if(!panel)return;
      if(target!==panel){target?.style.removeProperty('--glass-x');target?.style.removeProperty('--glass-y');}
      target=panel;
      if(frame)cancelAnimationFrame(frame);
      frame=requestAnimationFrame(()=>{
        frame=0;
        const bounds=panel.getBoundingClientRect();
        panel.style.setProperty('--glass-x',100*(event.clientX-bounds.left)/bounds.width+'%');
        panel.style.setProperty('--glass-y',100*(event.clientY-bounds.top)/bounds.height+'%');
      });
    };
    document.addEventListener('pointermove',move,{passive:true});
    return ()=>{document.removeEventListener('pointermove',move);if(frame)cancelAnimationFrame(frame);};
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
