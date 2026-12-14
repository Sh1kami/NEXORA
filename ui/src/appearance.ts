export type Preferences = Record<string, string | boolean | null>;

export function backdropStrength(options: Preferences) {
  return options.ui_glass_system_blur==='1' && options.ui_experimental_glass!=='0'
    ? Number(options.ui_backdrop_strength ?? 40) : 0;
}

export const palettes = {
  violet: 'Графит и фиолетовый', ocean: 'Полночный океан',
  forest: 'Тёмный лес', ember: 'Медный закат',
};

export function applyAppearance(options: Preferences) {
  const root = document.documentElement;
  const opacity = Number(options.ui_window_opacity ?? 73);
  const blur = Number(options.ui_glass_blur ?? 65);
  root.style.setProperty('--window-alpha', String((Number.isFinite(opacity) ? Math.max(0, Math.min(opacity, 100)) : 73) / 100));
  root.style.setProperty('--liquid-blur', `${Math.min(100, Math.max(0, Number.isFinite(blur) ? blur : 65)) * .18}px`);
  root.dataset.theme = String(options.ui_theme ?? 'violet');
  root.dataset.background = String(options.ui_background ?? 'gradient');
}
