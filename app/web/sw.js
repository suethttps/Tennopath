/*
 * Service worker do Tennos Path. O build (plugin `pwa` em vite.config.ts) troca __VERSION__ e
 * __PRECACHE__ e publica o resultado em /sw.js; uma versão nova do site é um sw.js novo.
 *
 * O que fica guardado no aparelho:
 * - as telas do site (HTML, JS, CSS, fontes e ícones): abrem sem internet;
 * - os dados do jogo (`/api/mastery`, `/api/items`, `/api/drops`, `/api/arsenal`, `/api/mods`):
 *   saem do cache na hora e se atualizam em segundo plano;
 * - as imagens dos itens, do servidor da DE, até MAX_IMAGES (o endereço muda quando a imagem muda).
 *
 * Nunca passa pelo cache: conta, login e progresso (`/api/auth`, `/api/progress`, `/api/account`),
 * nem nada que não seja GET.
 *
 * Também mostra os avisos de rotação (Web Push): o back manda `{title, body, url, tag}`, e tocar
 * na notificação abre a página (ou volta para a aba que já está aberta).
 */

const VERSION = '__VERSION__'
/** @type {string[]} */
const PRECACHE = __PRECACHE__

const SHELL = `shell-${VERSION}`
// dados de outra versão do site podem ter outro formato: vão embora com ela
const DATA = `data-${VERSION}`
const IMAGES = 'images-v1'
const MAX_IMAGES = 1500
const KEEP = [SHELL, DATA, IMAGES]

/** Só dados públicos do jogo, iguais para todo mundo. */
const DATA_ROUTES = /^\/api\/((mastery|drops|arsenal|mods)$|items\/)/
const IMAGE_HOSTS = ['https://content.warframe.com']
/** Rede lenta: depois disso a tela sai do cache. */
const PAGE_TIMEOUT = 3500

self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(SHELL).then((cache) => cache.addAll(PRECACHE)))
})

self.addEventListener('activate', (event) => {
  event.waitUntil(
    (async () => {
      for (const key of await caches.keys()) if (!KEEP.includes(key)) await caches.delete(key)
      await self.clients.claim()
    })(),
  )
})

// a página pede para a versão nova assumir (botão "Atualizar")
self.addEventListener('message', (event) => {
  if (event.data === 'skip-waiting') self.skipWaiting()
})

self.addEventListener('push', (event) => {
  let data = {}
  try {
    data = event.data ? event.data.json() : {}
  } catch {
    // sem JSON: mostra o aviso padrão
  }
  const title = data.title || 'Tennos Path'
  event.waitUntil(
    self.registration.showNotification(title, {
      body: data.body || '',
      tag: data.tag || 'rotation',
      icon: '/brand/icon-192.png',
      data: { url: data.url || '/rotation' },
    }),
  )
})

self.addEventListener('notificationclick', (event) => {
  event.notification.close()
  const url = new URL(event.notification.data?.url || '/rotation', self.location.origin).href
  event.waitUntil(
    (async () => {
      const open = await self.clients.matchAll({ type: 'window', includeUncontrolled: true })
      const tab = open.find((c) => c.url === url) || open[0]
      if (tab) {
        await tab.focus()
        if (tab.url !== url && 'navigate' in tab) await tab.navigate(url)
        return
      }
      await self.clients.openWindow(url)
    })(),
  )
})

self.addEventListener('fetch', (event) => {
  const req = event.request
  if (req.method !== 'GET') return
  const url = new URL(req.url)

  if (url.origin === self.location.origin) {
    if (req.mode === 'navigate') return event.respondWith(page(req))
    if (url.pathname.startsWith('/api/')) {
      if (DATA_ROUTES.test(url.pathname)) event.respondWith(staleWhileRevalidate(event, req))
      return
    }
    if (url.pathname.startsWith('/assets/') || PRECACHE.includes(url.pathname)) event.respondWith(cacheFirst(req))
    return
  }
  if (IMAGE_HOSTS.includes(url.origin) && req.destination === 'image') event.respondWith(image(req))
})

/** Telas: da rede, para pegar a versão do dia; sem rede (ou rede lenta), a guardada. */
async function page(req) {
  const cache = await caches.open(SHELL)
  const shell = await cache.match('/')
  const network = fetch(req)
  if (!shell) return network
  network.catch(() => {}) // se o cache ganhar, a falha da rede não importa
  const timeout = new Promise((resolve) => setTimeout(() => resolve(shell), PAGE_TIMEOUT))
  try {
    return await Promise.race([network.then((res) => (res.ok ? res : shell)), timeout])
  } catch {
    return shell
  }
}

async function cacheFirst(req) {
  const cache = await caches.open(SHELL)
  const hit = await cache.match(req)
  if (hit) return hit
  const res = await fetch(req)
  if (res.ok) await cache.put(req, res.clone())
  return res
}

/** Dados do jogo: o que está guardado sai na hora, e a rede atualiza para a próxima vez. */
async function staleWhileRevalidate(event, req) {
  const cache = await caches.open(DATA)
  const hit = await cache.match(req)
  const network = fetch(req).then(async (res) => {
    if (res.ok) await cache.put(req, res.clone())
    return res
  })
  if (!hit) return network
  event.waitUntil(network.catch(() => {}))
  return hit
}

let puts = 0
/**
 * Imagens da DE. A tag <img> pede sem CORS, e uma resposta opaca ocupa muito mais espaço na cota
 * do navegador; o servidor da DE libera CORS, então o pedido sai com CORS e a resposta é normal.
 */
async function image(req) {
  const cache = await caches.open(IMAGES)
  const hit = await cache.match(req.url)
  if (hit) return hit
  let res
  try {
    res = await fetch(req.url, { mode: 'cors', credentials: 'omit' })
  } catch {
    return fetch(req) // sem CORS: só não guarda
  }
  if (res.ok) {
    await cache.put(req.url, res.clone())
    if (++puts % 50 === 0) await trim(cache)
  }
  return res
}

/** As mais antigas saem primeiro. */
async function trim(cache) {
  const keys = await cache.keys()
  for (const key of keys.slice(0, Math.max(0, keys.length - MAX_IMAGES))) await cache.delete(key)
}
