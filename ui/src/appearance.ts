export type Preferences = Record<string, string | boolean | null>;

export const palettes = {
  violet: 'Графит и фиолетовый', ocean: 'Полночный океан',
  forest: 'Тёмный лес', ember: 'Медный закат',
};

export function applyAppearance(options: Preferences) {
  const root = document.documentElement;
  const opacity = Number(options.ui_window_opacity ?? 73);
  root.style.setProperty('--window-alpha', String((Number.isFinite(opacity) ? Math.max(55, Math.min(opacity, 100)) : 73) / 100));
  root.dataset.theme = String(options.ui_theme ?? 'violet');
  root.dataset.background = String(options.ui_background ?? 'gradient');
}
