import { useMemo, useState } from 'react'
import { Link, useSearchParams } from 'react-router'
import { api } from '../api'
import { ProgressPanel } from '../components/Backup'
import { MASTERY_CATEGORIES } from '../components/labels'
import { GroupButton } from '../components/GroupButton'
import { ItemDrawer, MasteryCard } from '../components/MasteryCard'
import { SidePicker } from '../components/SidePicker'
import { AsyncView, useAsync } from '../components/ui'
import { categoriesOf, playerRank } from '../lib/breakdown'
import { t, tr, useLang } from '../lib/i18n'
import { withoutFounders } from '../lib/founders'
import { byName, matchesName } from '../lib/names'
import { progress, useProgress } from '../lib/progress'
import { tallyIntrinsics, tallyNodes } from '../lib/starChart'
import { STATUS_FILTERS, matchesStatus, type StatusFilter } from '../lib/statusFilter'
import type { MasteryCatalog, MasteryItem } from '../types'

type Sort = 'name' | 'mr' | 'xp'

const PAGE = 120

/** `/arsenal`: tudo que se sobe de rank, o que o jogador tem e o que já mestrou. */
export default function Arsenal() {
  const all = useAsync(() => api.mastery(), [])
  return (
    <>
      <div className="page-head">
        <div>
          <div className="kicker">Arsenal</div>
          <h1>{t('O que falta mestrar', 'What’s left to master')}</h1>
          <p>
            {t(
              'Marque o que você já tem e o que já mestrou. O site mostra o que falta, quanto XP de maestria isso vale e onde cada item cai, pela tabela de drops oficial da DE.',
              'Mark what you own and what you have mastered. The site shows what is left, how much mastery XP it is worth and where each item drops, from DE’s official drop table.',
            )}
          </p>
        </div>
      </div>
      <AsyncView state={all}>{(catalog) => <MasteryBoard catalog={catalog} />}</AsyncView>
    </>
  )
}

function MasteryBoard({ catalog }: { catalog: MasteryCatalog }) {
  const { items: catalogItems, nodes } = catalog
  const p = useProgress()
  const founders = useMemo(() => catalogItems.filter((i) => i.founder).length, [catalogItems])
  // escondidos, os de Fundador também saem das contas: ninguém consegue mais esses itens
  const items = useMemo(() => withoutFounders(catalogItems, p.founders, p.items), [catalogItems, p.founders, p.items])
  const lang = useLang()
  // in the address, so the mastery breakdown can link to a category
  const [params, setParams] = useSearchParams()
  const param = params.get('c')
  const categories = useMemo(() => categoriesOf(param), [param])
  const [filter, setFilter] = useState<StatusFilter>('todo')
  const [query, setQuery] = useState('')
  const [sort, setSort] = useState<Sort>('name')
  const [limit, setLimit] = useState(PAGE)
  const [open, setOpen] = useState<MasteryItem | null>(null)

  const byCat = useMemo(() => {
    const out = new Map<string, { total: number; owned: number; mastered: number }>()
    for (const i of items) {
      const c = out.get(i.category) ?? { total: 0, owned: 0, mastered: 0 }
      const st = p.items[i.unique_name]
      c.total++
      if (st) c.owned++
      if (st === 'mastered') c.mastered++
      out.set(i.category, c)
    }
    return out
  }, [items, p.items])

  const q = query.trim().toLowerCase()
  const visible = useMemo(
    () =>
      items
        .filter(
          (i) =>
            (!categories || categories.includes(i.category)) &&
            matchesStatus(filter, p.items[i.unique_name]) &&
            (!q || matchesName(i, q)),
        )
        .sort((a, b) =>
          sort === 'mr'
            ? a.mastery_req - b.mastery_req || byName(a, b)
            : sort === 'xp'
              ? b.mastery_xp - a.mastery_xp || byName(a, b)
              : byName(a, b),
        ),
    [items, categories, filter, q, sort, p.items, lang],
  )
  // o resto da maestria: mapa, Steel Path e Intrínsecos
  const others = [
    { to: '/planets', label: t('Mapa normal', 'Normal star chart'), n: tallyNodes(nodes, p.nodes) },
    { to: '/planets?v=steel', label: 'Steel Path', n: tallyNodes(nodes, p.steel) },
    { to: '/planets?v=intrinsics', label: t('Intrínsecos', 'Intrinsics'), n: tallyIntrinsics(p.intrinsics) },
  ]
  const mr = useMemo(() => playerRank(catalog, p), [catalog, p])
  const mastered = [...byCat.values()].reduce((n, c) => n + c.mastered, 0)
  const owned = [...byCat.values()].reduce((n, c) => n + c.owned, 0)
  const current = categories
    ? MASTERY_CATEGORIES.filter((c) => categories.includes(c.id))
        .map((c) => tr(c.label))
        .join(', ')
    : t('Todos os itens', 'All items')
  const shown = { total: 0, mastered: 0 }
  for (const [id, c] of byCat) {
    if (categories && !categories.includes(id)) continue
    shown.total += c.total
    shown.mastered += c.mastered
  }

  return (
    <div className="mastery">
      <SidePicker
        title={t('Categorias', 'Categories')}
        current={current}
        detail={t(`${shown.mastered}/${shown.total} mestrados`, `${shown.mastered}/${shown.total} mastered`)}
        progress={shown.total ? shown.mastered / shown.total : 0}
      >
      <aside className="side">
        <nav className="panel groups" aria-label={t('Categorias', 'Categories')}>
          <h3>{t('Itens', 'Items')}</h3>
          <ul>
            {[{ id: 'all', label: ['Todos', 'All'] as const }, ...MASTERY_CATEGORIES].map((c) => {
              const n = c.id === 'all' ? { total: items.length, owned, mastered } : byCat.get(c.id)
              if (!n?.total) return null
              return (
                <li key={c.id}>
                  <GroupButton
                    label={tr(c.label)}
                    tally={n}
                    pressed={categories ? categories.includes(c.id) : c.id === 'all'}
                    onClick={() => {
                      setParams(c.id === 'all' ? {} : { c: c.id })
                      setLimit(PAGE)
                    }}
                  />
                </li>
              )
            })}
          </ul>
          <h3>{t('Mapa e Intrínsecos', 'Star chart and intrinsics')}</h3>
          <ul>
            {others.map((o) => (
              <li key={o.to}>
                <Link className="group" to={o.to}>
                  <span>{o.label} ›</span>
                  <span className="num">
                    {o.n.done}/{o.n.total}
                  </span>
                  <span className="bar" aria-hidden="true">
                    <i style={{ width: `${o.n.total ? (o.n.done / o.n.total) * 100 : 0}%` }} />
                  </span>
                </Link>
              </li>
            ))}
          </ul>
        </nav>
        <ProgressPanel />
      </aside>
      </SidePicker>

      <div className="workbench">
        <div className="toolbar">
          <input
            className="input"
            type="search"
            placeholder={t('Buscar pelo nome…', 'Search by name…')}
            aria-label={t('Buscar', 'Search')}
            value={query}
            onChange={(e) => {
              setQuery(e.target.value)
              setLimit(PAGE)
            }}
          />
        </div>
        <div className="toolbar">
          <div className="chips-filter" role="group" aria-label="Status">
            {STATUS_FILTERS.map((f) => (
              <button
                key={f.id}
                className="chip-btn"
                aria-pressed={filter === f.id}
                onClick={() => {
                  setFilter(f.id)
                  setLimit(PAGE)
                }}
              >
                {tr(f.label)}
              </button>
            ))}
          </div>
          <label className="sort">
            {t('Ordenar', 'Sort')}
            <select className="input" value={sort} onChange={(e) => setSort(e.target.value as Sort)} aria-label={t('Ordenar', 'Sort')}>
              <option value="name">{t('Nome', 'Name')}</option>
              <option value="mr">{t('MR exigido', 'Required MR')}</option>
              <option value="xp">{t('XP de maestria', 'Mastery XP')}</option>
            </select>
          </label>
          {founders > 0 && (
            <label
              className="sort founders-toggle"
              title={t(
                'Excalibur, Lato e Skana Prime só vieram nos pacotes de Fundador (2012–2013) e não dá mais para conseguir. Escondidos, ficam fora das contas do que falta.',
                'Excalibur, Lato and Skana Prime only came in the Founders packs (2012–2013) and can no longer be obtained. While hidden, they are left out of what is left.',
              )}
            >
              <input
                type="checkbox"
                checked={p.founders}
                onChange={(e) => {
                  progress.setFounders(e.target.checked)
                  setLimit(PAGE)
                }}
              />
              {t('Revelar itens do pacote de Fundador', 'Show Founders pack items')}
              <span className="num">{founders}</span>
            </label>
          )}
          <span className="muted count">{visible.length} {t('itens', 'items')}</span>
        </div>

        {visible.length === 0 ? (
          <div className="panel empty">{filter === 'todo' ? t('Tudo mestrado aqui. 🎉', 'Everything here is mastered. 🎉') : t('Nada encontrado.', 'Nothing found.')}</div>
        ) : (
          <div className="grid-items mastery-grid">
            {visible.slice(0, limit).map((i) => (
              <MasteryCard
                key={i.unique_name}
                item={i}
                xp={i.mastery_xp}
                status={p.items[i.unique_name]}
                mr={mr}
                onOpen={() => setOpen(i)}
              />
            ))}
          </div>
        )}
        {visible.length > limit && (
          <button className="btn ghost more" onClick={() => setLimit(limit + PAGE)}>
            {t('Mostrar mais', 'Show more')} ({visible.length - limit})
          </button>
        )}
      </div>

      {open && <ItemDrawer item={open} stats={open.buildable} xp={open.mastery_xp} status={p.items[open.unique_name]} mr={mr} onClose={() => setOpen(null)} />}
    </div>
  )
}
