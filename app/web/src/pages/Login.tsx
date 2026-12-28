import { useEffect, useState } from 'react'
import { Link, useNavigate, useSearchParams } from 'react-router'
import { ApiError } from '../api'
import { LoginDialog } from '../components/Account'
import { account } from '../lib/account'
import { t } from '../lib/i18n'

type Step = { at: 'ready' } | { at: 'checking' } | { at: 'done'; name: string; added: boolean; created: boolean } | { at: 'failed' } | { at: 'taken' }

/**
 * `/login?token=...`: aonde o link do e-mail leva (para entrar, ou para confirmar o e-mail
 * novo de uma conta). Só entra com um clique, porque antivírus de e-mail abrem os links
 * sozinhos e gastariam o token.
 */
export default function Login() {
  const [params] = useSearchParams()
  const [token] = useState(() => params.get('token') ?? '')
  const navigate = useNavigate()
  const [step, setStep] = useState<Step>(token ? { at: 'ready' } : { at: 'failed' })
  const [asking, setAsking] = useState(false)

  // tira o token do endereço: não fica no histórico nem vai junto em links
  useEffect(() => {
    if (params.has('token')) navigate('/login', { replace: true })
  }, [params, navigate])

  const enter = async () => {
    setStep({ at: 'checking' })
    try {
      setStep({ at: 'done', ...(await account.verify(token)) })
    } catch (err) {
      setStep(err instanceof ApiError && err.status === 409 ? { at: 'taken' } : { at: 'failed' })
    }
  }

  return (
    <section className="panel login-page">
      {step.at === 'done' && step.added ? (
        <>
          <h1>{t('E-mail confirmado', 'Email confirmed')}</h1>
          <p>
            {t(
              `Agora ${step.name} também serve para entrar na sua conta: é só pedir o link no e-mail.`,
              `${step.name} now also signs you in to your account: just ask for the email link.`,
            )}
          </p>
          <Link className="btn" to="/arsenal">
            {t('Ver meu progresso', 'See my progress')}
          </Link>
        </>
      ) : step.at === 'taken' ? (
        <>
          <h1>{t('Esse e-mail já tem conta', 'This email already has an account')}</h1>
          <p>
            {t(
              'Esse e-mail já entra em outra conta do Tennos Path, então não dá para pô-lo nesta. Use outro e-mail, ou entre na outra conta com ele.',
              'This email already signs in to another Tennos Path account, so it cannot be added to this one. Use another email, or sign in to the other account with it.',
            )}
          </p>
          <Link className="btn" to="/arsenal">
            {t('Voltar', 'Back')}
          </Link>
        </>
      ) : step.at === 'done' ? (
        <>
          <h1>{t('Pronto, você entrou', 'You are signed in')}</h1>
          <p>
            {step.created
              ? t(
                  `Conta criada: ${step.name}. O que estava marcado neste navegador foi para a conta e agora aparece em todos os seus aparelhos.`,
                  `Account created: ${step.name}. What was marked in this browser went into the account and now shows up on all your devices.`,
                )
              : t(
                  `Conectado como ${step.name}. Este navegador agora mostra o progresso da sua conta.`,
                  `Signed in as ${step.name}. This browser now shows your account's progress.`,
                )}
          </p>
          <Link className="btn" to="/arsenal">
            {t('Ver meu progresso', 'See my progress')}
          </Link>
        </>
      ) : step.at === 'failed' ? (
        <>
          <h1>{t('Esse link não vale mais', 'This link no longer works')}</h1>
          <p>
            {t(
              'O link do e-mail vale por 15 minutos e só uma vez. Peça outro para entrar.',
              'The email link works once, for 15 minutes. Ask for another one to sign in.',
            )}
          </p>
          <button className="btn" onClick={() => setAsking(true)}>
            {t('Pedir outro link', 'Get a new link')}
          </button>
        </>
      ) : (
        <>
          <h1>{t('Entrar no Tennos Path', 'Sign in to Tennos Path')}</h1>
          <p>
            {t(
              'Clique para entrar neste navegador. Se a conta for nova, o que já está marcado aqui vai para ela; se ela já existir, este navegador passa a mostrar o progresso dela.',
              'Click to sign in on this browser. If the account is new, what is already marked here goes into it; if it already exists, this browser shows its progress instead.',
            )}
          </p>
          <button className="btn" disabled={step.at === 'checking'} onClick={() => void enter()}>
            {step.at === 'checking' ? t('Entrando…', 'Signing in…') : t('Entrar', 'Sign in')}
          </button>
        </>
      )}
      {asking && <LoginDialog onClose={() => setAsking(false)} />}
    </section>
  )
}
