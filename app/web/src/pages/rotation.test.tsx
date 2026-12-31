import { act, fireEvent, screen, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { mergeProgress, parseProgress, progress } from '../lib/progress'
import { acrithisWeek, countdown, teshinItem, weekStart } from '../lib/rotation'
import { mockFetch } from '../test/fetch'
import { renderAt } from '../test/render'
import type { Vendors } from '../types'

const WEDNESDAY = Date.UTC(2026, 11, 30, 22)
const MONDAY = Date.UTC(2026, 11, 28)
const NEXT_MONDAY = Date.UTC(2027, 0, 4)
const offer = (id: string, over = {}) => ({ id: `/Lotus/${id}`, name: `${id} pt`, name_en: id, image: null, prime: null, regular: null, always: false, ...over })
const stock: Vendors = {
  baro: { activation: Date.UTC(2027, 0, 8, 14), expiry: Date.UTC(2027, 0, 10, 14), node: 'PlutoHUB', offers: [] },
  varzia: {
    activation: Date.UTC(2026, 10, 26), expiry: Date.UTC(2027, 0, 7), node: 'TradeHUB1',
    offers: [offer('Sevagoth', { prime: 3 }), offer('Lith', { regular: 1 }), offer('Lex', { prime: 1, always: true })],
  },
  circuit: [{ activation: MONDAY, expiry: NEXT_MONDAY, normal: [offer('Nekros')], hard: [offer('Vectis')] }],
  acrithis: { observed: MONDAY, items: ['Forma', 'Something New'] },
}
const card = (name: string) => within(screen.getByRole('region', { name }))
const box = (vendor: string, name: string | RegExp) => card(vendor).getByRole('checkbox', { name })
const at = async (time: number) => {
  vi.setSystemTime(time)
  await act(() => vi.advanceTimersByTimeAsync(30_000))
}
const open = async (vendors: Vendors = stock) => {
  mockFetch({ '/api/vendors': vendors })
  renderAt('/rotation')
  await act(() => vi.advanceTimersByTimeAsync(0))
}

beforeEach(() => {
  localStorage.clear()
  progress.reload()
  vi.useFakeTimers()
  vi.setSystemTime(WEDNESDAY)
})
afterEach(() => vi.useRealTimers())

describe('Vendor rotation', () => {
  it('weekly purchases expire on Monday at 00:00 UTC, one-time ones stay', async () => {
    await open()
    fireEvent.click(box('Teshin', /Escopeta/))
    fireEvent.click(box('Palladino', /35.000 Kuva/))
    fireEvent.click(box('Archimedean Yonta', /Voruna: Chassi/))
    expect(card('Archimedean Yonta').getByText('1/11')).toBeInTheDocument()
    expect(card('Teshin').getByText('4d 2h')).toBeInTheDocument()

    await at(NEXT_MONDAY - 60_000)
    expect(box('Palladino', /35.000 Kuva/)).toBeChecked()
    await at(NEXT_MONDAY)
    expect(box('Palladino', /35.000 Kuva/)).not.toBeChecked()
    // Teshin starts over with his next item
    expect(box('Teshin', /Forma Umbra/)).not.toBeChecked()
    expect(card('Teshin').queryByRole('checkbox', { name: /Escopeta/ })).toBeNull()
    expect(box('Archimedean Yonta', /Voruna: Chassi/)).toBeChecked()
  })

  it('the daily purchase expires at 00:00 UTC', async () => {
    await open()
    fireEvent.click(box('Acrithis', /Arcano do dia/))
    fireEvent.click(box('Acrithis', /Forma/))
    await at(Date.UTC(2026, 11, 31))
    expect(box('Acrithis', /Arcano do dia/)).not.toBeChecked()
    expect(box('Acrithis', /Forma/)).toBeChecked()
  })

  it('a purchase can be undone', async () => {
    await open()
    fireEvent.click(box('Palladino', /6.000 Endo/))
    fireEvent.click(box('Palladino', /6.000 Endo/))
    expect(progress.get().bought).toEqual({})
  })

  it('shows when Baro arrives, and then what he has', async () => {
    progress.setBought('baro//Lotus/Primed', true) // from an older visit
    await open()
    expect(screen.getByRole('region', { name: 'Baro Ki’Teer' })).toHaveTextContent('Relay Orcus, Plutão')
    expect(screen.getByRole('region', { name: 'Baro Ki’Teer' })).toHaveTextContent('Chega em 8d 16h')
    mockFetch({ '/api/vendors': { ...stock, baro: { ...stock.baro!, offers: [offer('Primed', { prime: 300, regular: 200000 })] } } })
    await at(Date.UTC(2027, 0, 8, 15))
    const item = box('Baro Ki’Teer', /Primed pt/)
    expect(item).not.toBeChecked()
    expect(item.closest('label')).toHaveTextContent('comprado em 30/12/2026300 ducats + 200.000 cr')
    fireEvent.click(item)
    expect(item).toBeChecked()
  })

  it('separates what Varzia always has', async () => {
    await open()
    expect(box('Varzia', /Sevagoth pt/).closest('label')).toHaveTextContent('3 Regal Aya')
    expect(box('Varzia', /Lith pt/).closest('label')).toHaveTextContent('1 Aya')
    fireEvent.click(box('Varzia', /Lex pt/))
    expect(card('Varzia').getByText('1/1')).toBeInTheDocument()
  })

  it('lists the week of The Circuit and waits for the next one', async () => {
    await open()
    fireEvent.click(box('O Circuito', 'Nekros pt'))
    expect(box('O Circuito', 'Vectis pt')).not.toBeChecked()
    await at(NEXT_MONDAY)
    expect(card('O Circuito').getByText('Esperando o estoque novo.')).toBeInTheDocument()
  })

  it('without the service, the fixed lists still work', async () => {
    mockFetch({})
    renderAt('/rotation')
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(box('Teshin', /Escopeta/)).toBeInTheDocument()
    expect(card('Varzia').getByText('Não foi possível ler o estoque agora.')).toBeInTheDocument()
    expect(card('Acrithis').getByText(/Ninguém informou na wiki/)).toBeInTheDocument()
  })
})

describe('rotation rules', () => {
  it('follows Teshin’s 8 weeks', () => {
    expect(teshinItem(WEDNESDAY).id).toBe('riven-shotgun')
    expect(teshinItem(Date.UTC(2026, 11, 10)).id).toBe('riven-zaw')
    expect(teshinItem(WEDNESDAY, 1).id).toBe('umbra-forma')
    expect(teshinItem(WEDNESDAY, 8)).toBe(teshinItem(WEDNESDAY))
    expect(weekStart(NEXT_MONDAY - 1)).toBe(MONDAY)
    expect(weekStart(NEXT_MONDAY)).toBe(NEXT_MONDAY)
  })

  it('uses Acrithis’s report only in its own week', () => {
    expect(acrithisWeek(stock.acrithis, WEDNESDAY).offers.map((o) => o.name[1])).toEqual(['Forma Blueprint', 'Something New'])
    expect(acrithisWeek(stock.acrithis, NEXT_MONDAY)).toMatchObject({ known: false })
    expect(acrithisWeek(stock.acrithis, NEXT_MONDAY).offers).toHaveLength(15)
  })

  it('writes the time left', () => {
    expect([90_000, 3_600_000 * 5, 86_400_000 * 3 + 1].map(countdown)).toEqual(['2min', '5h 0min', '3d 0h'])
  })

  it('goes into the backup, and merging keeps the latest purchase', () => {
    const base = { version: 1, items: {}, mods: {} }
    const a = parseProgress({ ...base, bought: { 'teshin/x': '2026-12-01T00:00:00Z', 'yonta/y': '2026-12-01T00:00:00Z', bad: '2026-12-01', 'a/b': 'never' } })
    const b = parseProgress({ ...base, bought: { 'teshin/x': '2026-12-30T00:00:00Z' } })
    expect(parseProgress(base).bought).toEqual({})
    expect(mergeProgress(a, b).bought).toEqual({ 'teshin/x': '2026-12-30T00:00:00Z', 'yonta/y': '2026-12-01T00:00:00Z' })
  })
})
