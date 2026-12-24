<script lang="ts">
  import mark from '../../assets/brand/nexora-mark.svg';
  let { size=64 }: {size?:number}=$props();
</script>
<img class="nexora-brand-mark" src={mark} width={size} height={size} alt="" aria-hidden="true" draggable="false"/>
<style>
  .nexora-brand-mark{display:block;flex:none;object-fit:contain;filter:drop-shadow(0 0 6px var(--accent-glow, #a89aff32))}
</style>
