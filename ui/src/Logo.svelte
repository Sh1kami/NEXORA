<script lang="ts">
  import mark from '../../assets/brand/nexora-mark.svg';
  let { size=64, animate=false }: {size?:number,animate?:boolean}=$props();
</script>
<img class="nexora-brand-mark" class:brand-intro={animate} src={mark} width={size} height={size} alt="" aria-hidden="true" draggable="false"/>
<style>
  .nexora-brand-mark{display:block;flex:none;object-fit:contain;filter:drop-shadow(0 0 6px var(--accent-glow, #a89aff32))}
  .brand-intro{animation:brand-intro 420ms cubic-bezier(.2,.8,.2,1) both}
  @keyframes brand-intro{from{opacity:.72;transform:scale(.92)}65%{opacity:1;transform:scale(1.035)}to{opacity:1;transform:scale(1)}}
  @media(prefers-reduced-motion:reduce){.brand-intro{animation:none}}
  :global(.reduce-motion) .brand-intro{animation:none}
</style>
