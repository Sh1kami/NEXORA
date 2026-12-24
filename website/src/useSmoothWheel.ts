import { useEffect } from 'react';

/**
 * Ease only the desktop document's vertical wheel input. Keep the real native
 * scroll position (not a transformed wrapper), so sticky headers, browser
 * anchors, keyboard navigation, modals, focus and accessibility keep working.
 * No animation library or frame loop while idle.
 */
export function useSmoothWheel(){
  useEffect(()=>{
    const fine=matchMedia('(hover: hover) and (pointer: fine)');
    const reduced=matchMedia('(prefers-reduced-motion: reduce)');
    let listening=false, frame=0, lastTime=0;
    let position=window.scrollY, target=position, written=position;
    const clamp=(value:number)=>Math.max(0,Math.min(value,Math.max(0,(document.scrollingElement?.scrollHeight??document.documentElement.scrollHeight)-document.documentElement.clientHeight)));

    function cancel(){
      if(frame)cancelAnimationFrame(frame);
      frame=0;lastTime=0;
      position=target=written=window.scrollY;
    }
    function nativeTarget(event:WheelEvent){
      // Leave forms, editable text, explicit opt-outs and modal surfaces alone.
      if(document.querySelector('dialog[open], [aria-modal="true"]'))return true;
      for(const node of event.composedPath()){
        if(!(node instanceof Element))continue;
        if(node.matches('input, textarea, select, [role="slider"], [role="spinbutton"], [role="listbox"], [data-native-scroll]') ||
            (node instanceof HTMLElement && node.isContentEditable))return true;
        // A nested scrolling region owns its own wheel (even at its edges).
        if(node===document.documentElement||node===document.body)break;
        if(node.scrollHeight>node.clientHeight+1 && /^(auto|scroll|overlay)$/.test(getComputedStyle(node).overflowY))return true;
      }
      return false;
    }
    function tick(now:number){
      if(document.hidden||reduced.matches||!fine.matches){cancel();return;}
      const dt=Math.max(1,lastTime?now-lastTime:16.7);
      lastTime=now;
      target=clamp(target);
      // Frame-rate independent, monotonic damping. Short gestures gently settle;
      // large scroll bursts accelerate toward the target instead of accumulating lag.
      const gap=target-position;
      const tau=95-Math.min(40,Math.abs(gap)/Math.max(1,window.innerHeight)*28);
      const next=position+gap*(-Math.expm1(-dt/tau));
      const done=Math.abs(gap)<.65;
      position=done?target:clamp(next);
      // Explicit instant updates prevent cumulative native CSS smooth animations.
      // The CSS behavior remains smooth for ordinary anchor links and navigation.
      window.scrollTo({top:position,behavior:'instant'});
      written=window.scrollY;
      frame=done?0:requestAnimationFrame(tick);
      if(done){lastTime=0;position=target=written;}
    }
    function wheel(event:WheelEvent){
      // Read deltaMode first; line/page-mode and pixel-mode input differ.
      const mode=event.deltaMode;
      const delta=event.deltaY;
      if(event.defaultPrevented||!event.cancelable||event.ctrlKey||event.metaKey||event.altKey||event.shiftKey||
          !Number.isFinite(delta)||!delta||Math.abs(event.deltaX)>=Math.abs(delta)||nativeTarget(event)){
        cancel();return;
      }
      const multiplier=mode===1?(parseFloat(getComputedStyle(document.documentElement).lineHeight)||16):mode===2?window.innerHeight:1;
      const movement=delta*multiplier;
      if(!Number.isFinite(movement)){cancel();return;}
      const actual=window.scrollY;
      if(frame&&Math.abs(actual-written)>2)cancel();
      if(!frame){position=target=written=actual;}
      // Reversing direction responds immediately rather than finishing the old fling.
      if((target-position)*movement<0)target=position=actual;
      const nextTarget=clamp(target+movement);
      if(nextTarget===target){
        if(!frame||Math.abs(target-position)<.65){cancel();return;}
        // At the far edge, finish a queued scroll instead of jumping there natively.
        event.preventDefault();return;
      }
      event.preventDefault();
      if(!frame){
        // Interrupt a browser anchor animation at the current real position.
        window.scrollTo({top:actual,behavior:'instant'});
        written=window.scrollY;
        lastTime=performance.now();
      }
      target=nextTarget;
      if(!frame)frame=requestAnimationFrame(tick);
    }
    function nativeScroll(){
      if(frame&&Math.abs(window.scrollY-written)>2)cancel();
    }
    function configure(){
      const enabled=fine.matches&&!reduced.matches;
      if(enabled===listening)return;
      cancel();listening=enabled;
      if(enabled)window.addEventListener('wheel',wheel,{passive:false});
      else window.removeEventListener('wheel',wheel);
    }
    const inputEvents=['pointerdown','touchstart','keydown','focusin','click'] as const;
    inputEvents.forEach(type=>document.addEventListener(type,cancel,{capture:true,passive:true}));
    const navigationEvents=['hashchange','popstate','pagehide','blur','resize'] as const;
    navigationEvents.forEach(type=>window.addEventListener(type,cancel,{passive:true}));
    window.addEventListener('scroll',nativeScroll,{passive:true});
    document.addEventListener('visibilitychange',cancel);
    fine.addEventListener('change',configure);
    reduced.addEventListener('change',configure);
    configure();
    return()=>{
      cancel();
      window.removeEventListener('wheel',wheel);
      inputEvents.forEach(type=>document.removeEventListener(type,cancel,true));
      navigationEvents.forEach(type=>window.removeEventListener(type,cancel));
      window.removeEventListener('scroll',nativeScroll);
      document.removeEventListener('visibilitychange',cancel);
      fine.removeEventListener('change',configure);
      reduced.removeEventListener('change',configure);
    };
  },[]);
}
