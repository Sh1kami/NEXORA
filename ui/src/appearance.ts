export type Preferences = Record<string, string | boolean | null>;

export function backdropStrength(options: Preferences) {
  return options.ui_glass_system_blur==='1' && options.ui_experimental_glass!=='0'
    ? Number(options.ui_backdrop_strength ?? 40) : 0;
}

export const palettes = {
  violet: 'Графит и фиолетовый', ocean: 'Полночный океан',
  forest: 'Тёмный лес', ember: 'Медный закат',
  oled:'OLED · Чёрный', graphite:'Графитовый', custom:'Своя палитра',
};

export const customColors = {
  ui_custom_from:'#131722',ui_custom_to:'#25263a',ui_custom_surface:'#2e334a',ui_custom_accent:'#c8b7f4',ui_glow_color:'#bd9df5',
};
function color(options:Preferences,key:keyof typeof customColors){
  const value=String(options[key]??customColors[key]);
  return /^#[0-9a-f]{6}$/i.test(value)?value:customColors[key];
}
function rgb(value:string){
  return [1,3,5].map(offset=>parseInt(value.slice(offset,offset+2),16)).join(' ');
}

export function applyAppearance(options: Preferences) {
  const root = document.documentElement;
  const opacity = Number(options.ui_window_opacity ?? 73);
  const blur = Number(options.ui_glass_blur ?? 65);
  root.style.setProperty('--window-alpha', String((Number.isFinite(opacity) ? Math.max(0, Math.min(opacity, 100)) : 73) / 100));
  root.style.setProperty('--liquid-blur', `${Math.min(100, Math.max(0, Number.isFinite(blur) ? blur : 65)) * .18}px`);
  root.dataset.theme = String(options.ui_theme ?? 'violet');
  root.dataset.background = String(options.ui_background ?? 'gradient');
  root.style.setProperty('--custom-from',rgb(color(options,'ui_custom_from')));
  root.style.setProperty('--custom-to',rgb(color(options,'ui_custom_to')));
  root.style.setProperty('--custom-surface',rgb(color(options,'ui_custom_surface')));
  root.style.setProperty('--custom-accent',color(options,'ui_custom_accent'));
  root.style.setProperty('--neon-color',color(options,'ui_glow_color'));
  root.dataset.neon=options.ui_neon==='1'?'on':'off';
  root.dataset.neonAnimation=options.ui_neon_animation==='1'?'on':'off';
}
