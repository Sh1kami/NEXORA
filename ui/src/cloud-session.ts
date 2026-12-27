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

export type CloudSessionReason =
  'google_reauth'|'google_unavailable'|'google_unconfirmed'|'cloud_network'|
  'cloud_busy'|'cloud_configuration'|'google_required'|'google_mismatch'|
  'profile_missing'|'google_already_linked'|'profile_key'|'cloud_unconfirmed';

const reasonLabels:Record<Locale,Record<CloudSessionReason,string>>={
  ru:{
    google_reauth:'Разрешение Google требует повторного входа.',
    google_unavailable:'Сервис проверки Google временно недоступен.',
    google_unconfirmed:'Google не подтвердил обновление разрешения.',
    cloud_network:'Нет связи с облаком NEXORA.',
    cloud_busy:'Облачный сервис занят. Повторите проверку позже.',
    cloud_configuration:'Облачный сервис или адрес не настроен.',
    google_required:'Облако не подтвердило личность Google.',
    google_mismatch:'Google-аккаунт не совпадает с привязанным профилем.',
    profile_missing:'Облачный профиль не найден по этому Google-аккаунту.',
    google_already_linked:'Google-аккаунт уже привязан к другому профилю.',
    profile_key:'Облако не приняло ключ профиля. Локальные записи сохранены.',
    cloud_unconfirmed:'Облачный ответ не подтвердил вход.'
  },
  uk:{
    google_reauth:'Дозвіл Google потребує повторного входу.',
    google_unavailable:'Служба перевірки Google тимчасово недоступна.',
    google_unconfirmed:'Google не підтвердив оновлення дозволу.',
    cloud_network:'Немає зв’язку з хмарою NEXORA.',
    cloud_busy:'Хмарна служба зайнята. Повторіть перевірку пізніше.',
    cloud_configuration:'Хмарна служба або адреса не налаштована.',
    google_required:'Хмара не підтвердила особу Google.',
    google_mismatch:'Обліковий запис Google не збігається з прив’язаним профілем.',
    profile_missing:'Хмарний профіль не знайдено для цього облікового запису Google.',
    google_already_linked:'Обліковий запис Google вже прив’язано до іншого профілю.',
    profile_key:'Хмара не прийняла ключ профілю. Локальні записи збережено.',
    cloud_unconfirmed:'Хмарна відповідь не підтвердила вхід.'
  },
  en:{
    google_reauth:'Google authorization requires sign-in again.',
    google_unavailable:'Google identity verification is temporarily unavailable.',
    google_unconfirmed:'Google did not confirm the authorization refresh.',
    cloud_network:'Could not connect to the NEXORA cloud.',
    cloud_busy:'The cloud service is busy. Try again later.',
    cloud_configuration:'The cloud service or endpoint is not configured.',
    google_required:'The cloud did not confirm the Google identity.',
    google_mismatch:'The Google account does not match the linked profile.',
    profile_missing:'No cloud profile was found for this Google account.',
    google_already_linked:'This Google account is linked to another profile.',
    profile_key:'The cloud did not accept the profile key. Local records are preserved.',
    cloud_unconfirmed:'The cloud response did not confirm sign-in.'
  },
  kk:{
    google_reauth:'Google рұқсаты қайта кіруді қажет етеді.',
    google_unavailable:'Google жеке басын тексеру қызметі уақытша қолжетімсіз.',
    google_unconfirmed:'Google рұқсаттың жаңартылғанын растаған жоқ.',
    cloud_network:'NEXORA бұлтымен байланыс жоқ.',
    cloud_busy:'Бұлттық қызмет бос емес. Кейін қайта тексеріңіз.',
    cloud_configuration:'Бұлттық қызмет немесе мекенжай бапталмаған.',
    google_required:'Бұлт Google жеке басын растамады.',
    google_mismatch:'Google есептік жазбасы байланыстырылған профильге сәйкес келмейді.',
    profile_missing:'Бұл Google есептік жазбасына арналған бұлттық профиль табылмады.',
    google_already_linked:'Google есептік жазбасы басқа профильге байланыстырылған.',
    profile_key:'Бұлт профиль кілтін қабылдамады. Жергілікті жазбалар сақталды.',
    cloud_unconfirmed:'Бұлт жауабы кіруді растамады.'
  }
};
export function parseSessionReason(value:unknown):CloudSessionReason|null {
  const reason=value&&typeof value==='object'?(value as {reason?:unknown}).reason:null;
  return typeof reason==='string'&&Object.prototype.hasOwnProperty.call(reasonLabels.en,reason)
    ? reason as CloudSessionReason : null;
}
export function sessionReasonLabel(locale:Locale,reason:CloudSessionReason){
  return (reasonLabels[locale]||reasonLabels.en)[reason];
}
export function parseRestoreSyncReason(value:unknown):CloudSessionReason|null {
  if(!value||typeof value!=='object')return null;
  const receipt=value as {restored?:unknown;syncReason?:unknown};
  return receipt.restored===true?parseSessionReason({reason:receipt.syncReason}):null;
}
export function restoreSyncLabel(locale:Locale,reason:CloudSessionReason){
  const prefix:Record<Locale,string>={
    ru:'Профиль восстановлен. Начальная синхронизация не завершена.',
    uk:'Профіль відновлено. Початкову синхронізацію не завершено.',
    en:'Profile restored. Initial cloud sync did not finish.',
    kk:'Профиль қалпына келтірілді. Бастапқы синхрондау аяқталмады.'
  };
  return (prefix[locale]||prefix.en)+' '+sessionReasonLabel(locale,reason);
}
