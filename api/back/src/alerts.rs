//! Avisos de rotação: o jogador escolhe de quais vendedores quer saber quando o estoque
//! renova, e recebe por notificação no aparelho (Web Push, sem conta) e/ou por e-mail (no
//! e-mail da conta, já confirmado pelo link de entrada).
//!
//! A cada [`TICK`] o back lê o estoque no data_warframe e compara com o último visto
//! (`vendor_seen`): cada vendedor que renovou vira uma novidade (`vendor_news`). Quando as
//! novidades param de chegar por [`QUIET_MINUTES`], cada inscrito recebe um aviso só com as
//! dos vendedores que escolheu: o reset de segunda (Teshin, Bird 3, Circuito) vai junto.
//!
//! Na primeira leitura de um vendedor não há aviso: só guarda o que viu.

use std::{sync::Arc, time::Duration};

use anyhow::Context;
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::StatusCode,
};
use base64ct::{Base64UrlUnpadded, Encoding};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use web_push_native::{
    Auth, WebPushBuilder,
    jwt_simple::algorithms::{ECDSAP256PublicKeyLike, ES256KeyPair},
    p256::PublicKey,
};

use crate::{
    account::{Session, escape, new_token},
    mail::Mail,
    routes::{ApiError, ApiResult, AppState},
};

/// Os vendedores com aviso, na ordem da página.
pub const VENDORS: [&str; 7] = [
    "teshin",
    "acrithis",
    "bird3",
    "circuit",
    "natahgasa",
    "baro",
    "varzia",
];
/// De quanto em quanto tempo o estoque é conferido.
pub const TICK: Duration = Duration::from_secs(2 * 60);
/// Espera as novidades pararem de chegar antes de avisar, para ir um aviso só.
const QUIET_MINUTES: i32 = 10;
/// Novidade mais velha que isso não vira aviso (o servidor ficou fora, o push falhou).
const STALE_HOURS: i32 = 24;
/// A notificação espera o aparelho ligar por até um dia.
const PUSH_TTL: Duration = Duration::from_secs(24 * 60 * 60);
/// Serviços de push dos navegadores: o back só manda para eles.
const PUSH_HOSTS: [&str; 5] = [
    "fcm.googleapis.com",         // Chrome, Edge no Android, Opera, Samsung
    "jmt17.google.com",           // Chromium sem as chaves do Google
    ".push.services.mozilla.com", // Firefox
    ".push.apple.com",            // Safari
    ".notify.windows.com",        // Edge no Windows
];

const DAY_MS: i64 = 86_400_000;
const WEEK_MS: i64 = 7 * DAY_MS;
/// Segunda-feira, 5/1/1970, 00:00 UTC: as semanas do jogo viram na segunda.
const MONDAY_MS: i64 = 4 * DAY_MS;
/// Segunda que começa o ciclo de 3 semanas do Bird 3 (12/9/2022).
const BIRD3_EPOCH_MS: i64 = 1_662_940_800_000;

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

/// Início da semana do jogo (segunda, 00:00 UTC).
pub fn week_start(now: i64) -> i64 {
    now - (now - MONDAY_MS).rem_euclid(WEEK_MS)
}

// ---------- Web Push ----------

/// Manda as notificações, assinadas com a chave VAPID do site (`VAPID_PRIVATE_KEY`).
pub struct Push {
    key: ES256KeyPair,
    /// A chave pública, que o navegador pede para se inscrever.
    pub public: String,
    contact: String,
    http: reqwest::Client,
}

/// Como terminou uma notificação.
#[derive(Debug, PartialEq, Eq)]
pub enum Sent {
    Delivered,
    /// O navegador cancelou a inscrição: sai da lista.
    Gone,
    /// Recusada de vez (não adianta tentar de novo).
    Refused(u16),
}

impl Push {
    /// `private`: os 32 bytes da chave em base64url, como `servico vapid-key` gera.
    pub fn new(private: &str, site: &str) -> anyhow::Result<Self> {
        let bytes = Base64UrlUnpadded::decode_vec(private.trim())
            .ok()
            .context("VAPID_PRIVATE_KEY não é base64url")?;
        let key = ES256KeyPair::from_bytes(&bytes)
            .ok()
            .context("VAPID_PRIVATE_KEY não é uma chave P-256")?;
        let public = Base64UrlUnpadded::encode_string(
            &key.public_key().public_key().to_bytes_uncompressed(),
        );
        // os serviços de push querem um contato: o endereço do site (nunca um e-mail pessoal)
        let contact = if site.starts_with("https://") {
            site.to_string()
        } else {
            "mailto:dev@localhost".to_string()
        };
        Ok(Self {
            key,
            public,
            contact,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(20))
                .build()?,
        })
    }

    /// Uma chave nova, em base64url, para `VAPID_PRIVATE_KEY`.
    pub fn new_key() -> String {
        Base64UrlUnpadded::encode_string(&ES256KeyPair::generate().to_bytes())
    }

    pub async fn send(&self, to: &Subscription, payload: &[u8]) -> anyhow::Result<Sent> {
        let public = PublicKey::from_sec1_bytes(&decode(&to.p256dh)?)
            .ok()
            .context("chave p256dh inválida")?;
        let auth: Auth = decode(&to.auth)?.try_into().ok().context("auth inválido")?;
        let request = WebPushBuilder::new(to.endpoint.parse()?, public, auth)
            .with_valid_duration(PUSH_TTL)
            .with_vapid(&self.key, &self.contact)
            .build(payload.to_vec())
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let (parts, body) = request.into_parts();
        let res = self
            .http
            .post(&to.endpoint)
            .headers(parts.headers)
            // a mesma etiqueta troca um aviso antigo que ainda não chegou pelo novo
            .header("Topic", "rotation")
            .body(body)
            .send()
            .await?;
        let status = res.status().as_u16();
        Ok(match status {
            200..=299 => Sent::Delivered,
            404 | 410 => Sent::Gone,
            429 | 500..=599 => anyhow::bail!("serviço de push respondeu {status}"),
            _ => Sent::Refused(status),
        })
    }
}

fn decode(text: &str) -> anyhow::Result<Vec<u8>> {
    // os navegadores mandam base64url, às vezes com `=` no fim
    Base64UrlUnpadded::decode_vec(text.trim_end_matches('='))
        .ok()
        .context("base64url inválido")
}

/// Um navegador inscrito.
#[derive(Debug, Clone, Deserialize)]
pub struct Subscription {
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
}

/// O endereço é de um serviço de push conhecido, por https.
pub fn push_endpoint_ok(endpoint: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(endpoint) else {
        return false;
    };
    let host = url.host_str().unwrap_or_default();
    endpoint.len() <= 1024
        && url.scheme() == "https"
        && PUSH_HOSTS.iter().any(|h| match h.strip_prefix('.') {
            Some(domain) => host.ends_with(h) && host.len() > domain.len(),
            None => host == *h,
        })
}

// ---------- rotas ----------

fn bad(msg: &str) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg.into())
}

/// Os vendedores pedidos, sem repetir e na ordem da página. Um desconhecido é erro.
fn vendors(list: &[String]) -> ApiResult<Vec<String>> {
    if let Some(v) = list.iter().find(|v| !VENDORS.contains(&v.as_str())) {
        return Err(bad(&format!("vendedor desconhecido: {v}")));
    }
    Ok(VENDORS
        .iter()
        .filter(|v| list.iter().any(|l| l == *v))
        .map(|v| v.to_string())
        .collect())
}

fn locale(lang: Option<&str>) -> &'static str {
    if lang == Some("en") { "en" } else { "pt" }
}

/// `GET /api/alerts`: se o site manda notificação (`push_key`) e, com conta que tem
/// e-mail, os avisos por e-mail dela.
pub async fn config(
    State(s): State<AppState>,
    session: Result<Session, ApiError>,
) -> ApiResult<Json<Value>> {
    let email = match session.ok().filter(|s| s.email.is_some()) {
        Some(session) => {
            let chosen: Option<Vec<String>> =
                sqlx::query_scalar("SELECT vendors FROM email_alerts WHERE account_id = $1")
                    .bind(session.account_id)
                    .fetch_optional(&s.pool)
                    .await?;
            json!({ "address": session.email, "vendors": chosen.unwrap_or_default() })
        }
        None => Value::Null,
    };
    Ok(Json(json!({
        "push_key": s.push.as_ref().map(|p| p.public.clone()),
        "email": email,
    })))
}

#[derive(Deserialize)]
pub struct PushKeys {
    p256dh: String,
    auth: String,
}

#[derive(Deserialize)]
pub struct PushRequest {
    endpoint: String,
    keys: Option<PushKeys>,
    #[serde(default)]
    vendors: Vec<String>,
    lang: Option<String>,
}

/// `PUT /api/alerts/push`: inscreve o navegador nos vendedores escolhidos (lista vazia
/// cancela). Quem acabou de se inscrever não recebe as novidades de antes.
pub async fn put_push(
    State(s): State<AppState>,
    Json(req): Json<PushRequest>,
) -> ApiResult<Json<Value>> {
    if s.push.is_none() {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            "notificações desligadas no servidor".into(),
        ));
    }
    if !push_endpoint_ok(&req.endpoint) {
        return Err(bad("endereço de push desconhecido"));
    }
    let chosen = vendors(&req.vendors)?;
    if chosen.is_empty() {
        delete(&s.pool, &req.endpoint).await?;
        return Ok(Json(json!({ "vendors": [] })));
    }
    let keys = req
        .keys
        .ok_or_else(|| bad("faltam as chaves da inscrição"))?;
    let valid = decode(&keys.p256dh)
        .ok()
        .is_some_and(|k| PublicKey::from_sec1_bytes(&k).is_ok())
        && decode(&keys.auth).is_ok_and(|a| a.len() == 16);
    if !valid {
        return Err(bad("chaves da inscrição inválidas"));
    }
    sqlx::query(concat!(
        "INSERT INTO push_alerts (endpoint, p256dh, auth, vendors, locale, last_news)",
        " VALUES ($1, $2, $3, $4, $5, (SELECT coalesce(max(id), 0) FROM vendor_news))",
        " ON CONFLICT (endpoint) DO UPDATE SET p256dh = EXCLUDED.p256dh, auth = EXCLUDED.auth,",
        " vendors = EXCLUDED.vendors, locale = EXCLUDED.locale"
    ))
    .bind(&req.endpoint)
    .bind(&keys.p256dh)
    .bind(&keys.auth)
    .bind(&chosen)
    .bind(locale(req.lang.as_deref()))
    .execute(&s.pool)
    .await?;
    Ok(Json(json!({ "vendors": chosen })))
}

async fn delete(pool: &PgPool, endpoint: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM push_alerts WHERE endpoint = $1")
        .bind(endpoint)
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct EmailRequest {
    #[serde(default)]
    vendors: Vec<String>,
    lang: Option<String>,
}

/// `PUT /api/alerts/email`: avisos no e-mail da conta (lista vazia desliga).
pub async fn put_email(
    State(s): State<AppState>,
    session: Session,
    Json(req): Json<EmailRequest>,
) -> ApiResult<Json<Value>> {
    if session.email.is_none() {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "a conta não tem e-mail".into(),
        ));
    }
    let chosen = vendors(&req.vendors)?;
    if chosen.is_empty() {
        sqlx::query("DELETE FROM email_alerts WHERE account_id = $1")
            .bind(session.account_id)
            .execute(&s.pool)
            .await?;
    } else {
        sqlx::query(concat!(
            "INSERT INTO email_alerts (account_id, vendors, locale, last_news, unsubscribe)",
            " VALUES ($1, $2, $3, (SELECT coalesce(max(id), 0) FROM vendor_news), $4)",
            " ON CONFLICT (account_id) DO UPDATE SET vendors = EXCLUDED.vendors, locale = EXCLUDED.locale"
        ))
        .bind(session.account_id)
        .bind(&chosen)
        .bind(locale(req.lang.as_deref()))
        .bind(new_token())
        .execute(&s.pool)
        .await?;
    }
    Ok(Json(json!({ "vendors": chosen })))
}

#[derive(Deserialize)]
pub struct TokenQuery {
    token: Option<String>,
}

/// `POST /api/alerts/unsubscribe`: o link do e-mail desliga os avisos por e-mail, sem
/// precisar entrar. O token vem no JSON (página do site) ou na URL (o botão de cancelar
/// do Gmail e de outros, pelo `List-Unsubscribe`).
pub async fn unsubscribe(
    State(s): State<AppState>,
    Query(q): Query<TokenQuery>,
    body: Bytes,
) -> ApiResult<StatusCode> {
    let token = q.token.or_else(|| {
        serde_json::from_slice::<Value>(&body)
            .ok()
            .and_then(|v| v["token"].as_str().map(String::from))
    });
    let token = token
        .filter(|t| t.len() == 64)
        .ok_or_else(|| bad("link inválido"))?;
    sqlx::query("DELETE FROM email_alerts WHERE unsubscribe = $1")
        .bind(token)
        .execute(&s.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- o que renovou ----------

/// O que identifica o estoque atual de cada vendedor: muda quando ele renova. Quem não
/// está (Baro fora, relato da semana ainda não feito) fica de fora e não gera aviso.
pub fn marks(stock: &Value, now: i64) -> Vec<(&'static str, String)> {
    let week = week_start(now);
    let mut out = vec![("teshin", week.to_string()), ("bird3", week.to_string())];
    let here = |t: &Value| {
        let (from, to) = (t["activation"].as_i64(), t["expiry"].as_i64());
        matches!((from, to), (Some(f), Some(e)) if f <= now && now < e)
    };
    if let Some(c) = stock["circuit"]
        .as_array()
        .and_then(|l| l.iter().find(|c| here(c)))
    {
        out.push(("circuit", c["activation"].to_string()));
    }
    for (key, list) in [("acrithis", "items"), ("natahgasa", "offers")] {
        let r = &stock[key];
        let seen = r["observed"].as_i64().filter(|o| week <= *o && *o <= now);
        if let Some(o) = seen.filter(|_| r[list].as_array().is_some_and(|l| !l.is_empty())) {
            out.push((key, o.to_string()));
        }
    }
    for key in ["baro", "varzia"] {
        let t = &stock[key];
        let has = t["offers"].as_array().is_some_and(|l| !l.is_empty());
        if here(t) && has {
            out.push((key, t["activation"].to_string()));
        }
    }
    out
}

/// Guarda o que viu e devolve quem renovou.
pub async fn detect(pool: &PgPool, marks: &[(&str, String)]) -> Result<Vec<String>, sqlx::Error> {
    let mut renewed = Vec::new();
    for (vendor, mark) in marks {
        let mut tx = pool.begin().await?;
        let old: Option<String> =
            sqlx::query_scalar("SELECT mark FROM vendor_seen WHERE vendor = $1 FOR UPDATE")
                .bind(vendor)
                .fetch_optional(&mut *tx)
                .await?;
        if old.as_ref() == Some(mark) {
            continue;
        }
        sqlx::query(concat!(
            "INSERT INTO vendor_seen (vendor, mark) VALUES ($1, $2)",
            " ON CONFLICT (vendor) DO UPDATE SET mark = EXCLUDED.mark, seen_at = now()"
        ))
        .bind(vendor)
        .bind(mark)
        .execute(&mut *tx)
        .await?;
        if old.is_some() {
            sqlx::query("INSERT INTO vendor_news (vendor) VALUES ($1)")
                .bind(vendor)
                .execute(&mut *tx)
                .await?;
            renewed.push(vendor.to_string());
        }
        tx.commit().await?;
    }
    Ok(renewed)
}

// ---------- o texto do aviso ----------

fn vendor_name(vendor: &str, pt: bool) -> &'static str {
    match vendor {
        "teshin" => "Teshin",
        "acrithis" => "Acrithis",
        "bird3" => "Bird 3",
        "circuit" if pt => "Circuito",
        "circuit" => "The Circuit",
        "natahgasa" => "Natahgasa",
        "baro" => "Baro Ki'Teer",
        "varzia" => "Varzia",
        _ => "?",
    }
}

/// `a, b e c` / `a, b and c`.
fn join(items: &[String], pt: bool) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!(
            "{} {} {last}",
            rest.join(", "),
            if pt { "e" } else { "and" }
        ),
    }
}

/// Até `max` nomes, e quantos mais.
fn some(names: Vec<String>, max: usize, pt: bool) -> String {
    let more = names.len().saturating_sub(max);
    let mut list = names.into_iter().take(max).collect::<Vec<_>>().join(", ");
    if more > 0 {
        list += &if pt {
            format!(" e mais {more}")
        } else {
            format!(" and {more} more")
        };
    }
    list
}

fn names(list: &Value) -> Vec<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| o["name"].as_str().or(o.as_str()).map(String::from))
        .collect()
}

fn bird3_shard(now: i64, pt: bool) -> &'static str {
    let shards = if pt {
        [
            "Fragmento de Arconte (Cerúleo)",
            "Fragmento de Arconte (Âmbar)",
            "Fragmento de Arconte (Carmesim)",
        ]
    } else {
        [
            "Azure Archon Shard",
            "Amber Archon Shard",
            "Crimson Archon Shard",
        ]
    };
    shards[((week_start(now) - BIRD3_EPOCH_MS) / WEEK_MS).rem_euclid(3) as usize]
}

/// O que dizer de um vendedor que renovou, com o estoque no idioma do aviso.
pub fn detail(vendor: &str, stock: &Value, now: i64, pt: bool) -> String {
    let t = |a: &str, b: &str| if pt { a.to_string() } else { b.to_string() };
    match vendor {
        "teshin" => t(
            "Item novo da semana na Steel Path.",
            "New item of the week in The Steel Path.",
        ),
        "bird3" => bird3_shard(now, pt).to_string(),
        "acrithis" => some(names(&stock["acrithis"]["items"]), 5, pt),
        "natahgasa" => some(names(&stock["natahgasa"]["offers"]), 4, pt),
        "circuit" => {
            let c = stock["circuit"]
                .as_array()
                .and_then(|l| {
                    l.iter().find(|c| {
                        c["activation"].as_i64().is_some_and(|a| a <= now)
                            && c["expiry"].as_i64().is_some_and(|e| now < e)
                    })
                })
                .cloned()
                .unwrap_or_default();
            format!(
                "{}: {} · Steel Path: {}",
                t("Normal", "Normal"),
                some(names(&c["normal"]), 3, pt),
                some(names(&c["hard"]), 5, pt)
            )
        }
        "baro" | "varzia" => {
            let s = &stock[vendor];
            let hours = (s["expiry"].as_i64().unwrap_or(now) - now).max(0) / 3_600_000;
            let stay = if hours >= 48 {
                t(
                    &format!("fica mais {} dias", hours / 24),
                    &format!("stays {} more days", hours / 24),
                )
            } else {
                t(
                    &format!("fica mais {hours} h"),
                    &format!("stays {hours} more hours"),
                )
            };
            let list = some(names(&s["offers"]), 3, pt);
            let head = if vendor == "baro" {
                t("Chegou", "He is here")
            } else {
                t("Primes novos", "New Primes")
            };
            if list.is_empty() {
                format!("{head}, {stay}.")
            } else {
                format!("{head}, {stay}: {list}")
            }
        }
        _ => String::new(),
    }
}

/// Título e linhas (vendedor, detalhe) do aviso.
pub fn message(
    renewed: &[String],
    stock: &Value,
    now: i64,
    pt: bool,
) -> (String, Vec<(String, String)>) {
    let who: Vec<String> = renewed
        .iter()
        .map(|v| vendor_name(v, pt).to_string())
        .collect();
    let title = format!(
        "{} {}",
        if pt {
            "Rotação nova:"
        } else {
            "New rotation:"
        },
        join(&who, pt)
    );
    let lines = renewed
        .iter()
        .map(|v| (vendor_name(v, pt).to_string(), detail(v, stock, now, pt)))
        .collect();
    (title, lines)
}

pub fn push_payload(title: &str, lines: &[(String, String)]) -> Vec<u8> {
    let mut body = lines
        .iter()
        .map(|(who, what)| format!("{who}: {what}"))
        .collect::<Vec<_>>()
        .join("\n");
    // o serviço de push aceita uns 4 KB já cifrado
    if body.len() > 1500 {
        let cut = (0..=1500)
            .rev()
            .find(|i| body.is_char_boundary(*i))
            .unwrap_or(0);
        body.truncate(cut);
        body.push('…');
    }
    json!({ "title": title, "body": body, "url": "/rotation", "tag": "rotation" })
        .to_string()
        .into_bytes()
}

const ALERT_HTML: &str = include_str!("templates/alert.html");

pub fn alert_mail(
    to: &str,
    site: &str,
    title: &str,
    lines: &[(String, String)],
    token: &str,
    pt: bool,
) -> Mail {
    let page = format!("{site}/rotation");
    let off = format!("{site}/alerts/off?token={token}");
    let [button, why, stop, footer] = if pt {
        [
            "Ver a rotação",
            "Você recebe este e-mail porque pediu avisos de rotação no Tennos Path.",
            "Parar de receber",
            "Projeto de fã, sem vínculo com a Digital Extremes. Warframe e suas imagens pertencem à Digital Extremes.",
        ]
    } else {
        [
            "See the rotation",
            "You get this email because you asked for rotation alerts on Tennos Path.",
            "Stop these emails",
            "Fan project, not affiliated with Digital Extremes. Warframe and its images belong to Digital Extremes.",
        ]
    };
    let rows: String = lines
        .iter()
        .map(|(who, what)| {
            format!(
                concat!(
                    "<tr><td style=\"padding:10px 0;border-top:1px solid #232a38;font-family:Inter,'Segoe UI',Arial,sans-serif;font-size:14px;line-height:1.5;color:#8f97a8;\">",
                    "<strong style=\"color:#e7e2d6;\">{}</strong><br>{}</td></tr>"
                ),
                escape(who),
                escape(what)
            )
        })
        .collect();
    let mut html = ALERT_HTML.replace("{{rows}}", &rows);
    for (key, value) in [
        ("lang", if pt { "pt-BR" } else { "en" }),
        ("title", title),
        ("button", button),
        ("why", why),
        ("stop", stop),
        ("footer", footer),
        ("page", &page),
        ("off", &off),
        ("site", site),
    ] {
        html = html.replace(&format!("{{{{{key}}}}}"), &escape(value));
    }
    let list: String = lines
        .iter()
        .map(|(who, what)| format!("{who}: {what}\n"))
        .collect();
    Mail {
        to: to.into(),
        subject: title.into(),
        text: format!("{title}\n\n{list}\n{page}\n\n{why}\n{stop}: {off}\n\n{footer}\n"),
        html,
        unsubscribe: Some(format!("{site}/api/alerts/unsubscribe?token={token}")),
    }
}

// ---------- mandar ----------

/// Os inscritos com novidade, e quais vendedores dela são dos que escolheram.
macro_rules! renewed_for {
    ($table:literal) => {
        concat!(
            "array(SELECT n.vendor FROM vendor_news n WHERE n.id > ",
            $table,
            ".last_news AND n.id <= $1 AND n.vendor = ANY(",
            $table,
            ".vendors) AND n.created_at > now() - make_interval(hours => $2)",
            " GROUP BY n.vendor ORDER BY min(n.id))"
        )
    };
}

/// O estoque nos dois idiomas, lido uma vez por rodada.
struct Stock {
    pt: Option<Arc<Value>>,
    en: Option<Arc<Value>>,
}

impl Stock {
    async fn get(&mut self, s: &AppState, pt: bool) -> anyhow::Result<Arc<Value>> {
        let slot = if pt { &mut self.pt } else { &mut self.en };
        if slot.is_none() {
            *slot = Some(s.catalog.vendors(if pt { "pt" } else { "en" }).await?);
        }
        Ok(slot.clone().unwrap_or_default())
    }
}

/// Manda os avisos pendentes, se as novidades já pararam de chegar. Devolve quantos foram.
pub async fn deliver(s: &AppState, now: i64) -> anyhow::Result<usize> {
    let (newest, busy): (Option<i64>, bool) = sqlx::query_as(concat!(
        "SELECT max(id), coalesce(bool_or(created_at > now() - make_interval(mins => $1)), false)",
        " FROM vendor_news"
    ))
    .bind(QUIET_MINUTES)
    .fetch_one(&s.pool)
    .await?;
    let Some(newest) = newest.filter(|_| !busy) else {
        return Ok(0);
    };
    let mut stock = Stock { pt: None, en: None };
    let mut sent = 0;

    if let Some(push) = &s.push {
        let due: Vec<(String, String, String, String, Vec<String>)> = sqlx::query_as(concat!(
            "SELECT endpoint, p256dh, auth, locale, ",
            renewed_for!("push_alerts"),
            " FROM push_alerts WHERE last_news < $1"
        ))
        .bind(newest)
        .bind(STALE_HOURS)
        .fetch_all(&s.pool)
        .await?;
        for (endpoint, p256dh, auth, locale, renewed) in due {
            let to = Subscription {
                endpoint,
                p256dh,
                auth,
            };
            if !renewed.is_empty() {
                let pt = locale != "en";
                let (title, lines) = message(&renewed, &*stock.get(s, pt).await?, now, pt);
                match push.send(&to, &push_payload(&title, &lines)).await {
                    Ok(Sent::Delivered) => sent += 1,
                    Ok(Sent::Gone) => {
                        delete(&s.pool, &to.endpoint).await?;
                        continue;
                    }
                    Ok(Sent::Refused(code)) => tracing::warn!(code, "notificação recusada"),
                    // fica para a próxima rodada
                    Err(e) => {
                        tracing::warn!("notificação não foi: {e:#}");
                        continue;
                    }
                }
            }
            sqlx::query("UPDATE push_alerts SET last_news = $2 WHERE endpoint = $1")
                .bind(&to.endpoint)
                .bind(newest)
                .execute(&s.pool)
                .await?;
        }
    }

    let due: Vec<(i64, String, String, String, Vec<String>)> = sqlx::query_as(concat!(
        "SELECT e.account_id, a.email, e.locale, e.unsubscribe, ",
        renewed_for!("e"),
        " FROM email_alerts e JOIN accounts a ON a.id = e.account_id",
        " WHERE e.last_news < $1 AND a.email IS NOT NULL"
    ))
    .bind(newest)
    .bind(STALE_HOURS)
    .fetch_all(&s.pool)
    .await?;
    for (account_id, email, locale, token, renewed) in due {
        if !renewed.is_empty() {
            let pt = locale != "en";
            let (title, lines) = message(&renewed, &*stock.get(s, pt).await?, now, pt);
            let mail = alert_mail(&email, &s.public_url, &title, &lines, &token, pt);
            if let Err(e) = s.mailer.send(mail).await {
                tracing::warn!("aviso por e-mail não foi: {e:#}");
                continue;
            }
            sent += 1;
        }
        sqlx::query("UPDATE email_alerts SET last_news = $2 WHERE account_id = $1")
            .bind(account_id)
            .bind(newest)
            .execute(&s.pool)
            .await?;
    }
    Ok(sent)
}

/// Uma rodada: confere o estoque, guarda o que renovou e manda os avisos.
pub async fn tick(s: &AppState, now: i64) -> anyhow::Result<usize> {
    let stock = s.catalog.vendors("en").await?;
    let renewed = detect(&s.pool, &marks(&stock, now)).await?;
    if !renewed.is_empty() {
        tracing::info!(?renewed, "rotação nova");
    }
    sqlx::query("DELETE FROM vendor_news WHERE created_at < now() - interval '30 days'")
        .execute(&s.pool)
        .await?;
    deliver(s, now).await
}

pub async fn run(s: AppState) {
    let mut ticker = tokio::time::interval(TICK);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        ticker.tick().await;
        match tick(&s, now_ms()).await {
            Ok(0) => {}
            Ok(n) => tracing::info!(avisos = n, "avisos de rotação mandados"),
            Err(e) => tracing::warn!("avisos de rotação: {e:#}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semana_vira_na_segunda() {
        // 31/12/2026 (quinta) → 28/12/2026 (segunda), 00:00 UTC
        assert_eq!(week_start(1_798_761_600_000), 1_798_416_000_000);
        assert_eq!(week_start(1_798_416_000_000), 1_798_416_000_000);
        assert_eq!(
            bird3_shard(1_798_761_600_000, true),
            "Fragmento de Arconte (Carmesim)"
        );
        assert_eq!(
            bird3_shard(1_798_761_600_000 + WEEK_MS, false),
            "Azure Archon Shard"
        );
    }

    #[test]
    fn so_servicos_de_push_conhecidos() {
        for ok in [
            "https://fcm.googleapis.com/fcm/send/abc",
            "https://jmt17.google.com/fcm/send/abc",
            "https://updates.push.services.mozilla.com/wpush/v2/abc",
            "https://web.push.apple.com/abc",
            "https://wns2-bl2p.notify.windows.com/w/?token=abc",
        ] {
            assert!(push_endpoint_ok(ok), "{ok}");
        }
        for bad in [
            "http://fcm.googleapis.com/fcm/send/abc",
            "https://fcm.googleapis.com.evil.com/x",
            "https://evilpush.apple.com/x",
            "https://push.apple.com/x",
            "https://127.0.0.1/x",
            "nada",
        ] {
            assert!(!push_endpoint_ok(bad), "{bad}");
        }
    }

    #[test]
    fn so_conta_quem_esta_e_o_relato_da_semana() {
        let now = 1_798_761_600_000; // quinta
        let week = week_start(now);
        let stock = json!({
            "baro": { "activation": now + 1000, "expiry": now + 2000, "offers": [] },
            "varzia": { "activation": now - 1000, "expiry": now + 1000, "offers": [{ "name": "X" }] },
            "circuit": [
                { "activation": week - WEEK_MS, "expiry": week, "normal": [], "hard": [] },
                { "activation": week, "expiry": week + WEEK_MS, "normal": [], "hard": [] },
            ],
            "acrithis": { "observed": week - DAY_MS, "items": ["Kuva"] },
            "natahgasa": { "observed": week + DAY_MS, "offers": [{ "name": "Y" }] },
        });
        let got = marks(&stock, now);
        let keys: Vec<&str> = got.iter().map(|(k, _)| *k).collect();
        assert_eq!(keys, ["teshin", "bird3", "circuit", "natahgasa", "varzia"]);
        assert_eq!(got[2].1, week.to_string());
    }

    #[test]
    fn aviso_junta_os_vendedores_no_idioma() {
        let now = 1_798_761_600_000;
        let stock = json!({
            "baro": { "activation": now - 1000, "expiry": now + 48 * 3_600_000, "offers": [
                { "name": "Primed Flow" }, { "name": "Prisma Gorgon" }, { "name": "A" }, { "name": "B" }
            ] },
            "natahgasa": { "offers": [{ "name": "Focalizador de Riven" }] },
        });
        let renewed = ["bird3".to_string(), "baro".into(), "natahgasa".into()];
        let (title, lines) = message(&renewed, &stock, now, true);
        assert_eq!(title, "Rotação nova: Bird 3, Baro Ki'Teer e Natahgasa");
        assert_eq!(
            lines[1].1,
            "Chegou, fica mais 2 dias: Primed Flow, Prisma Gorgon, A e mais 1"
        );
        assert_eq!(lines[2].1, "Focalizador de Riven");
        let (title, _) = message(&renewed[..1], &stock, now, false);
        assert_eq!(title, "New rotation: Bird 3");
        let payload: Value = serde_json::from_slice(&push_payload("t", &lines)).unwrap();
        assert_eq!(payload["url"], "/rotation");
        assert!(
            payload["body"]
                .as_str()
                .unwrap()
                .starts_with("Bird 3: Fragmento de Arconte")
        );
    }

    #[test]
    fn email_tem_link_de_cancelar_e_escapa_o_html() {
        let lines = [("Varzia".to_string(), "<b>Prime</b>".to_string())];
        let m = alert_mail(
            "a@b.com",
            "https://site",
            "Rotação nova: Varzia",
            &lines,
            "tok",
            true,
        );
        assert_eq!(
            m.unsubscribe.as_deref(),
            Some("https://site/api/alerts/unsubscribe?token=tok")
        );
        assert!(m.html.contains("https://site/alerts/off?token=tok"));
        assert!(m.html.contains("&lt;b&gt;Prime&lt;/b&gt;"));
        assert!(!m.html.contains("{{"));
        assert!(m.text.contains("Varzia: <b>Prime</b>"));
    }

    #[test]
    fn chave_vapid_ida_e_volta() {
        let key = Push::new_key();
        let push = Push::new(&key, "https://site").unwrap();
        assert_eq!(decode(&push.public).unwrap().len(), 65);
        assert!(Push::new("não é chave", "https://site").is_err());
    }
}
