import type { Locale } from './i18n';
export type StaticStatus={server:string;id:string|null;state:'unconfirmed'|'pending'|'locked'|'conflict';legacy:string|null;legacy_ambiguous:boolean};
export function normalizeStatic(value:string):string|null{
  const trimmed=value.trim();if(!/^[0-9]{1,12}$/.test(trimmed))return null;
  const normalized=trimmed.replace(/^0+/,'');return normalized||null;
}
const copy={
  static:['Игровой статик','Ігровий статик','Game Static ID','Ойынның статик ID-і'],
  review:['Перепроверьте статик','Перевірте статик ще раз','Review your Static ID','Статикті қайта тексеріңіз'],
  hint:['Статик будет виден рядом с ником. После подтверждения смена только через поддержку.','Статик буде видно біля ніку. Після підтвердження зміна лише через підтримку.','Your Static ID appears next to your nickname. After confirmation, changes require support.','Статик лақап атыңыздың жанында көрінеді. Растағаннан кейін тек қолдау арқылы өзгертіледі.'],
  invalid:['Укажите 1–12 цифр, не ноль.','Вкажіть 1–12 цифр, не нуль.','Enter 1–12 digits, not zero.','Нөлден басқа 1–12 цифр енгізіңіз.'],
  locked:['Статик зафиксирован в NEXORA. Для изменения обратитесь в поддержку.','Статик зафіксовано в NEXORA. Для зміни зверніться в підтримку.','Static ID is locked in NEXORA. Contact support to change it.','Статик NEXORA-да бекітілген. Өзгерту үшін қолдауға жүгініңіз.'],
  pending:['Подтверждён на устройстве. Облачная фиксация ещё не подтверждена.','Підтверджено на пристрої. Хмарна фіксація ще не підтверджена.','Confirmed on this device; cloud lock is pending.','Құрылғыда расталды. Бұлтта бекіту әлі расталмады.'],
  verification:['Это самостоятельно указанный игровой ID, а не проверка игрового аккаунта.','Це самостійно вказаний ігровий ID, а не перевірка акаунта гри.','This is self-declared, not independently verified by the game.','Бұл өзіңіз көрсеткен ID, ойын аккаунтының тәуелсіз тексеруі емес.'],
  previous:['Ранее опубликованный статик','Раніше опублікований статик','Previously published Static ID','Бұрын жарияланған статик'],
  conflict:['Облако не приняло статик. Перепроверьте значение; данные сохранены.','Хмара не прийняла статик. Перевірте значення; дані збережено.','Cloud did not accept this ID. Review it; your data is safe.','Бұлт ID-ді қабылдамады. Қайта тексеріңіз; деректер сақталған.'],
  ambiguous:['Найдены противоречащие старые значения. Обратитесь в поддержку; данные не изменены.','Знайдено суперечливі старі значення. Зверніться в підтримку; дані не змінено.','Conflicting legacy IDs found. Contact support; nothing was changed.','Ескі ID мәндері қайшы. Қолдауға жүгініңіз; деректер өзгерген жоқ.'],
  confirmIdentity:['Подтвердить статик','Підтвердити статик','Confirm Static ID','Статикті растау'],
  selectServer:['Подтвердить сервер и статик','Підтвердити сервер і статик','Confirm server and Static ID','Сервер мен статикті растау'],
  checkProfile:['Подтвердите игровой статик в профиле','Підтвердьте ігровий статик у профілі','Confirm your game Static ID in your profile','Профильде ойын статигін растаңыз'],
  signIn:['Войти через Google','Увійти через Google','Sign in with Google','Google арқылы кіру'],
  signInHint:['Войдите через Google, чтобы создать или открыть свой профиль NEXORA.','Увійдіть через Google, щоб створити або відкрити профіль NEXORA.','Sign in with Google to create or access your NEXORA profile.','NEXORA профилін жасау немесе ашу үшін Google арқылы кіріңіз.'],
  googleLinked:['Google подключён на этом устройстве','Google підключено на цьому пристрої','Google connected on this device','Google осы құрылғыда қосылған'],
  googleRetry:['Войти повторно','Увійти повторно','Sign in again','Қайта кіру'],
  existing:['Найден существующий профиль NEXORA','Знайдено наявний профіль NEXORA','Existing NEXORA profile found','Бар NEXORA профилі табылды'],
  recoverHint:['Восстановите профиль на этом компьютере. Если нет сохранённой копии ключа, восстановление через Google может обновить ключ и потребовать повторный вход на других устройствах. Обычный вход этого не делает.','Відновіть профіль на цьому комп’ютері. Якщо немає копії ключа, відновлення через Google може оновити ключ і вимагати повторний вхід на інших пристроях. Звичайний вхід цього не робить.','Restore the profile on this device. If no saved credential copy exists, Google recovery may rotate the profile key and require sign-in on other devices. Ordinary sign-in does not do this.','Профильді осы құрылғыда қалпына келтіріңіз. Кілт көшірмесі болмаса, Google қалпына келтіруі кілтті жаңартып, басқа құрылғыларда қайта кіруді талап етуі мүмкін. Қалыпты кіру мұны істемейді.'],
  create:['Создать профиль','Створити профіль','Create profile','Профиль жасау'],
  unknown:['Google подключён, но наличие профиля не удалось проверить. Выберите действие, только если знаете, есть ли у вас профиль.','Google підключено, але наявність профілю не вдалося перевірити. Оберіть дію, лише якщо знаєте, чи маєте профіль.','Google connected, but profile discovery is unavailable. Choose only if you know whether you have a profile.','Google қосылды, бірақ профильді тексеру мүмкін болмады. Профиліңіз бар-жоғын білсеңіз ғана таңдаңыз.'],
  localCreate:['Продолжить без Google','Продовжити без Google','Continue without Google','Google-сыз жалғастыру'],
} as const;
export type StaticText=keyof typeof copy;
export function identityText(locale:Locale,key:StaticText){return copy[key][locale==='uk'?1:locale==='en'?2:locale==='kk'?3:0];}
