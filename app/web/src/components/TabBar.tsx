import { useState, type ReactNode } from 'react'
import { NavLink, useLocation } from 'react-router'
import { t } from '../lib/i18n'
import { BackupButton } from './Backup'
import { InstallButton } from './Install'
import { LangSwitch } from './LangSwitch'
import { Modal } from './Modal'

const icon = (d: ReactNode) => (
  <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden="true">
    {d}
  </svg>
)

const ICONS = {
  arsenal: icon(
    <>
      <path d="M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z" />
    </>,
  ),
  planets: icon(
    <>
      <circle cx="12" cy="12" r="4.5" />
      <ellipse cx="12" cy="12" rx="10" ry="3.6" transform="rotate(-20 12 12)" />
    </>,
  ),
  regions: icon(
    <>
      <path d="M12 21s-6.5-6-6.5-11a6.5 6.5 0 0 1 13 0c0 5-6.5 11-6.5 11Z" />
      <circle cx="12" cy="10" r="2.3" />
    </>,
  ),
  updates: icon(
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M12 7.5V12l3 2" />
    </>,
  ),
  more: icon(
    <>
      <path d="M12 3 21 12 12 21 3 12Z" />
      <path d="M8.5 12h7" />
    </>,
  ),
}

/** Páginas que ficam no "Mais". */
const MORE_PATHS = ['/rotation', '/mastery', '/about', '/privacy', '/login']

/** Abas do celular, embaixo da tela, ao alcance do polegar. O resto do topo vai para o "Mais". */
export function TabBar() {
  const { pathname } = useLocation()
  const [more, setMore] = useState(false)
  const tab = (to: string, label: string, i: ReactNode) => (
    <NavLink to={to} className="tab-link">
      {i}
      <span>{label}</span>
    </NavLink>
  )
  return (
    <>
      <nav className="tab-bar" aria-label={t('Principal', 'Main')}>
        {tab('/arsenal', 'Arsenal', ICONS.arsenal)}
        {tab('/planets', t('Planetas', 'Planets'), ICONS.planets)}
        {tab('/regions', t('Regiões', 'Regions'), ICONS.regions)}
        {tab('/updates', 'Updates', ICONS.updates)}
        <button
          className={`tab-link${MORE_PATHS.includes(pathname) ? ' active' : ''}`}
          aria-haspopup="dialog"
          aria-expanded={more}
          onClick={() => setMore(true)}
        >
          {ICONS.more}
          <span>{t('Mais', 'More')}</span>
        </button>
      </nav>
      {more && <MoreSheet onClose={() => setMore(false)} />}
    </>
  )
}

function MoreSheet({ onClose }: { onClose: () => void }) {
  return (
    <Modal title={t('Mais', 'More')} variant="sheet" onClose={onClose}>
      <nav className="more-links" aria-label={t('Mais páginas', 'More pages')} onClick={(e) => (e.target as Element).closest('a') && onClose()}>
        <NavLink to="/rotation">{t('Rotação dos vendedores', 'Vendor rotation')}</NavLink>
        <NavLink to="/mastery">{t('Como funciona a maestria', 'How mastery works')}</NavLink>
        <NavLink to="/about">{t('Sobre o site', 'About')}</NavLink>
        <NavLink to="/privacy">{t('Privacidade', 'Privacy')}</NavLink>
      </nav>
      <div className="more-row">
        <span>{t('Idioma', 'Language')}</span>
        <LangSwitch />
      </div>
      <div className="more-actions">
        <InstallButton className="btn" />
        <BackupButton />
      </div>
    </Modal>
  )
}
