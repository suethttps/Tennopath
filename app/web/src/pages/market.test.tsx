import { fireEvent, screen, within } from '@testing-library/react'
import { beforeEach, describe, expect, it } from 'vitest'
import { marketUrl } from '../lib/market'
import { progress } from '../lib/progress'
import { mockFetch } from '../test/fetch'
import { renderAt } from '../test/render'
import type { Drop, MasteryCatalog, MasteryItem } from '../types'

const VOLT_PRIME = '/Lotus/Powersuits/Volt/VoltPrime'
const extra = { buildable: true, update: null, regions: [] }
const items: MasteryItem[] = [
  {
    unique_name: VOLT_PRIME, name: 'Volt Prime', name_en: 'Volt Prime', category: 'warframe', image: null, mastery_req: 0,
    weapon_class: null, max_rank: 30, mastery_xp: 6000, market: 'volt_prime_set', ...extra,
    parts: [
      { id: '/Lotus/Types/Recipes/WarframeRecipes/VoltPrimeBlueprint', name: null, name_en: null, count: 1, market: 'volt_prime_blueprint' },
      { id: '/Lotus/Types/Recipes/WarframeRecipes/VoltPrimeHelmetComponent', name: 'Volt Prime Neuroptics', name_en: 'Volt Prime Neuroptics', count: 1, market: 'volt_prime_neuroptics_blueprint' },
      { id: '/Lotus/Types/Items/MiscItems/OrokinCell', name: 'Peça sem market', name_en: 'Odd Part', count: 1, market: null },
    ],
  },
  { unique_name: '/Lotus/Weapons/Tenno/Rifle/Rifle', name: 'Braton', name_en: 'Braton', category: 'primary', image: null, mastery_req: 0, weapon_class: 'rifle', max_rank: 30, mastery_xp: 3000, ...extra },
]
const catalog: MasteryCatalog = { updates: [], items, nodes: [] }
const relic = (source: string, market: string | null): Drop => ({
  section: 'relicRewards', source, detail: 'Intact', item: 'Volt Prime Blueprint', rarity: 'Rare', chance: 2, source_chance: null, relic_available: true, market,
})
const card = (name: string) => screen.getByRole('button', { name: `Detalhes de ${name}` })
const MARKET = 'https://warframe.market/items/'

beforeEach(() => {
  localStorage.clear()
  progress.reload()
})

describe('warframe.market', () => {
  it('só os itens trocáveis ganham o ícone e o link', async () => {
    mockFetch({ '/api/mastery': catalog })
    renderAt('/arsenal')
    await screen.findByRole('navigation', { name: 'Categorias' })
    const link = within(card('Volt Prime')).getByRole('link', { name: 'Volt Prime: trocável, ver no warframe.market' })
    expect(link).toHaveAttribute('href', `${MARKET}volt_prime_set`)
    expect(link).toHaveAttribute('target', '_blank')
    expect(link).toHaveAttribute('rel', 'noopener noreferrer')
    expect(link.querySelector('svg.trade-icon')).not.toBeNull()
    expect(within(card('Braton')).queryByRole('link', { name: /warframe.market/ })).not.toBeInTheDocument()

    // o clique no link não abre o painel do cartão
    fireEvent.click(link)
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('o painel mostra o item, as partes e as relíquias trocáveis', async () => {
    mockFetch({
      '/api/mastery': catalog,
      [`/api/drops?for=${encodeURIComponent(VOLT_PRIME)}`]: { name: 'Volt Prime', items: [relic('Meso V2 Relic', 'meso_v2_relic'), relic('Requiem Relic', null)] },
    })
    renderAt('/arsenal')
    await screen.findByRole('navigation', { name: 'Categorias' })
    fireEvent.click(card('Volt Prime'))
    const panel = within(screen.getByRole('dialog', { name: 'Volt Prime' }))
    expect(panel.getByText('Trocável')).toBeInTheDocument()
    expect(panel.getByRole('link', { name: 'Volt Prime: trocável, ver no warframe.market' })).toHaveTextContent('Ver no warframe.market')

    const parts = within(panel.getByRole('region', { name: 'Partes' }))
    expect(parts.getByRole('link', { name: 'Volt Prime · Diagrama: trocável, ver no warframe.market' })).toHaveAttribute('href', `${MARKET}volt_prime_blueprint`)
    expect(parts.getByRole('link', { name: 'Volt Prime · Neuroptics: trocável, ver no warframe.market' })).toHaveAttribute('href', `${MARKET}volt_prime_neuroptics_blueprint`)
    expect(parts.queryByRole('link', { name: /Peça sem market/ })).not.toBeInTheDocument()

    expect(await panel.findByRole('link', { name: 'Meso V2 Relic: trocável, ver no warframe.market' })).toHaveAttribute('href', `${MARKET}meso_v2_relic`)
    expect(panel.queryByRole('link', { name: 'Requiem Relic: trocável, ver no warframe.market' })).not.toBeInTheDocument()
  })

  it('a página do item leva ao market', async () => {
    mockFetch({
      '/api/mastery': catalog,
      [`/api/items${VOLT_PRIME}`]: {
        unique_name: VOLT_PRIME, kind: 'warframe', category: 'warframe', name: 'Volt Prime', name_en: 'Volt Prime', description: null,
        passive: null, mastery_req: 0, image: null, stats: {}, abilities: [], market: 'volt_prime_set',
      },
    })
    renderAt(`/item?u=${encodeURIComponent(VOLT_PRIME)}`)
    expect(await screen.findByRole('link', { name: 'Volt Prime: trocável, ver no warframe.market' })).toHaveAttribute('href', `${MARKET}volt_prime_set`)
  })

  it('slug fora do formato do market não vira link', () => {
    expect(marketUrl('volt_prime_set')).toBe(`${MARKET}volt_prime_set`)
    for (const bad of [null, undefined, '', '../x', 'Volt', 'a b', 'javascript:alert(1)']) expect(marketUrl(bad)).toBeNull()
  })
})
