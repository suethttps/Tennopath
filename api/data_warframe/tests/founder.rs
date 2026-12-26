//! Itens dos pacotes de Fundador: a DE não marca, o texto de aquisição da wiki diz.
mod common;

use std::sync::Arc;

use axum::{body::Body, http::Request};
use common::{FakeDe, pool, syncer};
use data_warframe::{
    db,
    http::{AppState, router},
};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use tower::ServiceExt;

const LEX: &str = "/Lotus/Weapons/Tenno/Pistol/HeavyPistol";
const HEK: &str = "/Lotus/Weapons/Tenno/Shotgun/QuadShotgun";
const SKANA: &str = "/Lotus/Weapons/Tenno/Melee/LongSword/LongSword";

#[sqlx::test(migrations = false)]
async fn so_quem_vinha_no_pacote_de_fundador_fica_marcado(
    _: PgPoolOptions,
    opts: PgConnectOptions,
) {
    let pool = pool(opts).await;
    let de = FakeDe::start().await;
    de.publish_all("en", "h1", 1).await;
    let s = Arc::new(syncer(&pool, &de.url(), &de.url(), &["en"]));
    s.sync().await.unwrap();
    for (unique, text) in [
        (
            LEX,
            "Lex was only available to owners of the Grand Master Founders package that was offered between 2012 and 2013.",
        ),
        (
            HEK,
            "Hek blueprints can be purchased from the Market. Founder of the Steel Meridian? No.",
        ),
        (
            SKANA,
            "Upgrading a Warframe account to Founder status of Hunter or greater.",
        ),
    ] {
        db::upsert_wiki(&pool, unique, "T", "https://wiki/T", 1, &[text.to_string()])
            .await
            .unwrap();
    }

    let app = router(AppState {
        pool: pool.clone(),
        syncer: s,
        admin_token: None,
    });
    let res = app
        .oneshot(Request::get("/mastery").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let body: Value =
        serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let founder = |u: &str| {
        body["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["unique_name"] == u)
            .unwrap()["founder"]
            .clone()
    };
    assert_eq!(founder(LEX), true);
    assert_eq!(founder(SKANA), true);
    assert_eq!(founder(HEK), false, "só citar \"Founder\" não basta");
    assert_eq!(
        founder("/Lotus/Powersuits/Volt/Volt"),
        false,
        "sem texto da wiki"
    );
}
