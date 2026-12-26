import { useSyncExternalStore } from 'react'

/**
 * O site como app (PWA): o service worker (`public/sw.js`, ver `vite.config.ts`) guarda as telas
 * e os dados do jogo para abrir sem internet, e o navegador pode instalar o site.
 *
 * - `install`: o Chrome e o Edge avisam com `beforeinstallprompt` que dá para instalar; o
 *   evento fica guardado até o jogador tocar em "Instalar app".
 * - `ios`: o Safari não tem esse aviso; instala-se pelo Compartilhar → Adicionar à Tela de Início.
 * - `update`: uma versão nova do site já baixou e espera; "Atualizar" troca e recarrega.
 */

type InstallEvent = Event & { prompt: () => Promise<void>; userChoice: Promise<{ outcome: 'accepted' | 'dismissed' }> }

export type PwaState = {
  /** Aberto como app instalado. */
  standalone: boolean
  /** O navegador pode instalar agora (Chrome, Edge, Android). */
  installable: boolean
  /** iPhone ou iPad no Safari, ainda fora da tela de início. */
  ios: boolean
  /** Há uma versão nova esperando. */
  update: boolean
}

let installEvent: InstallEvent | null = null
let waiting: ServiceWorker | null = null
/** O jogador tocou em "Atualizar": quando a versão nova assumir, recarrega. */
let updating = false
let state: PwaState = { standalone: false, installable: false, ios: false, update: false }
const listeners = new Set<() => void>()

const set = (patch: Partial<PwaState>) => {
  state = { ...state, ...patch }
  listeners.forEach((l) => l())
}

const isStandalone = () =>
  (typeof matchMedia === 'function' && matchMedia('(display-mode: standalone)').matches) ||
  (navigator as Navigator & { standalone?: boolean }).standalone === true

/** iPhone, iPod ou iPad (que no iPadOS se diz Mac, mas tem toque). */
export const isIos = (ua = navigator.userAgent, touch = navigator.maxTouchPoints) => /iphone|ipad|ipod/i.test(ua) || (/macintosh/i.test(ua) && touch > 1)

export const pwa = {
  get: () => state,
  subscribe(l: () => void) {
    listeners.add(l)
    return () => listeners.delete(l)
  },

  /** Chamado uma vez na abertura do site. `register`: só no build de produção. */
  start(register = import.meta.env.PROD) {
    const standalone = isStandalone()
    set({ standalone, ios: !standalone && isIos() })
    window.addEventListener('beforeinstallprompt', (e) => {
      e.preventDefault() // o convite sai do botão do site, não de um aviso do navegador
      installEvent = e as InstallEvent
      set({ installable: true })
    })
    window.addEventListener('appinstalled', () => {
      installEvent = null
      set({ installable: false, standalone: true, ios: false })
    })
    if (register && 'serviceWorker' in navigator) {
      // depois que a página carregou: o service worker não disputa a rede com ela
      const go = () => void registerWorker()
      if (document.readyState === 'complete') go()
      else window.addEventListener('load', go, { once: true })
    }
  },

  /** Abre o convite do navegador. Devolve se o jogador instalou. */
  async install(): Promise<boolean> {
    const e = installEvent
    if (!e) return false
    await e.prompt()
    const { outcome } = await e.userChoice
    installEvent = null
    set({ installable: false })
    return outcome === 'accepted'
  },

  /** Troca para a versão nova; a página recarrega quando ela assume. */
  applyUpdate() {
    if (!waiting) return
    updating = true
    waiting.postMessage('skip-waiting')
  },
}

async function registerWorker() {
  let reg: ServiceWorkerRegistration
  try {
    reg = await navigator.serviceWorker.register('/sw.js', { scope: '/' })
  } catch {
    return // sem service worker, o site funciona como antes
  }
  // a primeira instalação não é "versão nova": só avisa quando já havia uma controlando a página
  const found = (w: ServiceWorker | null) => {
    if (w && navigator.serviceWorker.controller) {
      waiting = w
      set({ update: true })
    }
  }
  found(reg.waiting)
  reg.addEventListener('updatefound', () => {
    const w = reg.installing
    w?.addEventListener('statechange', () => w.state === 'installed' && found(w))
  })
  // a primeira instalação também troca o controle (clients.claim): essa não recarrega
  navigator.serviceWorker.addEventListener('controllerchange', () => {
    if (!updating) return
    updating = false
    location.reload()
  })
  // um app aberto por dias também procura versão nova
  setInterval(() => void reg.update().catch(() => {}), 60 * 60 * 1000)
}

export const usePwa = () => useSyncExternalStore(pwa.subscribe, pwa.get, pwa.get)
