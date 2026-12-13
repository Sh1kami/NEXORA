<script lang="ts">
  import { money, type Day } from './api';
  let {days,metric}: {days:Day[];metric:'capital'|'income'|'expense'|'realized_trade'}=$props();
  let values=$derived(days.map(day=>Number(day[metric])));
  let range=$derived([Math.min(...values,0),Math.max(...values,1)]);
  let points=$derived(values.map((value,i)=>[12+i*776/Math.max(1,values.length-1),155-140*(value-range[0])/Math.max(1,range[1]-range[0])]));
  let line=$derived(points.map(([x,y])=>x+','+y).join(' '));
</script>
{#if values.length}
  <svg class="chart" viewBox="0 0 800 168" preserveAspectRatio="none" role="img" aria-label={'График · последнее значение '+money(days.at(-1)?.[metric])}>
    <defs><linearGradient id={'chart-'+metric} x1="0" y1="0" x2="0" y2="1"><stop stop-color="#9980ef" stop-opacity=".32"/><stop offset="1" stop-color="#9980ef" stop-opacity="0"/></linearGradient></defs>
    {#each [16,62,109,155] as y}<line x1="12" x2="788" y1={y} y2={y} stroke="#ffffff18"/>{/each}
    <polygon points={'12,155 '+line+' 788,155'} fill={'url(#chart-'+metric+')'}/>
    <polyline points={line} fill="none" stroke="#c9bffc" stroke-width="2.5" stroke-linejoin="round" vector-effect="non-scaling-stroke"/>
  </svg>
{/if}
