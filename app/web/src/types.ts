/** Formatos devolvidos pelo back (que repassa o data_warframe). */

export type Category = 'warframe' | 'primary' | 'secondary' | 'melee'

export type Polarity =
  | 'madurai'
  | 'vazarin'
  | 'naramon'
  | 'zenurik'
  | 'unairu'
  | 'penjaga'
  | 'umbra'
  | 'universal'
  | 'any'

export type ArsenalItem = {
  unique_name: string
  name: string
  /** Nome em inglês: o da wiki e da tabela de drops. */
  name_en: string
  category: Category
  image: string | null
  mastery_req: number
  weapon_class: string | null
  /** Rank máximo (30; 40 nas Kuva/Tenet...). Define o XP de maestria. */
  max_rank: number | null
  /** Página no warframe.market; só os trocáveis têm. */
  market?: string | null
}

/** Item de `GET /api/mastery`: tudo que dá maestria, não só o que o arsenal lista. */
export type MasteryItem = Omit<ArsenalItem, 'category'> & {
  category: string
  /** XP de maestria no rank máximo. */
  mastery_xp: number
  /** Tem página de atributos (`/item`). */
  buildable: boolean
  /** Id em `updates`; `null` = a wiki não informa. */
  update: string | null
  /** Ver `lib/regions.ts`. */
  regions: string[]
  /** Some part only comes from relics that no longer drop. */
  vaulted?: boolean
  /** Só vinha nos pacotes de Fundador (2012–2013): não dá mais para conseguir. */
  founder?: boolean
  /** Empty = not built from parts. Missing = the service has not synced the recipes yet. */
  parts?: ItemPart[] | null
}

/** Blueprint or component of an item. */
export type ItemPart = {
  id: string
  /** `null` = the item's own blueprint. */
  name: string | null
  name_en: string | null
  count: number
  /** Página no warframe.market; só as partes trocáveis têm. */
  market?: string | null
}

export type GameUpdate = { id: string; name: string; number: string; released: string }

/** Missão ou Junção do mapa que dá XP de maestria. */
export type StarNode = {
  id: string
  name: string
  planet: string
  mission_type: string
  mastery_xp: number
  min_level: number
  max_level: number
}

export type MasteryCatalog = { updates: GameUpdate[]; items: MasteryItem[]; nodes: StarNode[] }

export type Ability = { unique_name: string; name: string; description: string }

export type Item = {
  unique_name: string
  kind: 'warframe' | 'weapon'
  category: Category
  name: string
  name_en: string
  description: string | null
  passive: string | null
  mastery_req: number
  image: string | null
  stats: Record<string, unknown>
  abilities: Ability[]
  /** Página no warframe.market; só os trocáveis têm. */
  market?: string | null
}

export type EffectRank = { value: number; duration_s?: number; max_stacks?: number }

export type Effect = {
  kind: 'stat' | 'triggered' | 'text'
  template: string
  values: number[][]
  stat?: string
  unit?: 'percent' | 'seconds' | 'meters' | 'multiplier' | 'flat'
  condition?: string
  trigger?: string
  damage_types?: string[]
  ranks?: EffectRank[]
}

export type Mod = {
  unique_name: string
  name: string
  name_en: string
  description: string | null
  type: string | null
  compat_name: string | null
  polarity: Polarity | null
  rarity: string | null
  base_drain: number
  fusion_limit: number
  is_exilus: boolean
  is_augment: boolean
  image: string | null
  level_stats: string[][]
  effects: Effect[]
}

/** Uma linha da tabela de drops oficial da DE (nomes em inglês). */
export type Drop = {
  section: string
  source: string
  detail: string | null
  item: string
  rarity: string | null
  /** % do item quando a fonte dá um drop. */
  chance: number
  /** % de a fonte (inimigo) dar um drop dessa tabela. */
  source_chance: number | null
  /** Relíquias: ainda cai em alguma missão? `false` = fora de circulação. */
  relic_available?: boolean | null
  /** Relíquias: página dela no warframe.market. */
  market?: string | null
}

/** Como conseguir, segundo a wiki oficial (só armas sem drop na tabela da DE). Texto em inglês. */
export type WikiAcquisition = {
  title: string
  url: string
  paragraphs: string[]
  license: string
  source: string
}

export type Drops = { name: string; items: Drop[]; wiki?: WikiAcquisition | null }

/** An item in Baro's or Varzia's stock. */
export type VendorOffer = {
  id: string
  name: string
  name_en: string
  image: string | null
  /** Ducats (Baro) or Regal Aya (Varzia). */
  prime: number | null
  /** Credits (Baro) or Aya (Varzia). */
  regular: number | null
  /** Sold in every rotation. */
  always: boolean
}
/** Dates in milliseconds. */
export type Trader = { activation: number; expiry: number; node: string; offers: VendorOffer[] }
export type CircuitChoice = Pick<VendorOffer, 'id' | 'name' | 'name_en' | 'image'>
export type CircuitWeek = { activation: number; expiry: number; normal: CircuitChoice[]; hard: CircuitChoice[] }
/** Acrithis's weekly draw, as players reported it on the wiki. */
export type Reported = { observed: number; items: string[] }
/** One of the two Tau resources a Natahgasa offer costs. `name`: DE's, or the wiki's when DE has none. */
export type NatahCost = { name: string; name_en: string; amount: number }
export type NatahOffer = Pick<VendorOffer, 'id' | 'name' | 'name_en' | 'image'> & { quantity: number; costs: NatahCost[] }
/** Natahgasa's weekly draw, as players reported it on the wiki. */
export type NatahReport = { observed: number; offers: NatahOffer[] }
/** `GET /api/vendors`. `null` = the service has not read it yet. */
export type Vendors = {
  baro: Trader | null
  varzia: Trader | null
  circuit: CircuitWeek[]
  acrithis: Reported | null
  natahgasa?: NatahReport | null
}
