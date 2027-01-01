import { localeTag, type Locale } from './i18n';
export type ChartMetric = 'capital' | 'income' | 'expense' | 'realized_trade' | 'profit';
export type ChartPeriod = 'today' | '7' | '14' | '30' | 'all' | 'custom';

export function chartDate(day:number, full=false, locale:Locale='ru') {
  return new Intl.DateTimeFormat(localeTag[locale],full?{dateStyle:'medium',timeZone:'UTC'}:{day:'numeric',month:'short',timeZone:'UTC'}).format(day*86_400_000);
}

// Four evenly spaced integer-dollar ticks, calculated without rounding amounts.
export function chartBounds(values:readonly bigint[], metric:ChartMetric) {
  if (!values.length) return { min:0n, max:3n };
  const first=metric==='capital'?values[0]:0n;
  let min=first, max=first;
  for(const value of values){
    if(value<min)min=value;
    if(value>max)max=value;
  }
  const spread=max-min;
  const buffer=spread>0n?spread/10n+1n:1n;
  if(metric==='capital' || min<0n)min-=buffer;
  max+=buffer;
  const span=max-min;
  max+=span<3n?3n-span:(3n-span%3n)%3n;
  return {min,max};
}

export function chartTicks(bounds:{min:bigint;max:bigint}) {
  const step=(bounds.max-bounds.min)/3n;
  return [bounds.max,bounds.max-step,bounds.max-2n*step,bounds.min];
}

// Compact notation is convenient only when no neighboring labels collapse.
// Fall back to complete, localized integer amounts; BigInt precision is retained.
export function chartAxisLabels(ticks:readonly bigint[], locale:Locale) {
  const format=(formatter:Intl.NumberFormat,value:bigint)=>(value<0n?'−$':'$')+formatter.format(value<0n?-value:value);
  const compact=new Intl.NumberFormat(localeTag[locale],{notation:'compact',maximumFractionDigits:1});
  const compactLabels=ticks.map(value=>format(compact,value));
  if(new Set(compactLabels).size===ticks.length)return compactLabels;
  const full=new Intl.NumberFormat(localeTag[locale],{maximumFractionDigits:0});
  return ticks.map(value=>format(full,value));
}

export const utcToday = () => Math.floor(Date.now()/86_400_000);
export const parseChartDay = (day:string) => Math.floor(Date.parse(day+'T00:00:00Z')/86_400_000);
