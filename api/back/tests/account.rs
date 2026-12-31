//! Contas: link mágico, app autenticador, sessão por cookie e progresso com revisão.
//! Postgres real, e-mail na memória.

use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use buildsframe_api::{
    catalog::Catalog,
    db,
    mail::MemoryMailer,
    report,
    routes::{AppState, router},
    totp,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use tower::ServiceExt;

struct Site {
    app: Router,
    pool: PgPool,
    mailer: Arc<MemoryMailer>,
}

async fn site(opts: PgConnectOptions, mailer: MemoryMailer, public_url: &str) -> Site {
    site_with(opts, mailer, public_url, true).await
}

async fn site_with(
    opts: PgConnectOptions,
    mailer: MemoryMailer,
    public_url: &str,
    auth_email: bool,
) -> Site {
    let pool = db::connect_with(opts).await.unwrap();
    let mailer = Arc::new(mailer);
    let app = router(AppState {
        pool: pool.clone(),
        catalog: Arc::new(Catalog::new("http://127.0.0.1:9")),
        mailer: mailer.clone(),
        public_url: public_url.into(),
        auth_email,
        push: None,
    });
    Site { app, pool, mailer }
}

struct Reply {
    status: StatusCode,
    body: Value,
    cookie: Option<String>,
}

async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    body: Option<Value>,
    ip: Option<&str>,
) -> Reply {
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(c) = cookie {
        req = req.header(header::COOKIE, c);
    }
    if let Some(ip) = ip {
        req = req.header("x-real-ip", ip);
    }
    let req = req
        .body(body.map_or(Body::empty(), |b| Body::from(b.to_string())))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().to_string());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Reply {
        status,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        cookie,
    }
}

/// Token do último link enviado.
fn last_token(site: &Site) -> String {
    let sent = site.mailer.sent.lock().unwrap();
    let text = &sent.last().expect("nenhum e-mail").text;
    let at = text.find("token=").unwrap() + 6;
    text[at..at + 64].to_string()
}

/// Pede o link, confirma e devolve o cookie `tp_session=...`.
async fn sign_in(site: &Site, email: &str) -> String {
    let r = call(
        &site.app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "email": email })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = call(
        &site.app,
        "POST",
        "/api/auth/verify",
        None,
        Some(json!({ "token": last_token(site) })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    r.cookie.unwrap().split(';').next().unwrap().to_string()
}

fn progress(items: Value) -> Value {
    json!({ "version": 1, "mr": null, "items": items, "mods": {}, "parts": {}, "nodes": {}, "steel": {}, "intrinsics": {}, "updated_at": null })
}

#[sqlx::test(migrations = false)]
async fn link_magico_cria_a_conta_e_a_sessao(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    let r = call(
        &site.app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "email": " Tenno@Exemplo.com ", "lang": "pt" })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    {
        let sent = site.mailer.sent.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].to, "tenno@exemplo.com");
        assert!(sent[0].subject.contains("Tennos Path"));
        assert!(sent[0].text.contains("http://localhost:5173/login?token="));
        assert!(sent[0].text.contains("senha da sua conta Warframe"));
    }
    let token = last_token(&site);
    // o banco só tem o hash SHA-256 do token
    let stored: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM app.login_tokens WHERE token_hash = sha256(convert_to($1, 'UTF8'))",
    )
    .bind(&token)
    .fetch_one(&site.pool)
    .await
    .unwrap();
    assert_eq!(stored, 1);

    let r = call(
        &site.app,
        "POST",
        "/api/auth/verify",
        None,
        Some(json!({ "token": token })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["name"], "tenno@exemplo.com");
    assert_eq!(r.body["created"], true, "primeiro link: conta nova");
    let set = r.cookie.unwrap();
    assert!(set.contains("HttpOnly") && set.contains("SameSite=Lax") && set.contains("Path=/api"));
    assert!(!set.contains("Secure"), "http em dev: sem Secure");
    let cookie = set.split(';').next().unwrap();

    let r = call(&site.app, "GET", "/api/auth/me", Some(cookie), None, None).await;
    assert_eq!(
        (r.status, r.body["name"].as_str()),
        (StatusCode::OK, Some("tenno@exemplo.com"))
    );

    // o mesmo link não vale de novo
    let r = call(
        &site.app,
        "POST",
        "/api/auth/verify",
        None,
        Some(json!({ "token": token })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    // entrar de novo usa a mesma conta
    sign_in(&site, "tenno@exemplo.com").await;
    let accounts: i64 = sqlx::query_scalar("SELECT count(*) FROM app.accounts")
        .fetch_one(&site.pool)
        .await
        .unwrap();
    assert_eq!(accounts, 1);
}

#[sqlx::test(migrations = false)]
async fn https_liga_o_cookie_secure(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "https://tennospath.example").await;
    call(
        &site.app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "email": "a@b.com" })),
        None,
    )
    .await;
    let r = call(
        &site.app,
        "POST",
        "/api/auth/verify",
        None,
        Some(json!({ "token": last_token(&site) })),
        None,
    )
    .await;
    assert!(r.cookie.unwrap().contains("; Secure"));
}

#[sqlx::test(migrations = false)]
async fn link_vencido_ou_errado_nao_entra(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    call(
        &site.app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "email": "a@b.com" })),
        None,
    )
    .await;
    let token = last_token(&site);
    sqlx::query("UPDATE app.login_tokens SET expires_at = now() - interval '1 minute'")
        .execute(&site.pool)
        .await
        .unwrap();
    for t in [token.as_str(), "curto", &"f".repeat(64)] {
        let r = call(
            &site.app,
            "POST",
            "/api/auth/verify",
            None,
            Some(json!({ "token": t })),
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{t}");
    }
    let r = call(
        &site.app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "email": "sem-arroba" })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = false)]
async fn limita_pedidos_por_email_e_por_ip(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    for _ in 0..3 {
        let r = call(
            &site.app,
            "POST",
            "/api/auth/login",
            None,
            Some(json!({ "email": "a@b.com" })),
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT);
    }
    let r = call(
        &site.app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "email": "a@b.com" })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(site.mailer.sent.lock().unwrap().len(), 3);

    for i in 0..10 {
        let r = call(
            &site.app,
            "POST",
            "/api/auth/login",
            None,
            Some(json!({ "email": format!("p{i}@b.com") })),
            Some("203.0.113.7"),
        )
        .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT);
    }
    let r = call(
        &site.app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "email": "outro@b.com" })),
        Some("203.0.113.7"),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    // outro IP segue normal
    let r = call(
        &site.app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "email": "outro@b.com" })),
        Some("203.0.113.8"),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = false)]
async fn smtp_fora_do_ar_vira_502(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(
        opts,
        MemoryMailer {
            failing: true,
            ..Default::default()
        },
        "http://localhost:5173",
    )
    .await;
    let r = call(
        &site.app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "email": "a@b.com" })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY);
}

#[sqlx::test(migrations = false)]
async fn sem_sessao_responde_401(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    let fake = format!("tp_session={}", "a".repeat(64));
    for (method, uri, cookie) in [
        ("GET", "/api/auth/me", None),
        ("GET", "/api/progress", None),
        ("GET", "/api/progress", Some(fake.as_str())),
        ("DELETE", "/api/account", Some(fake.as_str())),
    ] {
        let r = call(&site.app, method, uri, cookie, None, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
    }
}

#[sqlx::test(migrations = false)]
async fn progresso_com_revisao_entre_dispositivos(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    let pc = sign_in(&site, "a@b.com").await;
    let phone = sign_in(&site, "a@b.com").await;

    let r = call(&site.app, "GET", "/api/progress", Some(&pc), None, None).await;
    assert_eq!(r.body, json!({ "data": null, "revision": 0 }));

    let volt = progress(json!({ "/Lotus/Powersuits/Volt/Volt": "owned" }));
    let r = call(
        &site.app,
        "PUT",
        "/api/progress",
        Some(&pc),
        Some(json!({ "data": volt, "revision": 0 })),
        None,
    )
    .await;
    assert_eq!(
        (r.status, r.body["revision"].as_i64()),
        (StatusCode::OK, Some(1))
    );

    // o celular ainda acha que está na revisão 0: conflito, com o que está salvo
    let braton = progress(json!({ "/Lotus/Weapons/Tenno/Rifle/Rifle": "mastered" }));
    let r = call(
        &site.app,
        "PUT",
        "/api/progress",
        Some(&phone),
        Some(json!({ "data": braton, "revision": 0 })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["revision"], 1);
    assert_eq!(
        r.body["data"]["items"]["/Lotus/Powersuits/Volt/Volt"],
        "owned"
    );

    let r = call(
        &site.app,
        "PUT",
        "/api/progress",
        Some(&phone),
        Some(json!({ "data": braton, "revision": 1 })),
        None,
    )
    .await;
    assert_eq!(r.body["revision"], 2);
    let r = call(&site.app, "GET", "/api/progress", Some(&pc), None, None).await;
    assert_eq!(r.body["revision"], 2);
    assert_eq!(
        r.body["data"]["items"]["/Lotus/Weapons/Tenno/Rifle/Rifle"],
        "mastered"
    );

    // revisão velha também é conflito
    let r = call(
        &site.app,
        "PUT",
        "/api/progress",
        Some(&pc),
        Some(json!({ "data": volt, "revision": 1 })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    // formato errado
    let r = call(
        &site.app,
        "PUT",
        "/api/progress",
        Some(&pc),
        Some(json!({ "data": { "version": 2 }, "revision": 2 })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    // grande demais
    let huge = progress(json!({ "/x": "a".repeat(1024 * 1024) }));
    let r = call(
        &site.app,
        "PUT",
        "/api/progress",
        Some(&pc),
        Some(json!({ "data": huge, "revision": 2 })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[sqlx::test(migrations = false)]
async fn sair_e_apagar_a_conta(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    let pc = sign_in(&site, "a@b.com").await;
    let phone = sign_in(&site, "a@b.com").await;
    let other = sign_in(&site, "c@d.com").await;
    call(
        &site.app,
        "PUT",
        "/api/progress",
        Some(&pc),
        Some(json!({ "data": progress(json!({})), "revision": 0 })),
        None,
    )
    .await;

    // sair encerra só este dispositivo
    let r = call(&site.app, "POST", "/api/auth/logout", Some(&pc), None, None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert!(r.cookie.unwrap().contains("Max-Age=0"));
    assert_eq!(
        call(&site.app, "GET", "/api/auth/me", Some(&pc), None, None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&site.app, "GET", "/api/auth/me", Some(&phone), None, None)
            .await
            .status,
        StatusCode::OK
    );
    // sair sem sessão também responde certo
    assert_eq!(
        call(&site.app, "POST", "/api/auth/logout", None, None, None)
            .await
            .status,
        StatusCode::NO_CONTENT
    );

    let r = call(
        &site.app,
        "DELETE",
        "/api/account",
        Some(&phone),
        None,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(
        call(&site.app, "GET", "/api/auth/me", Some(&phone), None, None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let left: (i64, i64, i64) = sqlx::query_as(concat!(
        "SELECT (SELECT count(*) FROM app.accounts), (SELECT count(*) FROM app.progress),",
        " (SELECT count(*) FROM app.sessions)"
    ))
    .fetch_one(&site.pool)
    .await
    .unwrap();
    assert_eq!(left, (1, 0, 1), "só a outra conta e a sessão dela ficam");
    assert_eq!(
        call(&site.app, "GET", "/api/auth/me", Some(&other), None, None)
            .await
            .status,
        StatusCode::OK
    );
}

// ---------- app autenticador ----------

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// O código que o app mostraria `offset` intervalos de 30 s a partir de agora.
fn code_for(secret: &str, offset: i64) -> String {
    let secret = totp::from_base32(secret).unwrap();
    let step = (totp::step_at(now()) as i64 + offset) as u64;
    format!("{:06}", totp::code(&secret, step))
}

/// Gera o segredo, cria a conta com o código atual e devolve (segredo, cookie).
async fn register(site: &Site, username: &str, ip: Option<&str>) -> (String, String) {
    let r = call(
        &site.app,
        "POST",
        "/api/auth/totp/setup",
        None,
        Some(json!({ "username": username })),
        ip,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let secret = r.body["secret"].as_str().unwrap().to_string();
    let r = call(
        &site.app,
        "POST",
        "/api/auth/totp/register",
        None,
        Some(json!({ "username": username, "secret": secret, "code": code_for(&secret, 0) })),
        ip,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let cookie = r.cookie.unwrap().split(';').next().unwrap().to_string();
    (secret, cookie)
}

async fn totp_login(site: &Site, username: &str, code: &str, ip: Option<&str>) -> Reply {
    call(
        &site.app,
        "POST",
        "/api/auth/totp/login",
        None,
        Some(json!({ "username": username, "code": code })),
        ip,
    )
    .await
}

#[sqlx::test(migrations = false)]
async fn autenticador_cria_a_conta_e_entra(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site_with(
        opts,
        MemoryMailer::default(),
        "http://localhost:5173",
        false,
    )
    .await;
    let r = call(&site.app, "GET", "/api/auth/methods", None, None, None).await;
    assert_eq!(r.body, json!({ "email": false, "totp": true }));

    let r = call(
        &site.app,
        "POST",
        "/api/auth/totp/setup",
        None,
        Some(json!({ "username": " Tenno_01 " })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["username"], "tenno_01");
    let secret = r.body["secret"].as_str().unwrap().to_string();
    assert_eq!(
        totp::from_base32(&secret).unwrap().len(),
        totp::SECRET_BYTES
    );
    assert!(
        r.body["uri"]
            .as_str()
            .unwrap()
            .starts_with("otpauth://totp/Tennos%20Path:tenno_01?secret=")
    );
    assert!(r.body["qr"].as_str().unwrap().contains("<svg"));
    // só gerar o QR não cria nada
    let accounts: i64 = sqlx::query_scalar("SELECT count(*) FROM app.accounts")
        .fetch_one(&site.pool)
        .await
        .unwrap();
    assert_eq!(accounts, 0);

    // código errado não cria a conta
    let wrong = format!(
        "{:06}",
        (code_for(&secret, 0).parse::<u32>().unwrap() + 1) % 1_000_000
    );
    let r = call(
        &site.app,
        "POST",
        "/api/auth/totp/register",
        None,
        Some(json!({ "username": "tenno_01", "secret": secret, "code": wrong })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    let r = call(
        &site.app,
        "POST",
        "/api/auth/totp/register",
        None,
        Some(json!({ "username": "tenno_01", "secret": secret, "code": code_for(&secret, 0) })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["name"], "tenno_01");
    assert_eq!(r.body["created"], true);
    let set = r.cookie.unwrap();
    assert!(set.contains("HttpOnly") && set.contains("Path=/api"));
    let cookie = set.split(';').next().unwrap();
    let r = call(&site.app, "GET", "/api/auth/me", Some(cookie), None, None).await;
    assert_eq!(r.body["name"], "tenno_01");

    // o nome agora está em uso
    let r = call(
        &site.app,
        "POST",
        "/api/auth/totp/setup",
        None,
        Some(json!({ "username": "TENNO_01" })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let other = totp::base32(&totp::new_secret());
    let r = call(
        &site.app,
        "POST",
        "/api/auth/totp/register",
        None,
        Some(json!({ "username": "tenno_01", "secret": other, "code": code_for(&other, 0) })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    // o código usado para criar não vale para entrar; o próximo vale, uma vez só
    let r = totp_login(&site, "tenno_01", &code_for(&secret, 0), None).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let next = code_for(&secret, 1);
    let r = totp_login(&site, "Tenno_01", &next, None).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["name"], "tenno_01");
    assert!(r.body.get("created").is_none(), "entrar não é criar");
    let second = r.cookie.unwrap().split(';').next().unwrap().to_string();
    let r = totp_login(&site, "tenno_01", &next, None).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    // as duas sessões veem o mesmo progresso
    let r = call(
        &site.app,
        "PUT",
        "/api/progress",
        Some(cookie),
        Some(json!({ "data": progress(json!({ "/Lotus/Volt": "mastered" })), "revision": 0 })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = call(&site.app, "GET", "/api/progress", Some(&second), None, None).await;
    assert_eq!(r.body["data"]["items"]["/Lotus/Volt"], "mastered");

    // o segredo inválido é recusado
    let r = call(
        &site.app,
        "POST",
        "/api/auth/totp/register",
        None,
        Some(json!({ "username": "outro", "secret": "ABC", "code": "123456" })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = false)]
async fn autenticador_limita_codigos_errados(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site_with(
        opts,
        MemoryMailer::default(),
        "http://localhost:5173",
        false,
    )
    .await;
    let (secret, _) = register(&site, "alvo", None).await;
    let (other, _) = register(&site, "vizinho", None).await;
    for _ in 0..5 {
        let r = totp_login(&site, "alvo", "000000", Some("10.0.0.1")).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST);
    }
    // bloqueado mesmo com o código certo, de qualquer IP
    let r = totp_login(&site, "alvo", &code_for(&secret, 1), Some("10.0.0.2")).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    // outro usuário continua entrando
    let r = totp_login(&site, "vizinho", &code_for(&other, 1), Some("10.0.0.2")).await;
    assert_eq!(r.status, StatusCode::OK);

    // nome que não existe também conta, e o IP inteiro para em 20 erros
    for i in 0..15 {
        let r = totp_login(&site, &format!("ninguem{i}"), "000000", Some("10.0.0.1")).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST);
    }
    let r = totp_login(&site, "vizinho", &code_for(&other, -1), Some("10.0.0.1")).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrations = false)]
async fn autenticador_limita_contas_por_ip(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site_with(
        opts,
        MemoryMailer::default(),
        "http://localhost:5173",
        false,
    )
    .await;
    for i in 0..5 {
        register(&site, &format!("conta{i}"), Some("10.0.0.9")).await;
    }
    let secret = totp::base32(&totp::new_secret());
    let body = json!({ "username": "conta5", "secret": secret, "code": code_for(&secret, 0) });
    let r = call(
        &site.app,
        "POST",
        "/api/auth/totp/register",
        None,
        Some(body.clone()),
        Some("10.0.0.9"),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    let r = call(
        &site.app,
        "POST",
        "/api/auth/totp/register",
        None,
        Some(body),
        Some("10.0.0.10"),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
}

#[sqlx::test(migrations = false)]
async fn email_desligado_nao_manda_link(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site_with(
        opts,
        MemoryMailer::default(),
        "http://localhost:5173",
        false,
    )
    .await;
    let r = call(
        &site.app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "email": "a@b.com" })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert!(site.mailer.sent.lock().unwrap().is_empty());
    let r = call(
        &site.app,
        "POST",
        "/api/auth/verify",
        None,
        Some(json!({ "token": "a".repeat(64) })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let on = site_with_pool(&site, true);
    let r = call(&on, "GET", "/api/auth/methods", None, None, None).await;
    assert_eq!(r.body["email"], true);
}

fn site_with_pool(site: &Site, auth_email: bool) -> Router {
    router(AppState {
        pool: site.pool.clone(),
        catalog: Arc::new(Catalog::new("http://127.0.0.1:9")),
        mailer: site.mailer.clone(),
        public_url: "http://localhost:5173".into(),
        auth_email,
        push: None,
    })
}

#[sqlx::test(migrations = false)]
async fn apagar_conta_do_autenticador(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site_with(
        opts,
        MemoryMailer::default(),
        "http://localhost:5173",
        false,
    )
    .await;
    let (secret, cookie) = register(&site, "some", None).await;
    totp_login(&site, "some", "000000", None).await;
    let r = call(
        &site.app,
        "DELETE",
        "/api/account",
        Some(&cookie),
        None,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = call(&site.app, "GET", "/api/auth/me", Some(&cookie), None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM app.accounts) + (SELECT count(*) FROM app.auth_attempts)",
    )
    .fetch_one(&site.pool)
    .await
    .unwrap();
    assert_eq!(left, 0);
    // o nome fica livre de novo
    let r = totp_login(&site, "some", &code_for(&secret, 1), None).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    register(&site, "some", None).await;
}

// ---------- as duas formas na mesma conta ----------

#[sqlx::test(migrations = false)]
async fn conta_do_autenticador_ganha_email(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    let (secret, cookie) = register(&site, "tenno", None).await;
    let r = call(&site.app, "GET", "/api/auth/me", Some(&cookie), None, None).await;
    assert_eq!(
        r.body,
        json!({ "name": "tenno", "email": null, "username": "tenno", "totp": true })
    );

    // só pedir não muda a conta: o e-mail entra quando o link é aberto
    let r = call(
        &site.app,
        "POST",
        "/api/account/email",
        Some(&cookie),
        Some(json!({ "email": "Tenno@B.com", "lang": "pt" })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert!(
        site.mailer.sent.lock().unwrap()[0]
            .subject
            .contains("Confirme seu e-mail")
    );
    let r = call(&site.app, "GET", "/api/auth/me", Some(&cookie), None, None).await;
    assert_eq!(r.body["email"], Value::Null);

    let r = call(
        &site.app,
        "POST",
        "/api/auth/verify",
        None,
        Some(json!({ "token": last_token(&site) })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["added"], true);
    assert_eq!(r.body["name"], "tenno@b.com");
    assert!(
        r.body.get("created").is_none(),
        "pôr o e-mail não cria conta"
    );
    assert_eq!(r.body["username"], "tenno");

    // agora entra pelos dois caminhos, na mesma conta
    let by_email = sign_in(&site, "tenno@b.com").await;
    let r = call(
        &site.app,
        "GET",
        "/api/auth/me",
        Some(&by_email),
        None,
        None,
    )
    .await;
    assert_eq!(
        (r.body["username"].as_str(), r.body["totp"].as_bool()),
        (Some("tenno"), Some(true))
    );
    let r = totp_login(&site, "tenno", &code_for(&secret, 1), None).await;
    assert_eq!(r.status, StatusCode::OK);
    let accounts: i64 = sqlx::query_scalar("SELECT count(*) FROM app.accounts")
        .fetch_one(&site.pool)
        .await
        .unwrap();
    assert_eq!(accounts, 1);

    // tira o app: sobra o e-mail, e o nome fica livre
    let r = call(
        &site.app,
        "DELETE",
        "/api/account/totp",
        Some(&cookie),
        None,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        r.body,
        json!({ "name": "tenno@b.com", "email": "tenno@b.com", "username": null, "totp": false })
    );
    let r = totp_login(&site, "tenno", &code_for(&secret, -1), None).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    // e o e-mail, agora o único, não sai
    let r = call(
        &site.app,
        "DELETE",
        "/api/account/email",
        Some(&cookie),
        None,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = call(
        &site.app,
        "DELETE",
        "/api/account/totp",
        Some(&cookie),
        None,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
}

#[sqlx::test(migrations = false)]
async fn conta_do_email_ganha_autenticador(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    register(&site, "ocupado", None).await;
    let cookie = sign_in(&site, "a@b.com").await;
    let setup = |name: &str| {
        call(
            &site.app,
            "POST",
            "/api/account/totp/setup",
            Some(&cookie),
            Some(json!({ "username": name })),
            None,
        )
    };
    assert_eq!(setup("Ocupado").await.status, StatusCode::CONFLICT);
    assert_eq!(setup("a").await.status, StatusCode::BAD_REQUEST);
    let r = setup("Novo_Nome").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["username"], "novo_nome");
    let secret = r.body["secret"].as_str().unwrap().to_string();

    let confirm = |code: String| {
        call(
            &site.app,
            "POST",
            "/api/account/totp",
            Some(&cookie),
            Some(json!({ "username": "novo_nome", "secret": secret, "code": code })),
            None,
        )
    };
    assert_eq!(
        confirm("000000".into()).await.status,
        StatusCode::BAD_REQUEST
    );
    let r = confirm(code_for(&secret, 0)).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        r.body,
        json!({ "name": "a@b.com", "email": "a@b.com", "username": "novo_nome", "totp": true })
    );
    // o código usado para ligar não entra; o próximo, sim
    let r = totp_login(&site, "novo_nome", &code_for(&secret, 0), None).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = totp_login(&site, "novo_nome", &code_for(&secret, 1), None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["email"], "a@b.com");
    // não liga duas vezes
    assert_eq!(setup("outro_nome").await.status, StatusCode::CONFLICT);

    // tira o e-mail: entra só pelo app
    let r = call(
        &site.app,
        "DELETE",
        "/api/account/email",
        Some(&cookie),
        None,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["name"], "novo_nome");
    let r = call(&site.app, "GET", "/api/auth/me", Some(&cookie), None, None).await;
    assert_eq!(r.body["email"], Value::Null);
    // entrar pelo e-mail agora cria outra conta, vazia
    sign_in(&site, "a@b.com").await;
    let accounts: i64 = sqlx::query_scalar("SELECT count(*) FROM app.accounts")
        .fetch_one(&site.pool)
        .await
        .unwrap();
    assert_eq!(accounts, 3);
}

#[sqlx::test(migrations = false)]
async fn email_de_outra_conta_nao_entra(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    sign_in(&site, "dono@b.com").await;
    let (_, cookie) = register(&site, "tenno", None).await;
    let r = call(
        &site.app,
        "POST",
        "/api/account/email",
        Some(&cookie),
        Some(json!({ "email": "dono@b.com" })),
        None,
    )
    .await;
    // responde igual: quem pediu não descobre se o e-mail tem conta
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = call(
        &site.app,
        "POST",
        "/api/auth/verify",
        None,
        Some(json!({ "token": last_token(&site) })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = call(&site.app, "GET", "/api/auth/me", Some(&cookie), None, None).await;
    assert_eq!(r.body["email"], Value::Null);

    // sem sessão não dá para pôr nada, e com o e-mail desligado também não
    for (uri, body) in [
        ("/api/account/email", json!({ "email": "x@b.com" })),
        ("/api/account/totp/setup", json!({ "username": "xyz" })),
    ] {
        let r = call(&site.app, "POST", uri, None, Some(body), None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{uri}");
    }
    let off = site_with_pool(&site, false);
    let r = call(
        &off,
        "POST",
        "/api/account/email",
        Some(&cookie),
        Some(json!({ "email": "x@b.com" })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = false)]
async fn apagar_conta_leva_o_link_pendente(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    let (_, cookie) = register(&site, "tenno", None).await;
    call(
        &site.app,
        "POST",
        "/api/account/email",
        Some(&cookie),
        Some(json!({ "email": "a@b.com" })),
        None,
    )
    .await;
    let token = last_token(&site);
    call(
        &site.app,
        "DELETE",
        "/api/account",
        Some(&cookie),
        None,
        None,
    )
    .await;
    let r = call(
        &site.app,
        "POST",
        "/api/auth/verify",
        None,
        Some(json!({ "token": token })),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = false)]
async fn so_o_primeiro_link_cria_a_conta(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    for created in [true, false] {
        let r = call(
            &site.app,
            "POST",
            "/api/auth/login",
            None,
            Some(json!({ "email": "a@b.com" })),
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT);
        let r = call(
            &site.app,
            "POST",
            "/api/auth/verify",
            None,
            Some(json!({ "token": last_token(&site) })),
            None,
        )
        .await;
        assert_eq!(r.status, StatusCode::OK);
        assert_eq!(r.body.get("created").is_some(), created, "{:?}", r.body);
    }
}

/// Hoje no fuso de Brasília, como o relatório conta.
async fn today(pool: &PgPool) -> String {
    sqlx::query_scalar("SELECT ((now() AT TIME ZONE 'America/Sao_Paulo')::date)::text")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn conta_aberturas_e_contas_ativas_sem_saber_quem(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    // duas aberturas sem conta
    for _ in 0..2 {
        let r = call(&site.app, "GET", "/api/auth/me", None, None, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    // entrar conta a conta como ativa; abrir o site de novo conta abertura, não outra conta
    let a = sign_in(&site, "a@b.com").await;
    for _ in 0..3 {
        let r = call(&site.app, "GET", "/api/auth/me", Some(&a), None, None).await;
        assert_eq!(r.status, StatusCode::OK);
    }
    register(&site, "tenno_01", None).await;

    let day = today(&site.pool).await;
    let s = report::stats(&site.pool, &day).await.unwrap();
    assert_eq!((s.opens, s.active), (5, 2), "{s:?}");
    assert_eq!(
        (s.active_7, s.active_30, s.accounts, s.created),
        (2, 2, 2, 2)
    );
    assert_eq!((s.email_only, s.app_only, s.both), (1, 1, 0));
    assert_eq!(s.week.len(), 7);
    assert_eq!(s.week.last().unwrap(), &(day.clone(), 5, 2));
    assert!(s.week[..6].iter().all(|w| w.1 == 0 && w.2 == 0));
}

#[sqlx::test(migrations = false)]
async fn relatorio_do_dia_vai_uma_vez_so(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    call(&site.app, "GET", "/api/auth/me", None, None, None).await;
    let day = today(&site.pool).await;

    // SMTP fora do ar: não marca como mandado, a próxima tentativa manda
    let down = MemoryMailer {
        failing: true,
        ..Default::default()
    };
    assert!(
        report::send_for(&site.pool, &down, "dono@exemplo.com", &day)
            .await
            .is_err()
    );

    let mailer = MemoryMailer::default();
    assert!(
        report::send_for(&site.pool, &mailer, "dono@exemplo.com", &day)
            .await
            .unwrap()
    );
    assert!(
        !report::send_for(&site.pool, &mailer, "dono@exemplo.com", &day)
            .await
            .unwrap()
    );
    let sent = mailer.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, "dono@exemplo.com");
    assert!(
        sent[0].text.contains("Aberturas do site: 1"),
        "{}",
        sent[0].text
    );
    // a abertura do dia continua contada depois do relatório
    let opens: i64 = sqlx::query_scalar("SELECT opens FROM daily_usage WHERE day = $1::date")
        .bind(&day)
        .fetch_one(&site.pool)
        .await
        .unwrap();
    assert_eq!(opens, 1);
}

#[sqlx::test(migrations = false)]
async fn relatorio_na_hora_nao_conta_como_o_da_meia_noite(
    _: PgPoolOptions,
    opts: PgConnectOptions,
) {
    let site = site(opts, MemoryMailer::default(), "http://localhost:5173").await;
    call(&site.app, "GET", "/api/auth/me", None, None, None).await;
    let day = today(&site.pool).await;
    let mailer = MemoryMailer::default();

    assert_eq!(
        report::send_now(&site.pool, &mailer, "dono@exemplo.com", "hoje")
            .await
            .unwrap(),
        day
    );
    assert!(
        report::send_now(&site.pool, &mailer, "dono@exemplo.com", "2026-1-1")
            .await
            .is_err()
    );
    assert!(
        report::send_now(&site.pool, &mailer, "dono@exemplo.com", "2026-12-01")
            .await
            .unwrap()
            == "2026-12-01"
    );
    let sent = mailer.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 2);
    assert!(sent[0].subject.contains("(até "), "{}", sent[0].subject);
    assert!(sent[0].text.contains("Aberturas do site: 1"));
    assert!(!sent[1].subject.contains("(até "));
    // o da meia-noite continua para ser mandado
    assert!(
        report::send_for(&site.pool, &mailer, "dono@exemplo.com", &day)
            .await
            .unwrap()
    );
}
