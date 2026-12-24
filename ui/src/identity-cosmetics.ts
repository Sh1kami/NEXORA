// Cosmetic metadata from the authenticated public-directory projection only.
// These codes have no authorization semantics and must never gate commands.
export const SUPPORT_RANKS = ['supporter', 'silver', 'gold', 'diamond', 'legendary'] as const;
export type SupportRank = typeof SUPPORT_RANKS[number];
export type PlayerCosmetics = { owner?: boolean; supporter?: string | null };
export function knownSupportRank(value: unknown): SupportRank | null {
  return typeof value === 'string' && (SUPPORT_RANKS as readonly string[]).includes(value) ? value as SupportRank : null;
}
