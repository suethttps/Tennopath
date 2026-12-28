import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import { beforeEach, describe, expect, it } from 'vitest'
import { account } from '../lib/account'
import { STORAGE_KEY, progress } from '../lib/progress'
import { mockFetch } from '../test/fetch'
import { renderAt } from '../test/render'
import type { MasteryCatalog, MasteryItem } from '../types'

const EXCAL_PRIME = '/Lotus/Powersuits/Excalibur/ExcaliburPrime'
const extra = { buildable: true, update: null, regions: [], weapon_class: null, max_rank: 30, image: null, mastery_req: 0 }
const items: MasteryItem[] = [
  { unique_name: '/Lotus/Powersuits/Volt/Volt', name: 'Volt', name_en: 'Volt', category: 'warframe', mastery_xp: 6000, ...extra },
  { unique_name: EXCAL_PRIME, name: 'Excalibur Prime', name_en: 'Excalibur Prime', category: 'warframe', mastery_xp: 6000, founder: true, ...extra },
  { unique_name: '/Lotus/Weapons/Tenno/Pistol/LatoPrime', name: 'Lato Prime', name_en: 'Lato Prime', category: 'secondary', mastery_xp: 3000, founder: true, ...extra },
]
const catalog: MasteryCatalog = { updates: [], items, nodes: [] }
const toggle = () => screen.getByRole('checkbox', { name: /Revelar itens do pacote de Fundador/ })
/** XP de tudo que falta (itens, mapa e Intrínsecos), como número. */
const left = (line: HTMLElement) => Number(within(line).getByText(/^Faltam/).textContent!.replace(/\D/g, ''))
const cards = () => screen.queryAllByRole('button', { name: /^Detalhes de/ }).map((b) => b.getAttribute('aria-label'))

beforeEach(() => {
  localStorage.clear()
  progress.reload()
  account.reset()
})
const saved = () => JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}') as { founders?: boolean }

describe('Pacote de Fundador', () => {
  it('fica escondido e fora das contas até revelar, e a escolha fica no progresso', async () => {
    mockFetch({ '/api/mastery': catalog })
    const { unmount } = renderAt('/arsenal')
    await screen.findByRole('navigation', { name: 'Categorias' })
    const line = await screen.findByRole('button', { name: /itens mestrados/ })
    expect(cards()).toEqual(['Detalhes de Volt'])
    expect(line).toHaveTextContent('/1 itens mestrados')
    const hidden = left(line)
    expect(toggle()).not.toBeChecked()
    expect(toggle().closest('label')).toHaveTextContent('2')

    fireEvent.click(toggle())
    expect(cards()).toEqual(['Detalhes de Excalibur Prime', 'Detalhes de Lato Prime', 'Detalhes de Volt'])
    expect(line).toHaveTextContent('/3 itens mestrados')
    expect(left(line) - hidden).toBe(9000)
    expect(saved().founders).toBe(true)

    unmount()
    renderAt('/arsenal')
    await screen.findByRole('navigation', { name: 'Categorias' })
    expect(toggle()).toBeChecked()
    fireEvent.click(toggle())
    expect(saved().founders).toBe(false)
  })

  it('quem já tem o item de Fundador continua vendo e contando ele', async () => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ version: 1, mr: null, items: { [EXCAL_PRIME]: 'mastered' }, mods: {} }))
    progress.reload()
    mockFetch({ '/api/mastery': catalog })
    renderAt('/arsenal')
    await screen.findByRole('navigation', { name: 'Categorias' })
    const line = await screen.findByRole('button', { name: /itens mestrados/ })
    expect(line).toHaveTextContent('/2 itens mestrados')
    fireEvent.click(screen.getByRole('button', { name: 'Mestrados' }))
    expect(cards()).toEqual(['Detalhes de Excalibur Prime'])
  })

  it('a escolha vai para a conta e vem dela em outro aparelho', async () => {
    let sent: { data: { founders?: boolean } } | null = null
    mockFetch({
      '/api/mastery': catalog,
      '/api/auth/me': { name: 'tenno_01' },
      '/api/progress': { data: { version: 1, mr: null, items: {}, mods: {}, founders: true }, revision: 3 },
      'PUT /api/progress': (init: RequestInit | undefined) => {
        sent = JSON.parse(String(init?.body))
        return { body: { revision: 4 } }
      },
    })
    renderAt('/arsenal')
    // o outro aparelho revelou: aqui já chega revelado
    await waitFor(() => expect(toggle()).toBeChecked())
    expect(cards()).toContain('Detalhes de Excalibur Prime')

    fireEvent.click(toggle())
    await waitFor(() => expect(sent).toMatchObject({ revision: 3, data: { founders: false } }), { timeout: 3000 })
    expect(cards()).toEqual(['Detalhes de Volt'])
  })

  it('sem itens de Fundador no catálogo, a opção nem aparece', async () => {
    mockFetch({ '/api/mastery': { ...catalog, items: [items[0]] } })
    renderAt('/arsenal')
    await screen.findByRole('navigation', { name: 'Categorias' })
    expect(screen.queryByRole('checkbox', { name: /Fundador/ })).not.toBeInTheDocument()
  })
})
