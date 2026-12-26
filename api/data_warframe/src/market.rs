//! Lista de itens do warframe.market, o site de trocas entre jogadores.
//!
//! A DE não publica quais itens são trocáveis: o que está nessa lista é. Cada entrada traz
//! o `gameRef` (o uniqueName da DE), o nome em inglês e o `slug` da página
//! (`warframe.market/items/<slug>`). Só a lista é lida: nada de preços ou ofertas.

use std::time::Duration;

use anyhow::Context;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Menos que isso é resposta quebrada: mantém a lista anterior.
pub const MIN_ITEMS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketItem {
    pub slug: String,
    /// uniqueName da DE; alguns itens (pacotes, variantes) não têm.
    pub game_ref: Option<String>,
    pub name_en: String,
}

#[derive(Debug, Clone)]
pub struct MarketClient {
    http: reqwest::Client,
    base: String,
}

impl MarketClient {
    pub fn new(base: &str, user_agent: &str) -> Self {
        Self {
            http: reqwest::Client::builder()
                .user_agent(user_agent)
                .timeout(Duration::from_secs(60))
                .build()
                .expect("cliente HTTP"),
            base: base.trim_end_matches('/').to_string(),
        }
    }

    pub fn items_url(&self) -> String {
        format!("{}/v2/items", self.base)
    }

    pub async fn items(&self) -> anyhow::Result<Vec<MarketItem>> {
        let body: Value = self
            .http
            .get(self.items_url())
            .header("Language", "en")
            .send()
            .await
            .context("warframe.market fora do ar")?
            .error_for_status()
            .context("warframe.market recusou o pedido")?
            .json()
            .await
            .context("resposta do warframe.market não é JSON")?;
        Ok(parse(&body))
    }
}

/// O slug vai num endereço do site: só aceita o formato que o market usa.
fn valid_slug(slug: &str) -> bool {
    (1..=120).contains(&slug.len())
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Entradas válidas de `{"data": [{slug, gameRef, i18n: {en: {name}}}]}`, sem repetir slug.
pub fn parse(body: &Value) -> Vec<MarketItem> {
    let mut items: Vec<MarketItem> = body["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| {
            let slug = i["slug"].as_str().filter(|s| valid_slug(s))?;
            let name = i["i18n"]["en"]["name"]
                .as_str()
                .map(str::trim)
                .filter(|n| !n.is_empty() && n.len() <= 200)?;
            let game_ref = i["gameRef"]
                .as_str()
                .filter(|g| g.starts_with("/Lotus/") && g.len() <= 300)
                .map(str::to_owned);
            Some(MarketItem {
                slug: slug.into(),
                game_ref,
                name_en: name.into(),
            })
        })
        .collect();
    items.sort_by(|a, b| a.slug.cmp(&b.slug));
    items.dedup_by(|a, b| a.slug == b.slug);
    items
}

/// Muda só quando a lista muda: evita regravar a tabela a cada sincronização.
pub fn signature(items: &[MarketItem]) -> String {
    let mut h = Sha256::new();
    for i in items {
        h.update(i.slug.as_bytes());
        h.update([0]);
        h.update(i.game_ref.as_deref().unwrap_or_default().as_bytes());
        h.update([0]);
        h.update(i.name_en.as_bytes());
        h.update([1]);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn le_a_lista_e_descarta_o_que_nao_serve() {
        let body = json!({ "apiVersion": "0.1", "data": [
            { "slug": "volt_prime_set", "gameRef": "/Lotus/Powersuits/Volt/VoltPrime",
              "i18n": { "en": { "name": "Volt Prime Set" } } },
            { "slug": "axi_a1_relic", "gameRef": "/Lotus/Types/Game/Projections/T4VoidProjectionE",
              "i18n": { "en": { "name": " Axi A1 Relic " } } },
            { "slug": "pacote", "gameRef": "", "i18n": { "en": { "name": "Pacote" } } },
            { "slug": "volt_prime_set", "gameRef": "/X", "i18n": { "en": { "name": "Repetido" } } },
            { "slug": "../admin", "gameRef": "/Lotus/X", "i18n": { "en": { "name": "Ruim" } } },
            { "slug": "sem_nome", "gameRef": "/Lotus/Y", "i18n": {} },
            { "slug": "Maiuscula", "i18n": { "en": { "name": "M" } } }
        ]});
        let items = parse(&body);
        assert_eq!(
            items,
            vec![
                MarketItem {
                    slug: "axi_a1_relic".into(),
                    game_ref: Some("/Lotus/Types/Game/Projections/T4VoidProjectionE".into()),
                    name_en: "Axi A1 Relic".into(),
                },
                MarketItem {
                    slug: "pacote".into(),
                    game_ref: None,
                    name_en: "Pacote".into(),
                },
                MarketItem {
                    slug: "volt_prime_set".into(),
                    game_ref: Some("/Lotus/Powersuits/Volt/VoltPrime".into()),
                    name_en: "Volt Prime Set".into(),
                },
            ]
        );
        assert!(parse(&json!({ "error": "x" })).is_empty());
    }

    #[test]
    fn assinatura_muda_com_a_lista() {
        let a = parse(&json!({ "data": [
            { "slug": "a", "gameRef": "/Lotus/A", "i18n": { "en": { "name": "A" } } }
        ]}));
        let b = parse(&json!({ "data": [
            { "slug": "a", "gameRef": "/Lotus/B", "i18n": { "en": { "name": "A" } } }
        ]}));
        assert_eq!(signature(&a), signature(&a.clone()));
        assert_ne!(signature(&a), signature(&b));
    }
}
