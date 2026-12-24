export type Preferences = Record<string, string | boolean | null>;

export const DEFAULT_MAIN_WINDOW_OPACITY=70;
const mainWindow=()=>typeof document!=='undefined'&&document.documentElement.classList.contains('main-window');

export function windowOpacity(options:Preferences,main=mainWindow()){
  const fallback=main?DEFAULT_MAIN_WINDOW_OPACITY:100;
  const value=options.ui_window_opacity;
  const opacity=value===null||value===undefined||value===''?fallback:Number(value);
  return Number.isFinite(opacity)?Math.max(0,Math.min(opacity,100)):fallback;
}
export function systemBackdropEnabled(options:Preferences,_main=mainWindow()){
  // Clear real desktop glass is the safe default; system blur is opt-in
  // because unsupported Windows host brushes can turn opaque.
  return options.ui_glass_system_blur==='1'||options.ui_glass_system_blur===true;
}
export function backdropStrength(options: Preferences,main=mainWindow()) {
  // An explicitly opaque main background cannot show a native blur.
  if(!systemBackdropEnabled(options,main)||(main&&windowOpacity(options,true)>=100))return 0;
  const value=options.ui_backdrop_strength;
  const strength=value===null||value===undefined||value===''?45:Number(value);
  return Number.isFinite(strength)?Math.max(0,Math.min(strength,100)):45;
}

// Login/recovery is a different surface from an authenticated workspace.
// Fresh startup may request native blur transiently, but never save it or
// override a user's explicit system-blur off (or fully opaque background).
export function startupBackdropStrength(options:Preferences){
  if(windowOpacity(options,true)>=100)return 0;
  const value=options.ui_glass_system_blur;
  return value===undefined||value===null||value===''?40:backdropStrength(options,true);
}

export const palettes = {
  violet: 'Графит и фиолетовый', ocean: 'Полночный океан',
  forest: 'Тёмный лес', ember: 'Медный закат',
  oled:'OLED · Чёрный', graphite:'Графитовый',
};

export function applyAppearance(options: Preferences) {
  const root = document.documentElement;
  const opacity = windowOpacity(options);
  const blur = Number(options.ui_glass_blur ?? 65);
  root.style.setProperty('--window-alpha', String(opacity / 100));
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
