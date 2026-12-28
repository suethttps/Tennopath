import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { progress } from '../lib/progress'
import { mockFetch } from '../test/fetch'
import { renderAt } from '../test/render'
import type { MasteryCatalog, MasteryItem } from '../types'

const item = (name: string, over: Partial<MasteryItem> = {}): MasteryItem => ({
  unique_name: `/Lotus/${name}`, name, name_en: name, category: 'primary', image: null, mastery_req: 0, weapon_class: 'rifle',
  max_rank: 30, mastery_xp: 3000, buildable: true, update: null, regions: ['other'], ...over,
})
const catalog: MasteryCatalog = {
  nodes: [],
  updates: [],
  items: [item('Volt', { category: 'warframe', mastery_xp: 6000, regions: ['tau'] }), item('Braton'), item('Lato', { category: 'secondary' })],
}
const cards = () => screen.queryAllByRole('button', { name: /^Detalhes de/ }).map((b) => b.getAttribute('aria-label')!.slice(12))

/** Uma tela de celular: só a media query do celular vale. */
function phone() {
  vi.stubGlobal(
    'matchMedia',
    (query: string) =>
      ({ matches: query.includes('max-width: 760px'), media: query, addEventListener: () => {}, removeEventListener: () => {} }) as unknown as MediaQueryList,
  )
}

beforeEach(() => {
  localStorage.clear()
  progress.reload()
  phone()
})
afterEach(() => vi.unstubAllGlobals())

describe('no celular', () => {
  it('o menu vai para as abas de baixo e o resto do topo para o "Mais"', async () => {
    mockFetch({ '/api/mastery': catalog })
    renderAt('/arsenal')
    const tabs = screen.getByRole('navigation', { name: 'Principal' })
    expect(within(tabs).getAllByRole('link').map((a) => a.textContent)).toEqual(['Arsenal', 'Planetas', 'Regiões', 'Updates'])
    expect(within(tabs).getByRole('link', { name: 'Arsenal' })).toHaveClass('active')
    // nada disso fica no topo
    expect(screen.queryByRole('button', { name: 'Submenu de Maestria' })).toBeNull()
    expect(screen.queryByRole('button', { name: /Salvar progresso/ })).toBeNull()

    fireEvent.click(within(tabs).getByRole('button', { name: 'Mais' }))
    const more = screen.getByRole('dialog', { name: 'Mais' })
    expect(within(more).getByRole('group', { name: 'Idioma' })).toBeInTheDocument()
    expect(within(more).getByRole('button', { name: /Salvar progresso/ })).toBeInTheDocument()
    fireEvent.click(within(more).getByRole('link', { name: 'Como funciona a maestria' }))
    expect(screen.queryByRole('dialog', { name: 'Mais' })).toBeNull()
    expect(await screen.findByRole('heading', { level: 1 })).toBeInTheDocument()
  })

  it('a coluna do Arsenal vira um botão que abre as categorias numa folha', async () => {
    mockFetch({ '/api/mastery': catalog })
    renderAt('/arsenal')
    const picker = await screen.findByRole('button', { name: /Todos os itens/ })
    expect(picker).toHaveTextContent('0/3 mestrados')
    // os cartões ficam logo abaixo, sem a lista de categorias no meio
    expect(screen.queryByRole('navigation', { name: 'Categorias' })).toBeNull()
    expect(cards()).toEqual(['Braton', 'Lato', 'Volt'])

    fireEvent.click(picker)
    const sheet = screen.getByRole('dialog', { name: 'Categorias' })
    fireEvent.click(within(sheet).getByRole('button', { name: /^Warframes/ }))
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(screen.getByRole('button', { name: /^Warframes/ })).toHaveTextContent('0/1 mestrados')
    expect(cards()).toEqual(['Volt'])
  })

  it('the mastery points are in sight, and a link closes the sheet', async () => {
    vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
    mockFetch({ '/api/mastery': catalog })
    renderAt('/arsenal')
    fireEvent.click(await screen.findByRole('button', { name: /itens mestrados/ }))
    fireEvent.click(within(screen.getByRole('dialog', { name: 'Pontos de maestria' })).getByRole('link', { name: /Armas secundárias/ }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(cards()).toEqual(['Lato'])
  })

  it('em Regiões, o botão da lista já traz o resumo', async () => {
    mockFetch({ '/api/mastery': catalog })
    renderAt('/regions')
    expect(await screen.findByRole('button', { name: /^Tudo/ })).toHaveTextContent('Faltam 3 de 3 itens · 12.000 XP de maestria')
    expect(screen.queryByRole('region', { name: 'Resumo' })).toBeNull()
  })

  it('o voltar do celular fecha o painel do item, e o X não deixa uma volta sobrando', async () => {
    mockFetch({ '/api/mastery': catalog, '/api/drops?for=%2FLotus%2FVolt': { items: [] } })
    renderAt('/arsenal')
    const open = async () => {
      fireEvent.click(await screen.findByRole('button', { name: 'Detalhes de Volt' }))
      // a entrada no histórico entra logo depois de abrir
      await act(() => new Promise((r) => setTimeout(r, 5)))
    }
    const start = history.length
    await open()
    expect(history.length).toBe(start + 1)
    act(() => history.back())
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Volt' })).toBeNull())

    // fechar pelo X tira a entrada; o próximo voltar fecha o painel de novo
    await open()
    fireEvent.click(screen.getByRole('button', { name: 'Fechar' }))
    await act(() => new Promise((r) => setTimeout(r, 20)))
    await open()
    act(() => history.back())
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Volt' })).toBeNull())
  })
})
