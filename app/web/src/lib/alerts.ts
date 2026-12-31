/**
 * Avisos de rotação: o jogador escolhe de quais vendedores quer saber quando o estoque renova.
 *
 * - Neste aparelho (Web Push): o navegador se inscreve no serviço de push dele com a chave do
 *   site, e o back manda a notificação cifrada; chega com o site fechado. Não precisa de conta.
 *   O service worker (`sw.js`) mostra a notificação. No iPhone só funciona com o app instalado.
 * - Por e-mail: no e-mail da conta, que já foi confirmado pelo link de entrada.
 *
 * O que este aparelho escolheu fica também no `localStorage`, para a página mostrar sem
 * perguntar ao servidor.
 */
import { request } from '../api'
import { getLang } from './i18n'
import { isIos } from './pwa'

/** Na ordem da página. Os mesmos nomes do back (`alerts::VENDORS`). */
export const ALERT_VENDORS = ['teshin', 'acrithis', 'bird3', 'circuit', 'natahgasa', 'baro', 'varzia'] as const
export type AlertVendor = (typeof ALERT_VENDORS)[number]

export const PUSH_KEY = 'tennospath:alerts:push:v1'

export type AlertsConfig = {
  /** Chave pública do site para o push; `null` = notificações desligadas no servidor. */
  push_key: string | null
  /** Avisos por e-mail da conta aberta, se ela tem e-mail. */
  email: { address: string; vendors: AlertVendor[] } | null
}

/**
 * Se dá para receber notificação aqui: `ok`, `install` (iPhone fora da tela de início),
 * `denied` (bloqueadas para o site) ou `unsupported`.
 */
export type PushSupport = 'ok' | 'install' | 'denied' | 'unsupported'

export function pushSupport(): PushSupport {
  const standalone =
    (typeof matchMedia === 'function' && matchMedia('(display-mode: standalone)').matches) ||
    (navigator as Navigator & { standalone?: boolean }).standalone === true
  const apis = 'serviceWorker' in navigator && typeof PushManager !== 'undefined' && typeof Notification !== 'undefined'
  if (!apis) return isIos() && !standalone ? 'install' : 'unsupported'
  return Notification.permission === 'denied' ? 'denied' : 'ok'
}

export function pushChosen(): AlertVendor[] {
  try {
    const list = JSON.parse(localStorage.getItem(PUSH_KEY) ?? '[]')
    return Array.isArray(list) ? ALERT_VENDORS.filter((v) => list.includes(v)) : []
  } catch {
    return []
  }
}

function savePush(list: AlertVendor[]) {
  if (list.length) localStorage.setItem(PUSH_KEY, JSON.stringify(list))
  else localStorage.removeItem(PUSH_KEY)
}

/** A chave do site vem em base64url; o navegador quer os bytes. */
export function keyBytes(key: string): Uint8Array<ArrayBuffer> {
  const b64 = key.replace(/-/g, '+').replace(/_/g, '/') + '='.repeat((4 - (key.length % 4)) % 4)
  const raw = atob(b64)
  const out = new Uint8Array(new ArrayBuffer(raw.length))
  for (let i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i)
  return out
}

const sameKey = (a: ArrayBuffer | null | undefined, b: Uint8Array) =>
  !!a && a.byteLength === b.length && new Uint8Array(a).every((x, i) => x === b[i])

/** O service worker já instalado (no build de produção; em dev não há). */
async function worker(): Promise<ServiceWorkerRegistration> {
  const reg = await navigator.serviceWorker.getRegistration('/')
  if (!reg) throw new Error('no-worker')
  return reg
}

/** Pede a permissão, se ainda não deu. Tem que vir direto do clique. */
export async function askPermission(): Promise<boolean> {
  if (Notification.permission === 'granted') return true
  return (await Notification.requestPermission()) === 'granted'
}

export const alerts = {
  config: () => request<AlertsConfig>('/alerts'),

  /**
   * Inscreve este aparelho nos vendedores escolhidos; lista vazia cancela a inscrição.
   * Uma inscrição com outra chave (o site trocou a chave) é refeita.
   */
  async setPush(list: AlertVendor[], key: string): Promise<AlertVendor[]> {
    const reg = await worker()
    let sub = await reg.pushManager.getSubscription()
    if (!list.length) {
      if (sub) {
        await request('/alerts/push', { method: 'PUT', body: JSON.stringify({ endpoint: sub.endpoint, vendors: [] }) })
        await sub.unsubscribe()
      }
      savePush([])
      return []
    }
    const server = keyBytes(key)
    if (sub && !sameKey(sub.options.applicationServerKey, server)) {
      await sub.unsubscribe()
      sub = null
    }
    sub ??= await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: server })
    const { vendors } = await request<{ vendors: AlertVendor[] }>('/alerts/push', {
      method: 'PUT',
      body: JSON.stringify({ ...sub.toJSON(), vendors: list, lang: getLang() }),
    })
    savePush(vendors)
    return vendors
  },

  /** Avisos no e-mail da conta; lista vazia desliga. */
  async setEmail(list: AlertVendor[]): Promise<AlertVendor[]> {
    const { vendors } = await request<{ vendors: AlertVendor[] }>('/alerts/email', {
      method: 'PUT',
      body: JSON.stringify({ vendors: list, lang: getLang() }),
    })
    return vendors
  },

  /** O link "parar de receber" do e-mail. */
  unsubscribe: (token: string) => request<void>('/alerts/unsubscribe', { method: 'POST', body: JSON.stringify({ token }) }),
}
