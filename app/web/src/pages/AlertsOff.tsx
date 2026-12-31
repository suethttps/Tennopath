import { useEffect, useState } from 'react'
import { Link, useNavigate, useSearchParams } from 'react-router'
import { alerts } from '../lib/alerts'
import { t } from '../lib/i18n'

/**
 * `/alerts/off?token=...`: o link "parar de receber" dos e-mails de aviso. Só desliga com um
 * clique, porque antivírus de e-mail abrem os links sozinhos.
 */
export default function AlertsOff() {
  const [params] = useSearchParams()
  const [token] = useState(() => params.get('token') ?? '')
  const navigate = useNavigate()
  const [step, setStep] = useState<'ready' | 'busy' | 'done' | 'failed'>(token ? 'ready' : 'failed')

  // tira o token do endereço
  useEffect(() => {
    if (params.has('token')) navigate('/alerts/off', { replace: true })
  }, [params, navigate])

  const stop = async () => {
    setStep('busy')
    try {
      await alerts.unsubscribe(token)
      setStep('done')
    } catch {
      setStep('failed')
    }
  }

  return (
    <section className="panel login-page">
      {step === 'done' ? (
        <>
          <h1>{t('Avisos por e-mail desligados', 'Email alerts turned off')}</h1>
          <p>
            {t(
              'Você não vai mais receber os avisos de rotação por e-mail. Para ligar de novo, use o painel Avisos na página de Rotação.',
              'You will not get rotation alerts by email anymore. To turn them back on, use the Alerts panel on the Rotation page.',
            )}
          </p>
          <Link className="btn" to="/rotation">
            {t('Ver a rotação', 'See the rotation')}
          </Link>
        </>
      ) : step === 'failed' ? (
        <>
          <h1>{t('Link inválido', 'Invalid link')}</h1>
          <p>
            {t(
              'Este link não funciona. Os avisos por e-mail também podem ser desligados no painel Avisos da página de Rotação.',
              'This link does not work. Email alerts can also be turned off in the Alerts panel on the Rotation page.',
            )}
          </p>
          <Link className="btn" to="/rotation">
            {t('Ver a rotação', 'See the rotation')}
          </Link>
        </>
      ) : (
        <>
          <h1>{t('Parar os avisos por e-mail', 'Stop email alerts')}</h1>
          <p>{t('Não vai mais chegar e-mail quando a rotação renovar.', 'No more emails when the rotation renews.')}</p>
          <button type="button" className="btn" disabled={step === 'busy'} onClick={() => void stop()}>
            {t('Parar de receber', 'Stop these emails')}
          </button>
        </>
      )}
    </section>
  )
}
