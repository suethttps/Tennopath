import { useEffect, useState } from 'react'
import { useAccount } from '../lib/account'
import { ALERT_VENDORS, alerts, askPermission, pushChosen, pushSupport, type AlertVendor, type AlertsConfig } from '../lib/alerts'
import { t } from '../lib/i18n'

const NAMES: Record<AlertVendor, () => string> = {
  teshin: () => 'Teshin',
  acrithis: () => 'Acrithis',
  bird3: () => 'Bird 3',
  circuit: () => t('O Circuito', 'The Circuit'),
  natahgasa: () => 'Natahgasa',
  baro: () => "Baro Ki'Teer",
  varzia: () => 'Varzia',
}

const toggle = (list: AlertVendor[], v: AlertVendor, on: boolean) =>
  ALERT_VENDORS.filter((x) => (x === v ? on : list.includes(x)))

/**
 * Painel "Avisos" da página de Rotação: de quais vendedores o jogador quer saber quando o
 * estoque renova, neste aparelho (notificação) e/ou por e-mail (conta com e-mail).
 */
export function AlertsPanel() {
  const a = useAccount()
  const signed = a.status === 'signed'
  const [config, setConfig] = useState<AlertsConfig | null>(null)
  const [push, setPush] = useState<AlertVendor[]>(pushChosen)
  const [email, setEmail] = useState<AlertVendor[]>([])
  const [support, setSupport] = useState(pushSupport)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  // a conta pode entrar ou sair com a página aberta: o e-mail muda junto
  const who = signed ? a.name : ''
  useEffect(() => {
    let alive = true
    alerts.config().then(
      (c) => {
        if (!alive) return
        setConfig(c)
        setEmail(c.email?.vendors ?? [])
      },
      () => alive && setConfig({ push_key: null, email: null }),
    )
    return () => {
      alive = false
    }
  }, [who])

  const on = new Set([...push, ...email]).size
  const pushReady = support === 'ok' && !!config?.push_key
  const emailReady = !!config?.email

  const changePush = async (v: AlertVendor, on: boolean) => {
    if (!config?.push_key) return
    setError('')
    // a permissão tem que ser pedida direto do clique
    if (on && !(await askPermission())) {
      setSupport(pushSupport())
      setError(t('O navegador não deixou mandar notificações.', 'The browser did not allow notifications.'))
      return
    }
    setBusy(true)
    try {
      setPush(await alerts.setPush(toggle(push, v, on), config.push_key))
    } catch (e) {
      setError(
        e instanceof Error && e.message === 'no-worker'
          ? t('As notificações precisam do site como app: recarregue a página e tente de novo.', 'Notifications need the site as an app: reload the page and try again.')
          : t('Não deu para mudar as notificações agora.', 'Could not change the notifications right now.'),
      )
    } finally {
      setBusy(false)
    }
  }

  const changeEmail = async (v: AlertVendor, on: boolean) => {
    setError('')
    setBusy(true)
    try {
      setEmail(await alerts.setEmail(toggle(email, v, on)))
    } catch {
      setError(t('Não deu para mudar os e-mails agora.', 'Could not change the emails right now.'))
    } finally {
      setBusy(false)
    }
  }

  const pushNote = !config
    ? ''
    : !config.push_key
      ? t('Notificações desligadas neste servidor.', 'Notifications are off on this server.')
      : support === 'install'
        ? t(
            'No iPhone e no iPad, instale o app (Compartilhar → Adicionar à Tela de Início) e abra por ele para receber notificações.',
            'On iPhone and iPad, install the app (Share → Add to Home Screen) and open it from there to get notifications.',
          )
        : support === 'denied'
          ? t(
              'As notificações deste site estão bloqueadas nas configurações do navegador.',
              'Notifications for this site are blocked in the browser settings.',
            )
          : support === 'unsupported'
            ? t('Este navegador não mostra notificações.', 'This browser does not show notifications.')
            : ''
  const emailNote = !config
    ? ''
    : config.email
      ? t(`Os e-mails vão para ${config.email.address}.`, `Emails go to ${config.email.address}.`)
      : signed
        ? t(
            'Para receber por e-mail, ponha um e-mail na sua conta (no botão da conta, no topo).',
            'To get emails, add an email to your account (in the account button, at the top).',
          )
        : t(
            'Para receber por e-mail, entre com uma conta que tenha e-mail (botão Entrar, no topo).',
            'To get emails, sign in with an account that has an email (Sign in button, at the top).',
          )

  return (
    <details className="panel alerts">
      <summary>
        <h2>{t('Avisos', 'Alerts')}</h2>
        <span className="muted">
          {on === 0
            ? t('avise quando a rotação renovar', 'get told when the rotation renews')
            : on === 1
              ? t('ligados para 1 vendedor', 'on for 1 vendor')
              : t(`ligados para ${on} vendedores`, `on for ${on} vendors`)}
        </span>
      </summary>
      <p className="muted">
        {t(
          'Escolha de quais vendedores quer saber quando o estoque renovar. O aviso chega alguns minutos depois; o da Acrithis e o da Natahgasa, quando alguém informar a semana na wiki.',
          'Pick which vendors you want to hear about when their stock renews. The alert comes a few minutes later; Acrithis’s and Natahgasa’s, when someone reports the week on the wiki.',
        )}
      </p>
      <table className="alerts-table">
        <thead>
          <tr>
            <th scope="col">{t('Vendedor', 'Vendor')}</th>
            <th scope="col">{t('Neste aparelho', 'On this device')}</th>
            <th scope="col">{t('Por e-mail', 'By email')}</th>
          </tr>
        </thead>
        <tbody>
          {ALERT_VENDORS.map((v) => (
            <tr key={v}>
              <th scope="row">{NAMES[v]()}</th>
              <td>
                <input
                  type="checkbox"
                  aria-label={`${NAMES[v]()}: ${t('notificação neste aparelho', 'notification on this device')}`}
                  checked={pushReady && push.includes(v)}
                  disabled={!pushReady || busy}
                  onChange={(e) => void changePush(v, e.target.checked)}
                />
              </td>
              <td>
                <input
                  type="checkbox"
                  aria-label={`${NAMES[v]()}: ${t('aviso por e-mail', 'email alert')}`}
                  checked={emailReady && email.includes(v)}
                  disabled={!emailReady || busy}
                  onChange={(e) => void changeEmail(v, e.target.checked)}
                />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {pushNote && <p className="muted">{pushNote}</p>}
      {emailNote && <p className="muted">{emailNote}</p>}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </details>
  )
}
