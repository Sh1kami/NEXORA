export type Preferences = Record<string, string | boolean | null>;

export function backdropStrength(options: Preferences) {
  return options.ui_glass_system_blur==='1'
    ? Number(options.ui_backdrop_strength ?? 45) : 0;
}

export const palettes = {
  violet: 'Графит и фиолетовый', ocean: 'Полночный океан',
  forest: 'Тёмный лес', ember: 'Медный закат',
  oled:'OLED · Чёрный', graphite:'Графитовый',
};

export function applyAppearance(options: Preferences) {
  const root = document.documentElement;
  const opacity = Number(options.ui_window_opacity ?? 100);
  const blur = Number(options.ui_glass_blur ?? 65);
  root.style.setProperty('--window-alpha', String((Number.isFinite(opacity) ? Math.max(0, Math.min(opacity, 100)) : 100) / 100));
  root.style.setProperty('--liquid-blur', `${Math.min(100, Math.max(0, Number.isFinite(blur) ? blur : 65)) * .18}px`);
  const theme=String(options.ui_theme??'violet');
  root.dataset.theme = Object.hasOwn(palettes,theme)?theme:'violet';
  root.dataset.background = String(options.ui_background ?? 'gradient');
  root.style.setProperty('--neon-color','var(--accent)');
  // Missing on older databases means enabled; retain saved neon subsettings
  // while disabling only their effective rendering when master FX is off.
  const fx=options.ui_fx_enabled!=='0'&&options.ui_fx_enabled!==false;
  root.dataset.fx=fx?'on':'off';
  root.dataset.neon=fx&&options.ui_neon==='1'?'on':'off';
  root.dataset.neonAnimation=fx&&options.ui_neon_animation==='1'?'on':'off';
}
