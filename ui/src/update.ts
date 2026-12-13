import { invoke } from '@tauri-apps/api/core';

export type UpdateResult={
  status:string; current_version?:string; latest_version?:string; release_date?:string;
  release_notes?:string; download_size?:number; checked_at?:number; message?:string;
  version?:string; notes?:string;
};
export const update=(name:string,version?:string)=>invoke<UpdateResult>('update_command',{name,version});
export const messages:Record<string,string>={
  up_to_date:'Установлена последняя версия.',offline:'Нет связи с GitHub.',
  rate_limited:'GitHub временно ограничил проверки.',incompatible:'Релиз несовместим с этой установкой.',
  invalid_signature:'Подпись релиза не подтверждена.',success:'Обновление установлено.',
  update_available:'Доступна новая версия.',cancelled:'Обновление отменено.',error:'Не удалось выполнить обновление.',
  busy:'Установка используется другим процессом.',rolled_back:'Предыдущая версия восстановлена.',
};
