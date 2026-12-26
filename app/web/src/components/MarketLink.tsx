import { t } from '../lib/i18n'
import { marketUrl } from '../lib/market'

/** Duas setas em sentidos opostos: o item pode ser trocado com outros jogadores. */
export function TradeIcon({ size = 12 }: { size?: number }) {
  return (
    <svg className="trade-icon" width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M2 5.5h11M10 2.5l3 3-3 3M14 10.5H3M6 7.5l-3 3 3 3" />
    </svg>
  )
}

/**
 * Ícone de trocável com o link para a página no warframe.market, numa aba nova.
 * Sem slug (não é trocável) não mostra nada.
 */
export function MarketLink({
  slug,
  name,
  label = 'Market',
  className = 'market-link',
}: {
  slug: string | null | undefined
  name: string
  label?: string
  className?: string
}) {
  const url = marketUrl(slug)
  if (!url) return null
  return (
    <a
      className={className}
      href={url}
      target="_blank"
      rel="noopener noreferrer"
      title={t('Trocável: ver no warframe.market', 'Tradeable: view on warframe.market')}
      aria-label={`${name}: ${t('trocável, ver no warframe.market', 'tradeable, view on warframe.market')}`}
      onClick={(e) => e.stopPropagation()}
      onKeyDown={(e) => e.stopPropagation()}
    >
      <TradeIcon />
      {label} ↗
    </a>
  )
}
