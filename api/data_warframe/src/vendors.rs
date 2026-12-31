//! What the vendors with a rotating stock have right now.
//!
//! - **Baro Ki'Teer, Varzia and The Circuit:** DE's own worldState.
//! - **Acrithis and Natahgasa (Tau):** DE does not publish their weekly draw; players report
//!   it on the official wiki.
//!
//! The vendors whose stock follows a fixed list or calendar (Teshin, Palladino, Yonta, Bird 3)
//! are kept by the site itself (`app/web/src/lib/rotation.ts`).

use std::{sync::LazyLock, time::Duration};

use anyhow::{Context, ensure};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Date, Month};

use crate::wiki::WikiClient;

/// How often the worldState is read. Baro's stock only shows up when he arrives.
pub const INTERVAL: Duration = Duration::from_secs(10 * 60);
/// The wiki is read once every this many worldState reads (1 hour).
const WIKI_EVERY: u32 = 6;
const ACRITHIS_PAGE: &str = "Acrithis/Current Offerings";
const NATAHGASA_PAGE: &str = "Natahgasa";

#[derive(Debug, Clone)]
pub struct WorldClient {
    http: reqwest::Client,
    url: String,
}

impl WorldClient {
    pub fn new(url: &str, user_agent: &str) -> Self {
        Self {
            http: reqwest::Client::builder()
                .user_agent(user_agent)
                .timeout(Duration::from_secs(30))
                .build()
                .expect("HTTP client"),
            url: url.into(),
        }
    }

    pub async fn stock(&self) -> anyhow::Result<World> {
        let body: Value = self
            .http
            .get(&self.url)
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .context("worldState unavailable")?
            .json()
            .await
            .context("worldState is not JSON")?;
        parse_world(&body)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    /// uniqueName without `/StoreItems`.
    pub id: String,
    /// Ducats (Baro) or Regal Aya (Varzia).
    pub prime: Option<i64>,
    /// Credits (Baro) or Aya (Varzia).
    pub regular: Option<i64>,
    /// Sold in every rotation.
    pub always: bool,
}

/// Dates are Unix times in milliseconds, as DE sends them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trader {
    pub activation: i64,
    pub expiry: i64,
    pub node: String,
    /// Empty while Baro is away.
    pub offers: Vec<Offer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CircuitWeek {
    pub activation: i64,
    pub expiry: i64,
    /// Warframes of the normal mode and Incarnon adapters of the Steel Path, by name.
    pub normal: Vec<String>,
    pub hard: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub baro: Option<Trader>,
    pub varzia: Option<Trader>,
    pub circuit: Vec<CircuitWeek>,
}

/// Takes `StoreItems` out of the path. The stock may have it twice
/// (`/Lotus/StoreItems/Types/StoreItems/AvatarImages/X`).
pub fn plain_id(path: &str) -> String {
    path.replace("/StoreItems/", "/")
}

fn date(v: &Value) -> Option<i64> {
    v["$date"]["$numberLong"].as_str()?.parse().ok()
}

fn offers(list: &Value, always: bool) -> impl Iterator<Item = Offer> + '_ {
    list.as_array().into_iter().flatten().filter_map(move |o| {
        Some(Offer {
            id: plain_id(
                o["ItemType"]
                    .as_str()
                    .filter(|p| p.starts_with("/Lotus/"))?,
            ),
            prime: o["PrimePrice"].as_i64().filter(|p| *p > 0),
            regular: o["RegularPrice"].as_i64().filter(|p| *p > 0),
            always,
        })
    })
}

fn trader(v: &Value) -> Option<Trader> {
    Some(Trader {
        activation: date(&v["Activation"])?,
        expiry: date(&v["Expiry"])?,
        node: v["Node"].as_str().unwrap_or_default().into(),
        offers: offers(&v["Manifest"], false)
            .chain(offers(&v["EvergreenManifest"], true))
            .collect(),
    })
}

/// The one that leaves first, when there is more than one (TennoCon).
fn next_trader(list: &Value) -> Option<Trader> {
    list.as_array()?
        .iter()
        .filter_map(trader)
        .min_by_key(|t| t.expiry)
}

pub fn parse_world(body: &Value) -> anyhow::Result<World> {
    let world = World {
        baro: next_trader(&body["VoidTraders"]),
        varzia: next_trader(&body["PrimeVaultTraders"]),
        circuit: body["EndlessXpSchedule"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|w| {
                let choices = |category: &str| -> Vec<String> {
                    w["CategoryChoices"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|c| c["Category"] == category)
                        .flat_map(|c| c["Choices"].as_array().into_iter().flatten())
                        .filter_map(|c| c.as_str().map(str::to_owned))
                        .collect()
                };
                Some(CircuitWeek {
                    activation: date(&w["Activation"])?,
                    expiry: date(&w["Expiry"])?,
                    normal: choices("EXC_NORMAL"),
                    hard: choices("EXC_HARD"),
                })
            })
            .collect(),
    };
    ensure!(
        world.baro.is_some() || world.varzia.is_some() || !world.circuit.is_empty(),
        "worldState has none of the vendors"
    );
    Ok(world)
}

/// Acrithis's weekly draw, as reported on the wiki.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reported {
    /// Day of the report (00:00 UTC), in milliseconds.
    pub observed: i64,
    /// Names in English, as the wiki page lists them.
    pub items: Vec<String>,
}

static VARDEFINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\{\{#vardefine:Acrithis(Observed|Item\d+)\|([^{}|]+)\}\}").unwrap()
});

/// `December 28, 2026`
fn parse_day(text: &str) -> Option<i64> {
    let (month, rest) = text.trim().split_once(' ')?;
    let (day, year) = rest.split_once(',')?;
    let month: Month = month.parse().ok()?;
    let date = Date::from_calendar_date(year.trim().parse().ok()?, month, day.trim().parse().ok()?);
    Some(date.ok()?.midnight().assume_utc().unix_timestamp() * 1000)
}

pub fn parse_acrithis(wikitext: &str) -> Option<Reported> {
    let mut observed = None;
    let mut items = Vec::new();
    for c in VARDEFINE.captures_iter(wikitext) {
        let value = c[2].trim();
        if &c[1] == "Observed" {
            observed = parse_day(value);
        } else if (1..=80).contains(&value.len()) && items.len() < 10 {
            items.push(value.to_owned());
        }
    }
    let observed = observed.filter(|_| !items.is_empty())?;
    Some(Reported { observed, items })
}

/// One price of a Natahgasa offer: she asks for two Tau resources.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    /// English name, as the wiki writes it.
    pub currency: String,
    pub amount: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NatahOffer {
    /// English name, as the wiki writes it, without the amount (`Vosfor Cache`).
    pub name: String,
    /// `5 X Vosfor Cache` → 5.
    pub quantity: i64,
    pub costs: Vec<Cost>,
}

/// Natahgasa's weekly draw (9 offers, random prices), as reported on the wiki.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NatahReport {
    /// Day of the report (00:00 UTC), in milliseconds.
    pub observed: i64,
    pub offers: Vec<NatahOffer>,
}

static NATAH_UPDATED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"Weekly Rotation - Updated ([A-Z][a-z]+),? (\d{1,2})(?:st|nd|rd|th)?(?:,? (\d{4}))?",
    )
    .unwrap()
});
static OFFERINGS_BOX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\{OfferingsBox\|([^{}]*)\}\}").unwrap());
static QUANTITY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+) ?[xX] (.+)$").unwrap());

/// `29,740` → 29740.
fn amount(text: &str) -> Option<i64> {
    text.trim()
        .replace([',', '.'], "")
        .parse()
        .ok()
        .filter(|n| *n > 0)
}

/// The wiki writes the day without the year (`December, 28th`): it is the latest such day
/// that is not after `now` (milliseconds).
pub fn parse_natahgasa(wikitext: &str, now: i64) -> Option<NatahReport> {
    let wares = wikitext.split("Previously-Offered").next()?;
    let c = NATAH_UPDATED.captures(wares)?;
    let month: Month = c[1].parse().ok()?;
    let day: u8 = c[2].parse().ok()?;
    let this_year = time::OffsetDateTime::from_unix_timestamp(now / 1000)
        .ok()?
        .year();
    let at = |year: i32| -> Option<i64> {
        let d = Date::from_calendar_date(year, month, day).ok()?;
        Some(d.midnight().assume_utc().unix_timestamp() * 1000)
    };
    let observed = match c.get(3) {
        Some(y) => at(y.as_str().parse().ok()?)?,
        None => at(this_year)
            .filter(|t| *t <= now)
            .or_else(|| at(this_year - 1))?,
    };
    let offers: Vec<NatahOffer> = OFFERINGS_BOX
        .captures_iter(&wares[c.get(0)?.end()..])
        .filter_map(|b| {
            let mut plain = Vec::new();
            let (mut currency2, mut cost2) = (None, None);
            for part in b[1].split('|').map(str::trim) {
                match part.split_once('=') {
                    Some(("currency2", v)) => currency2 = Some(v.trim()),
                    Some(("cost2", v)) => cost2 = amount(v),
                    Some(_) => {}
                    None => plain.push(part),
                }
            }
            // image | link | name | currency | cost
            let (label, currency, cost) = (*plain.get(2)?, *plain.get(3)?, amount(plain.get(4)?)?);
            let (quantity, name) = match QUANTITY.captures(label) {
                Some(q) => (q[1].parse().ok()?, q[2].to_string()),
                None => (1, label.to_string()),
            };
            let mut costs = vec![Cost {
                currency: currency.into(),
                amount: cost,
            }];
            if let (Some(currency), Some(amount)) = (currency2, cost2) {
                costs.push(Cost {
                    currency: currency.into(),
                    amount,
                });
            }
            (1..=80).contains(&name.len()).then_some(NatahOffer {
                name,
                quantity,
                costs,
            })
        })
        .take(12)
        .collect();
    (!offers.is_empty()).then_some(NatahReport { observed, offers })
}

async fn save(pool: &PgPool, source: &str, data: &impl Serialize) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO vendor_stock (source, data) VALUES ($1, $2)
         ON CONFLICT (source) DO UPDATE SET data = EXCLUDED.data, fetched_at = now()",
    )
    .bind(source)
    .bind(serde_json::to_value(data)?)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn refresh_world(pool: &PgPool, world: &WorldClient) -> anyhow::Result<()> {
    save(pool, "world", &world.stock().await?).await
}

pub async fn refresh_acrithis(pool: &PgPool, wiki: &WikiClient) -> anyhow::Result<()> {
    let title = ACRITHIS_PAGE.to_string();
    let pages = wiki.revisions(std::slice::from_ref(&title), true).await?;
    let reported = pages
        .get(&title)
        .and_then(|p| parse_acrithis(p.wikitext.as_deref()?))
        .context("the wiki page has no report")?;
    save(pool, "acrithis", &reported).await
}

pub async fn refresh_natahgasa(pool: &PgPool, wiki: &WikiClient) -> anyhow::Result<()> {
    let title = NATAHGASA_PAGE.to_string();
    let pages = wiki.revisions(std::slice::from_ref(&title), true).await?;
    let now = time::OffsetDateTime::now_utc().unix_timestamp() * 1000;
    let reported = pages
        .get(&title)
        .and_then(|p| parse_natahgasa(p.wikitext.as_deref()?, now))
        .context("the wiki page has no report")?;
    save(pool, "natahgasa", &reported).await
}

/// Keeps the stock fresh. A failure keeps the previous one.
pub async fn run(pool: PgPool, world: Option<WorldClient>, wiki: Option<WikiClient>) {
    let mut ticker = tokio::time::interval(INTERVAL);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    for n in (0..WIKI_EVERY).cycle() {
        ticker.tick().await;
        if let Some(world) = &world
            && let Err(e) = refresh_world(&pool, world).await
        {
            tracing::warn!(error = %format!("{e:#}"), "could not read the worldState");
        }
        if n == 0
            && let Some(wiki) = &wiki
            && let Err(e) = refresh_acrithis(&pool, wiki).await
        {
            tracing::warn!(error = %format!("{e:#}"), "could not read Acrithis's stock");
        }
        if n == 0
            && let Some(wiki) = &wiki
            && let Err(e) = refresh_natahgasa(&pool, wiki).await
        {
            tracing::warn!(error = %format!("{e:#}"), "could not read Natahgasa's stock");
        }
    }
}

/// `CeramicDagger` and `MPVSevagothPrimeSinglePack` → words. Only for what DE names nowhere.
pub fn name_from_path(path: &str) -> String {
    let last = path.rsplit('/').next().unwrap_or(path);
    let last = last.strip_prefix("MPV").unwrap_or(last);
    let chars: Vec<char> = last.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let after = i.checked_sub(1).map(|p| chars[p]);
        let starts_word = c.is_uppercase()
            && after.is_some_and(|p| {
                !p.is_uppercase() || chars.get(i + 1).is_some_and(|n| n.is_lowercase())
            });
        if starts_word && !out.ends_with(' ') {
            out.push(' ');
        }
        out.push(c);
    }
    out.replace(" Sent ", " Sentinel ")
}

type NameRow = (String, Option<String>, Option<String>, Option<String>);

async fn named_offers(
    pool: &PgPool,
    locale: Option<&str>,
    offers: &[Offer],
) -> sqlx::Result<Vec<Value>> {
    let ids: Vec<&str> = offers.iter().map(|o| o.id.as_str()).collect();
    let rows: Vec<NameRow> = sqlx::query_as(
        "SELECT o.id, COALESCE(tt.name, it.name, mt.name, m.name, nt.name, ne.name),
           COALESCE(it.name, m.name, ne.name),
           (SELECT i.url FROM images i
            WHERE i.unique_name IN (o.id, replace(o.id, '/Lotus/Types/', '/Lotus/Types/StoreItems/')) LIMIT 1)
         FROM UNNEST($2::text[]) WITH ORDINALITY AS o(id, pos)
         LEFT JOIN items it ON it.unique_name = o.id
         LEFT JOIN item_translations tt ON tt.unique_name = o.id AND tt.locale = $1
         LEFT JOIN mods m ON m.unique_name = o.id
         LEFT JOIN mod_translations mt ON mt.unique_name = o.id AND mt.locale = $1
         LEFT JOIN store_names ne ON ne.unique_name = o.id AND ne.locale = 'en'
         LEFT JOIN store_names nt ON nt.unique_name = o.id AND nt.locale = $1
         ORDER BY o.pos",
    )
    .bind(locale)
    .bind(&ids)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .zip(offers)
        .map(|((id, name, name_en, image), o)| {
            let name_en = name_en.unwrap_or_else(|| name_from_path(&id));
            json!({
                "id": id, "name": name.unwrap_or_else(|| name_en.clone()), "name_en": name_en,
                "image": image, "prime": o.prime, "regular": o.regular, "always": o.always,
            })
        })
        .collect())
}

/// The Circuit sends only names, some with no spaces (`CeramicDagger`).
async fn named_choices(
    pool: &PgPool,
    locale: Option<&str>,
    names: &[String],
) -> sqlx::Result<Vec<Value>> {
    let key = |s: &str| -> String {
        let s = s.replace("And", "&").replace(" and ", "&");
        s.chars()
            .filter(|c| c.is_alphanumeric() || *c == '&')
            .collect::<String>()
            .to_lowercase()
    };
    let keys: Vec<String> = names.iter().map(|n| key(n)).collect();
    let rows: Vec<NameRow> = sqlx::query_as(
        "SELECT DISTINCT ON (o.pos) o.key, COALESCE(t.name, it.name), it.name, i.url
         FROM UNNEST($2::text[]) WITH ORDINALITY AS o(key, pos)
         LEFT JOIN items it ON it.removed_at IS NULL AND it.buildable
           AND regexp_replace(lower(it.name), '[^a-z0-9&]', '', 'g') = o.key
         LEFT JOIN item_translations t ON t.unique_name = it.unique_name AND t.locale = $1
         LEFT JOIN images i ON i.unique_name = it.unique_name
         ORDER BY o.pos, it.unique_name",
    )
    .bind(locale)
    .bind(&keys)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .zip(names)
        .map(|((_, name, name_en, image), raw)| {
            let name_en = name_en.unwrap_or_else(|| name_from_path(raw));
            json!({ "id": raw, "name": name.unwrap_or_else(|| name_en.clone()), "name_en": name_en, "image": image })
        })
        .collect())
}

/// English names (the wiki's) → DE's name in `locale` and image, by DE's English name.
async fn named_by_english(
    pool: &PgPool,
    locale: Option<&str>,
    names: &[&str],
) -> sqlx::Result<Vec<(String, Option<String>)>> {
    let rows: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT o.name, COALESCE(t.name, e.name),
           (SELECT i.url FROM images i WHERE i.unique_name = e.unique_name LIMIT 1)
         FROM UNNEST($2::text[]) WITH ORDINALITY AS o(name, pos)
         LEFT JOIN LATERAL (
           SELECT s.unique_name, s.name FROM store_names s
           WHERE s.locale = 'en' AND s.name = o.name ORDER BY s.unique_name LIMIT 1
         ) e ON true
         LEFT JOIN store_names t ON t.unique_name = e.unique_name AND t.locale = $1
         ORDER BY o.pos",
    )
    .bind(locale)
    .bind(names)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(en, name, image)| (name.unwrap_or(en), image))
        .collect())
}

async fn named_natahgasa(
    pool: &PgPool,
    locale: Option<&str>,
    report: &NatahReport,
) -> sqlx::Result<Value> {
    let mut names: Vec<&str> = report.offers.iter().map(|o| o.name.as_str()).collect();
    for o in &report.offers {
        names.extend(o.costs.iter().map(|c| c.currency.as_str()));
    }
    let named = named_by_english(pool, locale, &names).await?;
    let lookup = |en: &str| {
        let i = names.iter().position(|n| *n == en).unwrap_or(0);
        named[i].clone()
    };
    let offers: Vec<Value> = report
        .offers
        .iter()
        .map(|o| {
            let (name, image) = lookup(&o.name);
            let costs: Vec<Value> = o
                .costs
                .iter()
                .map(|c| json!({ "name": lookup(&c.currency).0, "name_en": c.currency, "amount": c.amount }))
                .collect();
            json!({
                "id": o.name, "name": name, "name_en": o.name, "image": image,
                "quantity": o.quantity, "costs": costs,
            })
        })
        .collect();
    Ok(json!({ "observed": report.observed, "offers": offers }))
}

async fn stored<T: serde::de::DeserializeOwned>(
    pool: &PgPool,
    source: &str,
) -> sqlx::Result<Option<T>> {
    let data: Option<Value> = sqlx::query_scalar("SELECT data FROM vendor_stock WHERE source = $1")
        .bind(source)
        .fetch_optional(pool)
        .await?;
    // written by an older version: as if not read yet
    Ok(data.and_then(|d| serde_json::from_value(d).ok()))
}

/// The answer of `GET /vendors`. `null` = not read yet.
pub async fn current(pool: &PgPool, locale: Option<&str>) -> sqlx::Result<Value> {
    let world: Option<World> = stored(pool, "world").await?;
    let acrithis: Option<Reported> = stored(pool, "acrithis").await?;
    let natahgasa = match stored::<NatahReport>(pool, "natahgasa").await? {
        Some(r) => named_natahgasa(pool, locale, &r).await?,
        None => Value::Null,
    };
    let mut out = json!({
        "baro": null, "varzia": null, "circuit": [], "acrithis": acrithis, "natahgasa": natahgasa,
    });
    let Some(world) = world else {
        return Ok(out);
    };
    for (key, trader) in [("baro", &world.baro), ("varzia", &world.varzia)] {
        if let Some(t) = trader {
            out[key] = json!({
                "activation": t.activation, "expiry": t.expiry, "node": t.node,
                "offers": named_offers(pool, locale, &t.offers).await?,
            });
        }
    }
    let mut weeks = Vec::new();
    for w in &world.circuit {
        weeks.push(json!({
            "activation": w.activation, "expiry": w.expiry,
            "normal": named_choices(pool, locale, &w.normal).await?,
            "hard": named_choices(pool, locale, &w.hard).await?,
        }));
    }
    out["circuit"] = json!(weeks);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_paths() {
        let cases = [
            (
                "/Lotus/X/MPVSevagothPrimeSinglePack",
                "Sevagoth Prime Single Pack",
            ),
            ("CeramicDagger", "Ceramic Dagger"),
            (
                "MPVNavicPrimeSentAccessories",
                "Navic Prime Sentinel Accessories",
            ),
            ("Nekros", "Nekros"),
            ("Dual Ichor", "Dual Ichor"),
            ("/Lotus/X/TC2025OrokinScarf", "TC2025 Orokin Scarf"),
        ];
        for (path, name) in cases {
            assert_eq!(name_from_path(path), name);
        }
    }

    #[test]
    fn reads_the_wiki_report() {
        let page = "<!-- names:\nForma\n-->{{#vardefine:AcrithisObserved|December 28, 2026}}<!--\n\
            -->{{#vardefine:AcrithisItem1|10,000 Kuva}}<!--\n-->{{#vardefine:AcrithisItem2|Forma}}<!--\n\
            --><noinclude>{{#var:AcrithisObserved}}: {{#var:AcrithisItem1}}</noinclude>";
        let found = parse_acrithis(page).unwrap();
        assert_eq!(found.observed, 1_798_416_000_000);
        assert_eq!(found.items, ["10,000 Kuva", "Forma"]);
        assert_eq!(parse_acrithis("{{#vardefine:AcrithisItem1|Forma}}"), None);
        assert_eq!(
            parse_acrithis(
                "{{#vardefine:AcrithisObserved|soon}}{{#vardefine:AcrithisItem1|Forma}}"
            ),
            None
        );
    }

    #[test]
    fn reads_natahgasas_report() {
        let page = "Weekly Rotation - Updated December, 28th\nResets every Monday\n\
            {{OfferingsBox|AuraForma.png|Omni Forma|Omni Forma|Chips|29,740|currency2=Universal Amniotika|cost2=70}}\n\
            {{OfferingsBox|Vosfor.png|Vosfor Cache|5 X Vosfor Cache|Universal Amniotika|50|currency2=Sentient Vitalizer|cost2=450}}\n\
            {{OfferingsBox|Kuva.png|Kuva|Kuva|Chips|oops}}\n\
            {{PrettyCollapsible|Previously-Offered Wares}}{{OfferingsBox|X.png|Umbra Forma|Umbra Forma|Chips|1}}";
        let dec_30_2026 = 1_798_588_800_000;
        let found = parse_natahgasa(page, dec_30_2026).unwrap();
        assert_eq!(found.observed, 1_798_416_000_000, "December 28, 2026");
        assert_eq!(
            found.offers,
            [
                NatahOffer {
                    name: "Omni Forma".into(),
                    quantity: 1,
                    costs: vec![
                        Cost {
                            currency: "Chips".into(),
                            amount: 29_740
                        },
                        Cost {
                            currency: "Universal Amniotika".into(),
                            amount: 70
                        },
                    ],
                },
                NatahOffer {
                    name: "Vosfor Cache".into(),
                    quantity: 5,
                    costs: vec![
                        Cost {
                            currency: "Universal Amniotika".into(),
                            amount: 50
                        },
                        Cost {
                            currency: "Sentient Vitalizer".into(),
                            amount: 450
                        },
                    ],
                },
            ]
        );
        // read on January 2: the December report is from the year before
        let jan_2_2027 = 1_798_848_000_000;
        assert_eq!(
            parse_natahgasa(page, jan_2_2027).unwrap().observed,
            1_798_416_000_000
        );
        assert_eq!(
            parse_natahgasa("{{OfferingsBox|a|b|c|Chips|1}}", dec_30_2026),
            None
        );
    }

    #[test]
    fn a_broken_world_state_is_refused() {
        assert!(parse_world(&json!({ "error": "x" })).is_err());
    }
}
