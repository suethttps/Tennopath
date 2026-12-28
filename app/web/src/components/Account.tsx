import { useEffect, useState, type FormEvent } from 'react'
import { Link } from 'react-router'
import { ApiError } from '../api'
import { account, useAccount, type LoginMethods, type SyncState, type TotpSetup } from '../lib/account'
import { t } from '../lib/i18n'
import { ConfirmDialog } from './ConfirmDialog'
import { Modal } from './Modal'

/** Aviso que aparece onde a conta é criada: o jogador nunca deve digitar a senha do jogo aqui. */
export function NotWarframeAccount() {
  return (
    <p className="account-note">
      {t(
        'Esta é uma conta só do Tennos Path, separada da sua conta Warframe. Nunca pedimos o login nem a senha do jogo.',
        'This is a Tennos Path account only, separate from your Warframe account. We never ask for your game login or password.',
      )}
    </p>
  )
}

function syncLabel(sync: SyncState): string {
  switch (sync) {
    case 'saving':
      return t('Sincronizando…', 'Syncing…')
    case 'saved':
      return t('Sincronizado', 'Synced')
    case 'offline':
      return t('Sem conexão: salva quando voltar', 'Offline: saves when back online')
    case 'error':
      return t('Não deu para sincronizar', 'Could not sync')
    default:
      return t('Salvando em instantes', 'Saving shortly')
  }
}

/** Botão do topo: "Entrar" ou a conta, com o estado da sincronização. */
export function AccountButton() {
  const a = useAccount()
  const [open, setOpen] = useState(false)
  if (a.status === 'loading') return null
  const signed = a.status === 'signed'
  const problem = signed && (a.sync === 'offline' || a.sync === 'error')
  return (
    <>
      <button
        className={`chip-btn account-btn${problem ? ' warn' : ''}`}
        aria-haspopup="dialog"
        title={signed ? `${a.name} · ${syncLabel(a.sync)}` : undefined}
        onClick={() => setOpen(true)}
      >
        {signed ? (
          <>
            <span className={`sync-dot ${a.sync}`} aria-hidden="true" />
            {t('Conta', 'Account')}
          </>
        ) : (
          t('Entrar', 'Sign in')
        )}
      </button>
      {open && (signed ? <AccountDialog onClose={() => setOpen(false)} /> : <LoginDialog onClose={() => setOpen(false)} />)}
    </>
  )
}

type View = 'email' | 'login' | 'create'

const status = (err: unknown) => (err instanceof ApiError ? err.status : 0)
const tryLater = () => t('Não deu certo agora. Tente de novo daqui a pouco.', 'That did not work. Try again in a moment.')

/** Como dá para entrar agora; sem resposta do servidor, só o app autenticador. */
function useMethods(): LoginMethods | null {
  const [methods, setMethods] = useState<LoginMethods | null>(null)
  useEffect(() => {
    let live = true
    account.methods().then(
      (m) => live && setMethods(m),
      () => live && setMethods({ email: false, totp: true }),
    )
    return () => {
      live = false
    }
  }, [])
  return methods
}

/** Entrar: primeiro com link no e-mail (se o servidor permitir), ou com o app autenticador. */
export function LoginDialog({ onClose }: { onClose: () => void }) {
  const methods = useMethods()
  const [picked, setPicked] = useState<View | null>(null)
  const [sentTo, setSentTo] = useState<string | null>(null)
  const view: View | null = picked ?? (methods ? (methods.email ? 'email' : 'login') : null)
  const app = view === 'login' || view === 'create'

  if (sentTo) {
    return (
      <Modal title={t('Veja seu e-mail', 'Check your email')} onClose={onClose}>
        <p>
          {t(
            `Mandamos um link para ${sentTo}. Abra o link neste aparelho para entrar; ele vale por 15 minutos. Se não chegar, olhe o spam.`,
            `We sent a link to ${sentTo}. Open it on this device to sign in; it works for 15 minutes. If it does not arrive, check your spam folder.`,
          )}
        </p>
        <div className="actions">
          <button className="btn" data-autofocus onClick={onClose}>
            {t('Fechar', 'Close')}
          </button>
        </div>
      </Modal>
    )
  }

  return (
    <Modal title={t('Entrar para sincronizar', 'Sign in to sync')} onClose={onClose}>
      <p>
        {methods?.email
          ? t(
              'Com uma conta, o que você marca fica igual no computador, no celular e em qualquer navegador. Sem senha: você entra com um link no e-mail ou com o código de um app autenticador no celular, e depois pode ligar os dois na mesma conta. Ao criar a conta, o que já está marcado aqui vai para ela. Ao entrar numa conta que já existe, este navegador passa a mostrar o progresso dela.',
              'With an account, what you mark stays the same on your computer, phone and any browser. No password: you sign in with an email link or with the code from an authenticator app on your phone, and you can link both to the same account later. When you create the account, what is already marked here goes into it. When you sign in to an account that already exists, this browser shows its progress instead.',
            )
          : t(
              'Com uma conta, o que você marca fica igual no computador, no celular e em qualquer navegador. Sem senha: você entra com o código de 6 dígitos de um app autenticador no celular (Google Authenticator, Microsoft Authenticator, Aegis, 2FAS…). Ao criar a conta, o que já está marcado aqui vai para ela. Ao entrar numa conta que já existe, este navegador passa a mostrar o progresso dela.',
              'With an account, what you mark stays the same on your computer, phone and any browser. No password: you sign in with the 6-digit code from an authenticator app on your phone (Google Authenticator, Microsoft Authenticator, Aegis, 2FAS…). When you create the account, what is already marked here goes into it. When you sign in to an account that already exists, this browser shows its progress instead.',
            )}
      </p>
      <NotWarframeAccount />
      {methods?.email && (
        <div className="tabs login-tabs" role="tablist" aria-label={t('Como entrar', 'How to sign in')}>
          <button role="tab" className="tab" aria-selected={view === 'email'} onClick={() => setPicked('email')}>
            {t('E-mail', 'Email')}
          </button>
          <button role="tab" className="tab" aria-selected={app} onClick={() => setPicked('login')}>
            {t('App autenticador', 'Authenticator app')}
          </button>
        </div>
      )}
      {app && (
        <div className="tabs login-tabs login-subtabs" role="tablist" aria-label={t('App autenticador', 'Authenticator app')}>
          <button role="tab" className="tab" aria-selected={view === 'login'} onClick={() => setPicked('login')}>
            {t('Entrar', 'Sign in')}
          </button>
          <button role="tab" className="tab" aria-selected={view === 'create'} onClick={() => setPicked('create')}>
            {t('Criar conta', 'Create account')}
          </button>
        </div>
      )}
      {view === null && <p className="muted">{t('Carregando…', 'Loading…')}</p>}
      {view === 'email' && <EmailLogin onClose={onClose} onSent={setSentTo} />}
      {view === 'login' && <TotpLogin onClose={onClose} />}
      {view === 'create' && <TotpCreate onClose={onClose} />}
    </Modal>
  )
}

function UsernameField({ value, onChange, autoFocus }: { value: string; onChange: (v: string) => void; autoFocus?: boolean }) {
  return (
    <label className="field">
      <span>{t('Nome de usuário', 'Username')}</span>
      <input
        required
        minLength={3}
        maxLength={24}
        autoComplete="username"
        autoCapitalize="none"
        spellCheck={false}
        value={value}
        data-autofocus={autoFocus || undefined}
        onChange={(e) => onChange(e.target.value)}
      />
    </label>
  )
}

function CodeField({ value, onChange, autoFocus }: { value: string; onChange: (v: string) => void; autoFocus?: boolean }) {
  return (
    <label className="field">
      <span>{t('Código de 6 dígitos do app', '6-digit code from the app')}</span>
      <input
        className="totp-code"
        required
        inputMode="numeric"
        autoComplete="one-time-code"
        pattern="[0-9]{6}"
        maxLength={6}
        value={value}
        autoFocus={autoFocus}
        onChange={(e) => onChange(e.target.value.replace(/\D/g, '').slice(0, 6))}
      />
    </label>
  )
}

function Problem({ error }: { error: string | null }) {
  return <div role="status">{error && <p className="backup-msg error">{error}</p>}</div>
}

function PrivacyNote({ onClose, children }: { onClose: () => void; children: string }) {
  return (
    <p className="fine-print">
      {children}{' '}
      <Link to="/privacy" onClick={onClose}>
        {t('Privacidade', 'Privacy')}
      </Link>
    </p>
  )
}

/** Usuário + código que o app mostra agora. */
function TotpLogin({ onClose }: { onClose: () => void }) {
  const [username, setUsername] = useState('')
  const [code, setCode] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const submit = async (e: FormEvent) => {
    e.preventDefault()
    setError(null)
    setBusy(true)
    try {
      await account.totpLogin(username, code)
      onClose()
    } catch (err) {
      setCode('')
      setError(
        status(err) === 400
          ? t(
              'Usuário ou código incorreto. Digite o código que aparece agora no app; se acabou de usar um, espere o próximo.',
              'Wrong username or code. Type the code the app shows now; if you just used one, wait for the next.',
            )
          : status(err) === 429
            ? t('Muitos códigos errados. Espere alguns minutos e tente de novo.', 'Too many wrong codes. Wait a few minutes and try again.')
            : tryLater(),
      )
    } finally {
      setBusy(false)
    }
  }

  return (
    <form className="login-form" onSubmit={(e) => void submit(e)}>
      <UsernameField value={username} onChange={setUsername} autoFocus />
      <CodeField value={code} onChange={setCode} />
      <Problem error={error} />
      <PrivacyNote onClose={onClose}>
        {t('Guardamos só o nome de usuário, a chave do app e o seu progresso.', 'We only keep your username, the app key and your progress.')}
      </PrivacyNote>
      <div className="actions">
        <button type="button" className="btn ghost" onClick={onClose}>
          {t('Cancelar', 'Cancel')}
        </button>
        <button className="btn" disabled={busy}>
          {busy ? t('Entrando…', 'Signing in…') : t('Entrar', 'Sign in')}
        </button>
      </div>
    </form>
  )
}

/** Chave em grupos de 4, mais fácil de digitar no app. */
const grouped = (secret: string) => secret.match(/.{1,4}/g)?.join(' ') ?? secret

/**
 * Escolhe o nome, escaneia o QR code e confirma com o primeiro código. Com `adding`, põe o
 * app na conta já conectada em vez de criar uma.
 */
function TotpCreate({ onClose, adding, onDone }: { onClose: () => void; adding?: boolean; onDone?: () => void }) {
  const [username, setUsername] = useState('')
  const [setup, setSetup] = useState<TotpSetup | null>(null)
  const [code, setCode] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const taken = () => t('Esse nome já está em uso. Escolha outro.', 'That name is taken. Pick another one.')

  const choose = async (e: FormEvent) => {
    e.preventDefault()
    setError(null)
    setBusy(true)
    try {
      setSetup(await (adding ? account.addTotpSetup(username) : account.totpSetup(username)))
    } catch (err) {
      setError(
        status(err) === 400
          ? t(
              'Use de 3 a 24 letras sem acento, números, _ - ou ., começando com letra ou número.',
              'Use 3 to 24 letters without accents, digits, _ - or ., starting with a letter or digit.',
            )
          : status(err) === 409
            ? taken()
            : tryLater(),
      )
    } finally {
      setBusy(false)
    }
  }

  const confirm = async (e: FormEvent) => {
    e.preventDefault()
    if (!setup) return
    setError(null)
    setBusy(true)
    try {
      if (adding) {
        await account.addTotp(setup.username, setup.secret, code)
        onDone?.()
      } else {
        await account.totpRegister(setup.username, setup.secret, code)
        onClose()
      }
    } catch (err) {
      setCode('')
      if (status(err) === 409) {
        setSetup(null)
        setError(taken())
      } else {
        setError(
          status(err) === 400
            ? t(
                'Código incorreto. Confira se o relógio do celular está no automático e digite o código que aparece agora.',
                'Wrong code. Check that the phone clock is set automatically and type the code shown now.',
              )
            : status(err) === 429
              ? t('Muitas contas criadas daqui. Espere um pouco e tente de novo.', 'Too many accounts created from here. Wait a bit and try again.')
              : tryLater(),
        )
      }
    } finally {
      setBusy(false)
    }
  }

  if (!setup) {
    return (
      <form className="login-form" onSubmit={(e) => void choose(e)}>
        <UsernameField value={username} onChange={setUsername} autoFocus />
        <Problem error={error} />
        {adding ? (
          <p className="fine-print">
            {t(
              'Você entra com esse nome e o código do app. Não precisa ser o seu nome da Warframe.',
              'You sign in with this name and the app code. It does not have to be your Warframe name.',
            )}
          </p>
        ) : (
          <PrivacyNote onClose={onClose}>
            {t(
              'Não use seu nome da Warframe se não quiser. Guardamos só o nome de usuário, a chave do app e o seu progresso.',
              'You do not have to use your Warframe name. We only keep your username, the app key and your progress.',
            )}
          </PrivacyNote>
        )}
        <div className="actions">
          <button type="button" className="btn ghost" onClick={adding ? onDone : onClose}>
            {t('Cancelar', 'Cancel')}
          </button>
          <button className="btn" disabled={busy}>
            {busy ? t('Gerando…', 'Generating…') : t('Continuar', 'Continue')}
          </button>
        </div>
      </form>
    )
  }

  return (
    <form className="login-form" onSubmit={(e) => void confirm(e)}>
      <ol className="totp-steps">
        <li>
          {t(
            'No app autenticador, toque em adicionar e escaneie o QR code.',
            'In your authenticator app, tap add and scan the QR code.',
          )}
        </li>
        <li>{t('Digite aqui o código de 6 dígitos que aparece.', 'Type the 6-digit code it shows here.')}</li>
      </ol>
      <img className="totp-qr" alt={t('QR code para o app autenticador', 'QR code for the authenticator app')} src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(setup.qr)}`} />
      <p className="totp-key">
        {t('Sem câmera? Digite esta chave no app: ', 'No camera? Type this key in the app: ')}
        <code>{grouped(setup.secret)}</code>{' '}
        <a className="link" href={setup.uri}>
          {t('ou abra direto no app deste aparelho', 'or open it in an app on this device')}
        </a>
      </p>
      <p className="account-note">
        {adding
          ? t(
              `Usuário: ${setup.username}. Guarde essa chave num lugar seguro: com ela você põe o mesmo login em outro celular. Se perder o celular, ainda dá para entrar pelo e-mail.`,
              `Username: ${setup.username}. Keep this key somewhere safe: with it you can add the same login to another phone. If you lose your phone, you can still sign in by email.`,
            )
          : t(
              `Conta: ${setup.username}. Guarde essa chave num lugar seguro: com ela você põe o mesmo login em outro celular. Se perder o celular sem ela, a conta não tem como ser recuperada, a não ser que você ponha também um e-mail na conta (o progresso continua neste navegador e dá para baixar uma cópia).`,
              `Account: ${setup.username}. Keep this key somewhere safe: with it you can add the same login to another phone. If you lose your phone without it, the account cannot be recovered unless you also add an email to it (your progress stays in this browser and you can download a copy).`,
            )}
      </p>
      <CodeField value={code} onChange={setCode} autoFocus />
      <Problem error={error} />
      <div className="actions">
        <button type="button" className="btn ghost" onClick={() => setSetup(null)}>
          {t('Voltar', 'Back')}
        </button>
        <button className="btn" disabled={busy}>
          {busy
            ? adding
              ? t('Ligando…', 'Turning on…')
              : t('Criando…', 'Creating…')
            : adding
              ? t('Ligar o app', 'Turn on the app')
              : t('Criar conta', 'Create account')}
        </button>
      </div>
    </form>
  )
}

function EmailField({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  return (
    <label className="field">
      <span>{t('Seu e-mail', 'Your email')}</span>
      <input type="email" required autoComplete="email" maxLength={254} value={value} autoFocus onChange={(e) => onChange(e.target.value)} />
    </label>
  )
}

const emailProblem = (err: unknown) =>
  status(err) === 400
    ? t('Confira o e-mail digitado.', 'Check the email you typed.')
    : status(err) === 429
      ? t('Muitos pedidos seguidos. Espere alguns minutos e tente de novo.', 'Too many requests. Wait a few minutes and try again.')
      : t('Não deu para mandar o e-mail agora. Tente de novo daqui a pouco.', 'Could not send the email right now. Try again in a moment.')

/** Pede o link mágico (só quando o servidor tem o e-mail ligado). */
function EmailLogin({ onClose, onSent }: { onClose: () => void; onSent: (to: string) => void }) {
  const [email, setEmail] = useState('')
  const [sending, setSending] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const submit = async (e: FormEvent) => {
    e.preventDefault()
    setError(null)
    setSending(true)
    try {
      await account.requestLink(email)
      onSent(email.trim())
    } catch (err) {
      setError(emailProblem(err))
      setSending(false)
    }
  }

  return (
    <form className="login-form" onSubmit={(e) => void submit(e)}>
      <p>
        {t(
          'Mandamos um link para o seu e-mail; abra-o neste aparelho para entrar. Sem conta ainda? Ela é criada no primeiro link.',
          'We email you a link; open it on this device to sign in. No account yet? The first link creates it.',
        )}
      </p>
      <EmailField value={email} onChange={setEmail} />
      <Problem error={error} />
      <PrivacyNote onClose={onClose}>{t('Guardamos só o e-mail e o seu progresso.', 'We only keep your email and your progress.')}</PrivacyNote>
      <div className="actions">
        <button type="button" className="btn ghost" onClick={onClose}>
          {t('Cancelar', 'Cancel')}
        </button>
        <button className="btn" disabled={sending}>
          {sending ? t('Enviando…', 'Sending…') : t('Mandar link', 'Send link')}
        </button>
      </div>
    </form>
  )
}

/** Põe um e-mail na conta conectada: ele só entra quando o link de confirmação é aberto. */
function AddEmail({ onSent, onCancel }: { onSent: (to: string) => void; onCancel: () => void }) {
  const [email, setEmail] = useState('')
  const [sending, setSending] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const submit = async (e: FormEvent) => {
    e.preventDefault()
    setError(null)
    setSending(true)
    try {
      await account.addEmail(email)
      onSent(email.trim())
    } catch (err) {
      setError(status(err) === 409 ? t('Esse já é o e-mail da conta.', 'That is already the account email.') : emailProblem(err))
      setSending(false)
    }
  }

  return (
    <form className="login-form method-form" onSubmit={(e) => void submit(e)}>
      <EmailField value={email} onChange={setEmail} />
      <Problem error={error} />
      <div className="actions">
        <button type="button" className="btn ghost" onClick={onCancel}>
          {t('Cancelar', 'Cancel')}
        </button>
        <button className="btn" disabled={sending}>
          {sending ? t('Enviando…', 'Sending…') : t('Mandar link de confirmação', 'Send confirmation link')}
        </button>
      </div>
    </form>
  )
}

type Method = 'email' | 'totp'

/** As formas de entrar da conta: pôr a que falta e tirar uma quando há as duas. */
function SignInMethods({ onClose }: { onClose: () => void }) {
  const a = useAccount()
  const methods = useMethods()
  const [adding, setAdding] = useState<Method | null>(null)
  const [removing, setRemoving] = useState<Method | null>(null)
  const [sentTo, setSentTo] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  if (a.status !== 'signed') return null
  const both = !!a.email && a.totp

  const remove = async (m: Method) => {
    setError(null)
    try {
      await (m === 'email' ? account.removeEmail() : account.removeTotp())
    } catch {
      setError(tryLater())
    }
  }

  return (
    <section className="signin-methods" aria-label={t('Formas de entrar', 'Ways to sign in')}>
      <h3>{t('Formas de entrar', 'Ways to sign in')}</h3>
      <div className="signin-method">
        <div>
          <b>{t('E-mail', 'Email')}</b>
          <span className={a.email ? 'account-email' : 'muted'}>{a.email ?? t('Não ligado', 'Not set up')}</span>
        </div>
        {a.email
          ? both && (
              <button className="link" onClick={() => setRemoving('email')}>
                {t('Tirar', 'Remove')}
              </button>
            )
          : methods?.email &&
            adding !== 'email' && (
              <button
                className="btn ghost"
                onClick={() => {
                  setSentTo(null)
                  setAdding('email')
                }}
              >
                {t('Adicionar', 'Add')}
              </button>
            )}
      </div>
      {adding === 'email' &&
        (sentTo ? (
          <p role="status" className="account-note">
            {t(
              `Mandamos um link para ${sentTo}. Abra-o para confirmar o e-mail; ele vale por 15 minutos. Se não chegar, olhe o spam.`,
              `We sent a link to ${sentTo}. Open it to confirm the email; it works for 15 minutes. If it does not arrive, check your spam folder.`,
            )}
          </p>
        ) : (
          <AddEmail onSent={setSentTo} onCancel={() => setAdding(null)} />
        ))}
      <div className="signin-method">
        <div>
          <b>{t('App autenticador', 'Authenticator app')}</b>
          <span className="muted">{a.totp ? t(`Ligado · usuário ${a.username}`, `On · username ${a.username}`) : t('Não ligado', 'Not set up')}</span>
        </div>
        {a.totp
          ? both && (
              <button className="link" onClick={() => setRemoving('totp')}>
                {t('Tirar', 'Remove')}
              </button>
            )
          : adding !== 'totp' && (
              <button className="btn ghost" onClick={() => setAdding('totp')}>
                {t('Adicionar', 'Add')}
              </button>
            )}
      </div>
      {adding === 'totp' && <TotpCreate adding onClose={onClose} onDone={() => setAdding(null)} />}
      {!both && (
        <p className="fine-print">
          {t(
            'Com as duas formas ligadas, perder o celular ou o acesso ao e-mail não tira você da conta.',
            'With both turned on, losing your phone or your email access does not lock you out.',
          )}
        </p>
      )}
      {error && <p className="backup-msg error">{error}</p>}
      {removing && (
        <ConfirmDialog
          title={removing === 'email' ? t('Tirar o e-mail?', 'Remove the email?') : t('Tirar o app autenticador?', 'Remove the authenticator app?')}
          message={
            removing === 'email'
              ? t(
                  'Você passa a entrar só com o app autenticador. Dá para pôr um e-mail de novo depois.',
                  'You will sign in only with the authenticator app. You can add an email again later.',
                )
              : t(
                  'Você passa a entrar só pelo e-mail, e o nome de usuário fica livre. Dá para ligar o app de novo depois.',
                  'You will sign in only by email, and the username is freed. You can turn the app on again later.',
                )
          }
          confirmLabel={t('Tirar', 'Remove')}
          onConfirm={() => void remove(removing)}
          onClose={() => setRemoving(null)}
        />
      )}
    </section>
  )
}

/** Conta conectada: estado da sincronização, sair e apagar. */
function AccountDialog({ onClose }: { onClose: () => void }) {
  const a = useAccount()
  const [asking, setAsking] = useState(false)
  const [error, setError] = useState<string | null>(null)
  if (a.status !== 'signed') return null

  const run = async (action: () => Promise<void>) => {
    setError(null)
    try {
      await action()
      onClose()
    } catch {
      setError(t('Não deu certo agora. Tente de novo.', 'That did not work. Try again.'))
    }
  }

  return (
    <Modal title={t('Sua conta', 'Your account')} onClose={onClose}>
      <p>
        {t('Conectado como ', 'Signed in as ')}
        <strong className="account-email">{a.name}</strong>.{' '}
        {t(
          'O que você marca é salvo na conta e aparece em qualquer aparelho onde você entrar.',
          'What you mark is saved to the account and shows up on any device where you sign in.',
        )}
      </p>
      <div role="status" className="sync-status">
        <span className={`sync-dot ${a.sync}`} aria-hidden="true" />
        {syncLabel(a.sync)}
        {(a.sync === 'offline' || a.sync === 'error') && (
          <button className="link" onClick={account.retry}>
            {t('Tentar de novo', 'Try again')}
          </button>
        )}
      </div>
      <SignInMethods onClose={onClose} />
      {error && <p className="backup-msg error">{error}</p>}
      <p className="fine-print">
        {t(
          'Sair só desconecta este navegador: o progresso continua aqui e na conta.',
          'Signing out only disconnects this browser: your progress stays here and in the account.',
        )}{' '}
        <Link to="/privacy" onClick={onClose}>
          {t('Privacidade', 'Privacy')}
        </Link>
      </p>
      <div className="actions">
        <button className="btn ghost danger" onClick={() => setAsking(true)}>
          {t('Apagar conta', 'Delete account')}
        </button>
        <button className="btn ghost" onClick={() => void run(account.signOut)}>
          {t('Sair', 'Sign out')}
        </button>
        <button className="btn" data-autofocus onClick={onClose}>
          {t('Fechar', 'Close')}
        </button>
      </div>
      {asking && (
        <ConfirmDialog
          title={t('Apagar a conta?', 'Delete your account?')}
          message={t(
            'Apaga a conta e o progresso guardado no servidor, e desconecta todos os aparelhos. O que está marcado neste navegador continua aqui. Não dá para desfazer.',
            'Deletes the account and the progress stored on the server, and signs out every device. What is marked in this browser stays here. This cannot be undone.',
          )}
          confirmLabel={t('Apagar conta', 'Delete account')}
          onConfirm={() => void run(account.deleteAccount)}
          onClose={() => setAsking(false)}
        />
      )}
    </Modal>
  )
}
