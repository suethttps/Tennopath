import { fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { breakdown } from '../lib/breakdown'
import { progress } from '../lib/progress'
import { MASTERY_CATEGORIES } from '../components/labels'
import { mockFetch } from '../test/fetch'
import { renderAt } from '../test/render'
import type { MasteryCatalog, MasteryItem } from '../types'

const item = (name: string, category: string, mastery_xp = 3000): MasteryItem => ({
  unique_name: `/Lotus/${name}`, name, name_en: name, category, image: null, mastery_req: 0, weapon_class: null,
  max_rank: 30, mastery_xp, buildable: true, update: null, regions: ['other'],
})
const catalog: MasteryCatalog = {
  nodes: [
    { id: 'n1', name: 'E Prime', planet: 'Earth', mission_type: 'Exterminate', mastery_xp: 24 },
    { id: 'n2', name: 'Mariana', planet: 'Earth', mission_type: 'Exterminate', mastery_xp: 100 },
  ] as MasteryCatalog['nodes'],
  updates: [],
  items: [item('Volt', 'warframe', 6000), item('Mag', 'warframe', 6000), item('Braton', 'primary'), item('Hec', 'hound', 6000), item('Kavat', 'beast', 6000)],
}
const cards = () => screen.queryAllByRole('button', { name: /^Detalhes de/ }).map((b) => b.getAttribute('aria-label')!.slice(12))
const open = async () => {
  fireEvent.click(await screen.findByRole('button', { name: /itens mestrados/ }))
  return screen.getByRole('dialog', { name: 'Pontos de maestria' })
}

beforeEach(() => {
  localStorage.clear()
  progress.reload()
  vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
  mockFetch({ '/api/mastery': catalog })
})
afterEach(() => vi.restoreAllMocks())

describe('Mastery breakdown', () => {
  it('adds up what is mastered or completed, by source', async () => {
    progress.setItem('/Lotus/Volt', 'mastered')
    progress.setItem('/Lotus/Mag', 'owned') // owned gives no points
    progress.setItem('/Lotus/Hec', 'mastered')
    progress.setItem('/Lotus/Kavat', 'mastered')
    progress.setNodes('normal', ['n1', 'n2'], true)
    progress.setNodes('steel', ['n1'], true)
    progress.setIntrinsic('piloting', 2)
    progress.setIntrinsic('riding', 1)
    renderAt('/arsenal')
    const dialog = await open()
    const line = (label: string) => within(dialog).getByRole('link', { name: new RegExp(`${label}$`) }).textContent
    expect(line('Warframes')).toBe('6.000 Warframes')
    expect(line('Armas primárias')).toBe('0 Armas primárias')
    expect(line('Companheiros')).toBe('12.000 Companheiros')
    expect(line('Missões')).toBe('124 Missões')
    expect(line('Missões do Steel Path')).toBe('24 Missões do Steel Path')
    expect(line('Intrínsecos de Railjack')).toBe('3.000 Intrínsecos de Railjack')
    expect(line('Intrínsecos do Drifter')).toBe('1.500 Intrínsecos do Drifter')
    // 22.648 → MR 3 is at 22.500 and MR 4 at 40.000
    expect(dialog).toHaveTextContent('MR 322.648 XP')
    expect(dialog).toHaveTextContent('Próximo rank: MR 4 em 17.352')
  })

  it.each(['/mastery', '/arsenal', '/planets', '/regions', '/updates'])('%s has the line with what is mastered and what is left', async (path) => {
    progress.setItem('/Lotus/Volt', 'mastered')
    renderAt(path)
    const line = await screen.findByRole('button', { name: /itens mestrados/ })
    // left: items 21.000 + missions 124 twice + intrinsics 135.000
    expect(line).toHaveTextContent('1/5 itens mestrados≈ MR 1Faltam 156.248 XP')
    fireEvent.click(line)
    expect(screen.getByRole('dialog', { name: 'Pontos de maestria' })).toHaveTextContent('Itens mestrados1/5')
  })

  it('stays out of the other pages', () => {
    renderAt('/privacy')
    expect(screen.queryByRole('button', { name: /itens mestrados/ })).not.toBeInTheDocument()
  })

  it('each line leads to its section', async () => {
    renderAt('/arsenal')
    fireEvent.click(within(await open()).getByRole('link', { name: /Companheiros$/ }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    const nav = await screen.findByRole('navigation', { name: 'Categorias' })
    expect(cards()).toEqual(['Hec', 'Kavat'])
    expect(within(nav).getAllByRole('button', { pressed: true }).map((b) => b.textContent)).toEqual(['Hounds0/1', 'Kubrows, Kavats e outros0/1'])

    // the side list still works after it
    fireEvent.click(within(await open()).getByRole('link', { name: /Warframes$/ }))
    expect(cards()).toEqual(['Mag', 'Volt'])
    fireEvent.click(within(screen.getByRole('navigation', { name: 'Categorias' })).getByRole('button', { name: /^Todos/ }))
    expect(cards()).toHaveLength(5)

    const scroll = (Element.prototype.scrollIntoView = vi.fn())
    fireEvent.click(within(await open()).getByRole('link', { name: /Drifter$/ }))
    expect(await screen.findByRole('tab', { name: 'Intrínsecos' })).toHaveAttribute('aria-selected', 'true')
    expect(scroll.mock.contexts).toEqual([document.getElementById('drifter')])
  })

  it('counts every category once', () => {
    const items = MASTERY_CATEGORIES.map((c) => item(c.id, c.id, 1000))
    const p = { ...progress.get(), items: Object.fromEntries(items.map((i) => [i.unique_name, 'mastered' as const])) }
    expect(breakdown({ ...catalog, items }, p).total).toBe(MASTERY_CATEGORIES.length * 1000)
  })
})
