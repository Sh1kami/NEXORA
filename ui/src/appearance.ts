export type Preferences = Record<string, string | boolean | null>;

export const DEFAULT_MAIN_WINDOW_OPACITY=85;
export const DEFAULT_MAIN_BACKDROP_STRENGTH=15;
const mainWindow=()=>typeof document!=='undefined'&&document.documentElement.classList.contains('main-window');

export function windowOpacity(options:Preferences,main=mainWindow()){
  const fallback=main?DEFAULT_MAIN_WINDOW_OPACITY:100;
  const value=options.ui_window_opacity;
  const opacity=value===null||value===undefined||value===''?fallback:Number(value);
  return Number.isFinite(opacity)?Math.max(0,Math.min(opacity,100)):fallback;
}
export function systemBackdropEnabled(options:Preferences,main=mainWindow()){
  // Main window defaults to gentle real Windows blur. Preserve explicitly
  // stored opt-outs, and do not enable blur by default in auxiliary windows.
  const value=options.ui_glass_system_blur;
  if(value===undefined||value===null||value==='')return main;
  return value==='1'||value===true;
}
export function preferredBackdropStrength(options:Preferences,main=mainWindow()){
  const fallback=main?DEFAULT_MAIN_BACKDROP_STRENGTH:45;
  const value=options.ui_backdrop_strength;
  const strength=value===null||value===undefined||value===''?fallback:Number(value);
  return Number.isFinite(strength)?Math.max(0,Math.min(strength,100)):fallback;
}
export function backdropStrength(options: Preferences,main=mainWindow()) {
  // An explicitly opaque main background cannot show a native blur.
  if(!systemBackdropEnabled(options,main)||(main&&windowOpacity(options,true)>=100))return 0;
  return preferredBackdropStrength(options,main);
}

// Keep the same gentle native preference on login/recovery and workspace,
// while startup's stronger minimum tint keeps the unauthenticated UI legible.
export function startupBackdropStrength(options:Preferences){
  return backdropStrength(options,true);
}

export const palettes = {
  violet: 'Графит и фиолетовый', ocean: 'Полночный океан',
  forest: 'Тёмный лес', ember: 'Медный закат',
  'rose-sunset': 'Розовый закат',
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
