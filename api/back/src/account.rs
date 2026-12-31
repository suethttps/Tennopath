//! Contas do Tennos Path: entrar com link no e-mail (se ligado) ou app autenticador, e
//! guardar o progresso. Uma conta pode ter as duas formas, e pôr ou tirar uma delas depois.
//!
//! Nada aqui tem a ver com a conta Warframe: o site nunca pede login ou senha do jogo.
//! Tokens (link e sessão) só existem no banco como hash SHA-256.

use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{HeaderMap, HeaderValue, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{
    mail::Mail,
    report,
    routes::{ApiError, ApiResult, AppState},
    totp,
};

pub const COOKIE: &str = "tp_session";
/// O link vale por 15 minutos e uma vez só.
const LINK_MINUTES: i32 = 15;
/// Sessão some depois de 180 dias sem uso.
const SESSION_DAYS: i32 = 180;
/// Pedidos de link por e-mail a cada 15 minutos, e por IP a cada hora.
const PER_EMAIL: i64 = 3;
const PER_IP: i64 = 10;
/// Códigos errados por usuário a cada 15 minutos, e por IP a cada hora.
const TOTP_FAILS_PER_USER: i64 = 5;
const TOTP_FAILS_PER_IP: i64 = 20;
/// Contas novas por IP a cada hora.
const REGISTERS_PER_IP: i64 = 5;
const ISSUER: &str = "Tennos Path";
/// O progresso de alguém com tudo marcado fica bem abaixo disso.
pub const MAX_PROGRESS_BYTES: usize = 1024 * 1024;

pub(crate) fn new_token() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("gerador de números aleatórios do sistema");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// Validação simples: o e-mail de verdade é confirmado pelo próprio link.
pub fn normalize_email(raw: &str) -> Option<String> {
    let email = raw.trim().to_lowercase();
    let (local, domain) = email.split_once('@')?;
    let ok = email.len() <= 254
        && !local.is_empty()
        && local.len() <= 64
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
        && email.chars().all(|c| c.is_ascii_graphic() || !c.is_ascii())
        && !email
            .chars()
            .any(|c| c.is_control() || "<>()[],;:\\\"".contains(c));
    ok.then_some(email)
}

/// Nome de usuário: 3 a 24 letras sem acento, números, `_`, `-` ou `.`, em minúsculas.
pub fn normalize_username(raw: &str) -> Option<String> {
    let name = raw.trim().to_lowercase();
    let ok = (3..=24).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-.".contains(&b))
        && name
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphanumeric());
    ok.then_some(name)
}

/// O nginx da frente põe o IP de quem pediu; sem ele (dev) não há limite por IP.
fn client_ip(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

fn email_off() -> ApiError {
    ApiError(
        StatusCode::NOT_FOUND,
        "entrar por e-mail está desligado".into(),
    )
}

fn too_many() -> ApiError {
    ApiError(
        StatusCode::TOO_MANY_REQUESTS,
        "muitos pedidos de link: espere alguns minutos".into(),
    )
}

// ---------- pedir o link ----------

#[derive(Deserialize)]
pub struct LoginRequest {
    email: String,
    lang: Option<String>,
}

/// `POST /api/auth/login`: manda o link. Responde igual exista a conta ou não.
pub async fn request_login(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> ApiResult<StatusCode> {
    if !s.auth_email {
        return Err(email_off());
    }
    let email = normalize_email(&req.email).ok_or_else(bad_email)?;
    send_link(
        &s,
        &headers,
        &email,
        None,
        req.lang.as_deref() == Some("pt"),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

fn bad_email() -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, "e-mail inválido".into())
}

/// Grava o token e manda o link. Com `account_id`, o link põe o e-mail nessa conta em vez
/// de entrar na conta do e-mail.
async fn send_link(
    s: &AppState,
    headers: &HeaderMap,
    email: &str,
    account_id: Option<i64>,
    pt: bool,
) -> ApiResult<()> {
    let ip = client_ip(headers);

    sqlx::query("DELETE FROM login_tokens WHERE expires_at < now() - interval '1 day'")
        .execute(&s.pool)
        .await?;
    let (by_email, by_ip): (i64, i64) = sqlx::query_as(concat!(
        "SELECT count(*) FILTER (WHERE email = $1 AND created_at > now() - interval '15 minutes'),",
        " count(*) FILTER (WHERE $2::text IS NOT NULL AND ip = $2 AND created_at > now() - interval '1 hour')",
        " FROM login_tokens"
    ))
    .bind(email)
    .bind(&ip)
    .fetch_one(&s.pool)
    .await?;
    if by_email >= PER_EMAIL || by_ip >= PER_IP {
        return Err(too_many());
    }

    let token = new_token();
    sqlx::query(concat!(
        "INSERT INTO login_tokens (token_hash, email, ip, expires_at, account_id)",
        " VALUES ($1, $2, $3, now() + make_interval(mins => $4), $5)"
    ))
    .bind(hash(&token))
    .bind(email)
    .bind(&ip)
    .bind(LINK_MINUTES)
    .bind(account_id)
    .execute(&s.pool)
    .await?;

    let purpose = if account_id.is_some() {
        Purpose::AddEmail
    } else {
        Purpose::SignIn
    };
    let mail = login_mail(email, &s.public_url, &token, pt, purpose);
    if let Err(e) = s.mailer.send(mail).await {
        tracing::error!(error = %e, "não deu para mandar o link");
        return Err(ApiError(
            StatusCode::BAD_GATEWAY,
            "não deu para mandar o e-mail agora".into(),
        ));
    }
    Ok(())
}

/// HTML do e-mail, com o visual do site. Os textos entram já escapados.
const LOGIN_HTML: &str = include_str!("templates/login.html");

pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Para que serve o link: entrar, ou confirmar o e-mail novo de uma conta.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    SignIn,
    AddEmail,
}

fn login_mail(to: &str, site: &str, token: &str, pt: bool, purpose: Purpose) -> Mail {
    let link = format!("{site}/login?token={token}");
    let [
        mut subject,
        mut title,
        mut intro,
        mut button,
        fallback,
        outro,
        footer,
    ] = if pt {
        [
            "Seu link para entrar no Tennos Path",
            "Entrar no Tennos Path",
            "Clique no botão para entrar no Tennos Path neste aparelho. O link vale por 15 minutos e só uma vez.",
            "Entrar",
            "Se o botão não funcionar, copie este endereço no navegador:",
            "Se não foi você que pediu, ignore este e-mail. O Tennos Path nunca pede o login nem a senha da sua conta Warframe.",
            "Projeto de fã, sem vínculo com a Digital Extremes. Warframe e suas imagens pertencem à Digital Extremes.",
        ]
    } else {
        [
            "Your link to sign in to Tennos Path",
            "Sign in to Tennos Path",
            "Click the button to sign in to Tennos Path on this device. The link works once, for 15 minutes.",
            "Sign in",
            "If the button does not work, paste this address into your browser:",
            "If you did not ask for it, ignore this email. Tennos Path never asks for your Warframe account login or password.",
            "Fan project, not affiliated with Digital Extremes. Warframe and its images belong to Digital Extremes.",
        ]
    };
    if purpose == Purpose::AddEmail {
        [subject, title, intro, button] = if pt {
            [
                "Confirme seu e-mail no Tennos Path",
                "Confirmar o e-mail",
                "Clique no botão para usar este e-mail para entrar na sua conta do Tennos Path. O link vale por 15 minutos e só uma vez.",
                "Confirmar e-mail",
            ]
        } else {
            [
                "Confirm your email on Tennos Path",
                "Confirm your email",
                "Click the button to use this email to sign in to your Tennos Path account. The link works once, for 15 minutes.",
                "Confirm email",
            ]
        };
    }
    let mut html = LOGIN_HTML.to_string();
    for (key, value) in [
        ("lang", if pt { "pt-BR" } else { "en" }),
        ("subject", subject),
        ("title", title),
        ("intro", intro),
        ("button", button),
        ("fallback", fallback),
        ("outro", outro),
        ("footer", footer),
        ("link", &link),
        ("site", site),
    ] {
        html = html.replace(&format!("{{{{{key}}}}}"), &escape(value));
    }
    Mail {
        to: to.into(),
        subject: subject.into(),
        text: format!("{title}\n\n{intro}\n\n{link}\n\n{outro}\n\n{footer}\n"),
        html,
        unsubscribe: None,
    }
}

// ---------- confirmar o link ----------

#[derive(Deserialize)]
pub struct VerifyRequest {
    token: String,
}

/// `POST /api/auth/verify`: troca o token do link por uma sessão (cookie).
pub async fn verify(
    State(s): State<AppState>,
    Json(req): Json<VerifyRequest>,
) -> ApiResult<Response> {
    if !s.auth_email {
        return Err(email_off());
    }
    let invalid = || {
        ApiError(
            StatusCode::BAD_REQUEST,
            "link inválido ou vencido: peça outro".into(),
        )
    };
    if req.token.len() != 64 {
        return Err(invalid());
    }
    let found: Option<(String, Option<i64>)> = sqlx::query_as(concat!(
        "DELETE FROM login_tokens WHERE token_hash = $1 AND expires_at > now()",
        " RETURNING email, account_id"
    ))
    .bind(hash(&req.token))
    .fetch_optional(&s.pool)
    .await?;
    let (email, add_to) = found.ok_or_else(invalid)?;

    let (account_id, start): (i64, Start) =
        match add_to {
            // link para pôr o e-mail numa conta que já existe
            Some(id) => {
                let used: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT 1 FROM accounts WHERE email = $1 AND id <> $2)",
                )
                .bind(&email)
                .bind(id)
                .fetch_one(&s.pool)
                .await?;
                if used {
                    return Err(email_taken());
                }
                sqlx::query_scalar(
                "UPDATE accounts SET email = $1, last_login_at = now() WHERE id = $2 RETURNING id",
            )
            .bind(&email)
            .bind(id)
            .fetch_optional(&s.pool)
            .await
            .map_err(|e| if is_unique(&e) { email_taken() } else { e.into() })?
            .map(|id| (id, Start::Added))
            .ok_or_else(invalid)?
            }
            None => {
                // `xmax = 0`: a linha acabou de ser inserida (conta nova), não atualizada
                let (id, created): (i64, bool) = sqlx::query_as(concat!(
                    "INSERT INTO accounts (email) VALUES ($1)",
                    " ON CONFLICT (email) DO UPDATE SET last_login_at = now()",
                    " RETURNING id, xmax = 0"
                ))
                .bind(&email)
                .fetch_one(&s.pool)
                .await?;
                (
                    id,
                    if created {
                        Start::Created
                    } else {
                        Start::Login
                    },
                )
            }
        };
    start_session(&s, account_id, start).await
}

fn email_taken() -> ApiError {
    ApiError(
        StatusCode::CONFLICT,
        "esse e-mail já é de outra conta".into(),
    )
}

/// O banco recusou por já existir (e-mail ou nome de usuário de outra conta).
fn is_unique(e: &sqlx::Error) -> bool {
    e.as_database_error()
        .is_some_and(|d| d.kind() == sqlx::error::ErrorKind::UniqueViolation)
}

/// Como a conta aparece no site: o nome que mostra e as formas de entrar que tem.
async fn account_info(s: &AppState, account_id: i64) -> Result<Value, sqlx::Error> {
    let (email, username, totp): (Option<String>, Option<String>, bool) = sqlx::query_as(
        "SELECT email, username, totp_secret IS NOT NULL FROM accounts WHERE id = $1",
    )
    .bind(account_id)
    .fetch_one(&s.pool)
    .await?;
    Ok(info_json(email, username, totp))
}

fn info_json(email: Option<String>, username: Option<String>, totp: bool) -> Value {
    let name = email
        .clone()
        .or_else(|| username.clone())
        .unwrap_or_default();
    json!({ "name": name, "email": email, "username": username, "totp": totp })
}

/// Como a sessão começou. O site usa para decidir o que fazer com o progresso marcado
/// sem conta: só uma conta nova fica com ele; entrar numa conta que existe traz o dela.
#[derive(Clone, Copy, PartialEq)]
enum Start {
    /// Entrou numa conta que já existia.
    Login,
    /// A conta acabou de ser criada (`created: true`).
    Created,
    /// O link era para pôr o e-mail numa conta que já existe (`added: true`).
    Added,
}

/// Cria a sessão e devolve o cookie, com a conta (`account_info`) no corpo e, conforme
/// `start`, `created` ou `added`.
async fn start_session(s: &AppState, account_id: i64, start: Start) -> ApiResult<Response> {
    sqlx::query("DELETE FROM sessions WHERE expires_at < now()")
        .execute(&s.pool)
        .await?;
    let session = new_token();
    sqlx::query(concat!(
        "INSERT INTO sessions (token_hash, account_id, expires_at)",
        " VALUES ($1, $2, now() + make_interval(days => $3))"
    ))
    .bind(hash(&session))
    .bind(account_id)
    .bind(SESSION_DAYS)
    .execute(&s.pool)
    .await?;

    let cookie = format!(
        "{COOKIE}={session}; Path=/api; HttpOnly; SameSite=Lax; Max-Age={}{}",
        SESSION_DAYS as i64 * 86_400,
        if s.public_url.starts_with("https://") {
            "; Secure"
        } else {
            ""
        }
    );
    active(s, account_id).await;
    let mut body = account_info(s, account_id).await?;
    match start {
        Start::Created => body["created"] = json!(true),
        Start::Added => body["added"] = json!(true),
        Start::Login => {}
    }
    Ok(with_cookie(Json(body), &cookie))
}

fn with_cookie(body: impl IntoResponse, cookie: &str) -> Response {
    let mut res = body.into_response();
    res.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(cookie).expect("cookie é ASCII"),
    );
    res
}

fn clear_cookie() -> String {
    format!("{COOKIE}=; Path=/api; HttpOnly; SameSite=Lax; Max-Age=0")
}

// ---------- sessão ----------

/// Quem está logado. Sem cookie válido a rota responde 401.
pub struct Session {
    pub account_id: i64,
    /// O e-mail ou, sem e-mail, o nome de usuário.
    pub name: String,
    pub email: Option<String>,
    pub username: Option<String>,
    pub totp: bool,
}

fn session_cookie(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|pair| pair.trim().strip_prefix(COOKIE)?.strip_prefix('='))
        .filter(|v| v.len() == 64)
}

impl FromRequestParts<AppState> for Session {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, s: &AppState) -> Result<Self, ApiError> {
        let unauthorized = || ApiError(StatusCode::UNAUTHORIZED, "entre na sua conta".into());
        let token_hash = hash(session_cookie(&parts.headers).ok_or_else(unauthorized)?);
        let found: Option<(i64, Option<String>, Option<String>, bool)> = sqlx::query_as(concat!(
            "SELECT a.id, a.email, a.username, a.totp_secret IS NOT NULL",
            " FROM sessions s JOIN accounts a ON a.id = s.account_id",
            " WHERE s.token_hash = $1 AND s.expires_at > now()"
        ))
        .bind(&token_hash)
        .fetch_optional(&s.pool)
        .await?;
        let (account_id, email, username, totp) = found.ok_or_else(unauthorized)?;
        // renova no máximo uma vez por dia, para não gravar a cada requisição
        sqlx::query(concat!(
            "UPDATE sessions SET last_seen_at = now(), expires_at = now() + make_interval(days => $2)",
            " WHERE token_hash = $1 AND last_seen_at < now() - interval '1 day'"
        ))
        .bind(&token_hash)
        .bind(SESSION_DAYS)
        .execute(&s.pool)
        .await?;
        let name = email
            .clone()
            .or_else(|| username.clone())
            .unwrap_or_default();
        Ok(Session {
            account_id,
            name,
            email,
            username,
            totp,
        })
    }
}

/// `GET /api/auth/me`: `{name, email, username, totp}`. O site pergunta uma vez cada vez
/// que é aberto, com ou sem conta: conta a abertura (e a conta ativa) para o relatório.
pub async fn me(
    State(s): State<AppState>,
    session: Result<Session, ApiError>,
) -> ApiResult<Json<Value>> {
    if let Err(e) = report::count_open(&s.pool).await {
        tracing::warn!("não contou a abertura do site: {e}");
    }
    let session = session?;
    active(&s, session.account_id).await;
    Ok(Json(info_json(
        session.email,
        session.username,
        session.totp,
    )))
}

/// Conta a conta como ativa hoje. Uma falha aqui não impede de usar o site.
async fn active(s: &AppState, account_id: i64) {
    if let Err(e) = report::count_active(&s.pool, account_id).await {
        tracing::warn!("não contou a conta ativa: {e}");
    }
}

/// `GET /api/auth/methods`: como dá para entrar agora.
pub async fn methods(State(s): State<AppState>) -> Json<Value> {
    Json(json!({ "email": s.auth_email, "totp": true }))
}

/// `POST /api/auth/logout`: encerra só esta sessão. Sem sessão também dá certo.
pub async fn logout(State(s): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    if let Some(token) = session_cookie(&headers) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(hash(token))
            .execute(&s.pool)
            .await?;
    }
    Ok(with_cookie(StatusCode::NO_CONTENT, &clear_cookie()))
}

/// `DELETE /api/account`: apaga a conta, o progresso guardado e todas as sessões.
pub async fn delete_account(State(s): State<AppState>, session: Session) -> ApiResult<Response> {
    sqlx::query("DELETE FROM accounts WHERE id = $1")
        .bind(session.account_id)
        .execute(&s.pool)
        .await?;
    sqlx::query("DELETE FROM login_tokens WHERE email = $1")
        .bind(&session.email)
        .execute(&s.pool)
        .await?;
    sqlx::query("DELETE FROM auth_attempts WHERE username = $1")
        .bind(&session.username)
        .execute(&s.pool)
        .await?;
    Ok(with_cookie(StatusCode::NO_CONTENT, &clear_cookie()))
}

// ---------- app autenticador ----------

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("relógio depois de 1970")
        .as_secs()
}

fn bad_username() -> ApiError {
    ApiError(
        StatusCode::BAD_REQUEST,
        "nome de usuário inválido: 3 a 24 letras, números, _ - ou .".into(),
    )
}

fn taken() -> ApiError {
    ApiError(StatusCode::CONFLICT, "esse nome já está em uso".into())
}

#[derive(Deserialize)]
pub struct SetupRequest {
    username: String,
}

/// `POST /api/auth/totp/setup`: confere se o nome está livre e gera o segredo para o app.
/// Nada é gravado: a conta só nasce no `register`, com um código certo desse segredo.
pub async fn totp_setup(
    State(s): State<AppState>,
    Json(req): Json<SetupRequest>,
) -> ApiResult<Json<Value>> {
    let username = normalize_username(&req.username).ok_or_else(bad_username)?;
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM accounts WHERE username = $1)")
            .bind(&username)
            .fetch_one(&s.pool)
            .await?;
    if exists {
        return Err(taken());
    }
    let secret = totp::new_secret();
    let uri = totp::uri(ISSUER, &username, &secret);
    Ok(Json(json!({
        "username": username,
        "secret": totp::base32(&secret),
        "uri": uri,
        "qr": totp::qr_svg(&uri),
    })))
}

#[derive(Deserialize)]
pub struct RegisterRequest {
    username: String,
    secret: String,
    code: String,
}

/// `POST /api/auth/totp/register`: cria a conta se o código bate com o segredo, e entra.
pub async fn totp_register(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RegisterRequest>,
) -> ApiResult<Response> {
    let username = normalize_username(&req.username).ok_or_else(bad_username)?;
    let secret = totp::from_base32(&req.secret)
        .filter(|s| s.len() == totp::SECRET_BYTES)
        .ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "segredo inválido".into()))?;
    let ip = client_ip(&headers);
    cleanup_attempts(&s).await?;
    let by_ip: i64 = sqlx::query_scalar(concat!(
        "SELECT count(*) FROM auth_attempts WHERE kind = 'register'",
        " AND $1::text IS NOT NULL AND ip = $1 AND created_at > now() - interval '1 hour'"
    ))
    .bind(&ip)
    .fetch_one(&s.pool)
    .await?;
    if by_ip >= REGISTERS_PER_IP {
        return Err(ApiError(
            StatusCode::TOO_MANY_REQUESTS,
            "muitas contas criadas daqui: espere um pouco".into(),
        ));
    }
    let step = totp::matching_step(&secret, &req.code, now()).ok_or_else(wrong_code)?;
    let id: Option<i64> = sqlx::query_scalar(concat!(
        "INSERT INTO accounts (username, totp_secret, totp_last_step) VALUES ($1, $2, $3)",
        " ON CONFLICT (username) DO NOTHING RETURNING id"
    ))
    .bind(&username)
    .bind(&secret)
    .bind(step as i64)
    .fetch_optional(&s.pool)
    .await?;
    let id = id.ok_or_else(taken)?;
    sqlx::query("INSERT INTO auth_attempts (kind, username, ip) VALUES ('register', $1, $2)")
        .bind(&username)
        .bind(&ip)
        .execute(&s.pool)
        .await?;
    start_session(&s, id, Start::Created).await
}

fn wrong_code() -> ApiError {
    ApiError(
        StatusCode::BAD_REQUEST,
        "usuário ou código incorreto: confira e espere o próximo código".into(),
    )
}

async fn cleanup_attempts(s: &AppState) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM auth_attempts WHERE created_at < now() - interval '1 day'")
        .execute(&s.pool)
        .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct TotpLogin {
    username: String,
    code: String,
}

/// `POST /api/auth/totp/login`: usuário + código do app. Errar muitas vezes bloqueia por um
/// tempo, e um código aceito não vale de novo (nem em outro aparelho).
pub async fn totp_login(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<TotpLogin>,
) -> ApiResult<Response> {
    let username = normalize_username(&req.username).ok_or_else(wrong_code)?;
    let ip = client_ip(&headers);
    cleanup_attempts(&s).await?;
    let (by_user, by_ip): (i64, i64) = sqlx::query_as(concat!(
        "SELECT count(*) FILTER (WHERE username = $1 AND created_at > now() - interval '15 minutes'),",
        " count(*) FILTER (WHERE $2::text IS NOT NULL AND ip = $2 AND created_at > now() - interval '1 hour')",
        " FROM auth_attempts WHERE kind = 'totp_failed'"
    ))
    .bind(&username)
    .bind(&ip)
    .fetch_one(&s.pool)
    .await?;
    if by_user >= TOTP_FAILS_PER_USER || by_ip >= TOTP_FAILS_PER_IP {
        return Err(ApiError(
            StatusCode::TOO_MANY_REQUESTS,
            "muitos códigos errados: espere alguns minutos".into(),
        ));
    }

    let found: Option<(i64, Vec<u8>)> = sqlx::query_as(
        "SELECT id, totp_secret FROM accounts WHERE username = $1 AND totp_secret IS NOT NULL",
    )
    .bind(&username)
    .fetch_optional(&s.pool)
    .await?;
    let matched = found.and_then(|(id, secret)| {
        totp::matching_step(&secret, &req.code, now()).map(|step| (id, step))
    });
    let Some((id, step)) = matched else {
        sqlx::query(
            "INSERT INTO auth_attempts (kind, username, ip) VALUES ('totp_failed', $1, $2)",
        )
        .bind(&username)
        .bind(&ip)
        .execute(&s.pool)
        .await?;
        return Err(wrong_code());
    };
    // só passa se o intervalo é mais novo que o último aceito: o mesmo código não entra duas vezes
    let fresh: Option<i64> = sqlx::query_scalar(concat!(
        "UPDATE accounts SET totp_last_step = $2, last_login_at = now()",
        " WHERE id = $1 AND (totp_last_step IS NULL OR totp_last_step < $2) RETURNING id"
    ))
    .bind(id)
    .bind(step as i64)
    .fetch_optional(&s.pool)
    .await?;
    if fresh.is_none() {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "esse código já foi usado: espere o próximo aparecer no app".into(),
        ));
    }
    start_session(&s, id, Start::Login).await
}

// ---------- pôr e tirar formas de entrar ----------

fn last_method() -> ApiError {
    ApiError(
        StatusCode::CONFLICT,
        "é a única forma de entrar na conta: ponha outra antes de tirar esta".into(),
    )
}

#[derive(Deserialize)]
pub struct AddEmail {
    email: String,
    lang: Option<String>,
}

/// `POST /api/account/email`: manda um link para confirmar o e-mail; só ao abrir o link ele
/// entra na conta (e passa a servir para entrar).
pub async fn add_email(
    State(s): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Json(req): Json<AddEmail>,
) -> ApiResult<StatusCode> {
    if !s.auth_email {
        return Err(email_off());
    }
    let email = normalize_email(&req.email).ok_or_else(bad_email)?;
    if session.email.as_deref() == Some(email.as_str()) {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "esse já é o e-mail da conta".into(),
        ));
    }
    send_link(
        &s,
        &headers,
        &email,
        Some(session.account_id),
        req.lang.as_deref() == Some("pt"),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /api/account/email`: só se a conta também entra pelo app autenticador.
pub async fn remove_email(State(s): State<AppState>, session: Session) -> ApiResult<Json<Value>> {
    if session.email.is_none() {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "a conta não tem e-mail".into(),
        ));
    }
    let done: Option<i64> = sqlx::query_scalar(concat!(
        "UPDATE accounts SET email = NULL WHERE id = $1",
        " AND username IS NOT NULL AND totp_secret IS NOT NULL RETURNING id"
    ))
    .bind(session.account_id)
    .fetch_optional(&s.pool)
    .await?;
    done.ok_or_else(last_method)?;
    sqlx::query("DELETE FROM login_tokens WHERE email = $1")
        .bind(&session.email)
        .execute(&s.pool)
        .await?;
    // os avisos iam para esse e-mail
    sqlx::query("DELETE FROM email_alerts WHERE account_id = $1")
        .bind(session.account_id)
        .execute(&s.pool)
        .await?;
    Ok(Json(account_info(&s, session.account_id).await?))
}

fn has_totp() -> ApiError {
    ApiError(
        StatusCode::CONFLICT,
        "a conta já entra pelo app autenticador".into(),
    )
}

/// `POST /api/account/totp/setup`: gera o segredo para pôr o app numa conta que entra por
/// e-mail. Pede um nome de usuário, que é o que se digita junto com o código.
pub async fn add_totp_setup(
    State(s): State<AppState>,
    session: Session,
    Json(req): Json<SetupRequest>,
) -> ApiResult<Json<Value>> {
    if session.totp {
        return Err(has_totp());
    }
    let username = normalize_username(&req.username).ok_or_else(bad_username)?;
    let used: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM accounts WHERE username = $1 AND id <> $2)",
    )
    .bind(&username)
    .bind(session.account_id)
    .fetch_one(&s.pool)
    .await?;
    if used {
        return Err(taken());
    }
    let secret = totp::new_secret();
    let uri = totp::uri(ISSUER, &username, &secret);
    Ok(Json(json!({
        "username": username,
        "secret": totp::base32(&secret),
        "uri": uri,
        "qr": totp::qr_svg(&uri),
    })))
}

/// `POST /api/account/totp`: liga o app se o código bate com o segredo.
pub async fn add_totp(
    State(s): State<AppState>,
    session: Session,
    Json(req): Json<RegisterRequest>,
) -> ApiResult<Json<Value>> {
    if session.totp {
        return Err(has_totp());
    }
    let username = normalize_username(&req.username).ok_or_else(bad_username)?;
    let secret = totp::from_base32(&req.secret)
        .filter(|s| s.len() == totp::SECRET_BYTES)
        .ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "segredo inválido".into()))?;
    let step = totp::matching_step(&secret, &req.code, now()).ok_or_else(|| {
        ApiError(
            StatusCode::BAD_REQUEST,
            "código incorreto: digite o que aparece agora no app".into(),
        )
    })?;
    let done: Option<i64> = sqlx::query_scalar(concat!(
        "UPDATE accounts SET username = $2, totp_secret = $3, totp_last_step = $4",
        " WHERE id = $1 AND totp_secret IS NULL RETURNING id"
    ))
    .bind(session.account_id)
    .bind(&username)
    .bind(&secret)
    .bind(step as i64)
    .fetch_optional(&s.pool)
    .await
    .map_err(|e| if is_unique(&e) { taken() } else { e.into() })?;
    done.ok_or_else(has_totp)?;
    Ok(Json(account_info(&s, session.account_id).await?))
}

/// `DELETE /api/account/totp`: só se a conta também entra por e-mail. O nome de usuário sai
/// junto, porque só serve para entrar com o código.
pub async fn remove_totp(State(s): State<AppState>, session: Session) -> ApiResult<Json<Value>> {
    if !session.totp {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "a conta não entra pelo app autenticador".into(),
        ));
    }
    let done: Option<i64> = sqlx::query_scalar(concat!(
        "UPDATE accounts SET username = NULL, totp_secret = NULL, totp_last_step = NULL",
        " WHERE id = $1 AND email IS NOT NULL RETURNING id"
    ))
    .bind(session.account_id)
    .fetch_optional(&s.pool)
    .await?;
    done.ok_or_else(last_method)?;
    sqlx::query("DELETE FROM auth_attempts WHERE username = $1")
        .bind(&session.username)
        .execute(&s.pool)
        .await?;
    Ok(Json(account_info(&s, session.account_id).await?))
}

// ---------- progresso ----------

/// `GET /api/progress`: `{data, revision}`; sem nada salvo, `data` é null e `revision` 0.
pub async fn get_progress(State(s): State<AppState>, session: Session) -> ApiResult<Json<Value>> {
    Ok(Json(current(&s, session.account_id).await?))
}

async fn current(s: &AppState, account_id: i64) -> Result<Value, sqlx::Error> {
    let row: Option<(Value, i64)> =
        sqlx::query_as("SELECT data, revision FROM progress WHERE account_id = $1")
            .bind(account_id)
            .fetch_optional(&s.pool)
            .await?;
    let (data, revision) = row.unwrap_or((Value::Null, 0));
    Ok(json!({ "data": data, "revision": revision }))
}

#[derive(Deserialize)]
pub struct SaveProgress {
    data: Value,
    /// A revisão que o dispositivo viu por último.
    revision: i64,
}

/// `PUT /api/progress`: salva se ninguém salvou desde `revision`; se alguém salvou,
/// responde 409 com o que está no servidor para o site juntar e tentar de novo.
pub async fn put_progress(
    State(s): State<AppState>,
    session: Session,
    Json(req): Json<SaveProgress>,
) -> ApiResult<Response> {
    let valid = req.data.get("version") == Some(&json!(1))
        && req.data.get("items").is_some_and(Value::is_object)
        && req.data.get("mods").is_some_and(Value::is_object);
    if !valid {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "progresso inválido".into(),
        ));
    }
    let saved: Option<i64> = if req.revision == 0 {
        sqlx::query_scalar(concat!(
            "INSERT INTO progress (account_id, data, revision) VALUES ($1, $2, 1)",
            " ON CONFLICT (account_id) DO NOTHING RETURNING revision"
        ))
        .bind(session.account_id)
        .bind(&req.data)
        .fetch_optional(&s.pool)
        .await?
    } else {
        sqlx::query_scalar(concat!(
            "UPDATE progress SET data = $2, revision = revision + 1, updated_at = now()",
            " WHERE account_id = $1 AND revision = $3 RETURNING revision"
        ))
        .bind(session.account_id)
        .bind(&req.data)
        .bind(req.revision)
        .fetch_optional(&s.pool)
        .await?
    };
    Ok(match saved {
        Some(revision) => Json(json!({ "revision": revision })).into_response(),
        None => (
            StatusCode::CONFLICT,
            Json(current(&s, session.account_id).await?),
        )
            .into_response(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails() {
        assert_eq!(
            normalize_email("  Tenno@Exemplo.COM "),
            Some("tenno@exemplo.com".into())
        );
        assert_eq!(
            normalize_email("a.b+wf@sub.exemplo.com.br"),
            Some("a.b+wf@sub.exemplo.com.br".into())
        );
        for bad in [
            "",
            "sem-arroba",
            "@exemplo.com",
            "a@exemplo",
            "a@.com",
            "a@b.com.",
            "a b@c.com",
            "a@b@c.com",
            "<a>@b.com",
        ] {
            assert_eq!(normalize_email(bad), None, "{bad}");
        }
    }

    #[test]
    fn nomes_de_usuario() {
        assert_eq!(normalize_username("  Tenno_01 "), Some("tenno_01".into()));
        assert_eq!(normalize_username("a.b-c"), Some("a.b-c".into()));
        for bad in [
            "",
            "ab",
            "_tenno",
            "tenno lotus",
            "ténno",
            &"a".repeat(25),
            "a@b",
        ] {
            assert_eq!(normalize_username(bad), None, "{bad}");
        }
    }

    #[test]
    fn cookie_da_sessao() {
        let token = "a".repeat(64);
        let mut h = HeaderMap::new();
        h.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("x=1; {COOKIE}={token}; y=2")).unwrap(),
        );
        assert_eq!(session_cookie(&h), Some(token.as_str()));
        h.insert(header::COOKIE, HeaderValue::from_static("tp_session=curto"));
        assert_eq!(session_cookie(&h), None);
    }

    #[test]
    fn tokens_sao_unicos_e_o_hash_nao_e_o_token() {
        let (a, b) = (new_token(), new_token());
        assert_ne!(a, b);
        assert_eq!(a.len(), 64);
        assert_eq!(hash(&a).len(), 32);
    }

    #[test]
    fn email_no_idioma_de_quem_pediu_com_o_visual_do_site() {
        let pt = login_mail("a@b.com", "http://x", "1", true, Purpose::SignIn);
        assert!(pt.subject.contains("entrar") && pt.text.contains("http://x/login?token=1"));
        assert!(pt.html.contains(r#"<html lang="pt-BR">"#));
        assert!(pt.html.contains(r#"href="http://x/login?token=1""#));
        assert!(
            pt.html
                .contains(r#"src="http://x/brand/apple-touch-icon.png""#)
        );
        assert!(pt.html.contains("#d6b46c"), "dourado do site");
        assert!(!pt.html.contains("{{"), "sobrou marcador sem trocar");
        let en = login_mail("a@b.com", "l", "t", false, Purpose::SignIn);
        assert!(en.text.contains("never asks for your Warframe"));
        assert!(en.html.contains("Fan project, not affiliated"));
        let add = login_mail("a@b.com", "http://x", "1", true, Purpose::AddEmail);
        assert!(add.subject.contains("Confirme seu e-mail"));
        assert!(
            add.html.contains("Confirmar e-mail") && add.text.contains("http://x/login?token=1")
        );
    }

    #[test]
    fn escapa_o_html() {
        assert_eq!(
            escape(r#"<a href="x">&</a>"#),
            "&lt;a href=&quot;x&quot;&gt;&amp;&lt;/a&gt;"
        );
    }
}
