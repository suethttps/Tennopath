import { useState } from 'react'
import { Link, useLocation } from 'react-router'
import { api } from '../api'
import { summary } from '../lib/breakdown'
import { t, tr } from '../lib/i18n'
import { rankLabel } from '../lib/mastery'
import { useMobile } from '../lib/media'
import { useProgress } from '../lib/progress'
import { formatStat } from '../lib/stats'
import type { MasteryCatalog } from '../types'
import { MasteryIcon } from './Icons'
import { Modal } from './Modal'
import { useAsync } from './ui'

const int = (n: number) => formatStat(n, 'int')

/** The pages of the menu. */
const PATHS = ['/mastery', '/arsenal', '/planets', '/regions', '/updates', '/rotation']

/** One line under the menu, on all of its pages: what is mastered and what is left. */
export function MasteryLine() {
  const { pathname } = useLocation()
  return PATHS.includes(pathname) ? <Line /> : null
}

function Line() {
  const { data, error } = useAsync(() => api.mastery(), [])
  const p = useProgress()
  const [open, setOpen] = useState(false)
  if (error) return null // the page itself tells about it
  if (!data) return <div className="mastery-line" aria-hidden="true" />
  const { mastered, items, left, rank } = summary(data, p)
  return (
    <>
      <button className="mastery-line" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        <MasteryIcon size={20} />
        <span>
          <b>{mastered}</b>/{items} <span className="wide-only">{t('itens mestrados', 'items mastered')}</span>
        </span>
        <span>≈ {rank.label}</span>
        <span className="bar" aria-hidden="true">
          <i style={{ width: `${rank.progress * 100}%` }} />
        </span>
        <span>{t(`Faltam ${int(left)} XP`, `${int(left)} XP left`)}</span>
        <svg width="12" height="12" viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden="true">
          <path d="M1.5 3.5 5 7l3.5-3.5" />
        </svg>
      </button>
      {open && <BreakdownDialog catalog={data} onClose={() => setOpen(false)} />}
    </>
  )
}

/** Everything: the summary and the points by source, like the game's profile. */
function BreakdownDialog({ catalog, onClose }: { catalog: MasteryCatalog; onClose: () => void }) {
  const mobile = useMobile()
  const { mastered, items, xp, left, rank, groups } = summary(catalog, useProgress())
  return (
    <Modal title={t('Pontos de maestria', 'Mastery breakdown')} variant={mobile ? 'sheet' : 'wide'} onClose={onClose}>
      <div className="breakdown">
        <div className="breakdown-rank">
          <b>{rank.label}</b>
          <span>{int(xp)} XP</span>
          <span className="bar" aria-hidden="true">
            <i style={{ width: `${rank.progress * 100}%` }} />
          </span>
          <small>
            {t('Próximo rank:', 'Next rank:')} <b>{rankLabel(rank.rank + 1)}</b> {t('em', 'in')} <b>{int(rank.missing)}</b>
          </small>
        </div>
        <dl className="breakdown-totals">
          <div>
            <dt>{t('Itens mestrados', 'Items mastered')}</dt>
            <dd>
              {mastered}
              <small>/{items}</small>
            </dd>
          </div>
          <div>
            <dt>{t('XP que falta em tudo', 'XP left in everything')}</dt>
            <dd>{int(left)}</dd>
          </div>
        </dl>
        <div className="breakdown-groups">
          {groups.map((lines, i) => (
            <ul key={i}>
              {lines.map((l) => (
                <li key={l.to}>
                  <Link
                    to={l.to}
                    // a sheet has its own entry in the history: the new page takes its place
                    replace={mobile}
                    className={l.xp === 0 ? 'none' : undefined}
                    onClick={() => {
                      onClose()
                      window.scrollTo(0, 0)
                    }}
                  >
                    <b>{int(l.xp)}</b> {tr(l.label)}
                  </Link>
                </li>
              ))}
            </ul>
          ))}
        </div>
        <small className="muted">
          {t(
            'Conta o que você marcou no site como mestrado ou completo. Itens que pedem MR maior que o seu ficam marcados até você chegar lá.',
            'Counts what you marked on the site as mastered or completed. Items that need a higher MR than yours are flagged until you get there.',
          )}
        </small>
      </div>
    </Modal>
  )
}
