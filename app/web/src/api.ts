import { getLang } from './lib/i18n'
import type { Drops, Item, MasteryCatalog, Vendors } from './types'

export type Health = { status: string; version: string }

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
    /** O JSON da resposta (ex.: o progresso do servidor num 409). */
    public body?: unknown,
  ) {
    super(message)
  }
}

export async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`/api${path}`, {
    ...init,
    headers: init?.body ? { 'Content-Type': 'application/json' } : undefined,
  })
  if (!res.ok) {
    let message = `${res.status} ${res.statusText}`
    let body: unknown
    try {
      body = await res.json()
      const error = (body as { error?: unknown } | null)?.error
      if (typeof error === 'string') message = error
    } catch {
      // corpo sem JSON: fica a mensagem do status
    }
    throw new ApiError(res.status, message, body)
  }
  return (res.status === 204 ? undefined : res.json()) as Promise<T>
}

const q = encodeURIComponent
/** O back responde em português por padrão. */
const locale = () => (getLang() === 'en' ? '?locale=en' : '')

/** The page and the mastery line ask for the catalog together: one request serves both. */
let catalog: Promise<MasteryCatalog> | undefined

export const api = {
  health: () => request<Health>('/health'),
  item: (uniqueName: string) => request<Item>(`/items${uniqueName}${locale()}`),
  /** Tudo que dá maestria, com update e regiões. Sem idioma: a resposta já traz os dois nomes (`name` e `name_en`). */
  mastery: () =>
    (catalog ??= request<MasteryCatalog>('/mastery').finally(() => {
      catalog = undefined
    })),
  /** What the vendors with a rotating stock have now. Both names come in the answer. */
  vendors: () => request<Vendors>('/vendors'),
  /** Onde cai um warframe, arma (e suas partes) ou mod. */
  drops: (uniqueName: string) => request<Drops>(`/drops?for=${q(uniqueName)}`),
  /** Onde cai algo pelo nome em inglês da tabela (ex.: uma relíquia). */
  dropsByName: (name: string) => request<Drops>(`/drops?name=${q(name)}`),
}
