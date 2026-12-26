import { act, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import swSource from '../../sw.js?raw'
import { InstallBanner, InstallButton } from '../components/Install'
import { isIos, pwa } from './pwa'

const IPHONE = 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1'

describe('instalar o app', () => {
  beforeEach(() => localStorage.clear())
  afterEach(() => vi.restoreAllMocks())

  it('reconhece iPhone e iPad (que se diz Mac, mas tem toque)', () => {
    expect(isIos(IPHONE, 5)).toBe(true)
    expect(isIos('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605.1.15', 5)).toBe(true)
    expect(isIos('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605.1.15', 0)).toBe(false)
    expect(isIos('Mozilla/5.0 (Linux; Android 15; Pixel 7) Chrome/140.0 Mobile', 5)).toBe(false)
  })

  it('com o convite do navegador, o botão o abre; depois some', async () => {
    pwa.start(false)
    render(<InstallButton />)
    expect(screen.queryByRole('button', { name: /Instalar app/ })).toBeNull()

    const prompt = vi.fn(async () => {})
    const event = Object.assign(new Event('beforeinstallprompt', { cancelable: true }), { prompt, userChoice: Promise.resolve({ outcome: 'accepted' }) })
    act(() => void window.dispatchEvent(event))
    expect(event.defaultPrevented).toBe(true) // o aviso do navegador não aparece sozinho
    await act(async () => fireEvent.click(screen.getByRole('button', { name: /Instalar app/ })))
    expect(prompt).toHaveBeenCalledOnce()
    expect(screen.queryByRole('button', { name: /Instalar app/ })).toBeNull()
  })

  it('no iPhone, explica o Compartilhar → Adicionar à Tela de Início; a faixa fechada não volta', () => {
    vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(IPHONE)
    pwa.start(false)
    const { unmount } = render(<InstallBanner />)
    fireEvent.click(screen.getByRole('button', { name: /Instalar app/ }))
    expect(screen.getByRole('dialog', { name: 'Instalar o Tennos Path' })).toHaveTextContent('Adicionar à Tela de Início')
    fireEvent.click(screen.getByRole('button', { name: 'Entendi' }))

    fireEvent.click(screen.getByRole('button', { name: 'Agora não' }))
    expect(screen.queryByRole('complementary', { name: 'Instalar o app' })).toBeNull()
    unmount()
    render(<InstallBanner />)
    expect(screen.queryByRole('complementary', { name: 'Instalar o app' })).toBeNull()
  })
})

describe('service worker', () => {
  const routes = new RegExp(/const DATA_ROUTES = \/(.+)\/\n/.exec(swSource)![1])

  it('guarda só os dados públicos do jogo, nunca conta ou progresso', () => {
    for (const path of ['/api/mastery', '/api/items/Lotus/Powersuits/Volt/Volt', '/api/drops', '/api/arsenal', '/api/mods']) expect(routes.test(path), path).toBe(true)
    for (const path of ['/api/progress', '/api/auth/me', '/api/auth/totp/login', '/api/account', '/api/health', '/api/mastery-x']) expect(routes.test(path), path).toBe(false)
  })

  it('só responde a GET', () => {
    expect(swSource).toContain("if (req.method !== 'GET') return")
  })
})
