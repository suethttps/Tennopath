//! Vendors' stock: a trimmed copy of DE's worldState and of the wiki page about Acrithis.
mod common;

use std::sync::Arc;

use axum::{body::Body, http::Request};
use common::{pool, syncer};
use data_warframe::{
    db,
    http::{AppState, router},
    vendors::{self, WorldClient},
    wiki::WikiClient,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use tower::ServiceExt;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

fn at(ms: i64) -> Value {
    json!({ "$date": { "$numberLong": ms.to_string() } })
}

async fn vendors(pool: &PgPool, locale: &str) -> Value {
    let app = router(AppState {
        pool: pool.clone(),
        syncer: Arc::new(syncer(
            pool,
            "http://127.0.0.1:9",
            "http://127.0.0.1:9",
            &["en"],
        )),
        admin_token: None,
    });
    let req = Request::get(format!("/vendors?locale={locale}"));
    let res = app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap()
}

#[sqlx::test(migrations = false)]
async fn names_what_the_vendors_have(_: PgPoolOptions, opts: PgConnectOptions) {
    let pool = pool(opts).await;
    assert_eq!(
        vendors(&pool, "pt").await,
        json!({ "baro": null, "varzia": null, "circuit": [], "acrithis": null })
    );

    sqlx::query(
        "INSERT INTO items (unique_name, kind, category, name, buildable, stats, raw)
         VALUES ('/Lotus/Dagger', 'weapon', 'melee', 'Ceramic Dagger', true, '{}', '{}'),
                ('/Lotus/Ack', 'weapon', 'melee', 'Ack & Brunt', true, '{}', '{}')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let mut tx = pool.begin().await.unwrap();
    // DE's exports and the stock put `StoreItems` in different places
    for (locale, name) in [("en", "Loki Glyph"), ("pt", "Glifo: Loki")] {
        let names = [(
            "/Lotus/Types/AvatarImages/Loki".to_string(),
            name.to_string(),
        )];
        db::replace_store_names(&mut tx, "ExportFlavour", locale, &names)
            .await
            .unwrap();
    }
    tx.commit().await.unwrap();
    sqlx::query("INSERT INTO images VALUES ('/Lotus/Types/StoreItems/AvatarImages/Loki', '/t.png', 'https://img/loki.png')")
        .execute(&pool)
        .await
        .unwrap();

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/world"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "VoidTraders": [{ "Activation": at(100), "Expiry": at(200), "Node": "PlutoHUB" }],
            "PrimeVaultTraders": [{
                "Activation": at(10), "Expiry": at(20), "Node": "TradeHUB1",
                "Manifest": [{ "ItemType": "/Lotus/Types/StoreItems/Packages/MPVVoltPrimeSinglePack", "PrimePrice": 6 }],
                "EvergreenManifest": [{ "ItemType": "/Lotus/StoreItems/Types/StoreItems/AvatarImages/Loki", "RegularPrice": 5 }]
            }],
            "EndlessXpSchedule": [{ "Activation": at(1), "Expiry": at(2), "CategoryChoices": [
                { "Category": "EXC_NORMAL", "Choices": ["Nekros"] },
                { "Category": "EXC_HARD", "Choices": ["CeramicDagger", "AckAndBrunt"] }
            ]}]
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api.php"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "query": { "pages": [{
            "title": "Acrithis/Current Offerings",
            "revisions": [{ "revid": 1, "slots": { "main": { "content":
                "{{#vardefine:AcrithisObserved|December 28, 2026}}{{#vardefine:AcrithisItem1|Forma}}" } } }]
        }] } })))
        .mount(&server)
        .await;
    let world = WorldClient::new(&format!("{}/world", server.uri()), "test");
    let wiki = WikiClient::new(&server.uri(), "test").without_pause();
    vendors::refresh_world(&pool, &world).await.unwrap();
    vendors::refresh_acrithis(&pool, &wiki).await.unwrap();

    let body = vendors(&pool, "pt").await;
    assert_eq!(
        body["baro"],
        json!({ "activation": 100, "expiry": 200, "node": "PlutoHUB", "offers": [] })
    );
    assert_eq!(
        body["varzia"]["offers"],
        json!([
            { "id": "/Lotus/Types/Packages/MPVVoltPrimeSinglePack", "name": "Volt Prime Single Pack",
              "name_en": "Volt Prime Single Pack", "image": null, "prime": 6, "regular": null, "always": false },
            { "id": "/Lotus/Types/AvatarImages/Loki", "name": "Glifo: Loki", "name_en": "Loki Glyph",
              "image": "https://img/loki.png", "prime": null, "regular": 5, "always": true }
        ])
    );
    let names = |v: &Value| -> Vec<String> {
        let list = v.as_array().unwrap().iter();
        list.map(|i| i["name"].as_str().unwrap().into()).collect()
    };
    assert_eq!(names(&body["circuit"][0]["normal"]), ["Nekros"]);
    assert_eq!(
        names(&body["circuit"][0]["hard"]),
        ["Ceramic Dagger", "Ack & Brunt"]
    );
    assert_eq!(
        body["acrithis"],
        json!({ "observed": 1_798_416_000_000_i64, "items": ["Forma"] })
    );

    // DE down: the previous stock stays
    assert!(vendors::refresh_world(&pool, &world).await.is_err());
    assert_eq!(vendors(&pool, "pt").await["baro"]["node"], "PlutoHUB");
}
