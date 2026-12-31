/**
 * Vendors with a stock that renews, and what the player already bought from them.
 *
 * A purchase is stored with its date. It counts while the vendor's current cycle is the one it
 * was made in, so marks expire by themselves, even with the site closed.
 *
 * The fixed lists below come from the official wiki (The Steel Path, Palladino, Archimedean
 * Yonta, Acrithis, Bird 3) and are kept by hand; names are DE's own. What changes with no fixed
 * calendar comes from the service (`/api/vendors`).
 */
import type { NatahReport, Reported } from '../types'
import type { Text } from './i18n'
import type { Progress } from './progress'

const HOUR = 3_600_000
export const DAY = 24 * HOUR
export const WEEK = 7 * DAY
/** A Monday at 00:00 UTC, when Teshin's 8-week rotation starts over. */
const TESHIN_EPOCH = Date.UTC(2020, 10, 16)

export const dayStart = (now: number) => Math.floor(now / DAY) * DAY
/** Weekly stocks renew on Mondays at 00:00 UTC. */
export const weekStart = (now: number) => TESHIN_EPOCH + Math.floor((now - TESHIN_EPOCH) / WEEK) * WEEK

/** `once` = bought a single time, never renews. */
export type Every = 'week' | 'day' | 'once'

export type Offer = {
  id: string
  name: Text
  price?: string
  every: Every
  /** How many can be bought per cycle, when it is more than one. */
  limit?: number
}

const offer = (every: Every, id: string, price: number | undefined, name: Text, limit?: number): Offer => ({
  id,
  name,
  price: price === undefined ? undefined : String(price),
  every,
  limit,
})
const blueprint = ([pt, en]: Text): Text => [`Diagrama: ${pt}`, `${en} Blueprint`]

export const CURRENCY = {
  teshin: ['Essência de Aço', 'Steel Essence'],
  palladino: ['Fragmento Riven', 'Riven Sliver'],
  yontaKuva: ['Adorno de Pluma do Void', 'Voidplume Pinion'],
  yonta: ['Plasma Thrax Lunar', 'Lua Thrax Plasm'],
  acrithis: ['Garra de Pathos', 'Pathos Clamp'],
  bird3: ['Reputação com a Cavia', 'Cavia Standing'],
  natahgasa: ['Recursos de Tau', 'Tau resources'],
} satisfies Record<string, Text>

const RIVEN = {
  melee: ['Mod Riven: Corpo a corpo', 'Melee Riven Mod'],
  pistol: ['Mod Riven: Pistola', 'Pistol Riven Mod'],
  rifle: ['Mod Riven: Rifle', 'Rifle Riven Mod'],
  kitgun: ['Mod Riven: Kitgun', 'Kitgun Riven Mod'],
  zaw: ['Mod Riven: Zaw', 'Zaw Riven Mod'],
  shotgun: ['Mod Riven: Escopeta', 'Shotgun Riven Mod'],
  companion: ['Mod Riven: Arma do Companheiro', 'Companion Weapon Riven Mod'],
} satisfies Record<string, Text>

/** One per week, in this order. */
const TESHIN_ROTATION: Offer[] = [
  offer('week', 'umbra-forma', 150, blueprint(['Forma Umbra', 'Umbra Forma'])),
  offer('week', 'kuva-50k', 55, ['50.000 Kuva', '50,000 Kuva']),
  offer('week', 'riven-kitgun', 75, RIVEN.kitgun),
  offer('week', 'forma-3', 75, ['3x Forma', '3x Forma']),
  offer('week', 'riven-zaw', 75, RIVEN.zaw),
  offer('week', 'endo-30k', 150, ['30.000 Endo', '30,000 Endo']),
  offer('week', 'riven-rifle', 75, RIVEN.rifle),
  offer('week', 'riven-shotgun', 75, RIVEN.shotgun),
]

/** Teshin's item of this week (`ahead` = 0) or of the next ones. */
export function teshinItem(now: number, ahead = 0): Offer {
  const weeks = (weekStart(now) - TESHIN_EPOCH) / WEEK + ahead
  const n = TESHIN_ROTATION.length
  return TESHIN_ROTATION[((weeks % n) + n) % n]
}

const glyph = (name: string, id: string) => offer('once', id, 15, [`Glifo: ${name} em Ação`, `${name} In Action Glyph`])

export const TESHIN_FIXED: Offer[] = [
  offer('week', 'riven-cipher', 20, ['Decodificador de Riven Oculto', 'Veiled Riven Cipher']),
  offer('week', 'kuva-10k', 15, ['10.000 Kuva', '10,000 Kuva'], 25),
  offer('week', 'relic-pack', 15, ['Pacote com 3 Relíquias', 'Relic Pack (3 relics)'], 25),
  offer('once', 'crania-ephemera', 85, ['Efêmera: Craniana', 'Crania Ephemera']),
  offer('once', 'trio-orbit-ephemera', 3, ['Efêmera: Trio Orbital', 'Trio Orbit Ephemera']),
  offer('once', 'counterbalance', 35, ['Counterbalance', 'Counterbalance']),
  offer('once', 'bishamo-helmet', 20, blueprint(['Elmo Bishamo', 'Bishamo Helmet'])),
  offer('once', 'bishamo-cuirass', 25, blueprint(['Traje Bishamo', 'Bishamo Cuirass'])),
  offer('once', 'bishamo-pauldrons', 15, blueprint(['Luva Bishamo', 'Bishamo Pauldrons'])),
  offer('once', 'bishamo-greaves', 25, blueprint(['Calça Bishamo', 'Bishamo Greaves'])),
  offer('once', 'noggle-teshin', 35, ['Estatueta: Teshin', 'Noggle Statue - Teshin']),
  offer('once', 'orokin-tea-set', 15, ['Conjunto de Chá Orokin', 'Orokin Tea Set']),
  glyph('Gauss', 'glyph-gauss'),
  glyph('Grendel', 'glyph-grendel'),
  glyph('Protea', 'glyph-protea'),
  glyph('Xaku', 'glyph-xaku'),
  offer('once', 'teacher-music', 25, ['Trilha sonora: O Mentor', 'The Teacher (Somachord)']),
  offer('once', 'teacher-earth', 50, ['Cena: O Mentor na Terra', 'The Teacher Earth Scene']),
  offer('once', 'teacher-dojo', 50, ['Cena: O Mentor (Dojo)', 'The Teacher Dojo Scene']),
  offer('once', 'teacher-reactor', 50, ['Cena: O Mentor (Reator)', 'The Teacher Reactor Scene']),
  offer('once', 'teacher-ship', 50, ['Cena: O Mentor (Nave)', 'The Teacher Ship Scene']),
]

export const PALLADINO: Offer[] = [
  offer('week', 'riven-mod', 10, ['Mod Riven Oculto', 'Veiled Riven Mod'], 2),
  offer('week', 'kuva', 10, ['35.000 Kuva', '35,000 Kuva']),
  offer('week', 'endo', 10, ['6.000 Endo', '6,000 Endo']),
  offer('week', 'credits', 5, ['150.000 créditos', '150,000 Credits']),
  offer('week', 'riven-transmuter', 10, ['Transmutador de Riven', 'Riven Transmuter'], 3),
  offer('week', 'riven-cipher', 10, ['Decodificador de Riven Oculto', 'Veiled Riven Cipher']),
  offer('week', 'requiem-ultimatum', 10, ['Ultimato Réquiem', 'Requiem Ultimatum']),
  ...['I', 'II', 'III', 'IV'].map((n) => offer('week', `requiem-${n}`, 10, [`Relíquia Réquiem ${n}`, `Requiem ${n} Relic`], 10)),
]

export const YONTA_WEEKLY: Offer[] = [offer('week', 'kuva', 5, ['35.000 Kuva', '35,000 Kuva'])]
export const YONTA_ONCE: Offer[] = [
  offer('once', 'voruna', 125, blueprint(['Voruna', 'Voruna'])),
  offer('once', 'voruna-chassis', 75, blueprint(['Voruna: Chassi', 'Voruna Chassis'])),
  offer('once', 'voruna-neuroptics', 75, blueprint(['Voruna: Neurovisor', 'Voruna Neuroptics'])),
  offer('once', 'voruna-systems', 75, blueprint(['Voruna: Sistemas', 'Voruna Systems'])),
  offer('once', 'sarofang', 100, blueprint(['Sarofang', 'Sarofang'])),
  offer('once', 'sarofang-blade', 50, ['Sarofang: Lâmina', 'Sarofang Blade']),
  offer('once', 'sarofang-handle', 50, ['Sarofang: Cabo', 'Sarofang Handle']),
  offer('once', 'perigale', 100, blueprint(['Perigale', 'Perigale'])),
  offer('once', 'perigale-barrel', 50, ['Perigale: Cano', 'Perigale Barrel']),
  offer('once', 'perigale-receiver', 50, ['Perigale: Receptor', 'Perigale Receiver']),
  offer('once', 'perigale-stock', 50, ['Perigale: Coronha', 'Perigale Stock']),
]

/** By the name on the wiki page where players report the weekly draw. Five of these per week. */
const ACRITHIS_WEEKLY: Record<string, Offer> = {
  'Orokin Reactor': offer('week', 'orokin-reactor', 20, blueprint(['Reator Orokin', 'Orokin Reactor'])),
  'Orokin Catalyst': offer('week', 'orokin-catalyst', 20, blueprint(['Catalisador Orokin', 'Orokin Catalyst'])),
  'Exilus Warframe Adapter': offer('week', 'exilus-warframe', 20, ['Adaptador Exilus para Warframe', 'Exilus Warframe Adapter']),
  'Exilus Weapon Adapter': offer('week', 'exilus-weapon', 20, ['Adaptador Exilus para Arma', 'Exilus Weapon Adapter']),
  'Primary Arcane Adapter': offer('week', 'arcane-primary', 25, ['Adaptador de Arcano (arma primária)', 'Primary Arcane Adapter']),
  'Secondary Arcane Adapter': offer('week', 'arcane-secondary', 25, ['Adaptador de Arcano (arma secundária)', 'Secondary Arcane Adapter']),
  Forma: offer('week', 'forma', 10, blueprint(['Forma', 'Forma'])),
  'Melee Riven Mod': offer('week', 'riven-melee', 15, RIVEN.melee),
  'Pistol Riven Mod': offer('week', 'riven-pistol', 15, RIVEN.pistol),
  'Rifle Riven Mod': offer('week', 'riven-rifle', 15, RIVEN.rifle),
  'Kitgun Riven Mod': offer('week', 'riven-kitgun', 15, RIVEN.kitgun),
  'Zaw Riven Mod': offer('week', 'riven-zaw', 15, RIVEN.zaw),
  'Shotgun Riven Mod': offer('week', 'riven-shotgun', 15, RIVEN.shotgun),
  'Companion Weapon Riven Mod': offer('week', 'riven-companion', 20, RIVEN.companion),
  '10,000 Kuva': offer('week', 'kuva', 10, ['10.000 Kuva', '10,000 Kuva']),
}
/** She sells one of 12 Arcanes per day, and nobody publishes which. */
export const ACRITHIS_DAILY: Offer[] = [offer('day', 'arcane', undefined, ['Arcano do dia', 'Arcane of the day'])]

/** What Acrithis has this week, if someone already reported it; otherwise, all it can be. */
export function acrithisWeek(reported: Reported | null | undefined, now: number): { offers: Offer[]; known: boolean } {
  const known = reported != null && reported.observed >= weekStart(now) && reported.observed <= now
  return known
    ? { known, offers: reported.items.map((n) => ACRITHIS_WEEKLY[n] ?? offer('week', n, undefined, [n, n])) }
    : { known, offers: Object.values(ACRITHIS_WEEKLY) }
}

/** A Monday at 00:00 UTC that starts Bird 3's 3-week cycle of Archon Shards. */
const BIRD3_EPOCH = Date.UTC(2022, 8, 12)
/** One per week, in this order, for 30,000 Cavia Standing (Rank 5 - Illuminate). */
const BIRD3_SHARDS: Text[] = [
  ['Fragmento de Arconte (Cerúleo)', 'Azure Archon Shard'],
  ['Fragmento de Arconte (Âmbar)', 'Amber Archon Shard'],
  ['Fragmento de Arconte (Carmesim)', 'Crimson Archon Shard'],
]

/** Bird 3's shard of this week (`ahead` = 0) or of the next ones. The mark has one id, so it renews weekly. */
export function bird3Shard(now: number, ahead = 0): Offer {
  const weeks = Math.floor((weekStart(now) - BIRD3_EPOCH) / WEEK) + ahead
  const n = BIRD3_SHARDS.length
  return offer('week', 'archon-shard', 30_000, BIRD3_SHARDS[((weeks % n) + n) % n])
}

/** Natahgasa's offers this week, if someone already reported them on the wiki. */
export function natahgasaWeek(reported: NatahReport | null | undefined, now: number): NatahReport | null {
  return reported != null && reported.observed >= weekStart(now) && reported.observed <= now ? reported : null
}

/** Relays and hubs where Baro and Varzia stay. */
const PLACES: Record<string, Text> = {
  MercuryHUB: ['Relay Larunda, Mercúrio', 'Larunda Relay, Mercury'],
  VenusHUB: ['Relay Vesper, Vênus', 'Vesper Relay, Venus'],
  EarthHUB: ['Relay Strata, Terra', 'Strata Relay, Earth'],
  SaturnHUB: ['Relay Kronia, Saturno', 'Kronia Relay, Saturn'],
  EuropaHUB: ['Relay Leonov, Europa', 'Leonov Relay, Europa'],
  ErisHUB: ['Relay Kuiper, Éris', 'Kuiper Relay, Eris'],
  PlutoHUB: ['Relay Orcus, Plutão', 'Orcus Relay, Pluto'],
  TradeHUB1: ['Bazar do Maroo, Marte', 'Maroo’s Bazaar, Mars'],
}
export const place = (node: string): Text | undefined => PLACES[node]

/** Key of a purchase in the saved progress. */
export const buyKey = (vendor: string, id: string) => `${vendor}/${id}`

export function cycleStart(every: Every, now: number): number {
  return every === 'week' ? weekStart(now) : every === 'day' ? dayStart(now) : 0
}

/** Date of the last purchase, even from an older cycle. */
export function boughtAt(p: Progress, key: string): number | null {
  const at = Date.parse(p.bought[key] ?? '')
  return Number.isNaN(at) ? null : at
}

/** Bought since the vendor's stock last renewed. */
export const isBought = (p: Progress, key: string, since: number) => (boughtAt(p, key) ?? -1) >= since

/** `3d 22h`, `5h 12min`, `12min`. */
export function countdown(ms: number): string {
  const min = Math.max(1, Math.ceil(ms / 60_000))
  const [d, h, m] = [Math.floor(min / 1440), Math.floor((min % 1440) / 60), min % 60]
  return d > 0 ? `${d}d ${h}h` : h > 0 ? `${h}h ${m}min` : `${m}min`
}
