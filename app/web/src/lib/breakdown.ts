/** Mastery points by source, with the lines and the order of the game's profile. */
import { MASTERY_CATEGORIES } from '../components/labels'
import type { MasteryCatalog } from '../types'
import { withoutFounders } from './founders'
import type { Text } from './i18n'
import { rankFromXp } from './mastery'
import type { Progress } from './progress'
import { INTRINSICS, INTRINSIC_XP, tallyIntrinsics, tallyNodes } from './starChart'

/** Categories that the game counts together. They work in the address too: `/arsenal?c=companions`. */
const CATEGORY_GROUPS: Record<string, string[]> = { companions: ['moa', 'hound', 'beast'] }

/** `?c=` of the Arsenal → the categories it shows. `null` = all of them. */
export function categoriesOf(param: string | null): string[] | null {
  if (param === null) return null
  return CATEGORY_GROUPS[param] ?? (MASTERY_CATEGORIES.some((c) => c.id === param) ? [param] : null)
}

export type BreakdownLine = { label: Text; to: string; xp: number }

export function breakdown({ items, nodes }: MasteryCatalog, p: Progress): { groups: BreakdownLine[][]; total: number } {
  const xp = new Map<string, number>()
  for (const i of items) if (p.items[i.unique_name] === 'mastered') xp.set(i.category, (xp.get(i.category) ?? 0) + i.mastery_xp)

  const line = (id: string, label: Text): BreakdownLine => ({
    label,
    to: `/arsenal?c=${id}`,
    xp: (CATEGORY_GROUPS[id] ?? [id]).reduce((sum, c) => sum + (xp.get(c) ?? 0), 0),
  })
  const intrinsics = (at: number, id: string, label: Text): BreakdownLine => ({
    label,
    to: `/planets?v=intrinsics#${id}`,
    xp: INTRINSICS[at]!.classes.reduce((sum, c) => sum + (p.intrinsics[c.id] ?? 0) * INTRINSIC_XP, 0),
  })

  const groups = [
    [
      line('warframe', ['Warframes', 'Warframes']),
      line('primary', ['Armas primárias', 'Primary Weapons']),
      line('secondary', ['Armas secundárias', 'Secondary Weapons']),
      line('melee', ['Armas corpo a corpo', 'Melee Weapons']),
      line('kitgun', ['Kitguns', 'Kitguns']),
      line('zaw', ['Zaws', 'Zaws']),
    ],
    [
      { label: ['Missões', 'Missions'] as Text, to: '/planets', xp: tallyNodes(nodes, p.nodes).xp },
      { label: ['Missões do Steel Path', 'The Steel Path Missions'] as Text, to: '/planets?v=steel', xp: tallyNodes(nodes, p.steel).xp },
      intrinsics(0, 'railjack', ['Intrínsecos de Railjack', 'Railjack Intrinsics']),
      intrinsics(1, 'drifter', ['Intrínsecos do Drifter', 'Drifter Intrinsics']),
    ],
    [
      line('sentinel', ['Sentinelas', 'Sentinels']),
      line('companion', ['Armas de Sentinela', 'Sentinel Weapons']),
      line('companions', ['Companheiros', 'Companions']),
    ],
    [
      line('archwing', ['Archwing', 'Archwing']),
      line('archgun', ['Archgun', 'Archgun']),
      line('archmelee', ['Archmelee', 'Archmelee']),
      line('amp', ['Amps', 'Amps']),
      line('kdrive', ['K-Drives', 'K-Drives']),
      line('necramech', ['Necramechs', 'Necramechs']),
      line('plexus', ['Plexus', 'Plexus']),
    ],
  ]
  return { groups, total: groups.flat().reduce((sum, l) => sum + l.xp, 0) }
}

/** The whole picture in a few numbers: items mastered, points, rank and what is left. */
export function summary(catalog: MasteryCatalog, p: Progress) {
  const items = withoutFounders(catalog.items, p.founders, p.items)
  const { total: xp, groups } = breakdown(catalog, p)
  const everything =
    items.reduce((sum, i) => sum + i.mastery_xp, 0) + 2 * tallyNodes(catalog.nodes, {}).totalXp + tallyIntrinsics(p.intrinsics).totalXp
  return {
    mastered: items.filter((i) => p.items[i.unique_name] === 'mastered').length,
    items: items.length,
    xp,
    left: everything - xp,
    rank: rankFromXp(xp),
    groups,
  }
}

/** MR reached with what is marked. Items that need a higher one are flagged until the player gets there. */
export const playerRank = (catalog: MasteryCatalog, p: Progress): number => rankFromXp(breakdown(catalog, p).total).rank
