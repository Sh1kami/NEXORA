import { useEffect } from 'react';

/**
 * Progressive, one-shot motion. Content is visible without JS, keyboard focus
 * reveals a pending section, and no pointer-driven work runs on touch or for
 * reduced-motion users. Only the hovered surface gets CSS variables.
 */
export function useMotionDesign(){
  useEffect(()=>{
    const root=document.documentElement;
    const reduced=matchMedia('(prefers-reduced-motion: reduce)');
    const fine=matchMedia('(min-width: 900px) and (hover: hover) and (pointer: fine)');
    const revealNodes=Array.from(document.querySelectorAll<HTMLElement>('[data-reveal]'));
    const visited=new WeakSet<HTMLElement>();
    const links=Array.from(document.querySelectorAll<HTMLAnchorElement>('.site-header nav a[href^="#"]'))
      .map(link=>({link,section:document.getElementById(link.hash.slice(1))}))
      .filter((entry):entry is {link:HTMLAnchorElement;section:HTMLElement}=>!!entry.section);
    const header=document.querySelector<HTMLElement>('.site-header');
    const hero=document.querySelector<HTMLElement>('.hero');
    let observer:IntersectionObserver|null=null, scrollFrame=0, pointerFrame=0;
    let pointing:HTMLElement|null=null;
    let sample:{x:number;y:number;target:Element|null}|null=null;

    function reveal(node:HTMLElement){
      visited.add(node);
      node.dataset.revealState='visible';
      observer?.unobserve(node);
    }
    function revealFor(target:HTMLElement){
      if(target.hasAttribute('data-reveal'))reveal(target);
      target.querySelectorAll<HTMLElement>('[data-reveal]').forEach(reveal);
      let ancestor=target.parentElement;
      while(ancestor){
        if(ancestor.hasAttribute('data-reveal'))reveal(ancestor);
        ancestor=ancestor.parentElement;
      }
    }
    function clearPointer(){
      if(pointing){
        pointing.removeAttribute('data-pointing');
        pointing.style.removeProperty('--pointer-x');
        pointing.style.removeProperty('--pointer-y');
      }
      pointing=null;
      if(hero){
        hero.style.removeProperty('--hero-dx');
        hero.style.removeProperty('--hero-dy');
      }
      sample=null;
    }
    function configure(){
      observer?.disconnect();observer=null;
      const enabled=!reduced.matches&&'IntersectionObserver' in window;
      root.dataset.motion=enabled?'enhanced':'still';
      clearPointer();
      if(!enabled){revealNodes.forEach(reveal);return;}
      observer=new IntersectionObserver(entries=>{
        for(const entry of entries)if(entry.isIntersecting)reveal(entry.target as HTMLElement);
      },{threshold:0.12,rootMargin:'0px 0px -12px 0px'});
      for(const node of revealNodes){
        // Initial viewport, restored positions and earlier sections never flash.
        if(visited.has(node)||node.getBoundingClientRect().top<window.innerHeight+24)reveal(node);
        else{node.dataset.revealState='waiting';observer.observe(node);}
      }
    }
    function updateScroll(){
      scrollFrame=0;
      if(document.hidden)return;
      const total=Math.max(1,document.documentElement.scrollHeight-window.innerHeight);
      root.style.setProperty('--scroll-progress',String(Math.max(0,Math.min(1,window.scrollY/total))));
      if(header)header.dataset.scrolled=window.scrollY>8?'true':'false';
      const top=(header?.getBoundingClientRect().height??0)+Math.min(130,window.innerHeight*.2);
      let current:HTMLAnchorElement|undefined;
      for(const entry of links){
        if(entry.section.getBoundingClientRect().top<=top)current=entry.link;
      }
      for(const {link} of links){
        if(link===current)link.setAttribute('aria-current','location');
        else link.removeAttribute('aria-current');
      }
    }
    function scroll(){if(!scrollFrame)scrollFrame=requestAnimationFrame(updateScroll)}
    function updatePointer(){
      pointerFrame=0;
      if(!sample||!fine.matches||reduced.matches||document.hidden){clearPointer();return;}
      const {x,y,target}=sample;
      const next=target?.closest<HTMLElement>('[data-glow], .button:not(:disabled), .download-row, .menu-toggle')??null;
      if(next!==pointing){
        if(pointing)pointing.removeAttribute('data-pointing');
        pointing=next;
      }
      if(pointing){
        const rect=pointing.getBoundingClientRect();
        if(rect.width&&rect.height){
          pointing.style.setProperty('--pointer-x',Math.max(0,Math.min(100,(x-rect.left)/rect.width*100))+'%');
          pointing.style.setProperty('--pointer-y',Math.max(0,Math.min(100,(y-rect.top)/rect.height*100))+'%');
          pointing.dataset.pointing='true';
        }
      }
      if(hero&&target&&hero.contains(target)){
        hero.style.setProperty('--hero-dx',((x/window.innerWidth-.5)*46)+'px');
        hero.style.setProperty('--hero-dy',((y/window.innerHeight-.5)*26)+'px');
      }else if(hero){
        hero.style.removeProperty('--hero-dx');hero.style.removeProperty('--hero-dy');
      }
    }
    function pointer(event:PointerEvent){
      if(!fine.matches||reduced.matches||event.pointerType==='touch')return;
      sample={x:event.clientX,y:event.clientY,target:event.target instanceof Element?event.target:null};
      if(!pointerFrame)pointerFrame=requestAnimationFrame(updatePointer);
    }
    function pointerOut(event:PointerEvent){
      if(event.relatedTarget===null)clearPointer();
    }
    function focus(event:FocusEvent){
      if(event.target instanceof HTMLElement)revealFor(event.target);
    }
    function hash(){
      const id=window.location.hash.slice(1);
      if(id){const target=document.getElementById(id);if(target)revealFor(target);}
      scroll();
    }
    function visibility(){
      if(document.hidden)clearPointer();
      else scroll();
    }
    configure();hash();scroll();
    reduced.addEventListener('change',configure);
    fine.addEventListener('change',clearPointer);
    window.addEventListener('scroll',scroll,{passive:true});
    window.addEventListener('resize',scroll,{passive:true});
    window.addEventListener('hashchange',hash);
    document.addEventListener('pointermove',pointer,{passive:true});
    document.addEventListener('pointerout',pointerOut);
    document.addEventListener('focusin',focus);
    document.addEventListener('visibilitychange',visibility);
    return()=>{
      observer?.disconnect();
      cancelAnimationFrame(scrollFrame);cancelAnimationFrame(pointerFrame);
      clearPointer();
      delete root.dataset.motion;root.style.removeProperty('--scroll-progress');
      if(header)delete header.dataset.scrolled;
      revealNodes.forEach(node=>{delete node.dataset.revealState});
      links.forEach(({link})=>link.removeAttribute('aria-current'));
      reduced.removeEventListener('change',configure);
      fine.removeEventListener('change',clearPointer);
      window.removeEventListener('scroll',scroll);
      window.removeEventListener('resize',scroll);
      window.removeEventListener('hashchange',hash);
      document.removeEventListener('pointermove',pointer);
      document.removeEventListener('pointerout',pointerOut);
      document.removeEventListener('focusin',focus);
      document.removeEventListener('visibilitychange',visibility);
    };
  },[]);
}
