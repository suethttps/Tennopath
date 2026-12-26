import { useState } from 'react'
import { t } from '../lib/i18n'
import { pwa, usePwa } from '../lib/pwa'
import { Modal } from './Modal'

const DISMISSED_KEY = 'tennospath:install-dismissed'

const dismissed = () => {
  try {
    return localStorage.getItem(DISMISSED_KEY) === '1'
  } catch {
    return false
  }
}

/** O celular tem como instalar o site: pelo convite do navegador ou, no iPhone, pelo Compartilhar. */
export function useCanInstall() {
  const s = usePwa()
  return !s.standalone && (s.installable || s.ios)
}

export function InstallIcon() {
  return (
    <svg width={14} height={14} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden="true">
      <rect x="4" y="1.5" width="8" height="13" rx="1.5" />
      <path d="M8 4.5v5M6 7.5l2 2 2-2" />
    </svg>
  )
}

/** "Instalar app": o convite do navegador, ou o passo a passo quando ele não tem convite. */
export function InstallButton({ className = 'chip-btn install-btn' }: { className?: string }) {
  const can = useCanInstall()
  const [help, setHelp] = useState(false)
  if (!can) return null
  return (
    <>
      <button className={className} onClick={() => (pwa.get().installable ? void pwa.install() : setHelp(true))}>
        <InstallIcon />
        {t('Instalar app', 'Install app')}
      </button>
      {help && <InstallHelp onClose={() => setHelp(false)} />}
    </>
  )
}

function ShareIcon() {
  return (
    <svg width={16} height={16} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" aria-label={t('Compartilhar', 'Share')} role="img">
      <path d="M8 1.5v9M5 4.5l3-3 3 3M4.5 7H3v7.5h10V7h-1.5" />
    </svg>
  )
}

function InstallHelp({ onClose }: { onClose: () => void }) {
  const ios = pwa.get().ios
  return (
    <Modal title={t('Instalar o Tennos Path', 'Install Tennos Path')} onClose={onClose}>
      <p>
        {t(
          'Instalado, o site abre como um app, em tela cheia, e funciona até sem internet. O progresso continua o mesmo.',
          'Installed, the site opens like an app, full screen, and works even offline. Your progress stays the same.',
        )}
      </p>
      {ios ? (
        <ol className="install-steps">
          <li>
            {t('No Safari, toque em', 'In Safari, tap')} <ShareIcon /> {t('(Compartilhar).', '(Share).')}
          </li>
          <li>{t('Escolha “Adicionar à Tela de Início”.', 'Choose “Add to Home Screen”.')}</li>
          <li>{t('Toque em “Adicionar”.', 'Tap “Add”.')}</li>
        </ol>
      ) : (
        <ol className="install-steps">
          <li>{t('Abra o menu do navegador (⋮ ou ☰).', 'Open the browser menu (⋮ or ☰).')}</li>
          <li>{t('Escolha “Instalar app” ou “Adicionar à tela inicial”.', 'Choose “Install app” or “Add to Home screen”.')}</li>
        </ol>
      )}
      <div className="actions">
        <button className="btn" data-autofocus onClick={onClose}>
          {t('Entendi', 'Got it')}
        </button>
      </div>
    </Modal>
  )
}

/** Faixa no celular convidando a instalar. Fechada, não volta. */
export function InstallBanner() {
  const can = useCanInstall()
  const [hidden, setHidden] = useState(dismissed)
  if (!can || hidden) return null
  const close = () => {
    setHidden(true)
    try {
      localStorage.setItem(DISMISSED_KEY, '1')
    } catch {
      // sem armazenamento: só some até recarregar
    }
  }
  return (
    <aside className="app-banner" aria-label={t('Instalar o app', 'Install the app')}>
      <span>
        <b>{t('Tennos Path no celular', 'Tennos Path on your phone')}</b>
        {t('Abre como app, até sem internet.', 'Opens like an app, even offline.')}
      </span>
      <InstallButton className="btn" />
      <button className="banner-close" onClick={close} aria-label={t('Agora não', 'Not now')}>
        ×
      </button>
    </aside>
  )
}

/** Uma versão nova do site já baixou: "Atualizar" troca e recarrega. */
export function UpdateBanner() {
  const { update } = usePwa()
  if (!update) return null
  return (
    <aside className="app-banner update" role="status">
      <span>
        <b>{t('Versão nova do site', 'New version of the site')}</b>
        {t('Atualize para ver as novidades.', 'Update to get the latest.')}
      </span>
      <button className="btn" onClick={() => pwa.applyUpdate()}>
        {t('Atualizar', 'Update')}
      </button>
    </aside>
  )
}
