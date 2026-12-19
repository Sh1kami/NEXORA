import { localeTag, type Locale } from './i18n';
export type ChartMetric = 'capital' | 'income' | 'expense' | 'realized_trade' | 'profit';
export type ChartPeriod = 'today' | '7' | '14' | '30' | 'all' | 'custom';

export function chartDate(day:number, full=false, locale:Locale='ru') {
  return new Intl.DateTimeFormat(localeTag[locale],full?{dateStyle:'medium',timeZone:'UTC'}:{day:'numeric',month:'short',timeZone:'UTC'}).format(day*86_400_000);
}

export const utcToday = () => Math.floor(Date.now()/86_400_000);
export const parseChartDay = (day:string) => Math.floor(Date.parse(day+'T00:00:00Z')/86_400_000);
