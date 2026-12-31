//! Avisos de rotação: inscrição, o que renovou e o envio por push (cifrado) e por e-mail.
//! Postgres real, data_warframe e serviço de push falsos (wiremock), e-mail na memória.

use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use base64ct::{Base64UrlUnpadded, Encoding};
use buildsframe_api::{
    alerts::{self, Push},
    catalog::Catalog,
    db,
    mail::MemoryMailer,
    routes::{AppState, router},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use tower::ServiceExt;
use web_push_native::p256::{SecretKey, elliptic_curve::Generate};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

const NOW: i64 = 1_798_761_600_000; // quinta, 31/12/2026
const HOUR: i64 = 3_600_000;
const AUTH: [u8; 16] = [7; 16];

fn stock(baro_from: i64) -> Value {
    json!({
        "baro": { "activation": baro_from, "expiry": NOW + 40 * HOUR, "node": "PlutoHUB",
                  "offers": [{ "name": "Primed Flow" }] },
        "varzia": null, "acrithis": null, "natahgasa": null, "circuit": [],
    })
}

struct Site {
    app: Router,
    state: AppState,
    pool: PgPool,
    mailer: Arc<MemoryMailer>,
    /// Faz de data_warframe e de serviço de push.
    server: MockServer,
    /// A chave do navegador, para abrir a notificação.
    browser: SecretKey,
}

async fn site(opts: PgConnectOptions, push: bool) -> Site {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/vendors"))
        .respond_with(ResponseTemplate::new(200).set_body_json(stock(NOW - HOUR)))
        .mount(&server)
        .await;
    let pool = db::connect_with(opts).await.unwrap();
    let mailer = Arc::new(MemoryMailer::default());
    let state = AppState {
        pool: pool.clone(),
        catalog: Arc::new(Catalog::new(&server.uri())),
        mailer: mailer.clone(),
        public_url: "https://tennospath.test".into(),
        auth_email: true,
        push: push
            .then(|| Arc::new(Push::new(&Push::new_key(), "https://tennospath.test").unwrap())),
    };
    Site {
        app: router(state.clone()),
        state,
        pool,
        mailer,
        server,
        browser: SecretKey::generate(),
    }
}

async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(c) = cookie {
        req = req.header(header::COOKIE, c);
    }
    let res = app
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// Conta com e-mail e uma sessão aberta: devolve o cookie.
async fn account(pool: &PgPool, email: &str) -> String {
    let id: i64 = sqlx::query_scalar("INSERT INTO accounts (email) VALUES ($1) RETURNING id")
        .bind(email)
        .fetch_one(pool)
        .await
        .unwrap();
    let token = format!("{id:064}");
    sqlx::query("INSERT INTO sessions (token_hash, account_id, expires_at) VALUES ($1, $2, now() + interval '1 day')")
        .bind(Sha256::digest(token.as_bytes()).to_vec())
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    format!("tp_session={token}")
}

fn subscription(site: &Site, vendors: &[&str]) -> Value {
    json!({
        "endpoint": "https://fcm.googleapis.com/fcm/send/abc",
        "keys": {
            "p256dh": Base64UrlUnpadded::encode_string(&site.browser.public_key().to_sec1_bytes()),
            "auth": Base64UrlUnpadded::encode_string(&AUTH),
        },
        "vendors": vendors,
        "lang": "pt",
    })
}

/// O que viu antes; agora o Baro chegou de novo (renovou), e as novidades já pararam de chegar.
async fn baro_renewed(site: &Site) {
    assert!(
        alerts::detect(
            &site.pool,
            &alerts::marks(&stock(NOW - 400 * HOUR), NOW - 2 * HOUR)
        )
        .await
        .unwrap()
        .is_empty()
    );
    let renewed = alerts::detect(&site.pool, &alerts::marks(&stock(NOW - HOUR), NOW))
        .await
        .unwrap();
    assert!(renewed.contains(&"baro".to_string()), "{renewed:?}");
    sqlx::query("UPDATE vendor_news SET created_at = now() - interval '11 minutes'")
        .execute(&site.pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = false)]
async fn push_e_email_de_quem_escolheu_o_vendedor(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, true).await;
    let (status, body) = call(&site.app, "GET", "/api/alerts", None, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["push_key"].as_str().is_some_and(|k| k.len() > 80));
    assert_eq!(body["email"], Value::Null, "sem conta, sem e-mail");

    // inscrições: o navegador quer Baro e Teshin, a conta quer Baro; outra conta só a Varzia
    let (status, body) = call(
        &site.app,
        "PUT",
        "/api/alerts/push",
        None,
        subscription(&site, &["teshin", "baro", "baro"]),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["vendors"], json!(["teshin", "baro"]));
    let cookie = account(&site.pool, "tenno@exemplo.com").await;
    let (status, _) = call(
        &site.app,
        "PUT",
        "/api/alerts/email",
        Some(&cookie),
        json!({ "vendors": ["baro"], "lang": "en" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let other = account(&site.pool, "outro@exemplo.com").await;
    call(
        &site.app,
        "PUT",
        "/api/alerts/email",
        Some(&other),
        json!({ "vendors": ["varzia"] }),
    )
    .await;
    let (_, body) = call(&site.app, "GET", "/api/alerts", Some(&cookie), Value::Null).await;
    assert_eq!(
        body["email"],
        json!({ "address": "tenno@exemplo.com", "vendors": ["baro"] })
    );

    // o push vai para o servidor falso
    sqlx::query("UPDATE push_alerts SET endpoint = $1")
        .bind(format!("{}/push/abc", site.server.uri()))
        .execute(&site.pool)
        .await
        .unwrap();
    Mock::given(method("POST"))
        .and(path("/push/abc"))
        .respond_with(ResponseTemplate::new(201))
        .mount(&site.server)
        .await;

    baro_renewed(&site).await;
    assert_eq!(alerts::deliver(&site.state, NOW).await.unwrap(), 2);

    let pushed: Vec<_> = site
        .server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .filter(|r| r.method.as_str() == "POST")
        .collect();
    assert_eq!(pushed.len(), 1);
    let req = &pushed[0];
    assert_eq!(req.headers["content-encoding"], "aes128gcm");
    assert!(
        req.headers["authorization"]
            .to_str()
            .unwrap()
            .starts_with("vapid t=")
    );
    let plain = web_push_native::decrypt(req.body.clone(), &site.browser, &AUTH).unwrap();
    let note: Value = serde_json::from_slice(&plain).unwrap();
    assert_eq!(note["title"], "Rotação nova: Baro Ki'Teer");
    assert_eq!(
        note["body"],
        "Baro Ki'Teer: Chegou, fica mais 40 h: Primed Flow"
    );
    assert_eq!(note["url"], "/rotation");

    {
        let sent = site.mailer.sent.lock().unwrap();
        assert_eq!(sent.len(), 1, "a outra conta não pediu o Baro");
        let mail = &sent[0];
        assert_eq!(mail.to, "tenno@exemplo.com");
        assert_eq!(mail.subject, "New rotation: Baro Ki'Teer");
        assert!(
            mail.text
                .contains("He is here, stays 40 more hours: Primed Flow")
        );
        let off = mail.unsubscribe.clone().unwrap();
        assert!(off.starts_with("https://tennospath.test/api/alerts/unsubscribe?token="));
    }

    // o mesmo aviso não vai duas vezes
    assert_eq!(alerts::deliver(&site.state, NOW).await.unwrap(), 0);

    // o botão de cancelar do e-mail desliga sem entrar
    let off = site.mailer.sent.lock().unwrap()[0]
        .unsubscribe
        .clone()
        .unwrap();
    let uri = off.trim_start_matches("https://tennospath.test");
    let (status, _) = call(&site.app, "POST", uri, None, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, body) = call(&site.app, "GET", "/api/alerts", Some(&cookie), Value::Null).await;
    assert_eq!(body["email"]["vendors"], json!([]));
}

#[sqlx::test(migrations = false)]
async fn espera_as_novidades_pararem_e_nao_manda_as_de_antes(
    _: PgPoolOptions,
    opts: PgConnectOptions,
) {
    let site = site(opts, false).await;
    let cookie = account(&site.pool, "tenno@exemplo.com").await;

    // inscreveu depois da novidade: não recebe
    baro_renewed(&site).await;
    call(
        &site.app,
        "PUT",
        "/api/alerts/email",
        Some(&cookie),
        json!({ "vendors": ["baro"] }),
    )
    .await;
    assert_eq!(alerts::deliver(&site.state, NOW).await.unwrap(), 0);
    assert!(site.mailer.sent.lock().unwrap().is_empty());

    // novidade ainda chegando: espera
    sqlx::query("INSERT INTO vendor_news (vendor) VALUES ('baro')")
        .execute(&site.pool)
        .await
        .unwrap();
    assert_eq!(alerts::deliver(&site.state, NOW).await.unwrap(), 0);
    sqlx::query("UPDATE vendor_news SET created_at = now() - interval '11 minutes'")
        .execute(&site.pool)
        .await
        .unwrap();
    assert_eq!(alerts::deliver(&site.state, NOW).await.unwrap(), 1);

    // tirou o e-mail da conta: os avisos por e-mail vão embora
    sqlx::query("UPDATE accounts SET username = 'tenno', totp_secret = '\\x00'")
        .execute(&site.pool)
        .await
        .unwrap();
    let (status, _) = call(
        &site.app,
        "DELETE",
        "/api/account/email",
        Some(&cookie),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM email_alerts")
        .fetch_one(&site.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = false)]
async fn recusa_o_que_nao_e_de_um_navegador(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, true).await;
    let mut sub = subscription(&site, &["baro"]);
    sub["endpoint"] = json!("https://meu-servidor.com/push");
    assert_eq!(
        call(&site.app, "PUT", "/api/alerts/push", None, sub)
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    let mut sub = subscription(&site, &["baro"]);
    sub["keys"]["p256dh"] = json!("AAAA");
    assert_eq!(
        call(&site.app, "PUT", "/api/alerts/push", None, sub)
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    let sub = subscription(&site, &["palladino"]);
    assert_eq!(
        call(&site.app, "PUT", "/api/alerts/push", None, sub)
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    // e-mail só com conta que tem e-mail
    assert_eq!(
        call(
            &site.app,
            "PUT",
            "/api/alerts/email",
            None,
            json!({ "vendors": ["baro"] })
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    // lista vazia cancela
    call(
        &site.app,
        "PUT",
        "/api/alerts/push",
        None,
        subscription(&site, &["baro"]),
    )
    .await;
    let (status, body) = call(
        &site.app,
        "PUT",
        "/api/alerts/push",
        None,
        subscription(&site, &[]),
    )
    .await;
    assert_eq!(
        (status, body["vendors"].clone()),
        (StatusCode::OK, json!([]))
    );
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM push_alerts")
        .fetch_one(&site.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = false)]
async fn navegador_que_cancelou_sai_da_lista(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, true).await;
    call(
        &site.app,
        "PUT",
        "/api/alerts/push",
        None,
        subscription(&site, &["baro"]),
    )
    .await;
    sqlx::query("UPDATE push_alerts SET endpoint = $1")
        .bind(format!("{}/push/gone", site.server.uri()))
        .execute(&site.pool)
        .await
        .unwrap();
    Mock::given(method("POST"))
        .and(path("/push/gone"))
        .respond_with(ResponseTemplate::new(410))
        .mount(&site.server)
        .await;
    baro_renewed(&site).await;
    assert_eq!(alerts::deliver(&site.state, NOW).await.unwrap(), 0);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM push_alerts")
        .fetch_one(&site.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = false)]
async fn sem_chave_vapid_nao_inscreve_no_push(_: PgPoolOptions, opts: PgConnectOptions) {
    let site = site(opts, false).await;
    let (_, body) = call(&site.app, "GET", "/api/alerts", None, Value::Null).await;
    assert_eq!(body["push_key"], Value::Null);
    let sub = subscription(&site, &["baro"]);
    assert_eq!(
        call(&site.app, "PUT", "/api/alerts/push", None, sub)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
}
