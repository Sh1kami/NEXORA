// Cosmetic metadata from the authenticated directory projection only.
// Presets are visual-only; never use them to grant permissions or ranks.
export const SUPPORT_RANKS = ['supporter', 'silver', 'gold', 'diamond', 'legendary'] as const;
export type SupportRank = typeof SUPPORT_RANKS[number];
export const IDENTITY_GRADIENTS = ['none','aurora','violet','ember','ocean','mint'] as const;
export const IDENTITY_GLOWS = ['none','soft','bright'] as const;
export const IDENTITY_SHIMMERS = ['none','subtle'] as const;
export const IDENTITY_FONTS = ['default','inter','noto','display'] as const;
export type IdentityStyle = {
  gradient:typeof IDENTITY_GRADIENTS[number];
  glow:typeof IDENTITY_GLOWS[number];
  shimmer:typeof IDENTITY_SHIMMERS[number];
  font:typeof IDENTITY_FONTS[number];
};
export type PlayerCosmetics = { owner?: boolean; supporter?: string | null; style?: IdentityStyle | null };
export type IdentityStyleState = { entitled:boolean; style:IdentityStyle|null };
const allowed={
  gradient:IDENTITY_GRADIENTS,glow:IDENTITY_GLOWS,shimmer:IDENTITY_SHIMMERS,font:IDENTITY_FONTS,
} as const;
const keys=Object.keys(allowed) as (keyof IdentityStyle)[];
export function knownSupportRank(value: unknown): SupportRank | null {
  return typeof value === 'string' && (SUPPORT_RANKS as readonly string[]).includes(value) ? value as SupportRank : null;
}
export function defaultIdentityStyle():IdentityStyle {
  return {gradient:'none',glow:'none',shimmer:'none',font:'default'};
}
/** Exact four-key schema. Unknown CSS, URLs, extra properties and invalid
 * enums invalidate the entire style; a stale/malformed client gets plain text. */
export function parseIdentityStyle(value:unknown):IdentityStyle|null {
  if(!value||typeof value!=='object'||Array.isArray(value))return null;
  const candidate=value as Record<string,unknown>;
  if(Object.keys(candidate).length!==keys.length||!keys.every(key=>Object.hasOwn(candidate,key)&&
    typeof candidate[key]==='string'&&(allowed[key] as readonly string[]).includes(candidate[key] as string)))return null;
  return {gradient:candidate.gradient,glow:candidate.glow,shimmer:candidate.shimmer,font:candidate.font} as IdentityStyle;
}
export function publicIdentityStyle(cosmetics:PlayerCosmetics|null|undefined):IdentityStyle|null {
  if(cosmetics?.owner!==true&&!knownSupportRank(cosmetics?.supporter))return null;
  return parseIdentityStyle(cosmetics?.style);
}
/** Only a fresh authenticated reply opens the editor. Explicit false clears
 * the preview; a missing or malformed entitlement is never treated as true. */
export function parseIdentityStyleState(value:unknown):IdentityStyleState|null {
  if(!value||typeof value!=='object'||Array.isArray(value))return null;
  const candidate=value as Record<string,unknown>;
  if(candidate.entitled===false)return {entitled:false,style:null};
  if(candidate.entitled!==true||!Object.hasOwn(candidate,'style'))return null;
  if(candidate.style===null)return {entitled:true,style:null};
  const style=parseIdentityStyle(candidate.style);
  return style?{entitled:true,style}:null;
}
export function stylePayload(value:IdentityStyle):IdentityStyle|null {
  const style=parseIdentityStyle(value);
  if(!style)throw new TypeError("Invalid identity style");
  const defaults=defaultIdentityStyle();
  return keys.every(key=>style[key]===defaults[key])?null:style;
}
export function sameIdentityStyle(a:IdentityStyle|null,b:IdentityStyle|null):boolean {
  const left=a??defaultIdentityStyle(),right=b??defaultIdentityStyle();
  return keys.every(key=>left[key]===right[key]);
}
