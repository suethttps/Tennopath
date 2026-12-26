/**
 * Página do item no warframe.market, o site de trocas entre jogadores. O data_warframe só
 * manda o `slug` dos itens que estão na lista do market, então ter slug = ser trocável.
 */
export const MARKET_BASE = 'https://warframe.market/items/'

/** `null` se o slug não tem o formato do market (não vira link). */
export function marketUrl(slug: string | null | undefined): string | null {
  return slug && /^[a-z0-9_]{1,120}$/.test(slug) ? MARKET_BASE + slug : null
}
