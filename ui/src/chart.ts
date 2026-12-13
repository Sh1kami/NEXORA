export type ChartMetric = 'capital' | 'income' | 'expense' | 'realized_trade' | 'profit';
export type ChartPeriod = 'today' | '7' | '14' | '30' | 'all' | 'custom';

const short = new Intl.DateTimeFormat('ru-RU', { day:'numeric', month:'short', timeZone:'UTC' });
const exact = new Intl.DateTimeFormat('ru-RU', { dateStyle:'medium', timeZone:'UTC' });
export function chartDate(day:number, full=false) {
  return (full?exact:short).format(day*86_400_000);
}

export const utcToday = () => Math.floor(Date.now()/86_400_000);
export const parseChartDay = (day:string) => Math.floor(Date.parse(day+'T00:00:00Z')/86_400_000);
