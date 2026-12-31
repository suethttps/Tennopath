/**
 * Progresso do jogador (o que tem, o que já mestrou, os mods coletados), salvo neste
 * navegador (`localStorage`). Sem conta fica só aqui; com conta, `account.ts` sincroniza
 * com o servidor. Exportar/importar serve de backup.
 */
import { useSyncExternalStore } from 'react'

export type ItemStatus = 'owned' | 'mastered'

export type Progress = {
  version: 1
  /** The MR players used to type in. The site now works it out (`playerRank`); kept for old saves and backups. */
  mr: number | null
  /** uniqueName → status. Ausente = não tem. */
  items: Record<string, ItemStatus>
  /** Item → parts the player already has. Only for unfinished items: owned means all of them. */
  parts: Record<string, string[]>
  /** uniqueName dos mods que o jogador tem. */
  mods: Record<string, true>
  /** Missões completas no mapa normal e no Steel Path (id do nó). */
  nodes: Record<string, true>
  steel: Record<string, true>
  /** Rank de cada classe de Intrínseco (1 a 10). Ausente = 0. */
  intrinsics: Record<string, number>
  /**
   * Mostrar os itens dos pacotes de Fundador (Excalibur, Lato e Skana Prime). Quem tem esses
   * itens tem maestria que os outros não conseguem mais: por isso vai junto com a conta.
   */
  founders: boolean
  /** `vendor/item` → when it was bought. Whether it still counts depends on the vendor (`rotation.ts`). */
  bought: Record<string, string>
  updated_at: string | null
}

export const STORAGE_KEY = 'tennospath:progress:v1'
/** Chave de quando o site se chamava BuildsFrame: migrada na primeira leitura. */
export const LEGACY_STORAGE_KEY = 'buildsframe:progress:v1'

export const emptyProgress = (): Progress => ({ version: 1, mr: null, items: {}, parts: {}, mods: {}, nodes: {}, steel: {}, intrinsics: {}, founders: false, bought: {}, updated_at: null })

/** Warframe → the companion that comes with it, which ranks up and gives mastery on its own. */
const BUNDLED_PETS: Record<string, string> = {
  '/Lotus/Powersuits/Khora/Khora': '/Lotus/Powersuits/Khora/Kavat/KhoraKavatPowerSuit', // Venari
  '/Lotus/Powersuits/Khora/KhoraPrime': '/Lotus/Powersuits/Khora/Kavat/KhoraPrimeKavatPowerSuit', // Venari Prime
  '/Lotus/Powersuits/Brysko/Brysko': '/Lotus/Powersuits/Brysko/Hound/BryskoHoundSuit', // Laika
}

/** Getting or losing the warframe does the same to its pet. A mastered pet stays mastered. */
function syncPet(items: Record<string, ItemStatus>, warframe: string, had: boolean) {
  const pet = BUNDLED_PETS[warframe]
  const has = items[warframe] !== undefined
  if (!pet || has === had || items[pet] === 'mastered') return
  if (has) items[pet] = 'owned'
  else delete items[pet]
}

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v)

/** Backups antigos não têm os campos do mapa: ausente = vazio. */
function parseSet(v: unknown): Record<string, true> {
  const entries = isObject(v) ? Object.entries(v).filter(([, on]) => on === true) : []
  return Object.fromEntries(entries.map(([k]) => [k, true as const]))
}

function parseParts(v: unknown, items: Record<string, ItemStatus>): Record<string, string[]> {
  const out: Record<string, string[]> = {}
  for (const [item, list] of isObject(v) ? Object.entries(v) : []) {
    if (!item.startsWith('/') || items[item] || !Array.isArray(list)) continue
    const parts = [...new Set(list.filter((x): x is string => typeof x === 'string' && x.startsWith('/')))]
    if (parts.length > 0) out[item] = parts
  }
  return out
}

function parseRanks(v: unknown): Record<string, number> {
  const valid = (n: unknown): n is number => typeof n === 'number' && Number.isInteger(n) && n >= 1 && n <= 10
  return isObject(v) ? Object.fromEntries(Object.entries(v).filter((e): e is [string, number] => valid(e[1]))) : {}
}

function parseBought(v: unknown): Record<string, string> {
  const valid = (at: unknown): at is string => typeof at === 'string' && !Number.isNaN(Date.parse(at))
  return isObject(v) ? Object.fromEntries(Object.entries(v).filter((e): e is [string, string] => e[0].includes('/') && valid(e[1]))) : {}
}

/** Valida o JSON (salvo ou importado). Erro = formato inválido. */
export function parseProgress(value: unknown): Progress {
  if (!isObject(value) || value.version !== 1 || !isObject(value.items) || !isObject(value.mods)) {
    throw new Error('arquivo de progresso inválido')
  }
  const items: Record<string, ItemStatus> = {}
  for (const [k, v] of Object.entries(value.items)) {
    if (k.startsWith('/') && (v === 'owned' || v === 'mastered')) items[k] = v
  }
  const mods: Record<string, true> = {}
  for (const [k, v] of Object.entries(value.mods)) if (k.startsWith('/') && v === true) mods[k] = true
  const mr = typeof value.mr === 'number' && Number.isInteger(value.mr) && value.mr >= 0 && value.mr <= 60 ? value.mr : null
  return {
    version: 1,
    mr,
    items,
    parts: parseParts(value.parts, items),
    mods,
    nodes: parseSet(value.nodes),
    steel: parseSet(value.steel),
    intrinsics: parseRanks(value.intrinsics),
    // backups de antes da opção não têm o campo: escondido
    founders: value.founders === true,
    bought: parseBought(value.bought),
    updated_at: typeof value.updated_at === 'string' ? value.updated_at : null,
  }
}

const unionSet = (a: Record<string, true>, b: Record<string, true>) => ({ ...a, ...b })

/**
 * Junta dois progressos sem perder nada que foi marcado: mestrado vence ter, partes e
 * conjuntos se unem, o maior rank de Intrínseco e o maior MR ficam. Se um dos dois mostra os
 * itens de Fundador, o resultado também mostra.
 */
export function mergeProgress(a: Progress, b: Progress): Progress {
  const items: Record<string, ItemStatus> = { ...a.items }
  for (const [k, v] of Object.entries(b.items)) if (items[k] !== 'mastered') items[k] = v
  const parts: Record<string, string[]> = {}
  for (const k of new Set([...Object.keys(a.parts), ...Object.keys(b.parts)])) {
    if (!items[k]) parts[k] = [...new Set([...(a.parts[k] ?? []), ...(b.parts[k] ?? [])])]
  }
  const intrinsics = { ...a.intrinsics }
  for (const [k, v] of Object.entries(b.intrinsics)) intrinsics[k] = Math.max(intrinsics[k] ?? 0, v)
  const bought = { ...a.bought }
  for (const [k, at] of Object.entries(b.bought)) if (!bought[k] || Date.parse(at) > Date.parse(bought[k])) bought[k] = at
  const mr = a.mr === null ? b.mr : b.mr === null ? a.mr : Math.max(a.mr, b.mr)
  const updated = [a.updated_at, b.updated_at].filter((d): d is string => d !== null).sort()
  return {
    version: 1,
    mr,
    items,
    parts,
    mods: unionSet(a.mods, b.mods),
    nodes: unionSet(a.nodes, b.nodes),
    steel: unionSet(a.steel, b.steel),
    intrinsics,
    founders: a.founders || b.founders,
    bought,
    updated_at: updated.at(-1) ?? null,
  }
}

/** Texto que muda só quando as marcações mudam (ignora a data e a ordem das chaves). */
export function progressKey(p: Progress): string {
  const sorted = (v: unknown): unknown =>
    Array.isArray(v)
      ? [...v].sort().map(sorted)
      : isObject(v)
        ? Object.fromEntries(Object.keys(v).sort().map((k) => [k, sorted(v[k])]))
        : v
  return JSON.stringify(sorted({ ...p, updated_at: null }))
}

function read(): Progress {
  try {
    let raw = localStorage.getItem(STORAGE_KEY)
    const legacy = raw === null ? localStorage.getItem(LEGACY_STORAGE_KEY) : null
    if (legacy !== null) {
      localStorage.setItem(STORAGE_KEY, legacy)
      localStorage.removeItem(LEGACY_STORAGE_KEY)
      raw = legacy
    }
    return raw ? parseProgress(JSON.parse(raw)) : emptyProgress()
  } catch {
    return emptyProgress()
  }
}

let current: Progress = read()
/** `false` quando o navegador recusou gravar (modo privado, cota cheia). */
let persisted = true
const listeners = new Set<() => void>()

function emit() {
  for (const l of listeners) l()
}

function write(next: Progress) {
  current = { ...next, updated_at: new Date().toISOString() }
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(current))
    persisted = true
  } catch {
    persisted = false
  }
  emit()
}

// outra aba mudou o progresso
if (typeof window !== 'undefined') {
  window.addEventListener('storage', (e) => {
    if (e.key === STORAGE_KEY) {
      current = read()
      emit()
    }
  })
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

/** Já marcou alguma coisa (ou informou o MR). */
export const hasProgress = (p: Progress) =>
  p.mr !== null ||
  p.founders || [p.items, p.parts, p.mods, p.nodes, p.steel, p.intrinsics, p.bought].some((marks) => Object.keys(marks).length > 0)

export function useProgress(): Progress {
  return useSyncExternalStore(subscribe, () => current)
}

export const progress = {
  get: () => current,
  /** Avisa a cada mudança (a sincronização da conta usa). */
  subscribe,
  isPersisted: () => persisted,
  /** `null` = não tem. Mestrado implica ter. */
  setItem(uniqueName: string, status: ItemStatus | null) {
    const items = { ...current.items }
    const parts = { ...current.parts }
    if (status) items[uniqueName] = status
    else delete items[uniqueName]
    // owned means every part, and not owned starts over
    delete parts[uniqueName]
    syncPet(items, uniqueName, current.items[uniqueName] !== undefined)
    write({ ...current, items, parts })
  },
  /** Checks one part. With `all` the item becomes owned; without one of them it no longer is. */
  setPart(uniqueName: string, part: string, has: boolean, all: string[]) {
    if (current.items[uniqueName] === 'mastered') return
    const before = current.items[uniqueName] ? all : (current.parts[uniqueName] ?? [])
    const mine = all.filter((x) => (x === part ? has : before.includes(x)))
    const items = { ...current.items }
    const parts = { ...current.parts }
    delete items[uniqueName]
    delete parts[uniqueName]
    if (mine.length === all.length) items[uniqueName] = 'owned'
    else if (mine.length > 0) parts[uniqueName] = mine
    syncPet(items, uniqueName, current.items[uniqueName] !== undefined)
    write({ ...current, items, parts })
  },
  setMod(uniqueName: string, owned: boolean) {
    const mods = { ...current.mods }
    if (owned) mods[uniqueName] = true
    else delete mods[uniqueName]
    write({ ...current, mods })
  },
  /** Marca ou desmarca missões do mapa normal ou do Steel Path. */
  setNodes(mode: 'normal' | 'steel', ids: string[], done: boolean) {
    const key = mode === 'steel' ? 'steel' : 'nodes'
    const next = { ...current[key] }
    for (const id of ids) {
      if (done) next[id] = true
      else delete next[id]
    }
    write({ ...current, [key]: next })
  },
  setIntrinsic(id: string, rank: number) {
    const intrinsics = { ...current.intrinsics }
    if (rank > 0) intrinsics[id] = rank
    else delete intrinsics[id]
    write({ ...current, intrinsics })
  },
  /** Marks a purchase from a vendor with a rotating stock, as of now. */
  setBought(key: string, on: boolean) {
    const bought = { ...current.bought }
    if (on) bought[key] = new Date().toISOString()
    else delete bought[key]
    write({ ...current, bought })
  },
  /** Mostrar ou esconder os itens dos pacotes de Fundador. */
  setFounders(founders: boolean) {
    write({ ...current, founders })
  },
  /** JSON para baixar como backup. */
  exportJson: () => JSON.stringify(current, null, 2),
  /** Substitui o progresso pelo do arquivo. Lança erro se o formato for inválido. */
  importJson(text: string) {
    const next = parseProgress(JSON.parse(text))
    write(next)
    return next
  },
  reset() {
    write(emptyProgress())
  },
  /** Troca tudo pelo progresso que veio do servidor (sem mudar a data dele). */
  replace(next: Progress) {
    current = next
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(current))
      persisted = true
    } catch {
      persisted = false
    }
    emit()
  },
  /** Relê do `localStorage` (testes). */
  reload() {
    current = read()
    emit()
  },
}
