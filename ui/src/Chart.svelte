<script lang="ts">
  import { amount, money, net, type Day } from './api';
  import { chartAxisLabels, chartBounds, chartDate, chartTicks, type ChartMetric } from './chart';
  import type { Locale } from './i18n';
  import { uiText } from './ui-text';

  let { days, metric, locale='ru', interactive = false }: { days:Day[]; metric:ChartMetric; locale?:Locale; interactive?:boolean } = $props();
  const t=(text:string)=>uiText(locale,text);
  const gradient = $props.id();
  const width=800, height=168, left=10, right=790, top=9, bottom=158;
  let focus=$state<number|null>(null);
  let values=$derived(days.map(day=>metric==='profit'?net(day):amount(day[metric])));
  let bounds=$derived(chartBounds(values,metric));
  function x(index:number){
    return values.length===1?width/2:left+index*(right-left)/Math.max(1,values.length-1);
  }
  function y(value:bigint){
    return bottom-(bottom-top)*Number((value-bounds.min)*100000n/(bounds.max-bounds.min))/100000;
  }
  let points=$derived.by(()=>{
    const stride=Math.max(1,Math.ceil(values.length/380));
    const indexes=new Set([0,values.length-1]);
    for(let start=0;start<values.length;start+=stride){
      let lo=start,hi=start;
      for(let i=start+1;i<Math.min(values.length,start+stride);i++){
        if(values[i]<values[lo])lo=i;
        if(values[i]>values[hi])hi=i;
      }
      indexes.add(lo);indexes.add(hi);
    }
    return values.length?[...indexes].sort((a,b)=>a-b).map(i=>({x:x(i),y:y(values[i])})):[];
  });
  let line=$derived(points.map((point,i)=>{
    if(i===0)return `M${point.x},${point.y}`;
    const preceding=points[i-1], mid=(preceding.x+point.x)/2;
    return `C${mid},${preceding.y} ${mid},${point.y} ${point.x},${point.y}`;
  }).join(' '));
  let baseline=$derived(y(bounds.min>0n?bounds.min:bounds.max<0n?bounds.max:0n));
  let labels=$derived(chartAxisLabels(chartTicks(bounds),locale));
  let active=$derived(focus===null?null:Math.min(focus,values.length-1));
  let current=$derived(active===null?values.at(-1):values[active]);
  let anchors=$derived([...new Set([0,Math.round((days.length-1)/2),days.length-1])]);
    function pointer(event:PointerEvent){
    if(!interactive||!values.length)return;
    const bounds=event.currentTarget instanceof HTMLElement?event.currentTarget.getBoundingClientRect():null;
    if(!bounds||bounds.width===0)return;
    const fraction=((event.clientX-bounds.left)/bounds.width*width-left)/(right-left);
    focus=Math.max(0,Math.min(values.length-1,Math.round(fraction*(values.length-1))));
  }
  function keyboard(event:KeyboardEvent){
    if(!['ArrowLeft','ArrowRight','Home','End'].includes(event.key))return;
    event.preventDefault();
    const current=active??values.length-1;
    if(event.key==='Home')focus=0;
    else if(event.key==='End')focus=values.length-1;
    else focus=Math.max(0,Math.min(values.length-1,current+(event.key==='ArrowRight'?1:-1)));
  }
  $effect(()=>{if(metric&&days)focus=null});
</script>

{#if interactive&&values.length===1}
  <div class="chart-single" role="status">
    <span class="muted">{chartDate(days[0].unix_day,true,locale)}</span>
    <strong>{money(values[0])}</strong>
    <p class="muted">{t("Для динамики нужна ещё одна запись.")}</p>
  </div>
{:else if values.length}
  <div class="chart-layout" class:chart-interactive={interactive}>
    {#if interactive}
      <div class="chart-axis" aria-hidden="true">{#each labels as label}<span>{label}</span>{/each}</div>
    {/if}
    <div class="chart-plot" role="group" aria-label={t("Область графика")} onpointermove={pointer} onpointerdown={pointer} onpointerleave={()=>focus=null}>
      <svg class="chart" viewBox="0 0 {width} {height}" preserveAspectRatio="none" role="img" aria-label={t('График · последнее значение')+' '+money(values.at(-1))}>
        <defs>
          <linearGradient id={gradient} x1="0" x2="0" y1="0" y2="1">
            <stop stop-color="#a88af6" stop-opacity=".34"/><stop offset="1" stop-color="#8d6ee6" stop-opacity=".04"/>
          </linearGradient>
        </defs>
        {#each [top,top+(bottom-top)/3,bottom-(bottom-top)/3,bottom] as level}
          <line x1={left} x2={right} y1={level} y2={level} class="chart-gridline"/>
        {/each}
        {#if bounds.min<0n && bounds.max>0n}<line x1={left} x2={right} y1={baseline} y2={baseline} class="chart-zero"/>{/if}
        {#key days.length+'-'+days[0].unix_day+'-'+metric}
          <g class="chart-series">
            {#if points.length>1}<path d={`${line} L${right},${baseline} ${left},${baseline} Z`} fill={'url(#'+gradient+')'}/>{/if}
            <path d={line} fill="none" stroke="var(--accent)" stroke-width="2" vector-effect="non-scaling-stroke"/>
            {#if points.length===1}<circle cx={points[0].x} cy={points[0].y} r="4" fill="var(--accent)"/>{/if}
          </g>
        {/key}
        {#if interactive&&active!==null&&current!==undefined}
          <line x1={x(active)} x2={x(active)} y1={top} y2={bottom} class="chart-cursor" vector-effect="non-scaling-stroke"/>
        {/if}
      </svg>
      {#if interactive&&active!==null&&current!==undefined}
        <span class="chart-point" style:left={x(active)/width*100+'%'} style:top={y(current)/height*100+'%'}></span>
        <div class="chart-tooltip glass" class:near-right={active>=(values.length-1)*.65}
          style:left={x(active)/width*100+'%'} aria-hidden="true">
          <span>{chartDate(days[active].unix_day, true, locale)}</span><strong>{money(current)}</strong>
        </div>
      {/if}
      {#if interactive}
        <button type="button" class="chart-keyboard" aria-label={t("Изучить значения графика стрелками")}
          onfocus={()=>focus=values.length-1} onblur={()=>focus=null} onkeydown={keyboard}
          onclick={()=>focus=active??values.length-1}>
          {chartDate(days[active??values.length-1].unix_day,true,locale)} · {money(current)}
        </button>
      {/if}
    </div>
    {#if interactive}
      <div class="chart-timeline" aria-hidden="true">
        {#each anchors as index (index)}<span>{chartDate(days[index].unix_day,false,locale)}</span>{/each}
      </div>
    {/if}
  </div>
{:else}
  <p class="chart-empty muted">{t("За этот период ещё нет данных.")}</p>
{/if}

<style>
  .chart-single{display:grid;justify-items:center;align-content:center;gap:6px;min-height:clamp(135px,20vh,220px);text-align:center}
  .chart-single strong{font-size:clamp(1.5rem,3vw,2.1rem);font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
  .chart-single p{margin:0;overflow-wrap:anywhere}
  .chart-axis span{font-variant-numeric:tabular-nums}
</style>
