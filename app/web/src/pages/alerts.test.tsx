import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { account } from '../lib/account'
import { keyBytes, PUSH_KEY } from '../lib/alerts'
import { progress } from '../lib/progress'
import { mockFetch } from '../test/fetch'
import { renderAt } from '../test/render'

const KEY = 'BOrq3Bw_wOzN0e6b0HNxH5c9fV7mBz4OQx6XIkVg7h1Hn5JbqJ3Hkq8Lz8lVQhQ8Q0H3o2r6kSgm1n2a3b4c5d6'
const stock = { baro: null, varzia: null, circuit: [], acrithis: null, natahgasa: null }
const panel = () => within(screen.getByText('Avisos').closest('details') as HTMLElement)
const row = (vendor: string) => within(panel().getByRole('row', { name: new RegExp(`^${vendor}`) }))
const body = (init: RequestInit | undefined) => JSON.parse(String(init?.body)) as Record<string, unknown>

/** Um navegador com push: o service worker instalado, a inscrição e a permissão. */
function fakePush(permission: NotificationPermission = 'default') {
  const sub = {
    endpoint: 'https://fcm.googleapis.com/fcm/send/abc',
    options: { applicationServerKey: keyBytes(KEY).buffer },
    toJSON: () => ({ endpoint: 'https://fcm.googleapis.com/fcm/send/abc', keys: { p256dh: 'p', auth: 'a' } }),
    unsubscribe: vi.fn(async () => true),
  }
  let current: typeof sub | null = null
  const pushManager = {
    getSubscription: vi.fn(async () => current),
    subscribe: vi.fn(async (_: PushSubscriptionOptionsInit) => (current = sub)),
  }
  const Notification = { permission, requestPermission: vi.fn(async () => (Notification.permission = 'granted')) }
  vi.stubGlobal('Notification', Notification)
  vi.stubGlobal('PushManager', function PushManager() {})
  Object.defineProperty(navigator, 'serviceWorker', {
    configurable: true,
    value: { getRegistration: async () => ({ pushManager }) },
  })
  return { sub, pushManager, Notification }
}

beforeEach(() => {
  localStorage.clear()
  progress.reload()
  account.reset()
})
afterEach(() => {
  vi.unstubAllGlobals()
  Reflect.deleteProperty(navigator, 'serviceWorker')
})

describe('Avisos de rotação', () => {
  it('sem push nem conta, explica o que falta', async () => {
    mockFetch({
      '/api/auth/me': () => ({ status: 401, body: {} }),
      '/api/vendors': stock,
      '/api/alerts': { push_key: KEY, email: null },
    })
    renderAt('/rotation')
    fireEvent.click(await screen.findByText('Avisos'))
    expect(await panel().findByText('Este navegador não mostra notificações.')).toBeInTheDocument()
    expect(panel().getByText(/entre com uma conta que tenha e-mail/)).toBeInTheDocument()
    expect(row('Baro').getByRole('checkbox', { name: /notificação/ })).toBeDisabled()
    expect(row('Baro').getByRole('checkbox', { name: /e-mail/ })).toBeDisabled()
  })

  it('inscreve este aparelho nos vendedores escolhidos e cancela quando tira todos', async () => {
    const { sub, pushManager, Notification } = fakePush()
    const sent: Record<string, unknown>[] = []
    mockFetch({
      '/api/auth/me': () => ({ status: 401, body: {} }),
      '/api/vendors': stock,
      '/api/alerts': { push_key: KEY, email: null },
      'PUT /api/alerts/push': (init: RequestInit | undefined) => {
        sent.push(body(init))
        return { body: { vendors: body(init).vendors } }
      },
    })
    renderAt('/rotation')
    const baro = row("Baro Ki'Teer").getByRole('checkbox', { name: /notificação/ })
    await waitFor(() => expect(baro).toBeEnabled())

    fireEvent.click(baro)
    await waitFor(() => expect(baro).toBeChecked())
    expect(Notification.requestPermission).toHaveBeenCalled()
    expect(pushManager.subscribe.mock.calls[0][0]).toMatchObject({ userVisibleOnly: true })
    expect(sent[0]).toMatchObject({ endpoint: sub.endpoint, keys: { p256dh: 'p', auth: 'a' }, vendors: ['baro'], lang: 'pt' })
    expect(JSON.parse(localStorage.getItem(PUSH_KEY)!)).toEqual(['baro'])

    // a ordem é a da página, e a inscrição é a mesma
    const teshin = row('Teshin').getByRole('checkbox', { name: /notificação/ })
    fireEvent.click(teshin)
    await waitFor(() => expect(teshin).toBeChecked())
    expect(sent[1].vendors).toEqual(['teshin', 'baro'])
    expect(pushManager.subscribe).toHaveBeenCalledTimes(1)

    fireEvent.click(teshin)
    await waitFor(() => expect(teshin).not.toBeChecked())
    fireEvent.click(baro)
    await waitFor(() => expect(baro).not.toBeChecked())
    expect(sent[3]).toEqual({ endpoint: sub.endpoint, vendors: [] })
    expect(sub.unsubscribe).toHaveBeenCalled()
    expect(localStorage.getItem(PUSH_KEY)).toBeNull()
  })

  it('notificação bloqueada no navegador: avisa e não inscreve', async () => {
    fakePush('denied')
    mockFetch({
      '/api/auth/me': () => ({ status: 401, body: {} }),
      '/api/vendors': stock,
      '/api/alerts': { push_key: KEY, email: null },
    })
    renderAt('/rotation')
    expect(await panel().findByText(/bloqueadas nas configurações do navegador/)).toBeInTheDocument()
    expect(row('Varzia').getByRole('checkbox', { name: /notificação/ })).toBeDisabled()
  })

  it('por e-mail, com a conta que tem e-mail', async () => {
    const sent: Record<string, unknown>[] = []
    mockFetch({
      '/api/auth/me': { name: 'tenno@exemplo.com', email: 'tenno@exemplo.com', username: null, totp: false },
      '/api/progress': { data: null, revision: 0 },
      '/api/vendors': stock,
      '/api/alerts': { push_key: null, email: { address: 'tenno@exemplo.com', vendors: ['natahgasa'] } },
      'PUT /api/alerts/email': (init: RequestInit | undefined) => {
        sent.push(body(init))
        return { body: { vendors: body(init).vendors } }
      },
    })
    renderAt('/rotation')
    expect(await panel().findByText('Os e-mails vão para tenno@exemplo.com.')).toBeInTheDocument()
    expect(panel().getByText('Notificações desligadas neste servidor.')).toBeInTheDocument()
    expect(row('Natahgasa').getByRole('checkbox', { name: /e-mail/ })).toBeChecked()
    const circuit = row('O Circuito').getByRole('checkbox', { name: /e-mail/ })
    fireEvent.click(circuit)
    await waitFor(() => expect(circuit).toBeChecked())
    expect(sent).toEqual([{ vendors: ['circuit', 'natahgasa'], lang: 'pt' }])
  })

  it('o link do e-mail desliga os avisos com um clique', async () => {
    let token = ''
    mockFetch({
      '/api/auth/me': () => ({ status: 401, body: {} }),
      'POST /api/alerts/unsubscribe': (init: RequestInit | undefined) => {
        token = String(body(init).token)
        return { status: 204 }
      },
    })
    renderAt('/alerts/off?token=abc')
    fireEvent.click(await screen.findByRole('button', { name: 'Parar de receber' }))
    expect(await screen.findByText('Avisos por e-mail desligados')).toBeInTheDocument()
    expect(token).toBe('abc')
  })

  it('a chave do site vira bytes', () => {
    expect(Array.from(keyBytes('AQID_w'))).toEqual([1, 2, 3, 255])
  })
})
