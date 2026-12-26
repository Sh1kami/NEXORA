import type {Locale} from './i18n';
export type CloudSession='local'|'checking'|'online'|'offline'|'signin'|'unconfirmed';
export const parseSession=(value:unknown):CloudSession=>{
  if(!value||typeof value!=='object')return 'unconfirmed';
  const state=(value as {state?:unknown}).state;
  return state==='local'||state==='online'||state==='offline'||state==='signin'||state==='unconfirmed'?state:'unconfirmed';
};
const labels:Record<string,Record<CloudSession,string>>={
  ru:{local:'Локально',checking:'Проверяем вход…',online:'Облако',offline:'Офлайн · нет связи',signin:'Офлайн · войдите снова',unconfirmed:'Офлайн · вход не подтверждён'},
  uk:{local:'Локально',checking:'Перевіряємо вхід…',online:'Хмара',offline:'Офлайн · немає зв’язку',signin:'Офлайн · увійдіть знову',unconfirmed:'Офлайн · вхід не підтверджено'},
  en:{local:'Local',checking:'Checking sign-in…',online:'Cloud',offline:'Offline · no connection',signin:'Offline · sign in again',unconfirmed:'Offline · sign-in unconfirmed'},
  kk:{local:'Жергілікті',checking:'Кіру тексерілуде…',online:'Бұлт',offline:'Офлайн · байланыс жоқ',signin:'Офлайн · қайта кіріңіз',unconfirmed:'Офлайн · кіру расталмаған'}
};
export function sessionLabel(locale:Locale,state:CloudSession){return (labels[locale]||labels.en)[state];}
