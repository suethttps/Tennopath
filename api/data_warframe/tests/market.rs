//! Lista do warframe.market (servidor falso): o que é trocável e o link de cada item,
//! parte e relíquia.
mod common;

use std::sync::Arc;

use axum::{body::Body, http::Request};
use common::{DROPTABLES, FakeDe, pool, syncer};
use data_warframe::{
    http::{AppState, router},
    market::MarketClient,
    sync::{SyncOutcome, SyncReport, Syncer},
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
    matchers::{header, method, path},
};

const LEX: &str = "/Lotus/Weapons/Tenno/Pistol/HeavyPistol";
const VOLT: &str = "/Lotus/Powersuits/Volt/Volt";
const VOLT_BP: &str = "/Lotus/Types/Recipes/WarframeRecipes/VOLTBlueprint";
const VOLT_CHASSIS: &str = "/Lotus/Types/Recipes/WarframeRecipes/VOLTChassisComponent";
const VOLT_CHASSIS_BP: &str = "/Lotus/Types/Recipes/WarframeRecipes/VOLTChassisBlueprint";

fn done(outcome: SyncOutcome) -> SyncReport {
    match outcome {
        SyncOutcome::Done(r) => r,
        SyncOutcome::AlreadyRunning => panic!("não deveria estar em andamento"),
    }
}

fn entry(slug: &str, game_ref: Option<&str>, name: &str) -> Value {
    json!({ "id": slug, "slug": slug, "gameRef": game_ref.unwrap_or(""), "tags": [],
            "i18n": { "en": { "name": name, "icon": "x.png" } } })
}

/// Lex, o blueprint do Volt, o blueprint do chassi (trocado no lugar do componente) e a
/// relíquia Axi A1, mais itens que não estão nos dados de teste.
fn list(extra: &[Value]) -> Value {
    let mut data = vec![
        entry("lex", Some(LEX), "Lex"),
        entry("volt_blueprint", Some(VOLT_BP), "Volt Blueprint"),
        entry(
            "volt_chassis_blueprint",
            Some(VOLT_CHASSIS_BP),
            "Volt Chassis Blueprint",
        ),
        entry(
            "axi_a1_relic",
            Some("/Lotus/Types/Game/Projections/T4VoidProjectionA"),
            "Axi A1 Relic",
        ),
    ];
    data.extend((0..120).map(|i| {
        entry(
            &format!("outro_{i}"),
            Some(&format!("/Lotus/Outro/{i}")),
            &format!("Outro {i}"),
        )
    }));
    data.extend_from_slice(extra);
    json!({ "apiVersion": "0.1", "data": data, "error": null })
}

async fn fake_market(server: &MockServer, body: Value, calls: u64) {
    Mock::given(method("GET"))
        .and(path("/v2/items"))
        .and(header("Language", "en"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .expect(calls)
        .mount(server)
        .await;
}

async fn get(pool: &PgPool, s: &Arc<Syncer>, uri: &str) -> Value {
    let app = router(AppState {
        pool: pool.clone(),
        syncer: s.clone(),
        admin_token: None,
    });
    let res = app
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap()
}

fn mastery_item<'a>(mastery: &'a Value, unique: &str) -> &'a Value {
    mastery["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["unique_name"] == unique)
        .unwrap_or_else(|| panic!("{unique} fora da maestria"))
}

/// Uma receita de componente, como as das partes Prime: o market lista o blueprint dela.
async fn add_chassis_recipe(pool: &PgPool) {
    sqlx::query(
        "UPDATE raw_exports SET payload = jsonb_set(payload, '{ExportRecipes}',
           payload->'ExportRecipes' || jsonb_build_array(jsonb_build_object(
             'uniqueName', $1::text, 'resultType', $2::text, 'ingredients', '[]'::jsonb)))
         WHERE export = 'ExportRecipes'",
    )
    .bind(VOLT_CHASSIS_BP)
    .bind(VOLT_CHASSIS)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = false)]
async fn itens_partes_e_reliquias_ganham_o_link_do_market(
    _: PgPoolOptions,
    opts: PgConnectOptions,
) {
    let pool = pool(opts).await;
    let de = FakeDe::start().await;
    de.publish_all("en", "h1", 1).await;
    de.publish_drops(DROPTABLES, 2).await;
    let market = MockServer::start().await;
    fake_market(&market, list(&[]), 2).await;
    let s = Arc::new(
        syncer(&pool, &de.url(), &de.url(), &["en"])
            .with_drops(de.drops_url())
            .with_market(Some(MarketClient::new(&market.uri(), "data-warframe-test"))),
    );

    let report = done(s.sync().await.unwrap());
    assert_eq!(report.summary.market_items, 124);
    assert_eq!(report.summary.market_error, None);

    let lex = get(&pool, &s, "/items/Lotus/Weapons/Tenno/Pistol/HeavyPistol").await;
    assert_eq!(lex["market"], "lex");
    let volt = get(&pool, &s, "/items/Lotus/Powersuits/Volt/Volt").await;
    assert_eq!(volt["market"], Value::Null, "o Volt montado não é trocável");

    let mastery = get(&pool, &s, "/mastery").await;
    assert_eq!(mastery_item(&mastery, LEX)["market"], "lex");
    let parts = mastery_item(&mastery, VOLT)["parts"]
        .as_array()
        .unwrap()
        .clone();
    let part = |id: &str| parts.iter().find(|p| p["id"] == id).unwrap()["market"].clone();
    assert_eq!(part(VOLT_BP), "volt_blueprint");
    // sem a receita do componente, o chassi ainda não tem página
    assert_eq!(part(VOLT_CHASSIS), Value::Null);

    // relíquia pelo nome; a que o market não lista fica sem link
    let drops = get(&pool, &s, "/drops?name=Braton%20Prime%20Stock").await;
    let relic = drops["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["section"] == "relicRewards")
        .unwrap();
    assert_eq!(
        (&relic["source"], &relic["market"]),
        (&json!("Axi A1 Relic"), &json!("axi_a1_relic"))
    );
    let barrel = get(&pool, &s, "/drops?name=Braton%20Prime%20Barrel").await;
    assert_eq!(barrel["items"][0]["market"], Value::Null);
    let other = get(&pool, &s, "/drops?name=Serration").await;
    assert!(
        other["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["market"].is_null())
    );

    // a lista igual não é regravada, mas os links são refeitos com a receita nova
    add_chassis_recipe(&pool).await;
    let report = done(s.sync().await.unwrap());
    assert_eq!(report.summary.market_items, 0);
    let mastery = get(&pool, &s, "/mastery").await;
    let parts = mastery_item(&mastery, VOLT)["parts"]
        .as_array()
        .unwrap()
        .clone();
    let chassis = parts.iter().find(|p| p["id"] == VOLT_CHASSIS).unwrap();
    assert_eq!(chassis["market"], "volt_chassis_blueprint");
}

#[sqlx::test(migrations = false)]
async fn market_fora_do_ar_mantem_a_lista_anterior(_: PgPoolOptions, opts: PgConnectOptions) {
    let pool = pool(opts).await;
    let de = FakeDe::start().await;
    de.publish_all("en", "h1", 1).await;
    let market = MockServer::start().await;
    fake_market(&market, list(&[]), 1).await;
    let client = MarketClient::new(&market.uri(), "data-warframe-test");
    let s =
        Arc::new(syncer(&pool, &de.url(), &de.url(), &["en"]).with_market(Some(client.clone())));
    done(s.sync().await.unwrap());

    // depois: fora do ar, e então uma lista quase vazia
    market.reset().await;
    Mock::given(method("GET"))
        .and(path("/v2/items"))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(1)
        .mount(&market)
        .await;
    Mock::given(method("GET"))
        .and(path("/v2/items"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "data": [entry("so_um", None, "Só um")] })),
        )
        .mount(&market)
        .await;
    for expected in ["recusou", "só 1 itens"] {
        let report = done(s.sync().await.unwrap());
        let error = report.summary.market_error.unwrap();
        assert!(error.contains(expected), "{error}");
        let lex = get(&pool, &s, "/items/Lotus/Weapons/Tenno/Pistol/HeavyPistol").await;
        assert_eq!(lex["market"], "lex", "a lista anterior continua valendo");
    }
}
