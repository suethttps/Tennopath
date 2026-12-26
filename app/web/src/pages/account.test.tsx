import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import { beforeEach, describe, expect, it } from 'vitest'
import { account } from '../lib/account'
import { progress } from '../lib/progress'
import { mockFetch } from '../test/fetch'
import { renderAt } from '../test/render'

const VOLT = '/Lotus/Powersuits/Volt/Volt'

beforeEach(() => {
  localStorage.clear()
  progress.reload()
  account.reset()
})

describe('Conta', () => {
  it('cria a conta com o app autenticador: nome, QR code e o primeiro código', async () => {
    progress.setItem(VOLT, 'owned')
    const sent: unknown[] = []
    let saved: unknown = null
    mockFetch({
      '/api/auth/me': () => ({ status: 401, body: {} }),
      '/api/auth/methods': { email: false, totp: true },
      'POST /api/auth/totp/setup': (init: RequestInit | undefined) => {
        const { username } = JSON.parse(String(init?.body)) as { username: string }
        if (username === 'usado') return { status: 409, body: { error: 'em uso' } }
        return { body: { username: 'tenno_01', secret: 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567', uri: 'otpauth://totp/x', qr: '<svg/>' } }
      },
      'POST /api/auth/totp/register': (init: RequestInit | undefined) => {
        const body = JSON.parse(String(init?.body)) as { code: string }
        sent.push(body)
        return body.code === '123456' ? { body: { name: 'tenno_01' } } : { status: 400, body: { error: 'código' } }
      },
      '/api/progress': { data: null, revision: 0 },
      'PUT /api/progress': (init: RequestInit | undefined) => {
        saved = JSON.parse(String(init?.body))
        return { body: { revision: 1 } }
      },
    })
    renderAt('/privacy')
    fireEvent.click(await screen.findByRole('button', { name: 'Entrar' }))
    const dialog = within(screen.getByRole('dialog', { name: 'Entrar para sincronizar' }))
    expect(dialog.getByText(/separada da sua conta Warframe/)).toBeInTheDocument()
    fireEvent.click(dialog.getByRole('tab', { name: 'Criar conta' }))

    fireEvent.change(dialog.getByLabelText('Nome de usuário'), { target: { value: 'usado' } })
    fireEvent.click(dialog.getByRole('button', { name: 'Continuar' }))
    expect(await dialog.findByText(/Esse nome já está em uso/)).toBeInTheDocument()

    fireEvent.change(dialog.getByLabelText('Nome de usuário'), { target: { value: 'Tenno_01' } })
    fireEvent.click(dialog.getByRole('button', { name: 'Continuar' }))
    const qr = await dialog.findByRole('img', { name: 'QR code para o app autenticador' })
    expect(qr.getAttribute('src')).toBe(`data:image/svg+xml;charset=utf-8,${encodeURIComponent('<svg/>')}`)
    expect(dialog.getByText('ABCD EFGH IJKL MNOP QRST UVWX YZ23 4567')).toBeInTheDocument()
    expect(dialog.getByRole('link', { name: /abra direto no app/ })).toHaveAttribute('href', 'otpauth://totp/x')

    const code = dialog.getByLabelText('Código de 6 dígitos do app')
    fireEvent.change(code, { target: { value: '12 34 5a' } })
    expect(code).toHaveValue('12345')
    fireEvent.change(code, { target: { value: '654321' } })
    fireEvent.click(dialog.getByRole('button', { name: 'Criar conta' }))
    expect(await dialog.findByText(/Código incorreto/)).toBeInTheDocument()

    fireEvent.change(dialog.getByLabelText('Código de 6 dígitos do app'), { target: { value: '123456' } })
    fireEvent.click(dialog.getByRole('button', { name: 'Criar conta' }))
    expect(await screen.findByRole('button', { name: 'Conta' })).toBeInTheDocument()
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(sent.at(-1)).toEqual({ username: 'tenno_01', secret: 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567', code: '123456' })
    await waitFor(() => expect(saved).toMatchObject({ revision: 0, data: { items: { [VOLT]: 'owned' } } }))
  })

  it('entra com usuário e código, e explica código errado e bloqueio', async () => {
    let tries = 0
    mockFetch({
      '/api/auth/me': () => ({ status: 401, body: {} }),
      '/api/auth/methods': { email: false, totp: true },
      'POST /api/auth/totp/login': () => {
        tries++
        if (tries === 1) return { status: 400, body: {} }
        if (tries === 2) return { status: 429, body: {} }
        return { body: { name: 'tenno_01' } }
      },
      '/api/progress': { data: null, revision: 0 },
    })
    renderAt('/privacy')
    fireEvent.click(await screen.findByRole('button', { name: 'Entrar' }))
    const dialog = within(screen.getByRole('dialog', { name: 'Entrar para sincronizar' }))
    const submit = () => {
      fireEvent.change(dialog.getByLabelText('Nome de usuário'), { target: { value: 'tenno_01' } })
      fireEvent.change(dialog.getByLabelText('Código de 6 dígitos do app'), { target: { value: '000000' } })
      fireEvent.submit(dialog.getByLabelText('Código de 6 dígitos do app').closest('form')!)
    }
    submit()
    expect(await dialog.findByText(/Usuário ou código incorreto/)).toBeInTheDocument()
    expect(dialog.getByLabelText('Código de 6 dígitos do app')).toHaveValue('')
    // sem e-mail ligado no servidor, a opção nem aparece
    expect(dialog.queryByRole('button', { name: /link no e-mail/ })).not.toBeInTheDocument()
    submit()
    expect(await dialog.findByText(/Muitos códigos errados/)).toBeInTheDocument()
    submit()
    expect(await screen.findByRole('button', { name: 'Conta' })).toBeInTheDocument()
  })

  it('com o e-mail ligado no servidor, ainda dá para pedir o link', async () => {
    let sent: unknown = null
    let calls = 0
    mockFetch({
      '/api/auth/me': () => ({ status: 401, body: { error: 'entre' } }),
      '/api/auth/methods': { email: true, totp: true },
      'POST /api/auth/login': (init: RequestInit | undefined) => {
        calls++
        sent = JSON.parse(String(init?.body))
        return calls === 1 ? { status: 429, body: { error: 'muitos' } } : { status: 204 }
      },
    })
    renderAt('/privacy')
    fireEvent.click(await screen.findByRole('button', { name: 'Entrar' }))
    const dialog = within(screen.getByRole('dialog', { name: 'Entrar para sincronizar' }))
    fireEvent.click(await dialog.findByRole('button', { name: 'Prefere entrar com um link no e-mail?' }))
    fireEvent.change(dialog.getByLabelText('Seu e-mail'), { target: { value: 'tenno@exemplo.com' } })
    fireEvent.click(dialog.getByRole('button', { name: 'Mandar link' }))
    expect(await dialog.findByText(/Muitos pedidos seguidos/)).toBeInTheDocument()
    fireEvent.click(dialog.getByRole('button', { name: 'Mandar link' }))
    expect(await screen.findByRole('dialog', { name: 'Veja seu e-mail' })).toHaveTextContent('tenno@exemplo.com')
    expect(sent).toEqual({ email: 'tenno@exemplo.com', lang: 'pt' })
  })

  it('o link do e-mail entra com um clique e junta o progresso daqui', async () => {
    progress.setItem(VOLT, 'owned')
    let saved: unknown = null
    mockFetch({
      '/api/auth/me': () => ({ status: 401, body: {} }),
      'POST /api/auth/verify': { name: 'tenno@exemplo.com' },
      '/api/progress': { data: null, revision: 0 },
      'PUT /api/progress': (init: RequestInit | undefined) => {
        saved = JSON.parse(String(init?.body))
        return { body: { revision: 1 } }
      },
    })
    renderAt(`/login?token=${'a'.repeat(64)}`)
    fireEvent.click(await screen.findByRole('button', { name: 'Entrar' }))
    expect(await screen.findByRole('heading', { name: 'Pronto, você entrou' })).toBeInTheDocument()
    expect(screen.getByText(/tenno@exemplo.com/)).toBeInTheDocument()
    await waitFor(() => expect(saved).toMatchObject({ revision: 0, data: { items: { [VOLT]: 'owned' } } }))
    expect(screen.getByRole('button', { name: 'Conta' })).toBeInTheDocument()
  })

  it('link vencido oferece pedir outro', async () => {
    mockFetch({
      '/api/auth/me': () => ({ status: 401, body: {} }),
      'POST /api/auth/verify': () => ({ status: 400, body: { error: 'link inválido' } }),
    })
    renderAt(`/login?token=${'a'.repeat(64)}`)
    fireEvent.click(await screen.findByRole('button', { name: 'Entrar' }))
    fireEvent.click(await screen.findByRole('button', { name: 'Pedir outro link' }))
    expect(screen.getByRole('dialog', { name: 'Entrar para sincronizar' })).toBeInTheDocument()
  })

  it('sem token, a página já diz que o link não vale', async () => {
    mockFetch({ '/api/auth/me': () => ({ status: 401, body: {} }) })
    renderAt('/login')
    expect(screen.getByRole('heading', { name: 'Esse link não vale mais' })).toBeInTheDocument()
  })

  it('conectado mostra a sincronização, sai e apaga a conta', async () => {
    let deleted = false
    mockFetch({
      '/api/auth/me': { name: 'tenno_01' },
      '/api/progress': { data: null, revision: 0 },
      'POST /api/auth/logout': () => ({ status: 204 }),
      'DELETE /api/account': () => {
        deleted = true
        return { status: 204 }
      },
    })
    renderAt('/privacy')
    fireEvent.click(await screen.findByRole('button', { name: 'Conta' }))
    const dialog = within(screen.getByRole('dialog', { name: 'Sua conta' }))
    expect(dialog.getByText('tenno_01')).toBeInTheDocument()
    await waitFor(() => expect(dialog.getByRole('status')).toHaveTextContent('Sincronizado'))

    fireEvent.click(dialog.getByRole('button', { name: 'Apagar conta' }))
    const confirm = within(screen.getByRole('alertdialog', { name: 'Apagar a conta?' }))
    fireEvent.click(confirm.getByRole('button', { name: 'Apagar conta' }))
    expect(await screen.findByRole('button', { name: 'Entrar' })).toBeInTheDocument()
    expect(deleted).toBe(true)
  })

  it('o salvar progresso oferece entrar, e a página de privacidade diz o que fica guardado', async () => {
    mockFetch({ '/api/auth/me': () => ({ status: 401, body: {} }) })
    renderAt('/privacy')
    expect(screen.getByRole('heading', { name: 'Privacidade' })).toBeInTheDocument()
    expect(screen.getByText(/Não pedimos nem guardamos o login ou a senha/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Salvar progresso' }))
    const backup = within(screen.getByRole('dialog', { name: 'Salvar seu progresso' }))
    fireEvent.click(await backup.findByRole('button', { name: 'Entrar' }))
    expect(screen.getByRole('dialog', { name: 'Entrar para sincronizar' })).toBeInTheDocument()
  })
})
