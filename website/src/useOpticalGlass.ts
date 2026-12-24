import { useEffect } from 'react';

/** Lazy-load real edge refraction for one visible desktop pane. Else CSS glass. */
export function useOpticalGlass(){
  useEffect(()=>{
    if(!('IntersectionObserver' in window))return;
    const reduce=matchMedia('(prefers-reduced-motion: reduce)');
    const desktop=matchMedia('(min-width: 900px) and (pointer: fine)');
    const visible=new Set<HTMLElement>(),attached=new Set<HTMLElement>(),failed=new WeakSet<HTMLElement>();
    const nodes=Array.from(document.querySelectorAll<HTMLElement>('[data-optical]'));
    type Glass=typeof import('@millkivey/liquid-glass')['glass'];
    let glass:Glass|null=null,loading=false,unavailable=false,alive=true;
    function detach(element:HTMLElement){try{glass?.remove(element)}catch{/* CSS fallback */}finally{attached.delete(element)}}
    function render(){
      if(!alive)return;
      const enabled=!document.hidden&&!reduce.matches&&desktop.matches&&!unavailable;
      for(const element of attached){if(!enabled||!visible.has(element))detach(element)}
      if(!enabled||!visible.size)return;
      if(!glass){
        if(!loading){
          loading=true;
          import('@millkivey/liquid-glass').then(module=>{if(alive){glass=module.glass;render()}}).catch(()=>{unavailable=true}).finally(()=>{loading=false});
        }
        return;
      }
      for(const element of visible){
        if(attached.size>=1)break;
        if(attached.has(element)||failed.has(element))continue;
        try{
          // A restrained rim: keep identical refraction and frost, but spread a
          // softer light instead of a strong top/bottom specular line.
          glass(element,{tone:'dark',tint:'rgb(53 41 77 / .33)',bezel:16,depth:26,gap:10,ior:1.52,blur:5,light:15,shine:.20,glow:.035,shade:.08,rim:.85,back:.42,side:.18,profile:'round',canvas:false});
          attached.add(element);
        }catch{failed.add(element);detach(element)}
      }
    }
    const observer=new IntersectionObserver(entries=>{for(const entry of entries){if(entry.isIntersecting)visible.add(entry.target as HTMLElement);else visible.delete(entry.target as HTMLElement)}render()},{threshold:.2});
    nodes.forEach(node=>observer.observe(node));
    document.addEventListener('visibilitychange',render);reduce.addEventListener('change',render);desktop.addEventListener('change',render);
    return()=>{alive=false;observer.disconnect();document.removeEventListener('visibilitychange',render);reduce.removeEventListener('change',render);desktop.removeEventListener('change',render);for(const element of attached)detach(element)};
  },[]);
}
