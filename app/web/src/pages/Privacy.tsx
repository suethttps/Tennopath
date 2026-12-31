import { REPO_URL } from '../lib/feedback'
import { t } from '../lib/i18n'

/** `/privacy`: o que o site guarda, para quê e como apagar. */
export default function Privacy() {
  return (
    <article className="panel privacy">
      <h1>{t('Privacidade', 'Privacy')}</h1>
      <p>
        {t(
          'O Tennos Path funciona sem conta: o que você marca fica só no seu navegador. A conta é opcional e serve apenas para ver o mesmo progresso em mais de um aparelho.',
          'Tennos Path works without an account: what you mark stays in your browser only. The account is optional and only lets you see the same progress on more than one device.',
        )}
      </p>
      <h2>{t('O que guardamos com uma conta', 'What we keep with an account')}</h2>
      <ul>
        <li>
          {t(
            'Só o que serve para você entrar: o e-mail, se entrar por link no e-mail, e o nome de usuário com a chave do app autenticador, se usar o app (para conferir o código). Se ligar os dois, guardamos os dois.',
            'Only what lets you sign in: your email, if you sign in with an email link, and your username with the authenticator app key, if you use the app (to check the code). If you turn on both, we keep both.',
          )}
        </li>
        <li>
          {t(
            'Seu progresso: os itens, mods, missões e Intrínsecos que você marcou, e o MR que você informou.',
            'Your progress: the items, mods, missions and intrinsics you marked, and the MR you entered.',
          )}
        </li>
        <li>
          {t(
            'Um cookie de sessão para manter você conectado, e o endereço IP de cada tentativa de entrada e de cada conta criada, apagado em até um dia, para evitar abuso.',
            'A session cookie to keep you signed in, and the IP address of each sign-in attempt and each new account, deleted within a day, to prevent abuse.',
          )}
        </li>
      </ul>
      <h2>{t('Contagem de uso', 'Usage counts')}</h2>
      <p>
        {t(
          'Para saber se o site está sendo usado, contamos quantas vezes ele é aberto por dia e quantas contas o usaram no dia (cada conta guarda só a data do último uso). São só números: não guardamos quem abriu, nem o IP, nem usamos cookies de rastreamento ou serviços de análise.',
          'To know whether the site is being used, we count how many times it is opened each day and how many accounts used it that day (each account keeps only the date it was last used). These are only numbers: we do not keep who opened it, nor the IP, and we use no tracking cookies or analytics services.',
        )}
      </p>
      <h2>{t('Avisos de rotação', 'Rotation alerts')}</h2>
      <p>
        {t(
          'Se você ligar as notificações na página de Rotação, guardamos o endereço que o seu navegador cria no serviço de notificação dele (Google, Mozilla, Apple ou Microsoft), as chaves que cifram a mensagem e os vendedores escolhidos, sem conta e sem saber quem é. A mensagem vai cifrada: o serviço só a entrega. Desmarcar todos apaga a inscrição. Os avisos por e-mail vão para o e-mail da sua conta e param pelo link no fim de cada e-mail, desmarcando no painel ou apagando a conta.',
          'If you turn on notifications on the Rotation page, we keep the address your browser creates on its notification service (Google, Mozilla, Apple or Microsoft), the keys that encrypt the message and the vendors you picked, with no account and without knowing who you are. The message goes encrypted: the service only delivers it. Unchecking them all deletes the subscription. Email alerts go to your account’s email and stop with the link at the end of each email, by unchecking them in the panel, or by deleting the account.',
        )}
      </p>
      <p>
        {t(
          'Não pedimos nem guardamos o login ou a senha da sua conta Warframe. Não vendemos nem compartilhamos seus dados; se você usar o e-mail, ele só passa pelo serviço que entrega a mensagem.',
          'We never ask for or keep your Warframe account login or password. We do not sell or share your data; if you use your email, it only goes through the service that delivers the message.',
        )}
      </p>
      <h2>{t('Apagar seus dados', 'Deleting your data')}</h2>
      <p>
        {t(
          'Em “Conta” → “Apagar conta”, o nome de usuário (ou e-mail), a chave do app, o progresso guardado e as sessões são apagados na hora. Para levar uma cópia do progresso, use “Salvar progresso” → “Baixar”.',
          'In “Account” → “Delete account”, your username (or email), the app key, the stored progress and the sessions are deleted right away. To keep a copy of your progress, use “Save progress” → “Download”.',
        )}
      </p>
      <p>
        {t('Dúvidas: abra uma issue no ', 'Questions: open an issue on ')}
        <a className="link" href={`${REPO_URL}/issues`} target="_blank" rel="noreferrer">
          GitHub
        </a>
        .
      </p>
    </article>
  )
}
